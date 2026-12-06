use std::time::Duration;

use mine_host_core::{guest, host};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[tokio::test]
async fn guest_diagnostics_show_host_and_traffic_metrics() {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mc_port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = l.accept().await {
            tokio::spawn(async move {
                let (mut r, mut w) = s.split();
                let _ = tokio::io::copy(&mut r, &mut w).await;
            });
        }
    });

    let host = host::start(host::HostOptions {
        port: mc_port,
        world_name: "Diag".into(),
        secret_key: None,
        use_relays: false,
        voice_port: None,
        max_players: None,
    })
    .await
    .unwrap();
    let guest = guest::join(guest::GuestOptions {
        code: host.invite_code.clone(),
        player_name: "diag".into(),
        use_relays: false,
        preferred_port: None,
    })
    .await
    .unwrap();

    // Прогоняем реальный трафик через туннель, чтобы счётчики гарантированно выросли.
    let mut s = TcpStream::connect(("127.0.0.1", guest.local_port)).await.unwrap();
    let payload = [0x5au8; 2048];
    s.write_all(&payload).await.unwrap();
    let mut echo = [0u8; 2048];
    tokio::time::timeout(Duration::from_secs(20), s.read_exact(&mut echo))
        .await
        .expect("echo timeout")
        .unwrap();
    assert_eq!(echo, payload);

    // Ждём заполнения диагностики.
    let mut diag = None;
    for _ in 0..40 {
        if let Some(d) = guest.diagnostics().await {
            if d.tx_bytes > 0 && d.rx_bytes > 0 && d.mtu > 0 {
                diag = Some(d);
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let d = diag.expect("диагностика с ненулевыми метриками недоступна");
    assert!(!d.peer_id.is_empty());
    assert!(!d.self_addrs.is_empty(), "должны знать свои адреса");
    assert!(d.tx_bytes > 0, "expected tx_bytes > 0");
    assert!(d.rx_bytes > 0, "expected rx_bytes > 0");
    assert!(d.mtu > 0, "expected mtu > 0");
    assert!(d.sent_packets > 0, "expected sent_packets > 0");
    assert!(!d.paths.is_empty(), "expected at least one open path");
    assert!(d.paths.iter().any(|p| p.mtu > 0), "expected path with mtu > 0");

    guest.close().await;
    host.close().await;
}
