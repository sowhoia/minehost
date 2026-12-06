/**
 * Состояние приложения и все вызовы бэкенда в одном месте.
 *
 * Экраны (`components/*Tab.svelte`) отсюда только читают и дёргают методы —
 * поэтому вкладки не знают друг о друге и не таскают состояние пропсами через
 * половину дерева. `$effect` тут жить не может (руна только для компонентов):
 * подписки на события и таймеры заводит `+page.svelte` и зовёт `handleEvent`.
 */
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { check } from "@tauri-apps/plugin-updater";

import {
  GREEN,
  RED,
  YELLOW,
  extractInviteToken,
  formatDiagReport,
  formatUptime,
} from "./format";
import {
  KEYS,
  loadRecents,
  pushRecent,
  readBool,
  readEnum,
  readString,
  removeRecent as removeRecentItem,
  saveRecents,
  sortRecents,
  togglePinRecent as togglePinRecentItem,
  writeBool,
  writeString,
} from "./storage";
import type {
  BlockedPeer,
  Diag,
  HostSource,
  HostStartInfo,
  LanWorld,
  MhEvent,
  Mode,
  Peer,
  Recent,
  ServerStartInfo,
  ServerStateEvent,
  SystemInfo,
  Tab,
  ToastItem,
  ToastKind,
} from "./types";

const HOST_SOURCES = ["lan", "port", "jar"] as const;

/** Точек rtt в спарклайне: тик статуса — раз в 2 с, то есть ~2 минуты истории. */
const RTT_HISTORY = 60;
/** Скользящее окно лога сервера: видно контекст, а не одну последнюю строку. */
const LOG_LINES = 300;
/** Максимум команд в истории серверной консоли. */
const CMD_HISTORY_LIMIT = 30;
/** Сколько «Скопировано» держится на кнопке. */
const COPIED_MS = 1600;
/** Сколько взведённый «КИК» ждёт подтверждения. */
const KICK_ARM_MS = 2800;
/** Сколько взведённая ротация кода ждёт подтверждения. */
const ROTATE_ARM_MS = 3000;
/** Время жизни всплывающего тоста. */
const TOAST_MS = 2600;
/** Максимум одновременных тостов на экране. */
const TOAST_MAX = 4;

export const portValid = (s: string): boolean => /^\d+$/.test(s) && +s > 0 && +s < 65536;
export const optionalPortValid = (s: string): boolean => s.trim() === "" || portValid(s.trim());

class Session {
  // ─── экран ───────────────────────────────────────────────────────────────
  tab = $state<Tab>("host");
  mode = $state<Mode>("home");
  busy = $state(false);
  error = $state("");
  appVersion = $state("");
  /** Секунды с начала сессии — крутит таймер в `+page.svelte`. */
  elapsed = $state(0);

  // ─── связь ───────────────────────────────────────────────────────────────
  /** Связь с хостом (в режиме гостя): жива или переустанавливается. */
  linkState = $state<"up" | "reconnecting">("up");
  /** Доступен ли Minecraft на стороне хоста (в режиме гостя). */
  mcOnline = $state(true);
  statusLine = $state("");
  /** Имя мира, к которому подключён гость. */
  worldName = $state("");
  /** Готовая `minehost://…`-ссылка от ядра — её показываем и копируем. */
  inviteLink = $state("");
  /** Короткий код `mh:…` от ядра. */
  inviteCode = $state("");
  /** Имя активного хост-мира. */
  hostWorldName = $state("");
  /** Активный порт Minecraft у хоста. */
  hostPort = $state(0);
  /** Активный UDP-порт голоса у хоста (0 — не настроен). */
  hostVoicePort = $state(0);
  /** Локальный порт туннеля у гостя — запасной вход через Direct Connect. */
  localPort = $state(0);
  /** Локальный UDP-порт голоса у гостя (null — голос не активен). */
  guestVoicePort = $state<number | null>(null);
  peers = $state<Record<string, Peer>>({});
  /** История rtt по пирам (тик статуса — раз в 2 с) для спарклайна. */
  rttHist = $state<Record<string, number[]>>({});

  // ─── модерация и настройки хоста (переживают перезапуск) ─────────────────
  customWorldName = $state(readString(KEYS.worldName, ""));
  customVoicePort = $state(readString(KEYS.voicePort, ""));
  maxPlayers = $state(Math.max(0, Number(readString(KEYS.maxPlayers, "0")) || 0));
  hostLocked = $state(false);
  blockedPeers = $state<BlockedPeer[]>([]);

  // ─── LAN-радар ───────────────────────────────────────────────────────────
  lanWorlds = $state<LanWorld[]>([]);
  lanScanning = $state(false);

  // ─── формы (переживают перезапуск) ───────────────────────────────────────
  playerName = $state(readString(KEYS.name, "Player"));
  joinCode = $state("");
  hostSource = $state<HostSource>(readEnum(KEYS.source, HOST_SOURCES, "lan"));
  manualPort = $state(readString(KEYS.port, ""));
  jarPath = $state(readString(KEYS.jar, ""));
  ramMb = $state(readString(KEYS.ram, "4096"));
  eula = $state(false);
  recents = $state<Recent[]>(sortRecents(loadRecents()));
  notifyMuted = $state(readBool(KEYS.notifyMuted, false));

  // ─── выделенный сервер и система ─────────────────────────────────────────
  serverLines = $state<string[]>([]);
  serverRunning = $state(false);
  systemInfo = $state<SystemInfo | null>(null);
  cmdHistory = $state<string[]>([]);

  // ─── диагностика и обновления ────────────────────────────────────────────
  diags = $state<Diag[]>([]);
  diagData = $state<Diag | Diag[] | null>(null);
  showRaw = $state(false);
  diagPaused = $state(false);
  updateMsg = $state("");
  updateReady = $state(false);
  /** Версия, найденная тихой проверкой при старте (бейдж на вкладке). */
  updateAvail = $state("");

  // ─── мелкий UI-стейт ─────────────────────────────────────────────────────
  copied = $state<"link" | "code" | "addr" | null>(null);
  /** Кик в два клика: первый «взводит», второй подтверждает. */
  kickArm = $state<string | null>(null);
  /** Ротация кода в два клика: защита от случайного сброса друзей. */
  rotateArm = $state(false);
  toasts = $state<ToastItem[]>([]);

  /**
   * Параметры последнего запуска хоста: ротация кода перезапускает хост
   * с теми же настройками, не заставляя снова ждать LAN-поиск.
   */
  private lastHostPort: number | null = null;
  private lastHostWorldName: string | null = null;
  private lastHostVoicePort: number | null = null;
  private copiedTimer: ReturnType<typeof setTimeout> | undefined;
  private kickTimer: ReturnType<typeof setTimeout> | undefined;
  private rotateTimer: ReturnType<typeof setTimeout> | undefined;
  private toastSeq = 0;
  private toastTimers = new Map<number, ReturnType<typeof setTimeout>>();
  private lanScanSeq = 0;

  // ─── производные ─────────────────────────────────────────────────────────
  phase = $derived(
    this.busy || (this.mode === "guest" && this.linkState === "reconnecting")
      ? "connecting"
      : this.mode === "home"
        ? "idle"
        : "online",
  );
  peerCount = $derived(Object.keys(this.peers).length);
  statusColor = $derived(
    this.phase === "online" ? GREEN : this.phase === "connecting" ? YELLOW : RED,
  );
  statusGlow = $derived(
    this.phase === "online"
      ? "rgba(95, 191, 79, 0.58)"
      : this.phase === "connecting"
        ? "rgba(243, 198, 58, 0.5)"
        : "rgba(224, 82, 76, 0.5)",
  );
  statusShort = $derived(
    this.phase === "online" ? "ОНЛАЙН" : this.phase === "connecting" ? ". . ." : "ОФФЛАЙН",
  );
  statusLabel = $derived(
    this.phase === "online"
      ? this.mode === "host"
        ? "Онлайн — хост запущен"
        : "Онлайн — ты в мире друга"
      : this.phase === "connecting"
        ? this.mode === "guest" && this.linkState === "reconnecting"
          ? "Переподключение к хосту…"
          : "Подключение к P2P-сети…"
        : "Оффлайн",
  );
  tunnelTxt = $derived(
    this.phase === "online" ? "установлен" : this.phase === "connecting" ? "установка…" : "—",
  );
  uptime = $derived(this.mode === "home" ? "—" : formatUptime(this.elapsed));
  footerStatus = $derived(
    this.phase === "connecting"
      ? "подключение…"
      : this.mode === "host"
        ? "хост запущен"
        : this.mode === "guest"
          ? "подключён к миру"
          : "хост остановлен",
  );
  canStart = $derived(
    optionalPortValid(this.customVoicePort) &&
      (this.hostSource === "lan"
        ? true
        : this.hostSource === "port"
          ? portValid(this.manualPort.trim())
          : !!this.jarPath && this.eula),
  );
  /** Строку JSON считаем только когда блок реально открыт. */
  diagRaw = $derived(this.showRaw ? JSON.stringify(this.diagData, null, 2) : "");
  sortedRecents = $derived(sortRecents(this.recents));
  totalTxBps = $derived(
    Object.values(this.peers).reduce((sum, p) => sum + (p.tx_bps || 0), 0),
  );
  totalRxBps = $derived(
    Object.values(this.peers).reduce((sum, p) => sum + (p.rx_bps || 0), 0),
  );
  avgRttMs = $derived.by(() => {
    const rtts = Object.values(this.peers)
      .map((p) => p.rtt_ms)
      .filter((v) => v > 0);
    if (rtts.length === 0) return 0;
    return Math.round(rtts.reduce((a, b) => a + b, 0) / rtts.length);
  });
  anyVoiceActive = $derived(Object.values(this.peers).some((p) => p.voice_active));

  // ─── тосты ───────────────────────────────────────────────────────────────
  toast(text: string, kind: ToastKind = "info"): void {
    const id = ++this.toastSeq;
    const next = [...this.toasts, { id, text, kind }];
    if (next.length > TOAST_MAX) {
      const removed = next.splice(0, next.length - TOAST_MAX);
      for (const item of removed) {
        const tm = this.toastTimers.get(item.id);
        if (tm) clearTimeout(tm);
        this.toastTimers.delete(item.id);
      }
    }
    this.toasts = next;
    const timer = setTimeout(() => this.dismissToast(id), TOAST_MS);
    this.toastTimers.set(id, timer);
  }

  dismissToast(id: number): void {
    const tm = this.toastTimers.get(id);
    if (tm) clearTimeout(tm);
    this.toastTimers.delete(id);
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }

  // ─── события ядра ────────────────────────────────────────────────────────
  handleEvent(ev: MhEvent): void {
    if (this.mode === "home" && !this.busy) return;
    switch (ev.type) {
      case "guest_joined":
        this.peers[ev.id] = {
          name: ev.name,
          rtt_ms: 0,
          path: "unknown",
          tx_bps: 0,
          rx_bps: 0,
          loss_pct: 0,
          voice_active: false,
          joined_at: Date.now(),
        };
        this.toast(`${ev.name} подключился`, "success");
        break;
      case "guest_left":
        delete this.peers[ev.id];
        delete this.rttHist[ev.id];
        break;
      case "peer_status":
        // У хоста только обновляем существующих: запоздавший тикер после
        // guest_left не должен воскрешать строку-призрак.
        if (this.mode === "guest") {
          const prev = this.peers[ev.id];
          this.peers[ev.id] = {
            name: prev?.name ?? "Хост",
            joined_at: prev?.joined_at ?? Date.now(),
            rtt_ms: ev.rtt_ms,
            path: ev.path,
            tx_bps: ev.tx_bps,
            rx_bps: ev.rx_bps,
            loss_pct: ev.loss_pct,
            voice_active: ev.voice_active,
          };
        } else if (this.peers[ev.id]) {
          this.peers[ev.id] = {
            ...this.peers[ev.id],
            rtt_ms: ev.rtt_ms,
            path: ev.path,
            tx_bps: ev.tx_bps,
            rx_bps: ev.rx_bps,
            loss_pct: ev.loss_pct,
            voice_active: ev.voice_active,
          };
        } else {
          break;
        }
        this.rttHist[ev.id] = [
          ...(this.rttHist[ev.id] ?? []).slice(-(RTT_HISTORY - 1)),
          ev.rtt_ms,
        ];
        break;
      case "joined_host": {
        this.worldName = ev.world_name;
        this.localPort = ev.local_port;
        this.guestVoicePort = ev.voice_port;
        this.linkState = "up";
        this.mcOnline = true;
        this.statusLine = `Подключено! Открой Minecraft → Multiplayer: «${ev.world_name}» в LAN-списке`;
        const cleanCode = extractInviteToken(this.joinCode) ?? this.joinCode.trim();
        if (cleanCode) this.saveRecent(cleanCode, ev.world_name);
        break;
      }
      case "disconnected":
        this.linkState = "reconnecting";
        this.statusLine = `Связь потеряна: ${ev.reason}`;
        break;
      case "reconnecting":
        this.linkState = "reconnecting";
        this.statusLine = `Переподключение (попытка ${ev.attempt})…`;
        break;
      case "host_minecraft_status":
        this.mcOnline = ev.online;
        this.statusLine = ev.online
          ? `Хост снова в игре! «${this.worldName}» доступен в LAN-списке`
          : "Хост офлайн (мир закрыт?) — туннель ждёт его возвращения";
        break;
    }
  }

  handleServerState(ev: ServerStateEvent): void {
    if (!ev.running) {
      const wasRunning = this.serverRunning;
      this.serverRunning = false;
      if (ev.exit_status && (wasRunning || this.mode === "home")) {
        this.appendServerLog(`[MineHost] Сервер завершил работу (${ev.exit_status})`);
        this.toast(`Сервер остановился: ${ev.exit_status}`, "warn");
      }
    } else {
      this.serverRunning = true;
    }
  }

  appendServerLog(line: string): void {
    this.serverLines = [...this.serverLines.slice(-(LOG_LINES - 1)), line];
  }

  /** Сохраняет всё, что не хочется вводить заново. */
  persistSettings(): void {
    writeString(KEYS.name, this.playerName);
    writeString(KEYS.source, this.hostSource);
    writeString(KEYS.port, this.manualPort);
    writeString(KEYS.jar, this.jarPath);
    writeString(KEYS.ram, this.ramMb);
    writeString(KEYS.worldName, this.customWorldName);
    writeString(KEYS.voicePort, this.customVoicePort);
    writeString(KEYS.maxPlayers, String(this.maxPlayers));
    writeBool(KEYS.notifyMuted, this.notifyMuted);
  }

  private saveRecent(code: string, world: string): void {
    this.recents = sortRecents(pushRecent(this.recents, code, world));
    saveRecents(this.recents);
  }

  // ─── хостинг ─────────────────────────────────────────────────────────────
  async startHost(
    port?: number,
    overrideWorldName?: string,
    overrideVoicePort?: number,
    manageBusy = true,
  ): Promise<boolean> {
    if (manageBusy) this.busy = true;
    this.error = "";
    this.lanScanning = false;
    const resolvedWorldName =
      overrideWorldName?.trim() || this.customWorldName.trim() || null;
    const customVoiceNum = portValid(this.customVoicePort.trim())
      ? Number(this.customVoicePort.trim())
      : null;
    const resolvedVoicePort = overrideVoicePort ?? customVoiceNum;
    const resolvedMaxPlayers = this.maxPlayers > 0 ? this.maxPlayers : null;

    try {
      const info = await invoke<HostStartInfo>("start_host", {
        manualPort: port ?? null,
        worldName: resolvedWorldName,
        voicePort: resolvedVoicePort,
        maxPlayers: resolvedMaxPlayers,
      });
      this.inviteLink = info.invite_link;
      this.inviteCode = info.invite_code;
      this.hostWorldName = info.world_name;
      this.hostPort = info.port;
      this.hostVoicePort = info.voice_port;
      this.hostLocked = false;
      this.blockedPeers = [];
      this.lastHostPort = port ?? (info.port > 0 ? info.port : null);
      this.lastHostWorldName = resolvedWorldName ?? (info.world_name || null);
      this.lastHostVoicePort =
        resolvedVoicePort ?? (info.voice_port > 0 ? info.voice_port : null);
      this.mode = "host";
      void this.stopLanScan();
      this.toast("Хост запущен — ссылка готова", "success");
      return true;
    } catch (e) {
      this.error = String(e);
      return false;
    } finally {
      if (manageBusy) this.busy = false;
    }
  }

  startLanWorld(w: LanWorld): void {
    if (this.busy || this.mode !== "home") return;
    void this.startHost(w.port, w.motd);
  }

  async startServerAndHost(): Promise<void> {
    this.busy = true;
    this.error = "";
    this.serverLines = ["[MineHost] Запускаю выделенный сервер…"];
    const parsedRam = Number(this.ramMb);
    const ramMb =
      Number.isFinite(parsedRam) && parsedRam > 0
        ? Math.min(65536, Math.max(512, Math.floor(parsedRam)))
        : 4096;
    try {
      const info = await invoke<ServerStartInfo>("server_start", {
        jarPath: this.jarPath,
        ramMb,
        acceptEula: this.eula,
      });
      this.serverRunning = true;
      const worldOverride = this.customWorldName.trim()
        ? undefined
        : (info.world_name ?? undefined);
      const voiceOverride = this.customVoicePort.trim()
        ? undefined
        : (info.voice_port ?? undefined);
      // startHost ловит свои ошибки сам — но java-сироту после неудачи
      // оставлять нельзя: иначе повторный запуск упрётся в «уже запущен».
      if (!(await this.startHost(info.port, worldOverride, voiceOverride, false))) {
        await invoke("server_stop").catch(() => {});
        this.serverRunning = false;
      }
    } catch (e) {
      this.error = String(e);
      await invoke("server_stop").catch(() => {});
      this.serverRunning = false;
    } finally {
      this.busy = false;
    }
  }

  startFromSource(): void {
    if (this.hostSource === "lan") {
      if (this.lanWorlds.length === 1) {
        this.startLanWorld(this.lanWorlds[0]);
      } else {
        void this.startHost();
      }
    } else if (this.hostSource === "port") {
      void this.startHost(Number(this.manualPort.trim()));
    } else {
      void this.startServerAndHost();
    }
  }

  async sendServerCommand(cmd: string): Promise<void> {
    const trimmed = cmd.trim();
    if (!trimmed) return;
    try {
      await invoke("server_send_command", { cmd: trimmed });
      if (this.cmdHistory[this.cmdHistory.length - 1] !== trimmed) {
        this.cmdHistory = [...this.cmdHistory.slice(-(CMD_HISTORY_LIMIT - 1)), trimmed];
      }
      this.appendServerLog(`> ${trimmed}`);
    } catch (e) {
      this.error = String(e);
      this.toast("Не удалось отправить команду", "error");
    }
  }

  async pickJar(): Promise<void> {
    const p = await open({ filters: [{ name: "Server JAR", extensions: ["jar"] }] });
    if (typeof p === "string") this.jarPath = p;
  }

  private async cleanupFailedHost(): Promise<void> {
    this.mode = "home";
    this.inviteLink = "";
    this.inviteCode = "";
    this.hostWorldName = "";
    this.hostPort = 0;
    this.hostVoicePort = 0;
    this.hostLocked = false;
    this.blockedPeers = [];
    if (this.serverRunning) {
      await invoke("server_stop").catch(() => {});
      this.serverRunning = false;
    }
  }

  async rotateCode(): Promise<void> {
    if (!this.rotateArm) {
      this.rotateArm = true;
      clearTimeout(this.rotateTimer);
      this.rotateTimer = setTimeout(() => {
        this.rotateArm = false;
      }, ROTATE_ARM_MS);
      return;
    }
    this.rotateArm = false;
    clearTimeout(this.rotateTimer);

    this.busy = true;
    this.error = "";
    const port = this.lastHostPort;
    const worldName = this.lastHostWorldName;
    const voicePort = this.lastHostVoicePort;
    try {
      await invoke("rotate_code");
      this.peers = {};
      this.rttHist = {};
      this.blockedPeers = [];
      this.hostLocked = false;
      // Тот же источник, что и был: для port/jar LAN-поиск не нужен и упал бы.
      const ok = await this.startHost(
        port ?? undefined,
        worldName ?? undefined,
        voicePort ?? undefined,
        false,
      );
      if (ok) {
        this.toast("Код приглашения обновлён", "success");
      } else {
        await this.cleanupFailedHost();
      }
    } catch (e) {
      this.error = String(e);
      await this.cleanupFailedHost();
    } finally {
      this.busy = false;
    }
  }

  async toggleHostLock(): Promise<void> {
    if (this.mode !== "host") return;
    const next = !this.hostLocked;
    try {
      await invoke("set_host_locked", { locked: next });
      this.hostLocked = next;
      this.toast(
        next ? "Вход закрыт для новых игроков" : "Вход снова открыт",
        next ? "warn" : "success",
      );
    } catch (e) {
      this.error = String(e);
    }
  }

  async updateMaxPlayers(n: number): Promise<void> {
    const value = Math.max(0, Math.floor(n));
    this.maxPlayers = value;
    if (this.mode === "host") {
      try {
        await invoke("set_max_players", { max: value > 0 ? value : null });
        this.toast(
          value > 0 ? `Лимит игроков: ${value}` : "Лимит игроков снят",
          "info",
        );
      } catch (e) {
        this.error = String(e);
      }
    }
  }

  // ─── LAN-радар ───────────────────────────────────────────────────────────
  async startLanScan(): Promise<void> {
    const seq = ++this.lanScanSeq;
    try {
      await invoke("start_lan_scan");
      if (seq !== this.lanScanSeq) {
        void invoke("stop_lan_scan").catch(() => {});
      } else {
        this.lanScanning = true;
      }
    } catch {
      if (seq === this.lanScanSeq) this.lanScanning = false;
    }
  }

  async stopLanScan(): Promise<void> {
    ++this.lanScanSeq;
    this.lanScanning = false;
    await invoke("stop_lan_scan").catch(() => {});
  }

  // ─── подключение ─────────────────────────────────────────────────────────
  async joinHost(): Promise<void> {
    if (this.mode !== "home" || this.busy) return;
    const raw = this.joinCode.trim();
    if (!raw) return;
    this.busy = true;
    this.error = "";
    this.lanScanning = false;
    this.worldName = "";
    this.guestVoicePort = null;
    this.peers = {};
    this.rttHist = {};
    this.linkState = "up";
    this.mcOnline = true;
    this.statusLine = "";
    try {
      const port = await invoke<number>("join", {
        code: raw,
        playerName: this.playerName.trim() || "Player",
      });
      this.localPort = port;
      if (!this.worldName) {
        this.statusLine = `Туннель готов (127.0.0.1:${port}), устанавливаем связь…`;
      }
      this.mode = "guest";
      void this.stopLanScan();
    } catch (e) {
      this.error = String(e);
    } finally {
      this.busy = false;
    }
  }

  joinRecent(code: string): void {
    this.joinCode = code;
    void this.joinHost();
  }

  removeRecent(code: string): void {
    this.recents = sortRecents(removeRecentItem(this.recents, code));
    saveRecents(this.recents);
    this.toast("Мир удалён из недавних", "info");
  }

  togglePinRecent(code: string): void {
    const wasPinned = this.recents.find((r) => r.code === code)?.pinned ?? false;
    this.recents = sortRecents(togglePinRecentItem(this.recents, code));
    saveRecents(this.recents);
    this.toast(wasPinned ? "Откреплено" : "Закреплено наверху", "info");
  }

  /** Клик по `minehost://…`: подключаемся, только если сейчас свободны. */
  tryJoinFromLink(url: string): void {
    if (url.startsWith("minehost://") && this.mode === "home" && !this.busy) {
      this.joinCode = url;
      this.tab = "join";
      void this.joinHost();
    }
  }

  async stopSession(): Promise<void> {
    await invoke("stop").catch(() => {});
    if (this.serverRunning) {
      await invoke("server_stop").catch(() => {});
      this.serverRunning = false;
    }
    this.peers = {};
    this.rttHist = {};
    this.worldName = "";
    this.diags = [];
    this.diagData = null;
    this.inviteLink = "";
    this.inviteCode = "";
    this.hostWorldName = "";
    this.hostPort = 0;
    this.hostVoicePort = 0;
    this.guestVoicePort = null;
    this.blockedPeers = [];
    this.hostLocked = false;
    this.statusLine = "";
    this.localPort = 0;
    this.lastHostPort = null;
    this.lastHostWorldName = null;
    this.lastHostVoicePort = null;
    this.linkState = "up";
    this.mcOnline = true;
    this.kickArm = null;
    this.rotateArm = false;
    clearTimeout(this.kickTimer);
    clearTimeout(this.rotateTimer);
    this.mode = "home";
  }

  // ─── игроки и модерация ──────────────────────────────────────────────────
  async kickPeer(id: string): Promise<void> {
    if (this.kickArm !== id) {
      this.kickArm = id;
      clearTimeout(this.kickTimer);
      this.kickTimer = setTimeout(() => {
        this.kickArm = null;
      }, KICK_ARM_MS);
      return;
    }
    this.kickArm = null;
    clearTimeout(this.kickTimer);
    const name = this.peers[id]?.name ?? "Игрок";
    try {
      await invoke<boolean>("kick", { id });
      delete this.peers[id];
      delete this.rttHist[id];
      await this.refreshBlocked();
      this.toast(`${name} выгнан из сессии`, "warn");
    } catch (e) {
      this.error = String(e);
    }
  }

  async unbanPeer(id: string): Promise<void> {
    const name = this.blockedPeers.find((b) => b.id === id)?.name ?? "Игрок";
    try {
      await invoke<boolean>("unban", { id });
      await this.refreshBlocked();
      this.toast(`${name} разблокирован`, "success");
    } catch (e) {
      this.error = String(e);
    }
  }

  async refreshBlocked(): Promise<void> {
    if (this.mode !== "host") {
      this.blockedPeers = [];
      return;
    }
    try {
      this.blockedPeers = await invoke<BlockedPeer[]>("blocked_peers");
    } catch {
      /* хост мог остановиться */
    }
  }

  // ─── буфер обмена ────────────────────────────────────────────────────────
  async copyText(
    text: string,
    tag: "link" | "code" | "addr",
    toastMsg: string,
  ): Promise<void> {
    try {
      await navigator.clipboard.writeText(text);
      this.copied = tag;
      clearTimeout(this.copiedTimer);
      this.copiedTimer = setTimeout(() => {
        this.copied = null;
      }, COPIED_MS);
      this.toast(toastMsg, "success");
    } catch {
      this.error = "Не удалось скопировать — выдели текст и скопируй вручную";
      this.toast("Буфер обмена недоступен", "error");
    }
  }

  async copyCode(): Promise<void> {
    if (!this.inviteLink) return;
    await this.copyText(this.inviteLink, "link", "Ссылка скопирована");
  }

  async copyShortCode(): Promise<void> {
    if (!this.inviteCode) return;
    await this.copyText(this.inviteCode, "code", "Код приглашения скопирован");
  }

  async copyAddress(addr: string): Promise<void> {
    if (!addr) return;
    await this.copyText(addr, "addr", `Адрес ${addr} скопирован`);
  }

  async copyDiagReport(): Promise<void> {
    const report = formatDiagReport(this.diags, this.mode, this.appVersion);
    try {
      await navigator.clipboard.writeText(report);
      this.toast("Отчёт диагностики скопирован", "success");
    } catch {
      this.error = "Не удалось скопировать отчёт диагностики";
      this.toast("Буфер обмена недоступен", "error");
    }
  }

  async pasteJoinCode(): Promise<void> {
    try {
      const text = await navigator.clipboard.readText();
      const trimmed = text.trim();
      if (!trimmed) {
        this.toast("Буфер обмена пуст", "warn");
        return;
      }
      this.joinCode = trimmed;
      if (extractInviteToken(trimmed)) {
        this.toast("Код приглашения распознан", "success");
      } else {
        this.toast("Вставлено — проверь формат кода", "info");
      }
    } catch {
      this.toast("Нет доступа к буферу обмена", "error");
    }
  }

  // ─── сеть, система и уведомления ─────────────────────────────────────────
  async refreshNetwork(): Promise<void> {
    try {
      await invoke("refresh_network");
      await this.refreshDiag();
      this.toast("Сетевые пути обновлены", "success");
    } catch (e) {
      this.error = String(e);
    }
  }

  async reconnectNow(): Promise<void> {
    try {
      await invoke("reconnect_now");
      this.toast("Переподключаемся…", "info");
    } catch (e) {
      this.error = String(e);
    }
  }

  async toggleNotifyMuted(): Promise<void> {
    const next = !this.notifyMuted;
    this.notifyMuted = next;
    await invoke("set_notifications_muted", { muted: next }).catch(() => {});
    this.toast(next ? "Уведомления отключены" : "Уведомления включены", "info");
  }

  async syncNotifyMuted(): Promise<void> {
    await invoke("set_notifications_muted", { muted: this.notifyMuted }).catch(() => {});
  }

  async loadSystemInfo(): Promise<void> {
    try {
      this.systemInfo = await invoke<SystemInfo>("system_info");
    } catch {
      /* системная сводка опциональна */
    }
  }

  // ─── диагностика и обновления ────────────────────────────────────────────
  async refreshDiag(): Promise<void> {
    try {
      const d = await invoke<Diag | Diag[] | null>("diagnostics");
      this.diagData = d;
      this.diags = d == null ? [] : Array.isArray(d) ? d : [d];
    } catch {
      /* сессия могла закрыться между тиками */
    }
  }

  async checkUpdate(): Promise<void> {
    this.updateMsg = "Проверяю…";
    try {
      const u = await check();
      if (u) {
        this.updateMsg = `Доступна ${u.version}, скачиваю…`;
        await u.downloadAndInstall();
        this.updateMsg = "Обновление установлено";
        this.updateReady = true;
        this.updateAvail = "";
        this.toast(`Обновление ${u.version} готово к перезапуску`, "success");
      } else {
        this.updateMsg = "У тебя последняя версия";
      }
    } catch (e) {
      this.updateMsg = `Проверка недоступна: ${e}`;
    }
  }

  /** Тихая проверка при старте: ничего не качаем, только показываем бейдж. */
  async checkUpdateQuietly(): Promise<void> {
    try {
      const u = await check();
      if (u) {
        this.updateAvail = u.version;
        this.updateMsg = `Доступна версия ${u.version}`;
      }
    } catch {
      /* без сети проверка обновлений просто недоступна */
    }
  }
}

export const session = new Session();
