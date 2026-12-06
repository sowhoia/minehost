//! Гостевая сессия: локальный прокси + LAN-маяк + переподключение.
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use iroh::endpoint::{Connection, ConnectionError, SendDatagramError};
use iroh::{Endpoint, EndpointAddr};
use tokio::io::BufReader;
use tokio::net::{TcpListener, UdpSocket};
use tokio::sync::{mpsc, Notify};

use crate::events::Event;
use crate::lan::{LanAnnounce, LanBeacon};
use crate::{invite, net, protocol, ALPN};

pub struct GuestOptions {
    pub code: String,
    pub player_name: String,
    pub use_relays: bool,
    /// None → пробуем 25565, иначе эфемерный.
    pub preferred_port: Option<u16>,
}

type SharedConn = Arc<tokio::sync::Mutex<Option<Connection>>>;

pub struct GuestSession {
    pub local_port: u16,
    events: Option<mpsc::Receiver<Event>>,
    endpoint: Endpoint,
    main_task: std::sync::Mutex<Option<tokio::task::JoinHandle<()>>>,
    current_conn: SharedConn,
    reconnect_trigger: Arc<Notify>,
}

impl GuestSession {
    pub fn take_events(&mut self) -> Option<mpsc::Receiver<Event>> {
        self.events.take()
    }

    /// Снимок состояния соединения с хостом (None — не подключены).
    pub async fn diagnostics(&self) -> Option<crate::net::Diagnostics> {
        let conn = self.current_conn.lock().await.clone()?;
        Some(crate::net::diagnostics(&self.endpoint, &conn).await)
    }

    /// Сообщает iroh о смене сети (Wi-Fi/VPN/интерфейсы).
    pub async fn refresh_network(&self) {
        self.endpoint.network_change().await;
    }

    /// Переинициализирует сеть и будит цикл переподключения, не дожидаясь backoff.
    pub async fn reconnect_now(&self) {
        self.endpoint.network_change().await;
        self.reconnect_trigger.notify_one();
    }

    pub async fn shutdown(&self) {
        let handle = self.main_task.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(ref h) = handle {
            h.abort();
        }
        self.endpoint.close().await;
        if let Some(h) = handle {
            let _ = h.await;
        }
    }

    pub async fn close(self) {
        self.shutdown().await;
    }
}

impl Drop for GuestSession {
    fn drop(&mut self) {
        if let Some(h) = self.main_task.lock().unwrap_or_else(|e| e.into_inner()).take() {
            h.abort();
        }
    }
}

/// Пауза перед N-й попыткой переподключения: 0.5 → 1 → 2 → 4 → 8 → 15 с.
/// Обрыв чаще всего устраним мгновенно (хост перезапустился, сеть моргнула),
/// поэтому начинаем быстро; потолок 15 с — чтобы не спамить мёртвый адрес.
pub fn backoff(attempt: u32) -> Duration {
    let ms = 500u64 << attempt.saturating_sub(1).min(5);
    Duration::from_millis(ms.min(15_000))
}

async fn bind_local(preferred: Option<u16>) -> Result<TcpListener> {
    if let Some(p) = preferred {
        return Ok(TcpListener::bind((Ipv4Addr::LOCALHOST, p)).await?);
    }
    match TcpListener::bind((Ipv4Addr::LOCALHOST, 25565)).await {
        Ok(l) => Ok(l),
        Err(_) => Ok(TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?),
    }
}

pub async fn join(opts: GuestOptions) -> Result<GuestSession> {
    let addr = invite::decode(&opts.code)?;
    let endpoint = net::make_endpoint(None, opts.use_relays).await?;
    let listener = bind_local(opts.preferred_port).await.context("bind local proxy")?;
    let local_port = listener.local_addr()?.port();
    let (tx, rx) = mpsc::channel::<Event>(64);
    let current_conn: SharedConn = Default::default();
    let reconnect_trigger = Arc::new(Notify::new());

    let ep = endpoint.clone();
    let name = opts.player_name.clone();
    let conn_slot = current_conn.clone();
    let trigger = reconnect_trigger.clone();
    let main_task =
        tokio::spawn(run_guest(ep, addr, listener, local_port, name, tx, conn_slot, trigger));

    Ok(GuestSession {
        local_port,
        events: Some(rx),
        endpoint,
        main_task: std::sync::Mutex::new(Some(main_task)),
        current_conn,
        reconnect_trigger,
    })
}

/// Главный цикл: подключение → обслуживание → переподключение с backoff.
#[allow(clippy::too_many_arguments)]
async fn run_guest(
    ep: Endpoint,
    addr: EndpointAddr,
    listener: TcpListener,
    local_port: u16,
    player_name: String,
    tx: mpsc::Sender<Event>,
    conn_slot: SharedConn,
    reconnect_trigger: Arc<Notify>,
) {
    // Голосовой UDP-сокет и маршрут последнего клиента живут через
    // переподключения: перебинд на каждый reconnect гонялся со старой
    // задачей за порт, проигрывал и оставлял голос мёртвым до конца сессии.
    let last_route: SharedVoiceRoute = Default::default();
    let mut voice_sock: Option<Arc<UdpSocket>> = None;
    let mut secondary_voice: Option<(u16, Arc<UdpSocket>)> = None;

    let mut attempt: u32 = 0;
    loop {
        if voice_sock.is_none() {
            match UdpSocket::bind((Ipv4Addr::LOCALHOST, local_port)).await {
                Ok(s) => voice_sock = Some(Arc::new(s)),
                Err(e) => {
                    tracing::warn!("UDP {local_port} занят — голосовые моды не будут работать: {e}")
                }
            }
        }
        // Таймаут — чтобы зависший хендшейк (смена сети, полумёртвый NAT)
        // не останавливал цикл переподключения навсегда.
        match tokio::time::timeout(Duration::from_secs(15), ep.connect(addr.clone(), ALPN)).await {
            Ok(Ok(conn)) => {
                *conn_slot.lock().await = Some(conn.clone());
                let res = serve_conn(
                    &conn,
                    &listener,
                    local_port,
                    &player_name,
                    &tx,
                    voice_sock.clone(),
                    &mut secondary_voice,
                    last_route.clone(),
                    &mut attempt,
                )
                .await;
                let reason = format_close_reason(&conn, res.as_ref().err());
                *conn_slot.lock().await = None;
                // Явно закрываем: живые клоны Connection (мост датаграмм) не
                // должны держать старое соединение параллельно с новым.
                conn.close(0u32.into(), b"reconnect");
                let _ = tx.send(Event::Disconnected { reason }).await;
            }
            Ok(Err(e)) => tracing::debug!("connect failed: {e:#}"),
            Err(_) => tracing::debug!("connect timed out"),
        }
        attempt += 1;
        if attempt.is_multiple_of(3) {
            ep.network_change().await;
        }
        let _ = tx.send(Event::Reconnecting { attempt }).await;
        tokio::select! {
            _ = tokio::time::sleep(backoff(attempt)) => {}
            _ = reconnect_trigger.notified() => {}
        }
    }
}

/// Преобразует причину закрытия QUIC-соединения хостом в понятное сообщение.
fn format_close_reason(conn: &Connection, err: Option<&anyhow::Error>) -> String {
    if let Some(ConnectionError::ApplicationClosed(close)) = conn.close_reason() {
        match close.reason.as_ref() {
            b"blocked" => return "хост заблокировал ваше подключение".into(),
            b"locked" => return "вход в мир закрыт хостом".into(),
            b"full" => return "мир заполнен (достигнут лимит игроков)".into(),
            b"kicked" => return "вы были кикнуты хостом".into(),
            _ => {}
        }
    }
    match err {
        Some(e) => format!("{e:#}"),
        None => "connection closed".into(),
    }
}

/// Обслуживает одно соединение до его закрытия.
#[allow(clippy::too_many_arguments)]
async fn serve_conn(
    conn: &Connection,
    listener: &TcpListener,
    local_port: u16,
    player_name: &str,
    tx: &mpsc::Sender<Event>,
    voice_sock: Option<Arc<UdpSocket>>,
    secondary_voice: &mut Option<(u16, Arc<UdpSocket>)>,
    last_route: SharedVoiceRoute,
    attempt: &mut u32,
) -> Result<()> {
    // Контрольный канал: hello → info, дальше ping-тикер.
    let (mut ctrl_send, ctrl_recv) = conn.open_bi().await?;
    // Пинги не должны стоять в очереди за чанками мира.
    let _ = ctrl_send.set_priority(1);
    ctrl_send.write_all(&[protocol::STREAM_CTRL]).await?;
    protocol::write_msg(
        &mut ctrl_send,
        &protocol::CtrlMsg::Hello { name: player_name.to_string() },
    )
    .await?;
    let mut ctrl_reader = BufReader::new(ctrl_recv);

    // Ждём Info с именем мира (и опциональным voice_port), поднимаем LAN-маяк.
    let (world_name, voice_port) =
        match tokio::time::timeout(Duration::from_secs(10), protocol::read_msg(&mut ctrl_reader))
            .await
            .context("таймаут ожидания Info от хоста")??
        {
            Some(protocol::CtrlMsg::Info { world_name, voice_port }) => (world_name, voice_port),
            other => anyhow::bail!("ожидал Info, получил {other:?}"),
        };
    // Соединение принято хостом (не отбито blocked/locked/full) — сбрасываем backoff.
    *attempt = 0;
    // Маяк — UX-сахар: без него мир не появится в LAN-списке, но туннель
    // обязан жить (можно подключиться вручную по 127.0.0.1:порт).
    let _beacon =
        match LanBeacon::start(LanAnnounce { motd: format!("{world_name} ⚡"), port: local_port })
        {
            Ok(b) => Some(b),
            Err(e) => {
                tracing::warn!("LAN-маяк недоступен: {e:#}");
                None
            }
        };
    let _ =
        tx.send(Event::JoinedHost { local_port, world_name: world_name.clone(), voice_port }).await;

    // Если хост использует отдельный UDP-порт для голоса, пробуем забиндить
    // дополнительный локальный сокет (best-effort) и переиспользовать его через
    // переподключения, чтобы не ловить EADDRINUSE на реконнекте.
    let secondary_sock = match voice_port {
        Some(vp) if vp != local_port => match secondary_voice {
            Some((existing_vp, sock)) if *existing_vp == vp => Some(sock.clone()),
            slot => {
                *slot = None;
                *last_route.lock().await = None;
                match UdpSocket::bind((Ipv4Addr::LOCALHOST, vp)).await {
                    Ok(s) => {
                        let s = Arc::new(s);
                        *slot = Some((vp, s.clone()));
                        Some(s)
                    }
                    Err(e) => {
                        tracing::warn!("UDP {vp} (voice_port) занят: {e}");
                        None
                    }
                }
            }
        },
        _ => {
            *secondary_voice = None;
            *last_route.lock().await = None;
            None
        }
    };

    // Счётчик пропущенных Pong'ов: позволяет обнаружить мёртвый хост за ~6-8 с
    // вместо ожидания 15 с QUIC idle timeout.
    let missed_pings = Arc::new(AtomicU32::new(0));

    // Читаем ответы хоста: Pong несёт mc_online («хост офлайн» в UI).
    // Читать обязательно — иначе непрочитанные Pong'и со временем
    // упрутся во flow control контрольного потока.
    let mut pong_task = net::AbortOnDrop({
        let tx = tx.clone();
        let missed = missed_pings.clone();
        tokio::spawn(async move {
            let mut mc_online = true;
            while let Ok(Some(msg)) = protocol::read_msg(&mut ctrl_reader).await {
                if let protocol::CtrlMsg::Pong { mc_online: ok, .. } = msg {
                    missed.store(0, Ordering::Relaxed);
                    if ok != mc_online {
                        mc_online = ok;
                        let _ = tx.send(Event::HostMinecraftStatus { online: ok }).await;
                    }
                }
            }
        })
    });

    // Мост датаграмм для голосовых модов (один читатель conn.read_datagram()).
    let voice_task = if voice_sock.is_some() || secondary_sock.is_some() {
        Some(net::AbortOnDrop(tokio::spawn(datagram_bridge_guest(
            conn.clone(),
            voice_sock,
            secondary_sock,
            last_route,
        ))))
    } else {
        None
    };

    // Пинг-тикер поверх контрольного канала (поддерживает связь живой и
    // детектирует зависший хост).
    let ping_conn = conn.clone();
    let mut ping_send = ctrl_send;
    let ping_missed = missed_pings.clone();
    let mut ping_task = net::AbortOnDrop(tokio::spawn(async move {
        let mut seq = 0u64;
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            if ping_missed.load(Ordering::Relaxed) >= 3 {
                break;
            }
            seq += 1;
            ping_missed.fetch_add(1, Ordering::Relaxed);
            if protocol::write_msg(&mut ping_send, &protocol::CtrlMsg::Ping { seq }).await.is_err()
            {
                break;
            }
            if ping_conn.close_reason().is_some() {
                break;
            }
        }
    }));

    // Статус-тикер (rtt + путь + скорость).
    let status_task = net::AbortOnDrop(net::spawn_status_ticker(conn, tx.clone()));

    // Принимаем TCP от Minecraft, пока соединение живо.
    let result = loop {
        tokio::select! {
            accepted = listener.accept() => {
                let (tcp, _) = accepted?;
                net::configure_tcp(&tcp);
                let conn = conn.clone();
                tokio::spawn(async move {
                    let Ok((mut send, recv)) = conn.open_bi().await else { return };
                    if send.write_all(&[protocol::STREAM_TCP]).await.is_err() { return; }
                    net::splice_tcp_quic(tcp, send, recv).await;
                });
            }
            _ = &mut pong_task.0 => {
                if conn.close_reason().is_some() {
                    break Ok(());
                }
                break Err(anyhow::anyhow!("host ping timeout"));
            }
            _ = &mut ping_task.0 => {
                if conn.close_reason().is_some() {
                    break Ok(());
                }
                break Err(anyhow::anyhow!("host ping timeout"));
            }
            _ = conn.closed() => break Ok(()),
        }
    };

    ping_task.0.abort();
    status_task.0.abort();
    pong_task.0.abort();
    if let Some(ref task) = voice_task {
        task.0.abort();
    }
    result
}

/// Последний локальный маршрут голосового клиента (сокет + адрес отправителя):
/// ответы хоста возвращаются через тот же сокет, с которого пришёл последний пакет.
#[derive(Clone)]
struct LastVoiceRoute {
    sock: Arc<UdpSocket>,
    addr: SocketAddr,
}

type SharedVoiceRoute = Arc<tokio::sync::Mutex<Option<LastVoiceRoute>>>;

async fn recv_opt(
    sock: Option<&UdpSocket>,
    buf: &mut [u8],
) -> std::io::Result<(usize, SocketAddr)> {
    match sock {
        Some(s) => s.recv_from(buf).await,
        None => std::future::pending().await,
    }
}

/// Мост локальный UDP ↔ QUIC-датаграммы. Один select-цикл обслуживает основной
/// и опциональный voice_port сокеты, без второго читателя `conn.read_datagram()`.
async fn datagram_bridge_guest(
    conn: Connection,
    primary: Option<Arc<UdpSocket>>,
    secondary: Option<Arc<UdpSocket>>,
    last_route: SharedVoiceRoute,
) {
    let mut buf1 = vec![0u8; 65535];
    let mut buf2 = if secondary.is_some() { vec![0u8; 65535] } else { Vec::new() };
    loop {
        tokio::select! {
            dgram = conn.read_datagram() => match dgram {
                Ok(d) => {
                    let route = last_route.lock().await.clone();
                    if let Some(r) = route {
                        let _ = r.sock.send_to(&d, r.addr).await;
                    }
                }
                Err(_) => break, // соединение закрыто
            },
            incoming = recv_opt(primary.as_deref(), &mut buf1) => match incoming {
                Ok((n, src)) => {
                    if let Some(ref sock) = primary {
                        *last_route.lock().await = Some(LastVoiceRoute { sock: sock.clone(), addr: src });
                    }
                    if conn.max_datagram_size().is_some_and(|max| n > max) {
                        continue;
                    }
                    match conn.send_datagram(bytes::Bytes::copy_from_slice(&buf1[..n])) {
                        // Пакет больше MTU пути — дропаем кадр, мост живёт дальше.
                        Ok(()) | Err(SendDatagramError::TooLarge) => {}
                        Err(_) => break,
                    }
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(200)).await,
            },
            incoming = recv_opt(secondary.as_deref(), &mut buf2) => match incoming {
                Ok((n, src)) => {
                    if let Some(ref sock) = secondary {
                        *last_route.lock().await = Some(LastVoiceRoute { sock: sock.clone(), addr: src });
                    }
                    if conn.max_datagram_size().is_some_and(|max| n > max) {
                        continue;
                    }
                    match conn.send_datagram(bytes::Bytes::copy_from_slice(&buf2[..n])) {
                        Ok(()) | Err(SendDatagramError::TooLarge) => {}
                        Err(_) => break,
                    }
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(200)).await,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::backoff;
    use std::time::Duration;

    #[test]
    fn backoff_grows_and_caps() {
        assert_eq!(backoff(1), Duration::from_millis(500));
        assert_eq!(backoff(2), Duration::from_secs(1));
        assert_eq!(backoff(5), Duration::from_secs(8));
        assert_eq!(backoff(10), Duration::from_secs(15));
    }
}
