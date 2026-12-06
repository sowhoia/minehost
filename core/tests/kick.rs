use std::time::Duration;

use mine_host_core::events::Event;
use mine_host_core::{guest, host};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

async fn next_event(rx: &mut tokio::sync::mpsc::Receiver<Event>, want: &str) -> Event {
    loop {
        let ev = tokio::time::timeout(Duration::from_secs(20), rx.recv())
            .await
            .expect("event timeout")
            .expect("channel closed");
        if serde_json::to_value(&ev).unwrap()["type"] == want {
            return ev;
        }
    }
}

#[tokio::test]
async fn kicked_guest_cannot_rejoin_until_unbanned() {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut host = host::start(host::HostOptions {
        port: l.local_addr().unwrap().port(),
        world_name: "Kick World".into(),
        secret_key: None,
        use_relays: false,
        voice_port: None,
        max_players: None,
    })
    .await
    .unwrap();
    let mut host_events = host.take_events().unwrap();

    let mut guest = guest::join(guest::GuestOptions {
        code: host.invite_code.clone(),
        player_name: "Griefer".into(),
        use_relays: false,
        preferred_port: None,
    })
    .await
    .unwrap();
    let mut guest_events = guest.take_events().unwrap();

    let Event::GuestJoined { id, .. } = next_event(&mut host_events, "guest_joined").await else {
        unreachable!()
    };
    next_event(&mut guest_events, "joined_host").await;

    assert!(host.kick(&id).await, "kick должен найти соединение");
    let blocked = host.blocked_peers().await;
    assert_eq!(blocked.len(), 1);
    assert_eq!(blocked[0].id, id);
    assert_eq!(blocked[0].name, "Griefer");

    let Event::GuestLeft { id: left_id } = next_event(&mut host_events, "guest_left").await else {
        unreachable!()
    };
    assert_eq!(left_id, id);

    let Event::Disconnected { reason } = next_event(&mut guest_events, "disconnected").await else {
        unreachable!()
    };
    assert_eq!(reason, "вы были кикнуты хостом");

    // Гость пытается переподключаться, но блок-лист не пускает:
    // joined_host больше не должен появиться.
    let rejoined = tokio::time::timeout(Duration::from_secs(4), async {
        next_event(&mut guest_events, "joined_host").await
    })
    .await;
    assert!(rejoined.is_err(), "кикнутый гость переподключился: {rejoined:?}");

    // Разбан возвращает гостю возможность зайти обратно.
    assert!(host.unban(&id).await);
    assert!(!host.unban(&id).await);
    assert!(host.blocked_peers().await.is_empty());

    guest.reconnect_now().await;
    next_event(&mut guest_events, "joined_host").await;
    let Event::GuestJoined { id: rejoined_id, name } =
        next_event(&mut host_events, "guest_joined").await
    else {
        unreachable!()
    };
    assert_eq!(rejoined_id, id);
    assert_eq!(name, "Griefer");

    guest.close().await;
    host.close().await;
}

#[tokio::test]
async fn locked_host_rejects_new_guests_without_kicking_existing() {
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

    let mut host = host::start(host::HostOptions {
        port: mc_port,
        world_name: "Lock World".into(),
        secret_key: None,
        use_relays: false,
        voice_port: None,
        max_players: None,
    })
    .await
    .unwrap();
    let mut host_events = host.take_events().unwrap();

    let mut guest1 = guest::join(guest::GuestOptions {
        code: host.invite_code.clone(),
        player_name: "Alice".into(),
        use_relays: false,
        preferred_port: Some(0),
    })
    .await
    .unwrap();
    let mut g1_events = guest1.take_events().unwrap();

    next_event(&mut host_events, "guest_joined").await;
    next_event(&mut g1_events, "joined_host").await;

    assert!(!host.is_locked());
    host.set_locked(true);
    assert!(host.is_locked());

    // Новый гость не должен пройти, пока мир закрыт.
    let mut guest2 = guest::join(guest::GuestOptions {
        code: host.invite_code.clone(),
        player_name: "Bob".into(),
        use_relays: false,
        preferred_port: Some(0),
    })
    .await
    .unwrap();
    let mut g2_events = guest2.take_events().unwrap();

    let g2_joined = tokio::time::timeout(Duration::from_secs(3), async {
        next_event(&mut g2_events, "joined_host").await
    })
    .await;
    assert!(g2_joined.is_err(), "гость прошёл в закрытую комнату: {g2_joined:?}");

    // Существующий гость всё ещё жив и гоняет трафик.
    let mut s = TcpStream::connect(("127.0.0.1", guest1.local_port)).await.unwrap();
    s.write_all(b"still-here").await.unwrap();
    let mut buf = [0u8; 10];
    tokio::time::timeout(Duration::from_secs(5), s.read_exact(&mut buf))
        .await
        .expect("existing guest echo timeout")
        .unwrap();
    assert_eq!(&buf, b"still-here");

    // После разблокировки второй гость подключается.
    host.set_locked(false);
    assert!(!host.is_locked());
    guest2.reconnect_now().await;
    next_event(&mut g2_events, "joined_host").await;

    guest2.close().await;
    guest1.close().await;
    host.close().await;
}

#[tokio::test]
async fn max_players_enforced() {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut host = host::start(host::HostOptions {
        port: l.local_addr().unwrap().port(),
        world_name: "Cap World".into(),
        secret_key: None,
        use_relays: false,
        voice_port: None,
        max_players: Some(1),
    })
    .await
    .unwrap();
    let mut host_events = host.take_events().unwrap();

    let mut guest1 = guest::join(guest::GuestOptions {
        code: host.invite_code.clone(),
        player_name: "First".into(),
        use_relays: false,
        preferred_port: Some(0),
    })
    .await
    .unwrap();
    let mut g1_events = guest1.take_events().unwrap();
    next_event(&mut host_events, "guest_joined").await;
    next_event(&mut g1_events, "joined_host").await;

    let mut guest2 = guest::join(guest::GuestOptions {
        code: host.invite_code.clone(),
        player_name: "Second".into(),
        use_relays: false,
        preferred_port: Some(0),
    })
    .await
    .unwrap();
    let mut g2_events = guest2.take_events().unwrap();

    let g2_joined = tokio::time::timeout(Duration::from_secs(3), async {
        next_event(&mut g2_events, "joined_host").await
    })
    .await;
    assert!(g2_joined.is_err(), "второй гость прошёл сверх max_players=1: {g2_joined:?}");

    host.set_max_players(Some(2));
    guest2.reconnect_now().await;
    next_event(&mut g2_events, "joined_host").await;

    guest2.close().await;
    guest1.close().await;
    host.close().await;
}

#[tokio::test]
async fn rejected_guest_increments_reconnect_attempts() {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host = host::start(host::HostOptions {
        port: l.local_addr().unwrap().port(),
        world_name: "Backoff World".into(),
        secret_key: None,
        use_relays: false,
        voice_port: None,
        max_players: None,
    })
    .await
    .unwrap();
    host.set_locked(true);

    let mut guest = guest::join(guest::GuestOptions {
        code: host.invite_code.clone(),
        player_name: "LockedOut".into(),
        use_relays: false,
        preferred_port: Some(0),
    })
    .await
    .unwrap();
    let mut guest_events = guest.take_events().unwrap();

    let Event::Disconnected { reason } = next_event(&mut guest_events, "disconnected").await else {
        unreachable!()
    };
    assert_eq!(reason, "вход в мир закрыт хостом");
    let Event::Reconnecting { attempt: a1 } = next_event(&mut guest_events, "reconnecting").await
    else {
        unreachable!()
    };
    assert_eq!(a1, 1);

    let Event::Disconnected { reason } = next_event(&mut guest_events, "disconnected").await else {
        unreachable!()
    };
    assert_eq!(reason, "вход в мир закрыт хостом");
    let Event::Reconnecting { attempt: a2 } = next_event(&mut guest_events, "reconnecting").await
    else {
        unreachable!()
    };
    assert_eq!(a2, 2);

    let Event::Reconnecting { attempt: a3 } = next_event(&mut guest_events, "reconnecting").await
    else {
        unreachable!()
    };
    assert_eq!(a3, 3);

    guest.close().await;
    host.close().await;
}
