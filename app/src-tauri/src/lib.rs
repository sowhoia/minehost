mod server;

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use mine_host_core::{guest, host, lan};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::{mpsc, Mutex, RwLock};

#[derive(Clone)]
enum Session {
    Host(Arc<host::HostSession>),
    Guest(Arc<guest::GuestSession>),
}

impl Session {
    async fn shutdown(&self) {
        match self {
            Self::Host(s) => s.shutdown().await,
            Self::Guest(s) => s.shutdown().await,
        }
    }
}

struct LanScanHandle {
    _scanner: lan::LanScanner,
    task: tokio::task::JoinHandle<()>,
}

struct AppState {
    session: RwLock<Option<Session>>,
    lan_scanner: Mutex<Option<LanScanHandle>>,
    notifications_muted: Arc<AtomicBool>,
    session_gen: Arc<AtomicU64>,
    exiting: Arc<AtomicBool>,
    shutdown_done: Arc<AtomicBool>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            session: RwLock::new(None),
            lan_scanner: Mutex::new(None),
            notifications_muted: Arc::new(AtomicBool::new(false)),
            session_gen: Arc::new(AtomicU64::new(0)),
            exiting: Arc::new(AtomicBool::new(false)),
            shutdown_done: Arc::new(AtomicBool::new(false)),
        }
    }
}

async fn current_session(state: &AppState) -> Option<Session> {
    state.session.read().await.clone()
}

#[derive(Debug, Clone, serde::Serialize)]
struct HostStartInfo {
    invite_link: String,
    invite_code: String,
    world_name: String,
    port: u16,
    voice_port: u16,
}

fn update_tray_tooltip(app: &AppHandle, state_label: &str) {
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_tooltip(Some(state_label));
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Стабильный ключ хоста: NodeId не меняется между запусками,
/// старые инвайт-коды продолжают работать.
fn load_or_create_key(app: &AppHandle) -> anyhow::Result<iroh::SecretKey> {
    let dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("host.key");
    if let Ok(hex_str) = std::fs::read_to_string(&path) {
        let bytes: [u8; 32] = hex::decode(hex_str.trim())
            .ok()
            .and_then(|b| <[u8; 32]>::try_from(b).ok())
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "файл ключа хоста повреждён ({}). Нажми «Сменить код» \
                     или удали этот файл — ключ создастся заново.",
                    path.display()
                )
            })?;
        // Старые версии писали ключ с правами 0644; чиним на месте.
        harden_perms(&path);
        return Ok(iroh::SecretKey::from_bytes(&bytes));
    }
    let key = iroh::SecretKey::generate();
    write_secret(&path, &hex::encode(key.to_bytes()))?;
    Ok(key)
}

/// Пишет приватный ключ атомарно и доступным только владельцу.
///
/// Атомарность: `fs::write` обрывается на полуслове при падении/выключении и
/// оставляет обрезанный ключ — хост после такого не стартует вообще. Пишем во
/// временный файл и переименовываем: rename в пределах каталога атомарен.
///
/// Права 0600: ключ — это личность хоста. Кто его прочитал, тот выпускает
/// инвайт-коды от твоего имени. На Windows режим не применяется, но
/// `app_data_dir` там и так лежит в профиле пользователя.
fn write_secret(path: &std::path::Path, contents: &str) -> anyhow::Result<()> {
    use std::io::Write;

    let tmp = path.with_extension("key.tmp");
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(&tmp)?;
    file.write_all(contents.as_bytes())?;
    // fsync до rename: иначе после внезапного выключения на месте окажется
    // переименованный, но пустой файл.
    file.sync_all()?;
    drop(file);
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Сужает права уже существующего файла ключа до 0600. Best-effort:
/// на чужой файловой системе (сетевой диск, exFAT) chmod может не сработать,
/// но это не повод не дать человеку запустить хост.
fn harden_perms(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            if meta.permissions().mode() & 0o077 != 0 {
                let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
            }
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

fn forward_events(
    app: AppHandle,
    mut rx: mpsc::Receiver<mine_host_core::events::Event>,
    notifications_muted: Arc<AtomicBool>,
    session_gen: Arc<AtomicU64>,
    my_gen: u64,
    is_host: bool,
) {
    use tauri_plugin_notification::NotificationExt;
    tauri::async_runtime::spawn(async move {
        let mut active_peers: HashSet<String> = HashSet::new();
        while let Some(ev) = rx.recv().await {
            if session_gen.load(Ordering::SeqCst) != my_gen {
                break;
            }
            if is_host {
                match &ev {
                    mine_host_core::events::Event::GuestJoined { id, name } => {
                        active_peers.insert(id.clone());
                        let count = active_peers.len();
                        update_tray_tooltip(&app, &format!("MineHost — Хост ({count} игр.)"));
                        if !notifications_muted.load(Ordering::Relaxed) {
                            let _ = app
                                .notification()
                                .builder()
                                .title("MineHost")
                                .body(format!("{name} подключился к миру"))
                                .show();
                        }
                    }
                    mine_host_core::events::Event::GuestLeft { id } => {
                        active_peers.remove(id);
                        let count = active_peers.len();
                        update_tray_tooltip(&app, &format!("MineHost — Хост ({count} игр.)"));
                    }
                    _ => {}
                }
            }
            let _ = app.emit("mh-event", &ev);
        }
    });
}

async fn stop_lan_scan_inner(state: &AppState) {
    if let Some(handle) = state.lan_scanner.lock().await.take() {
        handle.task.abort();
        drop(handle._scanner);
    }
}

async fn stop_inner(app: &AppHandle, state: &AppState) {
    state.session_gen.fetch_add(1, Ordering::SeqCst);
    let prev = {
        let mut guard = state.session.write().await;
        guard.take()
    };
    if let Some(session) = prev {
        session.shutdown().await;
    }
    update_tray_tooltip(app, "MineHost — Оффлайн");
}

async fn graceful_shutdown(app: AppHandle) {
    let state = app.state::<AppState>();
    let srv = app.state::<server::ServerState>();
    let _ = tokio::time::timeout(Duration::from_secs(5), async {
        stop_lan_scan_inner(&state).await;
        stop_inner(&app, &state).await;
    })
    .await;
    let _ = tokio::time::timeout(Duration::from_secs(35), server::stop(&app, &srv)).await;
    state.shutdown_done.store(true, Ordering::SeqCst);
    app.exit(0);
}

fn begin_graceful_shutdown(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !state.exiting.swap(true, Ordering::SeqCst) {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.hide();
        }
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            graceful_shutdown(handle).await;
        });
    }
}

#[tauri::command]
async fn start_host(
    app: AppHandle,
    state: State<'_, AppState>,
    manual_port: Option<u16>,
    world_name: Option<String>,
    voice_port: Option<u16>,
    max_players: Option<usize>,
) -> Result<HostStartInfo, String> {
    stop_inner(&app, &state).await;
    stop_lan_scan_inner(&state).await;

    let expected_gen = state.session_gen.fetch_add(1, Ordering::SeqCst) + 1;
    if state.exiting.load(Ordering::SeqCst) {
        return Err("запуск сессии отменён".into());
    }

    let (port, discovered_name) = match manual_port {
        Some(p) => (p, "Сервер".to_string()),
        None => {
            let w = lan::discover_lan_world(Duration::from_secs(15))
                .await
                .map_err(|e| format!("{e:#}"))?;
            (w.port, w.motd)
        }
    };

    if state.session_gen.load(Ordering::SeqCst) != expected_gen
        || state.exiting.load(Ordering::SeqCst)
    {
        return Err("запуск сессии отменён".into());
    }

    let final_world_name = world_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or(discovered_name);

    let key = load_or_create_key(&app).map_err(|e| format!("{e:#}"))?;
    let mut session = host::start(host::HostOptions {
        port,
        world_name: final_world_name,
        secret_key: Some(key),
        use_relays: true,
        voice_port,
        max_players,
    })
    .await
    .map_err(|e| format!("{e:#}"))?;

    let info = HostStartInfo {
        invite_link: session.invite_link.clone(),
        invite_code: session.invite_code.clone(),
        world_name: session.world_name().to_string(),
        port: session.port(),
        voice_port: session.voice_port(),
    };
    let events_rx = session.take_events();
    let arc_session = Arc::new(session);

    let prev = {
        let mut guard = state.session.write().await;
        if state.session_gen.load(Ordering::SeqCst) != expected_gen
            || state.exiting.load(Ordering::SeqCst)
        {
            drop(guard);
            arc_session.shutdown().await;
            return Err("запуск сессии отменён".into());
        }
        guard.replace(Session::Host(arc_session))
    };
    if let Some(old) = prev {
        old.shutdown().await;
    }

    if let Some(rx) = events_rx {
        forward_events(
            app.clone(),
            rx,
            state.notifications_muted.clone(),
            state.session_gen.clone(),
            expected_gen,
            true,
        );
    }
    if state.session_gen.load(Ordering::SeqCst) == expected_gen {
        update_tray_tooltip(&app, "MineHost — Хост (0 игр.)");
    }
    Ok(info)
}

#[tauri::command]
async fn join(
    app: AppHandle,
    state: State<'_, AppState>,
    code: String,
    player_name: String,
) -> Result<u16, String> {
    stop_inner(&app, &state).await;
    stop_lan_scan_inner(&state).await;

    let expected_gen = state.session_gen.fetch_add(1, Ordering::SeqCst) + 1;
    if state.exiting.load(Ordering::SeqCst) {
        return Err("запуск сессии отменён".into());
    }

    let mut session = guest::join(guest::GuestOptions {
        code,
        player_name,
        use_relays: true,
        preferred_port: None,
    })
    .await
    .map_err(|e| format!("{e:#}"))?;

    let port = session.local_port;
    let events_rx = session.take_events();
    let arc_session = Arc::new(session);

    let prev = {
        let mut guard = state.session.write().await;
        if state.session_gen.load(Ordering::SeqCst) != expected_gen
            || state.exiting.load(Ordering::SeqCst)
        {
            drop(guard);
            arc_session.shutdown().await;
            return Err("запуск сессии отменён".into());
        }
        guard.replace(Session::Guest(arc_session))
    };
    if let Some(old) = prev {
        old.shutdown().await;
    }

    if let Some(rx) = events_rx {
        forward_events(
            app.clone(),
            rx,
            state.notifications_muted.clone(),
            state.session_gen.clone(),
            expected_gen,
            false,
        );
    }
    if state.session_gen.load(Ordering::SeqCst) == expected_gen {
        update_tray_tooltip(&app, "MineHost — Гость");
    }
    Ok(port)
}

#[tauri::command]
async fn stop(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    stop_inner(&app, &state).await;
    Ok(())
}

#[tauri::command]
async fn kick(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    match current_session(&state).await {
        Some(Session::Host(h)) => Ok(h.kick(&id).await),
        _ => Err("нет активной хост-сессии".into()),
    }
}

#[tauri::command]
async fn unban(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    match current_session(&state).await {
        Some(Session::Host(h)) => Ok(h.unban(&id).await),
        _ => Err("нет активной хост-сессии".into()),
    }
}

#[tauri::command]
async fn blocked_peers(state: State<'_, AppState>) -> Result<Vec<host::BlockedPeer>, String> {
    match current_session(&state).await {
        Some(Session::Host(h)) => Ok(h.blocked_peers().await),
        _ => Err("нет активной хост-сессии".into()),
    }
}

#[tauri::command]
async fn set_host_locked(state: State<'_, AppState>, locked: bool) -> Result<(), String> {
    match current_session(&state).await {
        Some(Session::Host(h)) => {
            h.set_locked(locked);
            Ok(())
        }
        _ => Err("нет активной хост-сессии".into()),
    }
}

#[tauri::command]
async fn set_max_players(state: State<'_, AppState>, max: Option<usize>) -> Result<(), String> {
    match current_session(&state).await {
        Some(Session::Host(h)) => {
            h.set_max_players(max);
            Ok(())
        }
        _ => Err("нет активной хост-сессии".into()),
    }
}

/// Новый код приглашения = новый ключ хоста (старые коды перестают работать).
/// Фронтенд после этого вызывает start_host заново.
#[tauri::command]
async fn rotate_code(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    stop_inner(&app, &state).await;
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    match std::fs::remove_file(dir.join("host.key")) {
        Ok(()) => Ok(()),
        // Ключа ещё нет — ротировать нечего, это не ошибка.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
async fn diagnostics(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let value = match current_session(&state).await {
        Some(Session::Host(h)) => serde_json::to_value(h.diagnostics().await),
        Some(Session::Guest(g)) => serde_json::to_value(g.diagnostics().await),
        None => return Ok(serde_json::Value::Null),
    };
    // Паника внутри команды роняет вебвью целиком, а диагностика — экран
    // «почему не работает»: ему падать нельзя тем более.
    value.map_err(|e| format!("не удалось собрать диагностику: {e}"))
}

#[tauri::command]
async fn refresh_network(state: State<'_, AppState>) -> Result<(), String> {
    match current_session(&state).await {
        Some(Session::Host(h)) => {
            h.refresh_network().await;
            Ok(())
        }
        Some(Session::Guest(g)) => {
            g.refresh_network().await;
            Ok(())
        }
        None => Err("нет активной сессии".into()),
    }
}

#[tauri::command]
async fn reconnect_now(state: State<'_, AppState>) -> Result<(), String> {
    match current_session(&state).await {
        Some(Session::Guest(g)) => {
            g.reconnect_now().await;
            Ok(())
        }
        _ => Err("нет активной гостевой сессии".into()),
    }
}

#[tauri::command]
async fn start_lan_scan(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    stop_lan_scan_inner(&state).await;
    let scanner = lan::LanScanner::start().map_err(|e| format!("{e:#}"))?;
    let mut rx = scanner.subscribe();
    let _ = app.emit("mh-lan-worlds", scanner.snapshot());
    let app_clone = app.clone();
    let task = tokio::spawn(async move {
        while rx.changed().await.is_ok() {
            let worlds = rx.borrow_and_update().clone();
            let _ = app_clone.emit("mh-lan-worlds", worlds);
        }
    });
    *state.lan_scanner.lock().await = Some(LanScanHandle { _scanner: scanner, task });
    Ok(())
}

#[tauri::command]
async fn stop_lan_scan(state: State<'_, AppState>) -> Result<(), String> {
    stop_lan_scan_inner(&state).await;
    Ok(())
}

#[tauri::command]
async fn server_start(
    app: AppHandle,
    srv: State<'_, server::ServerState>,
    jar_path: String,
    ram_mb: u32,
    accept_eula: bool,
) -> Result<server::ServerStartInfo, String> {
    server::start(app, &srv, jar_path, ram_mb, accept_eula).await
}

#[tauri::command]
async fn server_stop(app: AppHandle, srv: State<'_, server::ServerState>) -> Result<(), String> {
    server::stop(&app, &srv).await;
    Ok(())
}

#[tauri::command]
async fn server_send_command(
    srv: State<'_, server::ServerState>,
    cmd: String,
) -> Result<(), String> {
    server::send_command(&srv, cmd).await
}

#[tauri::command]
async fn system_info() -> Result<server::SystemInfo, String> {
    Ok(server::detect_system_info().await)
}

#[tauri::command]
async fn set_notifications_muted(state: State<'_, AppState>, muted: bool) -> Result<(), String> {
    state.notifications_muted.store(muted, Ordering::Relaxed);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let app = tauri::Builder::default()
        // single-instance должен регистрироваться первым: вторая копия,
        // запущенная кликом по minehost://-ссылке, пробрасывает argv сюда.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            show_main_window(app);
            let _ = app.emit("mh-deeplink", argv);
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(AppState::default())
        .manage(server::ServerState::default())
        .invoke_handler(tauri::generate_handler![
            start_host,
            join,
            stop,
            kick,
            unban,
            blocked_peers,
            set_host_locked,
            set_max_players,
            rotate_code,
            diagnostics,
            refresh_network,
            reconnect_now,
            start_lan_scan,
            stop_lan_scan,
            server_start,
            server_stop,
            server_send_command,
            system_info,
            set_notifications_muted
        ])
        .setup(|app| {
            let show = MenuItem::with_id(app, "show", "Показать", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("MineHost — Оффлайн")
                .menu(&menu)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                })
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "quit" => begin_graceful_shutdown(app),
                    _ => {}
                })
                .build(app)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::ExitRequested { api, .. } = event {
            let state = app_handle.state::<AppState>();
            if !state.shutdown_done.load(Ordering::SeqCst) {
                api.prevent_exit();
                begin_graceful_shutdown(app_handle);
            }
        }
    });
}
