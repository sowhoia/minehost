use std::time::Duration;

use mine_host_core::{guest, host};
use tokio::net::{TcpListener, UdpSocket};

#[tokio::test]
async fn udp_roundtrip_through_tunnel() {
    // TCP-листенер задаёт номер порта; UDP-эхо садится на тот же номер.
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mc_port = l.local_addr().unwrap().port();
    let udp_echo = UdpSocket::bind(("127.0.0.1", mc_port)).await.unwrap();
    tokio::spawn(async move {
        let mut buf = [0u8; 1500];
        loop {
            let (n, src) = udp_echo.recv_from(&mut buf).await.unwrap();
            let _ = udp_echo.send_to(&buf[..n], src).await;
        }
    });

    let host = host::start(host::HostOptions {
        port: mc_port,
        world_name: "Voice World".into(),
        secret_key: None,
        use_relays: false,
        voice_port: None,
        max_players: None,
    })
    .await
    .unwrap();

    let guest = guest::join(guest::GuestOptions {
        code: host.invite_code.clone(),
        player_name: "singer".into(),
        use_relays: false,
        preferred_port: None,
    })
    .await
    .unwrap();

    // Даём контрольному каналу установиться (мост стартует после Info).
    tokio::time::sleep(Duration::from_secs(2)).await;

    // «Голосовой клиент» шлёт UDP в локальный прокси гостя.
    let voice = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let mut buf = [0u8; 1500];
    let mut got = None;
    for _ in 0..10 {
        voice.send_to(b"opus-frame", ("127.0.0.1", guest.local_port)).await.unwrap();
        match tokio::time::timeout(Duration::from_secs(2), voice.recv_from(&mut buf)).await {
            Ok(Ok((n, _))) => {
                got = Some(buf[..n].to_vec());
                break;
            }
            _ => continue,
        }
    }
    assert_eq!(got.as_deref(), Some(b"opus-frame".as_slice()));

    // Пакет больше лимита QUIC-датаграммы (~1200 байт) должен быть молча
    // отброшен, НЕ убивая мост: следующий обычный кадр обязан пройти.
    voice.send_to(&[0u8; 5000], ("127.0.0.1", guest.local_port)).await.unwrap();
    let mut got2 = None;
    for _ in 0..10 {
        voice.send_to(b"still-alive", ("127.0.0.1", guest.local_port)).await.unwrap();
        match tokio::time::timeout(Duration::from_secs(2), voice.recv_from(&mut buf)).await {
            Ok(Ok((n, _))) if &buf[..n] == b"still-alive" => {
                got2 = Some(buf[..n].to_vec());
                break;
            }
            _ => continue,
        }
    }
    assert_eq!(got2.as_deref(), Some(b"still-alive".as_slice()), "мост умер после TooLarge-пакета");

    guest.close().await;
    host.close().await;
}

#[tokio::test]
async fn dedicated_voice_port_forwards_udp_and_announces_in_event() {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mc_port = l.local_addr().unwrap().port();
    let udp_echo = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let voice_port = udp_echo.local_addr().unwrap().port();
    assert_ne!(mc_port, voice_port);

    tokio::spawn(async move {
        let mut buf = [0u8; 1500];
        loop {
            let (n, src) = udp_echo.recv_from(&mut buf).await.unwrap();
            let _ = udp_echo.send_to(&buf[..n], src).await;
        }
    });

    let host = host::start(host::HostOptions {
        port: mc_port,
        world_name: "Voice Dedicated".into(),
        secret_key: None,
        use_relays: false,
        voice_port: Some(voice_port),
        max_players: None,
    })
    .await
    .unwrap();
    assert_eq!(host.port(), mc_port);
    assert_eq!(host.voice_port(), voice_port);
    assert_eq!(host.world_name(), "Voice Dedicated");

    let mut guest = guest::join(guest::GuestOptions {
        code: host.invite_code.clone(),
        player_name: "vocalist".into(),
        use_relays: false,
        preferred_port: Some(0),
    })
    .await
    .unwrap();
    let mut guest_events = guest.take_events().unwrap();

    // Ждём JoinedHost и проверяем, что voice_port прокинут в событие.
    let announced_vp = loop {
        let ev = tokio::time::timeout(Duration::from_secs(10), guest_events.recv())
            .await
            .expect("event timeout")
            .expect("channel closed");
        if let mine_host_core::events::Event::JoinedHost { voice_port, .. } = ev {
            break voice_port;
        }
    };
    assert_eq!(announced_vp, Some(voice_port));

    // Голосовой клиент шлёт UDP на локальный порт гостя → хост пересылает на voice_port.
    let voice = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let mut buf = [0u8; 1500];
    let mut got = None;
    for _ in 0..10 {
        voice.send_to(b"voice-ping", ("127.0.0.1", guest.local_port)).await.unwrap();
        if let Ok(Ok((n, _))) =
            tokio::time::timeout(Duration::from_secs(2), voice.recv_from(&mut buf)).await
        {
            got = Some(buf[..n].to_vec());
            break;
        }
    }
    assert_eq!(got.as_deref(), Some(b"voice-ping".as_slice()));

    guest.close().await;
    host.close().await;
}
