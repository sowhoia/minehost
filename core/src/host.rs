//! Хост-сессия: принимает гостей и проксирует их в локальный Minecraft.
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use iroh::endpoint::{Connection, SendDatagramError};
use iroh::{Endpoint, SecretKey};
use tokio::io::BufReader;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, watch};

use crate::events::Event;
use crate::{invite, net, protocol};

#[derive(Debug, Clone, serde::Serialize)]
pub struct BlockedPeer {
    pub id: String,
    pub name: String,
}

pub struct HostOptions {
    /// Локальный порт Minecraft (LAN-мир или выделенный сервер).
    pub port: u16,
    /// Имя мира — уйдёт гостям и попадёт в их LAN-список.
    pub world_name: String,
    /// Постоянный ключ хоста (стабильный NodeId между запусками).
    pub secret_key: Option<SecretKey>,
    /// false — герметичный режим для тестов.
    pub use_relays: bool,
    /// Отдельный локальный UDP-порт голосового мода (None → используется `port`).
    pub voice_port: Option<u16>,
    /// Лимит одновременно подключённых гостей (None или Some(0) → без лимита).
    pub max_players: Option<usize>,
}

type ConnMap = Arc<tokio::sync::Mutex<HashMap<String, Connection>>>;
type NameMap = Arc<tokio::sync::Mutex<HashMap<String, String>>>;
type BlockedMap = Arc<tokio::sync::Mutex<HashMap<String, String>>>;

pub struct HostSession {
    pub invite_code: String,
    /// Тот же код, но кликабельной ссылкой — её и отправляют друзьям.
    /// Схему `minehost://` знает только `invite`, чтобы её не пришлось
    /// повторять во фронтенде и не забыть поправить в одном из двух мест.
    pub invite_link: String,
    world_name: String,
    port: u16,
    voice_port: u16,
    events: Option<mpsc::Receiver<Event>>,
    endpoint: Endpoint,
    accept_task: std::sync::Mutex<Option<tokio::task::JoinHandle<()>>>,
    conns: ConnMap,
    peer_names: NameMap,
    blocked: BlockedMap,
    locked: Arc<AtomicBool>,
    max_players: Arc<AtomicUsize>,
}

impl HostSession {
    /// Receiver событий (забирается один раз — для UI).
    pub fn take_events(&mut self) -> Option<mpsc::Receiver<Event>> {
        self.events.take()
    }

    /// Выгоняет гостя и заносит в блок-лист (до конца сессии или unban).
    pub async fn kick(&self, id: &str) -> bool {
        // Строгий порядок локов везде: blocked → conns → peer_names.
        // Держим blocked и conns одновременно — иначе гость, прошедший
        // проверку блок-листа мгновением раньше, попадёт в conns уже после
        // remove: kick вернёт false, а кикнутый останется в игре.
        let mut blocked = self.blocked.lock().await;
        let mut conns = self.conns.lock().await;
        let known_name = self.peer_names.lock().await.remove(id);
        blocked
            .entry(id.to_string())
            .and_modify(|existing| {
                if let Some(ref name) = known_name {
                    *existing = name.clone();
                }
            })
            .or_insert_with(|| known_name.unwrap_or_else(|| id.to_string()));
        match conns.remove(id) {
            Some(c) => {
                c.close(0u32.into(), b"kicked");
                true
            }
            None => false,
        }
    }

    /// Убирает гостя из блок-листа, позволяя ему подключиться снова.
    pub async fn unban(&self, id: &str) -> bool {
        self.blocked.lock().await.remove(id).is_some()
    }

    /// Список заблокированных гостей (отсортированный по имени и id).
    pub async fn blocked_peers(&self) -> Vec<BlockedPeer> {
        let blocked = self.blocked.lock().await;
        let mut peers: Vec<BlockedPeer> = blocked
            .iter()
            .map(|(id, name)| BlockedPeer { id: id.clone(), name: name.clone() })
            .collect();
        peers.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        peers
    }

    /// Блокирует приём новых гостей, не выкидывая уже подключённых.
    pub fn set_locked(&self, locked: bool) {
        self.locked.store(locked, Ordering::Relaxed);
    }

    pub fn is_locked(&self) -> bool {
        self.locked.load(Ordering::Relaxed)
    }

    /// Обновляет лимит гостей (None или Some(0) — без ограничения).
    pub fn set_max_players(&self, max: Option<usize>) {
        self.max_players.store(max.unwrap_or(0), Ordering::Relaxed);
    }

    /// Сообщает iroh о смене сети (Wi-Fi/VPN/интерфейсы) для немедленного ребинда.
    pub async fn refresh_network(&self) {
        self.endpoint.network_change().await;
    }

    pub fn world_name(&self) -> &str {
        &self.world_name
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn voice_port(&self) -> u16 {
        self.voice_port
    }

    /// Диагностика всех активных гостевых соединений.
    pub async fn diagnostics(&self) -> Vec<crate::net::Diagnostics> {
        let conns: Vec<Connection> = self.conns.lock().await.values().cloned().collect();
        let mut out = Vec::new();
        for c in conns {
            out.push(crate::net::diagnostics(&self.endpoint, &c).await);
        }
        out
    }

    pub async fn shutdown(&self) {
        let handle = self.accept_task.lock().unwrap_or_else(|e| e.into_inner()).take();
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

impl Drop for HostSession {
    fn drop(&mut self) {
        if let Some(h) = self.accept_task.lock().unwrap_or_else(|e| e.into_inner()).take() {
            h.abort();
        }
    }
}

pub async fn start(opts: HostOptions) -> Result<HostSession> {
    let endpoint = net::make_endpoint(opts.secret_key.clone(), opts.use_relays).await?;
    if opts.use_relays {
        // Дождаться релея, чтобы тикет содержал relay url. С таймаутом:
        // без интернета online() висит вечно, а «хост не стартует» хуже,
        // чем тикет без релея (прямые адреса в нём всё равно есть).
        if tokio::time::timeout(Duration::from_secs(10), endpoint.online()).await.is_err() {
            tracing::warn!("релей недоступен за 10 с — стартуем без него");
        }
    }
    let addr = endpoint.addr();
    let invite_code = invite::encode(&addr);
    let invite_link = invite::encode_link(&addr);
    let (tx, rx) = mpsc::channel::<Event>(64);
    let _ = tx.try_send(Event::HostReady { invite_code: invite_code.clone() });

    let conns: ConnMap = Arc::new(tokio::sync::Mutex::new(HashMap::new()));
    let peer_names: NameMap = Arc::new(tokio::sync::Mutex::new(HashMap::new()));
    let blocked: BlockedMap = Arc::new(tokio::sync::Mutex::new(HashMap::new()));
    let locked = Arc::new(AtomicBool::new(false));
    let max_players = Arc::new(AtomicUsize::new(opts.max_players.unwrap_or(0)));

    let ep = endpoint.clone();
    let port = opts.port;
    let voice_port = opts.voice_port.unwrap_or(opts.port);
    let info_voice_port = opts.voice_port.filter(|&vp| vp != opts.port);
    let world_name = opts.world_name.clone();
    let accept_conns = conns.clone();
    let accept_names = peer_names.clone();
    let accept_blocked = blocked.clone();
    let accept_locked = locked.clone();
    let accept_max = max_players.clone();
    // Пробер живёт, пока жив accept_task (он держит receiver).
    let mc_status = spawn_mc_prober(port);
    let accept_task = tokio::spawn(async move {
        while let Some(incoming) = ep.accept().await {
            let world_name = world_name.clone();
            let tx = tx.clone();
            let conns = accept_conns.clone();
            let peer_names = accept_names.clone();
            let blocked = accept_blocked.clone();
            let locked = accept_locked.clone();
            let max_players = accept_max.clone();
            let mc_status = mc_status.clone();
            // Хендшейк — в отдельной задаче: медленный или зависший гость
            // не мешает подключаться остальным.
            tokio::spawn(async move {
                let Ok(conn) = incoming.await else { return };
                let id = conn.remote_id().to_string();
                // Порядок локов тот же, что в kick (blocked → conns), и оба
                // держим до конца вставки — иначе одновременный kick пройдёт
                // между проверкой и insert и потеряет это соединение.
                {
                    let blocked = blocked.lock().await;
                    let mut conns = conns.lock().await;
                    if blocked.contains_key(&id) {
                        conn.close(0u32.into(), b"blocked");
                        return;
                    }
                    if locked.load(Ordering::Relaxed) {
                        conn.close(0u32.into(), b"locked");
                        return;
                    }
                    let max = max_players.load(Ordering::Relaxed);
                    if max > 0 && !conns.contains_key(&id) && conns.len() >= max {
                        conn.close(0u32.into(), b"full");
                        return;
                    }
                    if let Some(old) = conns.insert(id, conn.clone()) {
                        old.close(0u32.into(), b"replaced");
                    }
                }
                handle_conn(
                    conn,
                    port,
                    voice_port,
                    info_voice_port,
                    world_name,
                    tx,
                    conns,
                    peer_names,
                    mc_status,
                )
                .await;
            });
        }
    });

    Ok(HostSession {
        invite_code,
        invite_link,
        world_name: opts.world_name,
        port,
        voice_port,
        events: Some(rx),
        endpoint,
        accept_task: std::sync::Mutex::new(Some(accept_task)),
        conns,
        peer_names,
        blocked,
        locked,
        max_players,
    })
}

/// Один пробер на сессию: гости читают кэш из watch-канала вместо того, чтобы
/// на каждый Ping каждого гостя открывать своё TCP-соединение к Minecraft
/// (спам подключений на сервер + до 500 мс блокировки контрольного канала).
fn spawn_mc_prober(port: u16) -> watch::Receiver<bool> {
    let (tx, rx) = watch::channel(true);
    tokio::spawn(async move {
        loop {
            let online = tokio::time::timeout(
                Duration::from_millis(750),
                TcpStream::connect((Ipv4Addr::LOCALHOST, port)),
            )
            .await
            .map(|r| r.is_ok())
            .unwrap_or(false);
            if tx.send(online).is_err() {
                break; // сессия закрыта — читателей больше нет
            }
            let delay = if online { Duration::from_secs(5) } else { Duration::from_secs(2) };
            tokio::select! {
                _ = tx.closed() => break,
                _ = tokio::time::sleep(delay) => {}
            }
        }
    });
    rx
}

#[allow(clippy::too_many_arguments)]
async fn handle_conn(
    conn: Connection,
    port: u16,
    voice_port: u16,
    info_voice_port: Option<u16>,
    world_name: String,
    tx: mpsc::Sender<Event>,
    conns: ConnMap,
    peer_names: NameMap,
    mc_status: watch::Receiver<bool>,
) {
    let id_str = conn.remote_id().to_string();
    let hello_done = Arc::new(AtomicBool::new(false));

    // Зомби-соединение без Hello не должно вечно занимать слот игрока.
    let hello_watchdog = net::AbortOnDrop({
        let conn = conn.clone();
        let hello_done = hello_done.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(10)).await;
            if !hello_done.load(Ordering::Acquire) {
                conn.close(0u32.into(), b"hello timeout");
            }
        })
    });

    // Мост датаграмм для голосовых модов.
    let voice_task = net::AbortOnDrop(tokio::spawn(datagram_bridge_host(conn.clone(), voice_port)));

    // Статус-тикер (rtt + путь + скорость) сам завершится по закрытию соединения.
    let status_task = net::AbortOnDrop(net::spawn_status_ticker(&conn, tx.clone()));

    loop {
        match conn.accept_bi().await {
            Ok((send, recv)) => {
                let tx = tx.clone();
                let world = world_name.clone();
                let id = id_str.clone();
                let mc_status = mc_status.clone();
                let peer_names = peer_names.clone();
                let hello_done = hello_done.clone();
                tokio::spawn(async move {
                    if let Err(e) = handle_stream(
                        send,
                        recv,
                        port,
                        info_voice_port,
                        world,
                        id,
                        tx,
                        mc_status,
                        peer_names,
                        hello_done,
                    )
                    .await
                    {
                        tracing::debug!("stream ended: {e:#}");
                    }
                });
            }
            Err(_) => {
                // Гость мог успеть переподключиться: запись в карте тогда уже
                // принадлежит новому соединению. Удалять её и слать GuestLeft
                // по смерти старого — значит «выкинуть» живого гостя из UI
                // и потерять его для kick/diagnostics.
                // Порядок локов: conns → peer_names.
                let replaced = {
                    let mut map = conns.lock().await;
                    let mut names = peer_names.lock().await;
                    match map.get(&id_str) {
                        Some(c) if c.stable_id() != conn.stable_id() => true,
                        Some(_) => {
                            map.remove(&id_str);
                            names.remove(&id_str);
                            false
                        }
                        None => {
                            names.remove(&id_str);
                            false
                        }
                    }
                };
                if !replaced && hello_done.load(Ordering::Acquire) {
                    let _ = tx.send(Event::GuestLeft { id: id_str.clone() }).await;
                }
                break;
            }
        }
    }

    hello_watchdog.0.abort();
    voice_task.0.abort();
    status_task.0.abort();
}

#[allow(clippy::too_many_arguments)]
async fn handle_stream(
    mut send: iroh::endpoint::SendStream,
    mut recv: iroh::endpoint::RecvStream,
    port: u16,
    info_voice_port: Option<u16>,
    world_name: String,
    guest_id: String,
    tx: mpsc::Sender<Event>,
    mc_status: watch::Receiver<bool>,
    peer_names: NameMap,
    hello_done: Arc<AtomicBool>,
) -> Result<()> {
    let mut tag = [0u8; 1];
    recv.read_exact(&mut tag).await?;
    match tag[0] {
        protocol::STREAM_TCP => {
            let tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
            net::configure_tcp(&tcp);
            net::splice_tcp_quic(tcp, send, recv).await;
        }
        protocol::STREAM_CTRL => {
            // Контрольные сообщения не должны стоять в очереди за чанками.
            let _ = send.set_priority(1);
            let mut reader = BufReader::new(recv);
            while let Some(msg) = protocol::read_msg(&mut reader).await? {
                match msg {
                    protocol::CtrlMsg::Hello { name } => {
                        if !hello_done.swap(true, Ordering::AcqRel) {
                            peer_names.lock().await.insert(guest_id.clone(), name.clone());
                            let _ =
                                tx.send(Event::GuestJoined { id: guest_id.clone(), name }).await;
                        }
                        protocol::write_msg(
                            &mut send,
                            &protocol::CtrlMsg::Info {
                                world_name: world_name.clone(),
                                voice_port: info_voice_port,
                            },
                        )
                        .await?;
                    }
                    protocol::CtrlMsg::Ping { seq } => {
                        // Кэш общего пробера: гость покажет «хост офлайн» вместо
                        // молчаливо мёртвого мира, а Pong уходит мгновенно.
                        let mc_online = *mc_status.borrow();
                        protocol::write_msg(&mut send, &protocol::CtrlMsg::Pong { seq, mc_online })
                            .await?;
                    }
                    _ => {}
                }
            }
        }
        other => tracing::warn!("unknown stream tag {other}"),
    }
    Ok(())
}

/// Мост QUIC-датаграммы ↔ локальный UDP (голосовые моды).
/// На каждое соединение — свой сокет: ответы сервера уходят нужному гостю.
/// Один select-цикл: выходит вместе с соединением, сирот не оставляет.
async fn datagram_bridge_host(conn: Connection, port: u16) {
    let Ok(sock) = tokio::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await else {
        return;
    };
    if sock.connect((Ipv4Addr::LOCALHOST, port)).await.is_err() {
        return;
    }
    let mut buf = vec![0u8; 65535];
    loop {
        tokio::select! {
            dgram = conn.read_datagram() => match dgram {
                Ok(d) => { let _ = sock.send(&d).await; }
                Err(_) => break, // соединение закрыто
            },
            incoming = sock.recv(&mut buf) => match incoming {
                Ok(n) => {
                    if conn.max_datagram_size().is_some_and(|max| n > max) {
                        continue;
                    }
                    match conn.send_datagram(bytes::Bytes::copy_from_slice(&buf[..n])) {
                        // Пакет больше MTU пути — дропаем кадр, мост живёт дальше.
                        Ok(()) | Err(SendDatagramError::TooLarge) => {}
                        Err(_) => break,
                    }
                }
                // ECONNREFUSED от ICMP «порт недоступен» (голосовой мод ещё не
                // запущен) — не повод навсегда убивать мост.
                Err(_) => tokio::time::sleep(Duration::from_millis(200)).await,
            },
        }
    }
}
