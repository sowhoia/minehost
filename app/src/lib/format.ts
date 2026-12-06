/** Чистое форматирование для UI. Без DOM и без Tauri — поэтому тестируемо. */
import type { Diag, Mode, PathKind } from "./types";

export const GREEN = "#5fbf4f";
export const YELLOW = "#f3c63a";
export const RED = "#d6504a";
export const GREY = "#8a8a8a";
export const IDLE_BAR = "#3a3a3a";

/** Заполненность шкалы (0 — пинг ещё не известен), цвет и подпись. */
export type PingView = { level: 0 | 1 | 2 | 3 | 4; col: string; txt: string };

/**
 * Пороги — по ощущению от игры, а не по красоте круглых чисел: до ~110 мс
 * Minecraft играется без «резины», после ~185 мс блоки начинают откатываться.
 */
export function pingView(rtt: number): PingView {
  if (!rtt) return { level: 0, col: GREY, txt: "…" };
  const level = rtt < 55 ? 4 : rtt < 110 ? 3 : rtt < 185 ? 2 : 1;
  const col = rtt < 110 ? GREEN : rtt < 185 ? YELLOW : RED;
  return { level, col, txt: `${rtt} ms` };
}

/** Цвет столбика спарклайна: та же шкала, что и у pingView. */
export function rttColor(rtt: number): string {
  if (!rtt) return IDLE_BAR;
  return rtt < 110 ? GREEN : rtt < 185 ? YELLOW : RED;
}

/** Высота столбика спарклайна в процентах (потолок шкалы — 250 мс). */
export function rttBarHeight(rtt: number): number {
  return Math.max(6, Math.min(100, (rtt / 250) * 100));
}

export function pathLabel(p: PathKind | string): string {
  switch (p) {
    case "direct":
      return "⚡ напрямую";
    case "relay":
      return "🌐 через релей";
    case "mixed":
      return "⚡🌐 смешанный";
    default:
      return "путь ищется…";
  }
}

/**
 * «Сколько времени назад» человеческим языком.
 * `now` — параметр, а не Date.now() внутри: так функция чистая и тестируемая.
 */
export function ago(at: number, now: number = Date.now()): string {
  const s = Math.floor((now - at) / 1000);
  if (s < 90) return "только что";
  if (s < 3600) return `${Math.floor(s / 60)} мин назад`;
  if (s < 86400) return `${Math.floor(s / 3600)} ч назад`;
  const d = Math.floor(s / 86400);
  return d === 1 ? "вчера" : `${d} дн назад`;
}

/** Время работы сессии: mm:ss, а после часа — h:mm:ss. */
export function formatUptime(seconds: number): string {
  const h = Math.floor(seconds / 3600);
  const mm = String(Math.floor((seconds % 3600) / 60)).padStart(2, "0");
  const ss = String(seconds % 60).padStart(2, "0");
  return h > 0 ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
}

/** NodeId целиком не влезает в строку — режем, полный остаётся в title. */
export function shortId(id: string): string {
  return id.length > 12 ? `${id.slice(0, 12)}…` : id;
}

/** Человекочитаемый объём трафика: 0 B, 512 B, 1.5 KB, 12.4 MB, 1.25 GB. */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb >= 100 ? Math.round(kb) : Number(kb.toFixed(1))} KB`;
  const mb = kb / 1024;
  if (mb < 1024) return `${mb >= 100 ? Math.round(mb) : Number(mb.toFixed(1))} MB`;
  const gb = mb / 1024;
  if (gb < 1024) return `${gb >= 100 ? Math.round(gb) : Number(gb.toFixed(gb < 10 ? 2 : 1))} GB`;
  const tb = gb / 1024;
  return `${tb >= 100 ? Math.round(tb) : Number(tb.toFixed(2))} TB`;
}

/** Скорость передачи: 0 B/s, 48 KB/s, 2.3 MB/s. */
export function formatSpeed(bps: number): string {
  if (!Number.isFinite(bps) || bps <= 0) return "0 B/s";
  if (bps < 1024) return `${Math.round(bps)} B/s`;
  const kb = bps / 1024;
  if (kb < 1024) return `${kb >= 10 ? Math.round(kb) : Number(kb.toFixed(1))} KB/s`;
  const mb = kb / 1024;
  if (mb < 1024) return `${mb >= 100 ? Math.round(mb) : Number(mb.toFixed(1))} MB/s`;
  const gb = mb / 1024;
  return `${Number(gb.toFixed(2))} GB/s`;
}

/** Доля потерь пакетов: 0%, 0.5%, 3.2%. */
export function formatLoss(pct: number): string {
  if (!Number.isFinite(pct) || pct <= 0) return "0%";
  const clamped = Math.min(100, pct);
  const rounded = Math.round(clamped * 10) / 10;
  if (rounded === 0) return "0%";
  return Number.isInteger(rounded) ? `${rounded}%` : `${rounded.toFixed(1)}%`;
}

export type RttStats = { min: number; avg: number; max: number; jitter: number };

/**
 * Статистика по истории RTT (в мс): нулевые/невалидные сэмплы игнорируются.
 * `jitter` — округлённая средняя абсолютная разность между соседними валидными сэмплами.
 */
export function rttStats(history: number[]): RttStats | null {
  const valid = history.filter((v) => Number.isFinite(v) && v > 0);
  if (valid.length === 0) return null;

  let min = valid[0];
  let max = valid[0];
  let sum = 0;
  let diffSum = 0;

  for (let i = 0; i < valid.length; i++) {
    const v = valid[i];
    if (v < min) min = v;
    if (v > max) max = v;
    sum += v;
    if (i > 0) diffSum += Math.abs(v - valid[i - 1]);
  }

  const avg = Math.round(sum / valid.length);
  const jitter = valid.length > 1 ? Math.round(diffSum / (valid.length - 1)) : 0;
  return { min, avg, max, jitter };
}

const INVITE_TOKEN_RE = /(?:minehost:\/\/join\/)?mh:[A-Za-z0-9_=-]{8,}/i;

/**
 * Вытаскивает `minehost://join/mh:...` или `mh:...` из вставленного сообщения,
 * очищая кавычки, скобки и окружающий текст. Если кода нет или он слишком короткий — `null`.
 */
export function extractInviteToken(input: string): string | null {
  if (!input) return null;
  const match = INVITE_TOKEN_RE.exec(input);
  if (!match) return null;
  return match[0];
}

/** Короткая текстовая сводка диагностики для отправки в Discord / Telegram. */
export function formatDiagReport(diags: Diag[], mode: Mode, version: string): string {
  const lines: string[] = [`MineHost v${version || "?"} · mode: ${mode}`];

  const net = diags.find((d) => d.net_report != null)?.net_report ?? null;
  if (net) {
    const parts: string[] = [
      `UDP v4=${net.udp_v4 ? "ok" : "no"} v6=${net.udp_v6 ? "ok" : "no"}`,
    ];
    if (net.symmetric_nat != null) {
      parts.push(`symNAT=${net.symmetric_nat ? "yes" : "no"}`);
    }
    if (net.preferred_relay) {
      const lat = net.relay_latency_ms != null ? ` (${net.relay_latency_ms} ms)` : "";
      parts.push(`relay=${net.preferred_relay}${lat}`);
    }
    if (net.captive_portal) {
      parts.push("captivePortal=yes");
    }
    lines.push(`Net: ${parts.join(" | ")}`);
  }

  if (diags.length === 0) {
    lines.push("Peers: none");
    return lines.join("\n");
  }

  for (const d of diags) {
    const lossPct = d.sent_packets > 0 ? (d.lost_packets / d.sent_packets) * 100 : 0;
    lines.push(
      `Peer ${shortId(d.peer_id)} | ${d.path} | rtt ${d.rtt_ms} ms | mtu ${d.mtu} | cwnd ${formatBytes(d.cwnd)}`,
    );
    lines.push(
      `  traffic: tx ${formatBytes(d.tx_bytes)} / rx ${formatBytes(d.rx_bytes)} | pkt ${d.sent_packets} (loss ${formatLoss(lossPct)}) | dgram ${d.datagrams_tx}/${d.datagrams_rx}`,
    );
    if (d.paths.length > 0) {
      const pathSummary = d.paths
        .map((p) => `${p.selected ? "*" : ""}${p.relay ? "relay" : "direct"} ${p.addr} (${p.rtt_ms}ms)`)
        .join(", ");
      lines.push(`  paths: ${pathSummary}`);
    }
  }

  return lines.join("\n");
}
