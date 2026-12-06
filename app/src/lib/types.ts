/**
 * Типы, зеркалящие сериализацию ядра (`core/src/events.rs`, `core/src/net.rs`)
 * и Tauri-команд (`app/src-tauri`).
 * serde пишет snake_case и тег `type` — здесь ровно то же, чтобы
 * рассинхрон с Rust ловился компилятором TypeScript, а не в рантайме.
 */

/** `core::events::PathKind`. */
export type PathKind = "direct" | "relay" | "mixed" | "unknown";

/** Пир в UI: у хоста это гость, у гостя — сам хост. */
export type Peer = {
  name: string;
  rtt_ms: number;
  path: PathKind;
  tx_bps: number;
  rx_bps: number;
  loss_pct: number;
  voice_active: boolean;
  joined_at: number;
};

/** `core::events::Event`. */
export type MhEvent =
  | { type: "host_ready"; invite_code: string }
  | { type: "guest_joined"; id: string; name: string }
  | { type: "guest_left"; id: string }
  | { type: "joined_host"; local_port: number; world_name: string; voice_port: number | null }
  | {
      type: "peer_status";
      id: string;
      rtt_ms: number;
      path: PathKind;
      tx_bps: number;
      rx_bps: number;
      loss_pct: number;
      voice_active: boolean;
    }
  | { type: "disconnected"; reason: string }
  | { type: "reconnecting"; attempt: number }
  | { type: "host_minecraft_status"; online: boolean };

/** `core::net::PathDiag`. */
export type DiagPath = {
  addr: string;
  relay: boolean;
  selected: boolean;
  rtt_ms: number;
  mtu: number;
  cwnd: number;
  lost_packets: number;
};

/** Сетевой отчёт iroh (NAT, UDP v4/v6, релей, captive portal). */
export type NetReportDiag = {
  udp_v4: boolean;
  udp_v6: boolean;
  symmetric_nat: boolean | null;
  preferred_relay: string | null;
  relay_latency_ms: number | null;
  global_v4: string | null;
  global_v6: string | null;
  captive_portal: boolean | null;
};

/** `core::net::Diagnostics`. */
export type Diag = {
  peer_id: string;
  rtt_ms: number;
  path: PathKind;
  paths: DiagPath[];
  addrs: string[];
  self_addrs: string[];
  tx_bytes: number;
  rx_bytes: number;
  sent_packets: number;
  lost_packets: number;
  mtu: number;
  cwnd: number;
  datagrams_tx: number;
  datagrams_rx: number;
  net_report: NetReportDiag | null;
};

/** Заблокированный пир в списке хоста. */
export type BlockedPeer = { id: string; name: string };

/** Обнаруженный локальный LAN-мир Minecraft. */
export type LanWorld = { motd: string; port: number };

/** Результат запуска хоста. */
export type HostStartInfo = {
  invite_link: string;
  invite_code: string;
  world_name: string;
  port: number;
  voice_port: number;
};

/** Результат запуска выделенного сервера. */
export type ServerStartInfo = {
  port: number;
  world_name: string | null;
  voice_port: number | null;
};

/** Информация о системе (Java и доступная RAM). */
export type SystemInfo = {
  java_version: string | null;
  total_ram_mb: number | null;
};

/** Событие состояния процесса выделенного сервера. */
export type ServerStateEvent = { running: boolean; exit_status?: string };

/** Недавно посещённый мир — хранится в localStorage. */
export type Recent = { code: string; world: string; at: number; pinned?: boolean };

/** Что хостим: LAN-мир, уже запущенный сервер на порту или свой server.jar. */
export type HostSource = "lan" | "port" | "jar";

/** Экран приложения. */
export type Tab = "host" | "join" | "players" | "diag";

/** Роль в текущей сессии. */
export type Mode = "home" | "host" | "guest";

/** Тип всплывающего уведомления. */
export type ToastKind = "success" | "warn" | "error" | "info";

/** Всплывающее уведомление в очереди. */
export type ToastItem = { id: number; text: string; kind: ToastKind };
