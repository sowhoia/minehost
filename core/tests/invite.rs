use mine_host_core::invite;

/// Хост-сессия обязана отдавать и код, и готовую ссылку, указывающие на один и
/// тот же endpoint: ссылку показывает и копирует UI, поэтому склеивать её у
/// себя (и разъехаться со схемой ядра) фронтенду не нужно.
#[tokio::test]
async fn host_session_exposes_matching_code_and_link() {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host = mine_host_core::host::start(mine_host_core::host::HostOptions {
        port: l.local_addr().unwrap().port(),
        world_name: "Link World".into(),
        secret_key: None,
        use_relays: false,
        voice_port: None,
        max_players: None,
    })
    .await
    .unwrap();

    assert!(host.invite_code.starts_with("mh:"), "got {}", host.invite_code);
    assert_eq!(host.invite_link, format!("minehost://join/{}", host.invite_code));
    assert_eq!(
        invite::decode(&host.invite_link).unwrap().id,
        invite::decode(&host.invite_code).unwrap().id,
    );

    host.close().await;
}

#[tokio::test]
async fn invite_link_roundtrip() {
    let ep = mine_host_core::net::make_endpoint(None, false).await.unwrap();
    let addr = ep.addr();
    let link = invite::encode_link(&addr);
    assert!(link.starts_with("minehost://join/mh:"), "got {link}");
    assert_eq!(invite::decode(&link).unwrap().id, addr.id);
    ep.close().await;
}

#[tokio::test]
async fn invite_code_roundtrip() {
    // Реальный endpoint, чтобы получить валидный EndpointAddr (bind локальный).
    let ep = mine_host_core::net::make_endpoint(None, false).await.unwrap();
    let addr = ep.addr();
    let code = invite::encode(&addr);
    assert!(code.starts_with("mh:"), "код должен иметь префикс mh:, получили {code}");
    let decoded = invite::decode(&code).unwrap();
    assert_eq!(decoded.id, addr.id);
    // decode должен прощать пробелы и отсутствие префикса
    let decoded2 = invite::decode(&format!("  {}  ", code.trim_start_matches("mh:"))).unwrap();
    assert_eq!(decoded2.id, addr.id);
    ep.close().await;
}

#[tokio::test]
async fn invite_decode_extracts_from_chat_and_rejects_garbage() {
    let ep = mine_host_core::net::make_endpoint(None, false).await.unwrap();
    let addr = ep.addr();
    let code = invite::encode(&addr);
    let link = invite::encode_link(&addr);

    let samples = [
        format!("Заходи в мир: {link}!"),
        format!("Вот ссылка <{link}>, ждём тебя."),
        format!("Код: `{code}`."),
        format!("Попробуй \"{code}\", должно зайти)"),
        format!("'({link})';"),
        format!("мой mh: черновик, а рабочий код тут: {code}!!!"),
    ];
    for sample in samples {
        let parsed = invite::decode(&sample)
            .unwrap_or_else(|e| panic!("failed to decode from {sample:?}: {e:#}"));
        assert_eq!(parsed.id, addr.id, "mismatch for {sample:?}");
    }

    for bad in ["", "   ", "hello world", "mh:not-a-valid-ticket", "minehost://join/mh:!!!"] {
        assert!(invite::decode(bad).is_err(), "expected error for {bad:?}");
    }

    ep.close().await;
}
