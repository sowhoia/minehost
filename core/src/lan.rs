//! Обнаружение LAN-мира Minecraft и LAN-маяк для гостя.

use std::collections::HashMap;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::UdpSocket;
use tokio::sync::watch;

pub const MC_MULTICAST_ADDR: Ipv4Addr = Ipv4Addr::new(224, 0, 2, 60);
pub const MC_MULTICAST_PORT: u16 = 4445;
pub const BEACON_INTERVAL: Duration = Duration::from_millis(1500);
pub const WORLD_TTL: Duration = Duration::from_secs(6);

/// Сокет для прослушивания анонсов. SO_REUSEADDR — Minecraft-клиент на этой же
/// машине тоже слушает 4445. Вступаем в группу и на default-, и на loopback-
/// интерфейсе, чтобы слышать и игру в локалке, и собственный маяк.
fn discovery_socket() -> io::Result<UdpSocket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    #[cfg(unix)]
    s.set_reuse_port(true)?;
    s.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, MC_MULTICAST_PORT)).into())?;
    s.set_nonblocking(true)?;
    let sock = UdpSocket::from_std(s.into())?;
    sock.join_multicast_v4(MC_MULTICAST_ADDR, Ipv4Addr::UNSPECIFIED)?;
    // loopback-вступление может быть недоступно на некоторых системах — не фатально
    let _ = sock.join_multicast_v4(MC_MULTICAST_ADDR, Ipv4Addr::LOCALHOST);
    Ok(sock)
}

/// Сокет маяка: шлём мультикаст через loopback, чтобы Minecraft-клиент на этой
/// машине увидел источник 127.0.0.1 и подключился к локальному прокси.
/// Настройки мультикаста — best-effort: на некоторых системах (Linux без
/// MULTICAST-флага на lo) они падают, но отправка всё равно может работать.
fn beacon_socket() -> io::Result<UdpSocket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    if let Err(e) = s.set_multicast_if_v4(&Ipv4Addr::LOCALHOST) {
        tracing::warn!("set_multicast_if_v4(loopback): {e}");
    }
    if let Err(e) = s.set_multicast_loop_v4(true) {
        tracing::warn!("set_multicast_loop_v4: {e}");
    }
    s.bind(&SocketAddr::from((Ipv4Addr::LOCALHOST, 0)).into())?;
    s.set_nonblocking(true)?;
    UdpSocket::from_std(s.into())
}

/// Ждёт ближайший LAN-анонс Minecraft (мир, открытый через Open to LAN).
pub async fn discover_lan_world(timeout: Duration) -> Result<LanAnnounce> {
    let sock = discovery_socket().context("bind multicast 4445")?;
    let mut buf = [0u8; 1024];
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        let (len, _src) = tokio::time::timeout_at(deadline, sock.recv_from(&mut buf))
            .await
            .context("не вижу открытый в LAN мир — открой мир через Esc → Open to LAN")??;
        if let Some(a) = parse_announce(&buf[..len]) {
            return Ok(a);
        }
    }
}

/// Фоновый маяк: анонсирует туннелированный мир в LAN-списке гостя.
/// Останавливается при drop.
pub struct LanBeacon {
    task: tokio::task::JoinHandle<()>,
}

impl LanBeacon {
    pub fn start(announce: LanAnnounce) -> Result<Self> {
        let sock = beacon_socket().context("bind beacon socket")?;
        let payload = build_announce(&announce);
        let task = tokio::spawn(async move {
            let dst = SocketAddr::from((MC_MULTICAST_ADDR, MC_MULTICAST_PORT));
            loop {
                let _ = sock.send_to(&payload, dst).await;
                tokio::time::sleep(BEACON_INTERVAL).await;
            }
        });
        Ok(Self { task })
    }
}

impl Drop for LanBeacon {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanAnnounce {
    pub motd: String,
    pub port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct LanWorld {
    pub motd: String,
    pub port: u16,
}

/// Чистая таблица активных LAN-миров: дедупликация по порту, обновление MOTD
/// и протухание записей, которых не было слышно дольше `WORLD_TTL`.
#[derive(Debug, Default)]
pub(crate) struct LanRegistry {
    entries: HashMap<u16, (String, Instant)>,
}

impl LanRegistry {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Возвращает `true`, если видимый список миров изменился.
    pub(crate) fn record(&mut self, port: u16, motd: String, now: Instant) -> bool {
        match self.entries.get_mut(&port) {
            Some((existing_motd, last_seen)) => {
                *last_seen = now;
                if *existing_motd != motd {
                    *existing_motd = motd;
                    true
                } else {
                    false
                }
            }
            None => {
                self.entries.insert(port, (motd, now));
                true
            }
        }
    }

    /// Удаляет миры, не анонсировавшиеся дольше `WORLD_TTL`.
    /// Возвращает `true`, если хотя бы одна запись была удалена.
    pub(crate) fn prune(&mut self, now: Instant) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|_, (_, last_seen)| now.saturating_duration_since(*last_seen) <= WORLD_TTL);
        self.entries.len() != before
    }

    pub(crate) fn snapshot(&self) -> Vec<LanWorld> {
        let mut worlds: Vec<LanWorld> = self
            .entries
            .iter()
            .map(|(&port, (motd, _))| LanWorld { motd: motd.clone(), port })
            .collect();
        worlds.sort_by_key(|w| w.port);
        worlds
    }
}

/// Фоновый радар LAN-миров: слушает мультикаст 224.0.2.60:4445 и публикует
/// актуальный отсортированный список через `watch`. Останавливается при drop.
pub struct LanScanner {
    rx: watch::Receiver<Vec<LanWorld>>,
    task: tokio::task::JoinHandle<()>,
}

impl LanScanner {
    pub fn start() -> Result<Self> {
        let sock = discovery_socket().context("bind multicast 4445")?;
        let (tx, rx) = watch::channel(Vec::new());
        let task = tokio::spawn(async move {
            let mut reg = LanRegistry::new();
            let mut buf = [0u8; 1024];
            let mut tick = tokio::time::interval(Duration::from_secs(1));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tokio::select! {
                    recv = sock.recv_from(&mut buf) => {
                        if let Ok((len, _src)) = recv {
                            if let Some(a) = parse_announce(&buf[..len]) {
                                if reg.record(a.port, a.motd, Instant::now())
                                    && tx.send(reg.snapshot()).is_err()
                                {
                                    break;
                                }
                            }
                        }
                    }
                    _ = tick.tick() => {
                        if reg.prune(Instant::now()) && tx.send(reg.snapshot()).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        Ok(Self { rx, task })
    }

    pub fn subscribe(&self) -> watch::Receiver<Vec<LanWorld>> {
        self.rx.clone()
    }

    pub fn snapshot(&self) -> Vec<LanWorld> {
        self.rx.borrow().clone()
    }
}

impl Drop for LanScanner {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn between<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let start = s.find(open)? + open.len();
    let end = s[start..].find(close)? + start;
    Some(&s[start..end])
}

pub fn parse_announce(payload: &[u8]) -> Option<LanAnnounce> {
    let s = std::str::from_utf8(payload).ok()?;
    let motd = between(s, "[MOTD]", "[/MOTD]")?.to_string();
    let ad = between(s, "[AD]", "[/AD]")?;
    // современный формат — только порт; legacy — ip:port
    let port_str = ad.rsplit(':').next()?;
    let port: u16 = port_str.parse().ok()?;
    Some(LanAnnounce { motd, port })
}

pub fn build_announce(a: &LanAnnounce) -> Vec<u8> {
    format!("[MOTD]{}[/MOTD][AD]{}[/AD]", a.motd, a.port).into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modern_announce() {
        let a = parse_announce(b"[MOTD]My World[/MOTD][AD]25565[/AD]").unwrap();
        assert_eq!(a.motd, "My World");
        assert_eq!(a.port, 25565);
    }

    #[test]
    fn parses_legacy_ip_port_announce() {
        let a = parse_announce(b"[MOTD]Old[/MOTD][AD]192.168.0.5:54321[/AD]").unwrap();
        assert_eq!(a.port, 54321);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_announce(b"hello").is_none());
        assert!(parse_announce(b"[MOTD]x[/MOTD][AD]notaport[/AD]").is_none());
    }

    #[test]
    fn build_then_parse_roundtrip() {
        let src = LanAnnounce { motd: "Мир Никиты ⚡".into(), port: 61234 };
        let parsed = parse_announce(&build_announce(&src)).unwrap();
        assert_eq!(parsed.motd, src.motd);
        assert_eq!(parsed.port, src.port);
    }

    #[test]
    fn registry_dedups_updates_sorts_and_expires() {
        let mut reg = LanRegistry::new();
        let t0 = Instant::now();

        assert!(reg.record(50002, "World B".into(), t0));
        assert!(reg.record(50001, "World A".into(), t0));
        // Повторный анонс с тем же MOTD только продлевает TTL, без лишнего события.
        assert!(!reg.record(50001, "World A".into(), t0 + Duration::from_secs(2)));
        assert_eq!(
            reg.snapshot(),
            vec![
                LanWorld { motd: "World A".into(), port: 50001 },
                LanWorld { motd: "World B".into(), port: 50002 },
            ]
        );

        // Обновление MOTD на том же порту считается изменением.
        assert!(reg.record(50001, "World A2".into(), t0 + Duration::from_secs(4)));
        assert_eq!(
            reg.snapshot(),
            vec![
                LanWorld { motd: "World A2".into(), port: 50001 },
                LanWorld { motd: "World B".into(), port: 50002 },
            ]
        );

        // Через 6с после t0 World B ещё жив (граница строго > 6с).
        assert!(!reg.prune(t0 + Duration::from_secs(6)));
        assert_eq!(reg.snapshot().len(), 2);

        // Через 7с после t0 World B протухает, а World A2 (обновлённый в t0+4с) остаётся.
        assert!(reg.prune(t0 + Duration::from_secs(7)));
        assert_eq!(reg.snapshot(), vec![LanWorld { motd: "World A2".into(), port: 50001 }]);

        // Через 11с протухает и World A2.
        assert!(reg.prune(t0 + Duration::from_secs(11)));
        assert!(reg.snapshot().is_empty());
        assert!(!reg.prune(t0 + Duration::from_secs(12)));
    }
}
