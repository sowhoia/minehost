//! Запуск, управление и остановка выделенного Minecraft-сервера (server.jar).
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{Mutex, Notify};

#[derive(Debug, Clone, serde::Serialize)]
pub struct ServerStartInfo {
    pub port: u16,
    pub world_name: Option<String>,
    pub voice_port: Option<u16>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SystemInfo {
    pub java_version: Option<String>,
    pub total_ram_mb: Option<u64>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ServerStateEvent {
    pub running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_status: Option<String>,
}

struct RunningServer {
    id: u64,
    child: Child,
}

#[derive(Default)]
enum ServerSlot {
    #[default]
    Idle,
    Running(RunningServer),
    Stopping(u64),
}

#[derive(Default)]
pub struct ServerState {
    slot: Arc<Mutex<ServerSlot>>,
    stdin: Arc<Mutex<Option<(u64, ChildStdin)>>>,
    stop_done: Arc<Notify>,
    next_id: AtomicU64,
}

/// Убирает Minecraft-коды форматирования (`§a`, `§l`, `§r` и т. д.) безопасно по UTF-8.
pub(crate) fn strip_mc_formatting(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            let _ = chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

/// Порт из `server.properties` рядом с jar (или 25565).
pub(crate) fn read_port(jar: &Path) -> u16 {
    if let Some(props) = jar.parent().map(|d| d.join("server.properties")) {
        if let Ok(text) = std::fs::read_to_string(props) {
            for line in text.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with('#') || trimmed.starts_with('!') {
                    continue;
                }
                if let Some(v) = trimmed.strip_prefix("server-port=") {
                    if let Ok(port) = v.trim().parse::<u16>() {
                        if port > 0 {
                            return port;
                        }
                    }
                }
            }
        }
    }
    25565
}

/// MOTD из `server.properties` рядом с jar (с разэкранированием и очисткой `§`-кодов).
pub(crate) fn read_motd(jar: &Path) -> Option<String> {
    let props = jar.parent()?.join("server.properties");
    let text = std::fs::read_to_string(props).ok()?;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') || trimmed.starts_with('!') {
            continue;
        }
        if let Some(raw) = trimmed.strip_prefix("motd=") {
            let unescaped = raw
                .replace("\\:", ":")
                .replace("\\=", "=")
                .replace("\\u00A7", "§")
                .replace("\\u00a7", "§");
            let cleaned = strip_mc_formatting(&unescaped);
            let final_motd = cleaned.trim();
            if final_motd.is_empty() {
                return None;
            }
            return Some(final_motd.to_string());
        }
    }
    None
}

/// Порт голосового мода Simple Voice Chat из `config/voicechat/` или `plugins/voicechat/`.
pub(crate) fn read_voice_port(jar: &Path) -> Option<u16> {
    let dir = jar.parent()?;
    let candidates = [
        dir.join("config/voicechat/voicechat-server.properties"),
        dir.join("plugins/voicechat/voicechat-server.properties"),
    ];
    for path in candidates {
        if let Ok(text) = std::fs::read_to_string(path) {
            for line in text.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with('#') || trimmed.starts_with('!') {
                    continue;
                }
                if let Some(v) = trimmed.strip_prefix("port=") {
                    if let Ok(port) = v.trim().parse::<u16>() {
                        if port > 0 {
                            return Some(port);
                        }
                    }
                }
            }
        }
    }
    None
}

/// Флаги JVM по Айкару с автопереключением профиля при ≥ 12 ГБ RAM.
pub(crate) fn build_jvm_args(jar: &Path, ram_mb: u32) -> Vec<String> {
    let ram = ram_mb.clamp(512, 65536);
    let large_heap = ram >= 12288;

    let (new_size, max_new_size, region_size, reserve, ihoc) = if large_heap {
        (
            "-XX:G1NewSizePercent=40",
            "-XX:G1MaxNewSizePercent=50",
            "-XX:G1HeapRegionSize=16M",
            "-XX:G1ReservePercent=15",
            "-XX:InitiatingHeapOccupancyPercent=20",
        )
    } else {
        (
            "-XX:G1NewSizePercent=30",
            "-XX:G1MaxNewSizePercent=40",
            "-XX:G1HeapRegionSize=8M",
            "-XX:G1ReservePercent=20",
            "-XX:InitiatingHeapOccupancyPercent=15",
        )
    };

    vec![
        // Xms=Xmx + AlwaysPreTouch — по Айкару: без ресайзов кучи в рантайме
        format!("-Xms{ram}M"),
        format!("-Xmx{ram}M"),
        // полный набор флагов Айкара — меньше GC-пауз (= лагов) на сервере
        "-XX:+UseG1GC".into(),
        "-XX:+ParallelRefProcEnabled".into(),
        "-XX:MaxGCPauseMillis=200".into(),
        "-XX:+UnlockExperimentalVMOptions".into(),
        "-XX:+DisableExplicitGC".into(),
        "-XX:+AlwaysPreTouch".into(),
        new_size.into(),
        max_new_size.into(),
        region_size.into(),
        reserve.into(),
        "-XX:G1HeapWastePercent=5".into(),
        "-XX:G1MixedGCCountTarget=4".into(),
        ihoc.into(),
        "-XX:G1MixedGCLiveThresholdPercent=90".into(),
        "-XX:G1RSetUpdatingPauseTimePercent=5".into(),
        "-XX:SurvivorRatio=32".into(),
        "-XX:+PerfDisableSharedMem".into(),
        "-XX:MaxTenuringThreshold=1".into(),
        "-jar".into(),
        jar.to_string_lossy().into_owned(),
        "nogui".into(),
    ]
}

fn configure_no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

async fn clear_stdin_if_matching(stdin_slot: &Mutex<Option<(u64, ChildStdin)>>, run_id: u64) {
    let mut guard = stdin_slot.lock().await;
    if guard.as_ref().is_some_and(|(id, _)| *id == run_id) {
        *guard = None;
    }
}

fn spawn_exit_watcher(
    app: AppHandle,
    slot: Arc<Mutex<ServerSlot>>,
    stdin_slot: Arc<Mutex<Option<(u64, ChildStdin)>>>,
    run_id: u64,
) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let exited = {
                let mut guard = slot.lock().await;
                match &mut *guard {
                    ServerSlot::Running(running) if running.id == run_id => {
                        match running.child.try_wait() {
                            Ok(Some(status)) => {
                                *guard = ServerSlot::Idle;
                                Some(status.to_string())
                            }
                            Ok(None) => None,
                            Err(e) => {
                                *guard = ServerSlot::Idle;
                                Some(e.to_string())
                            }
                        }
                    }
                    // Сервер остановлен вручную, останавливается или заменён новым запуском — уходим тихо.
                    _ => return,
                }
            };
            if let Some(status) = exited {
                clear_stdin_if_matching(&stdin_slot, run_id).await;
                let _ = app.emit(
                    "mh-server-state",
                    ServerStateEvent { running: false, exit_status: Some(status) },
                );
                return;
            }
        }
    });
}

pub async fn start(
    app: AppHandle,
    state: &ServerState,
    jar_path: String,
    ram_mb: u32,
    accept_eula: bool,
) -> Result<ServerStartInfo, String> {
    // Лок держим от проверки до записи ребёнка: между ними нет ни одного
    // await по внешнему I/O, так что второй одновременный server_start не
    // проскочит проверку и не оставит осиротевшую JVM, занявшую порт.
    let jar = PathBuf::from(&jar_path);
    let dir = jar.parent().ok_or("некорректный путь к jar")?.to_path_buf();

    let (run_id, port, initial_motd, initial_voice_port) = {
        let mut slot = state.slot.lock().await;
        match &*slot {
            ServerSlot::Running(_) => return Err("сервер уже запущен".into()),
            ServerSlot::Stopping(_) => {
                return Err("сервер ещё останавливается — подождите".into());
            }
            ServerSlot::Idle => {}
        }
        if accept_eula {
            std::fs::write(dir.join("eula.txt"), "eula=true\n").map_err(|e| e.to_string())?;
        }
        let port = read_port(&jar);
        let initial_motd = read_motd(&jar);
        let initial_voice_port = read_voice_port(&jar);
        let jvm_args = build_jvm_args(&jar, ram_mb);

        let mut cmd = Command::new("java");
        configure_no_window(&mut cmd);
        let mut child = cmd
            .current_dir(&dir)
            .args(&jvm_args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .stdin(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("не удалось запустить java: {e} (установлена ли Java?)"))?;

        let run_id = state.next_id.fetch_add(1, Ordering::Relaxed) + 1;

        // стримим строки лога в UI
        if let Some(out) = child.stdout.take() {
            let app = app.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(out).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let _ = app.emit("mh-server-log", &line);
                }
                let _ = app.emit("mh-server-log", "[процесс сервера завершился]");
            });
        }
        // stderr тоже в UI: падения JVM и ошибки флагов должны быть видны пользователю
        if let Some(err) = child.stderr.take() {
            let app = app.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(err).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let _ = app.emit("mh-server-log", &line);
                }
            });
        }

        // Вынимаем stdin до помещения Child в состояние, чтобы send_command не
        // конкурировал с локом процесса.
        let stdin = child.stdin.take();
        *state.stdin.lock().await = stdin.map(|s| (run_id, s));
        *slot = ServerSlot::Running(RunningServer { id: run_id, child });

        (run_id, port, initial_motd, initial_voice_port)
    };

    // ждём, пока сервер откроет порт (тяжёлый модпак грузится минутами)
    for _ in 0..600 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        if tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            let probe = {
                let mut guard = state.slot.lock().await;
                match &mut *guard {
                    ServerSlot::Running(running) if running.id == run_id => {
                        match running.child.try_wait() {
                            Ok(None) => Ok(()),
                            Ok(Some(status)) => {
                                *guard = ServerSlot::Idle;
                                Err(Some(status.to_string()))
                            }
                            Err(e) => {
                                *guard = ServerSlot::Idle;
                                Err(Some(e.to_string()))
                            }
                        }
                    }
                    _ => Err(None),
                }
            };
            match probe {
                Ok(()) => {
                    // Перечитываем properties после старта — на первом запуске сервер мог
                    // создать server.properties и конфиги модов только что.
                    let world_name = read_motd(&jar).or(initial_motd);
                    let voice_port = read_voice_port(&jar).or(initial_voice_port);
                    let _ = app.emit(
                        "mh-server-state",
                        ServerStateEvent { running: true, exit_status: None },
                    );
                    spawn_exit_watcher(
                        app.clone(),
                        state.slot.clone(),
                        state.stdin.clone(),
                        run_id,
                    );
                    return Ok(ServerStartInfo { port, world_name, voice_port });
                }
                Err(Some(status_str)) => {
                    clear_stdin_if_matching(&state.stdin, run_id).await;
                    let _ = app.emit(
                        "mh-server-state",
                        ServerStateEvent { running: false, exit_status: Some(status_str.clone()) },
                    );
                    return Err(format!("сервер завершился ({status_str}) — смотри лог"));
                }
                Err(None) => return Err("сервер остановлен".into()),
            }
        }

        // Упавшая JVM (нет Java нужной версии, битый jar, мало RAM) не должна
        // держать пользователя в «Запускаю…» все 10 минут.
        let exited = {
            let mut guard = state.slot.lock().await;
            match &mut *guard {
                ServerSlot::Running(running) if running.id == run_id => {
                    match running.child.try_wait() {
                        Ok(Some(status)) => {
                            *guard = ServerSlot::Idle;
                            Ok(Some(status.to_string()))
                        }
                        Ok(None) => Ok(None),
                        Err(e) => {
                            *guard = ServerSlot::Idle;
                            Ok(Some(e.to_string()))
                        }
                    }
                }
                _ => Err(()),
            }
        };
        match exited {
            Ok(Some(status_str)) => {
                clear_stdin_if_matching(&state.stdin, run_id).await;
                let _ = app.emit(
                    "mh-server-state",
                    ServerStateEvent { running: false, exit_status: Some(status_str.clone()) },
                );
                return Err(format!("сервер завершился ({status_str}) — смотри лог"));
            }
            Ok(None) => {}
            Err(()) => return Err("сервер остановлен".into()),
        }
    }

    // Не дождались открытия порта — подчищаем зависший процесс, чтобы не блокировал
    // последующие запуски.
    let timed_out = {
        let mut guard = state.slot.lock().await;
        match std::mem::replace(&mut *guard, ServerSlot::Idle) {
            ServerSlot::Running(r) if r.id == run_id => {
                *guard = ServerSlot::Stopping(run_id);
                Some(r)
            }
            other => {
                *guard = other;
                None
            }
        }
    };
    if let Some(mut running) = timed_out {
        clear_stdin_if_matching(&state.stdin, run_id).await;
        let _ = running.child.kill().await;
        let _ = running.child.wait().await;
        {
            let mut guard = state.slot.lock().await;
            if matches!(*guard, ServerSlot::Stopping(id) if id == run_id) {
                *guard = ServerSlot::Idle;
            }
        }
        state.stop_done.notify_waiters();
        let _ = app.emit(
            "mh-server-state",
            ServerStateEvent { running: false, exit_status: Some("timeout".into()) },
        );
    }
    Err("сервер не открыл порт за 10 минут — смотри лог".into())
}

pub async fn stop(app: &AppHandle, state: &ServerState) {
    let taken = loop {
        let mut guard = state.slot.lock().await;
        match std::mem::replace(&mut *guard, ServerSlot::Idle) {
            ServerSlot::Running(running) => {
                let run_id = running.id;
                *guard = ServerSlot::Stopping(run_id);
                let mut stdin_guard = state.stdin.lock().await;
                let stdin = if stdin_guard.as_ref().is_some_and(|(id, _)| *id == run_id) {
                    stdin_guard.take().map(|(_, s)| s)
                } else {
                    None
                };
                break Some((running, stdin));
            }
            ServerSlot::Stopping(id) => {
                // Другой вызов stop() уже ждёт завершения процесса — не сбрасываем
                // в Idle досрочно и дожидаемся его окончания (важно при выходе из приложения).
                *guard = ServerSlot::Stopping(id);
                let notified = state.stop_done.notified();
                tokio::pin!(notified);
                notified.as_mut().enable();
                drop(guard);
                notified.await;
                let guard = state.slot.lock().await;
                if !matches!(*guard, ServerSlot::Stopping(cur) if cur == id) {
                    break None;
                }
            }
            ServerSlot::Idle => break None,
        }
    };

    if let Some((mut running, stdin)) = taken {
        let run_id = running.id;
        // вежливая остановка: команда stop в stdin (сохранит мир), потом kill
        if let Some(mut stdin) = stdin {
            let _ = stdin.write_all(b"stop\n").await;
            let _ = stdin.flush().await;
        }
        if !matches!(
            tokio::time::timeout(Duration::from_secs(30), running.child.wait()).await,
            Ok(Ok(_))
        ) {
            let _ = running.child.kill().await;
            let _ = running.child.wait().await;
        }
        clear_stdin_if_matching(&state.stdin, run_id).await;
        {
            let mut guard = state.slot.lock().await;
            if matches!(*guard, ServerSlot::Stopping(id) if id == run_id) {
                *guard = ServerSlot::Idle;
            }
        }
        state.stop_done.notify_waiters();
        let _ = app.emit("mh-server-state", ServerStateEvent { running: false, exit_status: None });
    }
}

pub async fn send_command(state: &ServerState, cmd: String) -> Result<(), String> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return Err("пустая команда".into());
    }
    let mut guard = state.stdin.lock().await;
    match guard.as_mut() {
        Some((_, stdin)) => {
            stdin
                .write_all(format!("{trimmed}\n").as_bytes())
                .await
                .map_err(|e| format!("не удалось отправить команду: {e}"))?;
            stdin.flush().await.map_err(|e| format!("не удалось отправить команду: {e}"))?;
            Ok(())
        }
        None => Err("сервер не запущен".into()),
    }
}

fn parse_java_version(text: &str) -> Option<String> {
    let first_line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    if let Some(start) = first_line.find('"') {
        let rest = &first_line[start + 1..];
        if let Some(end) = rest.find('"') {
            let ver = rest[..end].trim();
            if !ver.is_empty() {
                return Some(ver.to_string());
            }
        }
    }
    Some(first_line.to_string())
}

async fn detect_java_version() -> Option<String> {
    let mut cmd = Command::new("java");
    configure_no_window(&mut cmd);
    cmd.arg("-version");
    let output = tokio::time::timeout(Duration::from_secs(3), cmd.output()).await.ok()?.ok()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if let Some(v) = parse_java_version(&stderr) {
        return Some(v);
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_java_version(&stdout)
}

async fn detect_total_ram_mb() -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        let out = tokio::time::timeout(
            Duration::from_secs(1),
            Command::new("sysctl").args(["-n", "hw.memsize"]).output(),
        )
        .await
        .ok()?
        .ok()?;
        let bytes: u64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
        Some(bytes / (1024 * 1024))
    }
    #[cfg(target_os = "linux")]
    {
        let text = tokio::fs::read_to_string("/proc/meminfo").await.ok()?;
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                let kb: u64 = rest.split_whitespace().next()?.parse().ok()?;
                return Some(kb / 1024);
            }
        }
        None
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        None
    }
}

pub async fn detect_system_info() -> SystemInfo {
    let (java_version, total_ram_mb) = tokio::join!(detect_java_version(), detect_total_ram_mb());
    SystemInfo { java_version, total_ram_mb }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn make_temp_dir(label: &str) -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "mine-host-server-test-{}-{}-{id}",
            label,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn read_port_default_and_custom() {
        let dir = make_temp_dir("port");
        let jar = dir.join("server.jar");

        assert_eq!(read_port(&jar), 25565);

        std::fs::write(dir.join("server.properties"), "#comment\nserver-port=25570\n").unwrap();
        assert_eq!(read_port(&jar), 25570);

        std::fs::write(dir.join("server.properties"), "server-port=invalid\n").unwrap();
        assert_eq!(read_port(&jar), 25565);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn strip_mc_formatting_utf8_and_trailing_section() {
        assert_eq!(strip_mc_formatting("§aПривет, §lмир§r!"), "Привет, мир!");
        assert_eq!(strip_mc_formatting("§6Сервер друзей§"), "Сервер друзей");
        assert_eq!(strip_mc_formatting("§"), "");
        assert_eq!(strip_mc_formatting("Обычное название"), "Обычное название");
    }

    #[test]
    fn read_motd_unescapes_and_strips_codes() {
        let dir = make_temp_dir("motd");
        let jar = dir.join("server.jar");

        assert_eq!(read_motd(&jar), None);

        std::fs::write(
            dir.join("server.properties"),
            "#Minecraft server properties\nmotd=  \\u00A7aМир\\: тест\\=1 §lда§  \n",
        )
        .unwrap();
        assert_eq!(read_motd(&jar).as_deref(), Some("Мир: тест=1 да"));

        std::fs::write(dir.join("server.properties"), "motd=§a§l   \n").unwrap();
        assert_eq!(read_motd(&jar), None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_voice_port_checks_config_and_plugins() {
        let dir = make_temp_dir("voice");
        let jar = dir.join("server.jar");

        assert_eq!(read_voice_port(&jar), None);

        // plugins/voicechat fallback
        let plugins_dir = dir.join("plugins/voicechat");
        std::fs::create_dir_all(&plugins_dir).unwrap();
        std::fs::write(plugins_dir.join("voicechat-server.properties"), "# comment\nport=24455\n")
            .unwrap();
        assert_eq!(read_voice_port(&jar), Some(24455));

        // config/voicechat takes priority over plugins/voicechat
        let config_dir = dir.join("config/voicechat");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::write(config_dir.join("voicechat-server.properties"), "port=24454\n").unwrap();
        assert_eq!(read_voice_port(&jar), Some(24454));

        // port=0 is ignored and falls back to plugins/voicechat
        std::fs::write(config_dir.join("voicechat-server.properties"), "port=0\n").unwrap();
        assert_eq!(read_voice_port(&jar), Some(24455));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_jvm_args_switches_aikar_profile_and_clamps() {
        let jar = Path::new("/srv/paper.jar");

        let args_4g = build_jvm_args(jar, 4096);
        assert!(args_4g.contains(&"-Xms4096M".to_string()));
        assert!(args_4g.contains(&"-Xmx4096M".to_string()));
        assert!(args_4g.contains(&"-XX:G1NewSizePercent=30".to_string()));
        assert!(args_4g.contains(&"-XX:G1MaxNewSizePercent=40".to_string()));
        assert!(args_4g.contains(&"-XX:G1HeapRegionSize=8M".to_string()));
        assert!(args_4g.contains(&"-XX:G1ReservePercent=20".to_string()));
        assert!(args_4g.contains(&"-XX:InitiatingHeapOccupancyPercent=15".to_string()));
        assert_eq!(&args_4g[args_4g.len() - 3..], &["-jar", "/srv/paper.jar", "nogui"]);

        let args_16g = build_jvm_args(jar, 16384);
        assert!(args_16g.contains(&"-Xms16384M".to_string()));
        assert!(args_16g.contains(&"-Xmx16384M".to_string()));
        assert!(args_16g.contains(&"-XX:G1NewSizePercent=40".to_string()));
        assert!(args_16g.contains(&"-XX:G1MaxNewSizePercent=50".to_string()));
        assert!(args_16g.contains(&"-XX:G1HeapRegionSize=16M".to_string()));
        assert!(args_16g.contains(&"-XX:G1ReservePercent=15".to_string()));
        assert!(args_16g.contains(&"-XX:InitiatingHeapOccupancyPercent=20".to_string()));

        // Clamp bounds: 512..=65536
        let args_low = build_jvm_args(jar, 128);
        assert!(args_low.contains(&"-Xms512M".to_string()));
        let args_high = build_jvm_args(jar, 128_000);
        assert!(args_high.contains(&"-Xmx65536M".to_string()));
    }

    #[test]
    fn parse_java_version_extracts_quoted_or_line() {
        assert_eq!(
            parse_java_version("openjdk version \"21.0.3\" 2024-04-16\nOpenJDK Runtime"),
            Some("21.0.3".into())
        );
        assert_eq!(parse_java_version("java 17 custom"), Some("java 17 custom".into()));
        assert_eq!(parse_java_version("   \n  "), None);
    }
}
