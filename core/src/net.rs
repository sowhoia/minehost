//! Адаптер над iroh::Endpoint. Вся специфика версии iroh — здесь.
use std::time::Duration;

use anyhow::Result;
use iroh::endpoint::{
    presets, AckFrequencyConfig, Connection, MtuDiscoveryConfig, PathId, QuicTransportConfig,
    RecvStream, SendStream, TransportAddrUsage, VarInt,
};
use iroh::{Endpoint, SecretKey, Watcher};
use tokio::sync::mpsc;

use crate::events::Event;
use crate::ALPN;

/// Guard, автоматически отменяющий tokio-задачу при дропе (в том числе при
/// отмене родительской задачи посреди `.await`).
pub(crate) struct AbortOnDrop(pub tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Буфер копирования TCP↔QUIC. Больше — меньше сисколлов на всплесках чанков;
/// задержки не добавляет (copy не ждёт заполнения буфера).
const COPY_BUF: usize = 64 * 1024;

/// relays=false — герметичный режим для тестов (без сети n0:
/// presets::Minimal ставит только обязательный crypto provider).
pub async fn make_endpoint(secret_key: Option<SecretKey>, relays: bool) -> Result<Endpoint> {
    let mut builder =
        if relays { Endpoint::builder(presets::N0) } else { Endpoint::builder(presets::Minimal) };
    builder = builder.alpns(vec![ALPN.to_vec()]);
    let mut ack_cfg = AckFrequencyConfig::default();
    ack_cfg
        .ack_eliciting_threshold(VarInt::from_u32(1))
        .max_ack_delay(Some(Duration::from_millis(5)));
    let mut mtu_cfg = MtuDiscoveryConfig::default();
    mtu_cfg.interval(Duration::from_secs(120));
    // Окна — компромисс «пропускная способность ↔ задержка». Гигантские окна
    // (16-64 МБ) — это bufferbloat: когда аплоад хоста медленнее, чем Minecraft
    // отдаёт чанки, туннель копит многосекундную очередь, пинг растёт без
    // предела, keep-alive'ы тонут за чанками и клиента выкидывает по таймауту.
    // 3 МБ на поток ≈ 120 Мбит/с при RTT 200 мс — логину в тяжёлый модпак
    // хватает, а очередь ограничена долями секунды; дальше backpressure по TCP
    // доходит до сервера, и Netty сам притормаживает отправку чанков.
    let transport = QuicTransportConfig::builder()
        .stream_receive_window(VarInt::from_u32(3 * 1024 * 1024))
        .receive_window(VarInt::from_u32(8 * 1024 * 1024))
        .send_window(8 * 1024 * 1024)
        // BBR держит очередь у бутылочного горлышка минимальной. Дефолтный
        // Cubic заполняет буферы домашнего роутера/релея до потерь — именно
        // так выглядит «пинг всё больше и больше» под нагрузкой.
        .congestion_controller_factory(std::sync::Arc::new(
            noq_proto::congestion::BbrConfig::default(),
        ))
        // Голосовые датаграммы: маленький буфер — лучше потерять кадр,
        // чем проиграть его с секундным опозданием.
        .datagram_send_buffer_size(64 * 1024)
        .datagram_receive_buffer_size(Some(64 * 1024))
        .initial_rtt(Duration::from_millis(80))
        .keep_alive_interval(Duration::from_secs(3))
        .default_path_keep_alive_interval(Duration::from_secs(3))
        .ack_frequency_config(Some(ack_cfg))
        .mtu_discovery_config(Some(mtu_cfg))
        .enable_segmentation_offload(true)
        // Дефолтные 30 с — это полминуты «призрака»: гость закрыл крышку
        // ноутбука, а хост всё ещё показывает его онлайн. Keep-alive каждые 3 с,
        // так что 15 с = несколько пропущенных подряд — мёртв.
        .max_idle_timeout(Some(VarInt::from_u32(15_000).into()))
        .build();
    builder = builder.transport_config(transport);
    if let Some(key) = secret_key {
        builder = builder.secret_key(key);
    }
    Ok(builder.bind().await?)
}

/// Тюнинг локального TCP-сокета Minecraft: убираем Nagle и включаем keepalive,
/// чтобы мелкие игровые пакеты уходили без задержки, а полумёртвые сокеты
/// чистились оперативно.
pub(crate) fn configure_tcp(tcp: &tokio::net::TcpStream) {
    let _ = tcp.set_nodelay(true);
    let ka = socket2::TcpKeepalive::new()
        .with_time(Duration::from_secs(15))
        .with_interval(Duration::from_secs(5));
    let _ = socket2::SockRef::from(tcp).set_tcp_keepalive(&ka);
}

/// Склеивает локальный TCP-поток с парой QUIC-стримов до закрытия любой
/// из сторон. Единственное место проксирования игрового трафика — хост
/// и гость зовут его со своих концов туннеля.
pub(crate) async fn splice_tcp_quic(
    mut tcp: tokio::net::TcpStream,
    send: SendStream,
    recv: RecvStream,
) {
    let mut quic = tokio::io::join(recv, send);
    let _ = tokio::io::copy_bidirectional_with_sizes(&mut tcp, &mut quic, COPY_BUF, COPY_BUF).await;
}

/// Тикер статуса для UI: раз в 2 с шлёт rtt, путь, скорость, потери и голос.
/// Сам завершается по close_reason; handle нужен тем, кто хочет прибить раньше.
pub(crate) fn spawn_status_ticker(
    conn: &Connection,
    tx: mpsc::Sender<Event>,
) -> tokio::task::JoinHandle<()> {
    let conn = conn.clone();
    tokio::spawn(async move {
        let id = conn.remote_id().to_string();
        let initial = conn.stats();
        let mut prev_tx_bytes = initial.udp_tx.bytes;
        let mut prev_rx_bytes = initial.udp_rx.bytes;
        let mut prev_sent = initial.udp_tx.datagrams;
        let mut prev_lost = initial.lost_packets;
        let mut prev_dgram_tx = initial.frame_tx.datagram;
        let mut prev_dgram_rx = initial.frame_rx.datagram;
        let mut prev_at = tokio::time::Instant::now();

        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            if conn.close_reason().is_some() {
                break;
            }
            let now = tokio::time::Instant::now();
            let elapsed = now.saturating_duration_since(prev_at).as_secs_f64().max(0.001);
            let stats = conn.stats();

            let delta_tx = stats.udp_tx.bytes.saturating_sub(prev_tx_bytes);
            let delta_rx = stats.udp_rx.bytes.saturating_sub(prev_rx_bytes);
            let delta_sent = stats.udp_tx.datagrams.saturating_sub(prev_sent);
            let delta_lost = stats.lost_packets.saturating_sub(prev_lost);
            let delta_dgram_tx = stats.frame_tx.datagram.saturating_sub(prev_dgram_tx);
            let delta_dgram_rx = stats.frame_rx.datagram.saturating_sub(prev_dgram_rx);

            prev_tx_bytes = stats.udp_tx.bytes;
            prev_rx_bytes = stats.udp_rx.bytes;
            prev_sent = stats.udp_tx.datagrams;
            prev_lost = stats.lost_packets;
            prev_dgram_tx = stats.frame_tx.datagram;
            prev_dgram_rx = stats.frame_rx.datagram;
            prev_at = now;

            let tx_bps = (delta_tx as f64 / elapsed) as u64;
            let rx_bps = (delta_rx as f64 / elapsed) as u64;
            let loss_pct = if delta_sent == 0 {
                0.0
            } else {
                ((delta_lost as f32 / delta_sent as f32) * 100.0).clamp(0.0, 100.0)
            };
            let voice_active = (delta_dgram_tx + delta_dgram_rx) > 0;

            let _ = tx.try_send(Event::PeerStatus {
                id: id.clone(),
                rtt_ms: conn_rtt_ms(&conn),
                path: path_kind(&conn),
                tx_bps,
                rx_bps,
                loss_pct,
                voice_active,
            });
        }
    })
}

/// RTT главного пути передачи в миллисекундах (0 — пока неизвестно).
/// PathId::ZERO — только запасной вариант: при multipath нулевой путь может
/// быть релейным, когда трафик давно идёт напрямую.
pub fn conn_rtt_ms(conn: &Connection) -> u32 {
    let selected =
        conn.paths().get().iter().find(|p| p.is_selected() && !p.is_closed()).and_then(|p| p.rtt());
    selected.or_else(|| conn.rtt(PathId::ZERO)).map(|d| d.as_millis() as u32).unwrap_or(0)
}

/// Один сетевой путь соединения — для экрана диагностики.
#[derive(Debug, Clone, serde::Serialize)]
pub struct PathDiag {
    pub addr: String,
    pub relay: bool,
    /// Главный путь передачи (по нему идёт трафик прямо сейчас).
    pub selected: bool,
    pub rtt_ms: u32,
    pub mtu: u16,
    pub cwnd: u64,
    pub lost_packets: u64,
}

/// Сводка сетевого отчёта iroh (NAT, релей, публичные адреса).
#[derive(Debug, Clone, serde::Serialize)]
pub struct NetReportDiag {
    pub udp_v4: bool,
    pub udp_v6: bool,
    pub symmetric_nat: Option<bool>,
    pub preferred_relay: Option<String>,
    pub relay_latency_ms: Option<u32>,
    pub global_v4: Option<String>,
    pub global_v6: Option<String>,
    pub captive_portal: Option<bool>,
}

/// Снимок состояния соединения для экрана диагностики.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Diagnostics {
    pub peer_id: String,
    pub rtt_ms: u32,
    pub path: crate::events::PathKind,
    /// Открытые QUIC-пути к пиру с их RTT и метриками.
    pub paths: Vec<PathDiag>,
    /// Активные транспортные адреса пира: Ip(..) / Relay(..).
    pub addrs: Vec<String>,
    /// Наши собственные адреса (что узнает о нас пир).
    pub self_addrs: Vec<String>,
    pub tx_bytes: u64,
    pub rx_bytes: u64,
    pub sent_packets: u64,
    pub lost_packets: u64,
    pub mtu: u16,
    pub cwnd: u64,
    pub datagrams_tx: u64,
    pub datagrams_rx: u64,
    pub net_report: Option<NetReportDiag>,
}

pub async fn diagnostics(ep: &Endpoint, conn: &Connection) -> Diagnostics {
    let id = conn.remote_id();
    let mut addrs = Vec::new();
    if let Some(info) = ep.remote_info(id).await {
        for a in info.addrs() {
            if matches!(a.usage(), TransportAddrUsage::Active) {
                addrs.push(format!("{:?}", a.addr()));
            }
        }
    }
    let paths: Vec<PathDiag> = conn
        .paths()
        .get()
        .iter()
        .filter(|p| !p.is_closed())
        .map(|p| {
            let st = p.stats();
            PathDiag {
                addr: format!("{:?}", p.remote_addr()),
                relay: p.is_relay(),
                selected: p.is_selected(),
                rtt_ms: st.map(|s| s.rtt.as_millis() as u32).unwrap_or(0),
                mtu: st.map(|s| s.current_mtu).unwrap_or(0),
                cwnd: st.map(|s| s.cwnd).unwrap_or(0),
                lost_packets: st.map(|s| s.lost_packets).unwrap_or(0),
            }
        })
        .collect();
    let primary = paths.iter().find(|p| p.selected).or_else(|| paths.first());
    let mtu = primary.map(|p| p.mtu).unwrap_or(0);
    let cwnd = primary.map(|p| p.cwnd).unwrap_or(0);

    let stats = conn.stats();
    let net_report = ep.last_net_report().map(|r| {
        let relay_latency_ms = r
            .preferred_relay
            .as_ref()
            .and_then(|pref| {
                r.relay_latency.iter().filter(|(_, url, _)| *url == pref).map(|(_, _, d)| d).min()
            })
            .or_else(|| r.relay_latency.iter().map(|(_, _, d)| d).min())
            .map(|d| d.as_millis() as u32);
        NetReportDiag {
            udp_v4: r.udp_v4,
            udp_v6: r.udp_v6,
            symmetric_nat: r.mapping_varies_by_dest(),
            preferred_relay: r.preferred_relay.as_ref().map(ToString::to_string),
            relay_latency_ms,
            global_v4: r.global_v4.map(|a| a.to_string()),
            global_v6: r.global_v6.map(|a| a.to_string()),
            captive_portal: r.captive_portal,
        }
    });

    let self_addrs = ep.addr().addrs.iter().map(|a| format!("{a:?}")).collect();
    Diagnostics {
        peer_id: id.to_string(),
        rtt_ms: conn_rtt_ms(conn),
        path: path_kind(conn),
        paths,
        addrs,
        self_addrs,
        tx_bytes: stats.udp_tx.bytes,
        rx_bytes: stats.udp_rx.bytes,
        sent_packets: stats.udp_tx.datagrams,
        lost_packets: stats.lost_packets,
        mtu,
        cwnd,
        datagrams_tx: stats.frame_tx.datagram,
        datagrams_rx: stats.frame_rx.datagram,
        net_report,
    }
}

/// Направление главного пути передачи: напрямую или через релей.
/// Смотрим selected-путь QUIC-multipath — это тот, по которому реально
/// идёт трафик, а не просто «какие адреса известны».
pub fn path_kind(conn: &Connection) -> crate::events::PathKind {
    use crate::events::PathKind;
    let (mut direct, mut relay) = (false, false);
    for p in conn.paths().get().iter() {
        if p.is_closed() || !p.is_selected() {
            continue;
        }
        if p.is_relay() {
            relay = true;
        } else {
            direct = true;
        }
    }
    match (direct, relay) {
        (true, false) => PathKind::Direct,
        (false, true) => PathKind::Relay,
        (true, true) => PathKind::Mixed,
        _ => PathKind::Unknown,
    }
}
