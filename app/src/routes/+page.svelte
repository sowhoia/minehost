<script lang="ts">
  /**
   * Каркас приложения: обсидиановый полноэкранный shell, шапка с живой
   * телеметрией, вкладки с горячими клавишами, подвал, тосты и подписки
   * на события Tauri.
   */
  import { untrack } from "svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { onOpenUrl } from "@tauri-apps/plugin-deep-link";

  import DiagTab from "$lib/components/DiagTab.svelte";
  import HostTab from "$lib/components/HostTab.svelte";
  import JoinTab from "$lib/components/JoinTab.svelte";
  import PixelIcon from "$lib/components/PixelIcon.svelte";
  import PlayersTab from "$lib/components/PlayersTab.svelte";
  import ToastStack from "$lib/components/ToastStack.svelte";
  import { formatSpeed, pingView } from "$lib/format";
  import { session } from "$lib/session.svelte";
  import type { LanWorld, MhEvent, ServerStateEvent, Tab } from "$lib/types";

  const TAB_KEYS: readonly Tab[] = ["host", "join", "players", "diag"];

  /** Отписка от Tauri-события переживает размонтирование компонента. */
  function unlistenOn(p: Promise<UnlistenFn>): () => void {
    return () => void p.then((f) => f()).catch(() => {});
  }

  $effect(() => {
    getVersion()
      .then((v) => (session.appVersion = v))
      .catch(() => {});
  });

  // Счётчик времени работы сессии.
  $effect(() => {
    if (session.mode === "home") {
      session.elapsed = 0;
      return;
    }
    const t = setInterval(() => (session.elapsed += 1), 1000);
    return () => clearInterval(t);
  });

  $effect(() => unlistenOn(listen<MhEvent>("mh-event", (e) => session.handleEvent(e.payload))));

  $effect(() =>
    unlistenOn(listen<string>("mh-server-log", (e) => session.appendServerLog(e.payload))),
  );

  $effect(() =>
    unlistenOn(
      listen<ServerStateEvent>("mh-server-state", (e) => session.handleServerState(e.payload)),
    ),
  );

  $effect(() =>
    unlistenOn(
      listen<LanWorld[]>("mh-lan-worlds", (e) => {
        session.lanWorlds = e.payload;
      }),
    ),
  );

  // Клик по minehost://-ссылке: и когда приложение уже открыто (onOpenUrl),
  // и когда вторую копию запустил сам клик (argv через single-instance).
  $effect(() => {
    const offUrl = onOpenUrl((urls) => urls.forEach((u) => session.tryJoinFromLink(u)));
    const offDeep = listen<string[]>("mh-deeplink", (e) =>
      e.payload.forEach((u) => session.tryJoinFromLink(u)),
    );
    return () => {
      void offUrl.then((f) => f()).catch(() => {});
      void offDeep.then((f) => f()).catch(() => {});
    };
  });

  // Персистим настройки: эффект перезапускается при изменении любой из них.
  $effect(() => session.persistSettings());

  $effect(() => {
    untrack(() => {
      void session.checkUpdateQuietly();
      void session.loadSystemInfo();
      void session.syncNotifyMuted();
    });
  });

  // Горячие клавиши: Alt/Ctrl/Cmd + 1..4 — вкладки; Escape — сброс баннеров/подтверждений.
  $effect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.isComposing || (e.ctrlKey && e.altKey)) return;
      if (e.key === "Escape") {
        session.error = "";
        session.kickArm = null;
        session.rotateArm = false;
        return;
      }
      const el = e.target as HTMLElement | null;
      const editing =
        !!el &&
        (el.tagName === "INPUT" ||
          el.tagName === "TEXTAREA" ||
          el.tagName === "SELECT" ||
          el.isContentEditable);
      if (editing) return;
      if ((e.altKey || e.metaKey || e.ctrlKey) && !e.shiftKey) {
        const idx = Number(e.key) - 1;
        if (idx >= 0 && idx < TAB_KEYS.length && e.key.length === 1) {
          e.preventDefault();
          session.tab = TAB_KEYS[idx];
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  const avgPing = $derived(pingView(session.avgRttMs));
</script>

<div class="page">
  <div class="shell">
    <!-- Верхняя 3px полоса статуса сессии -->
    <div
      class="phase-bar"
      class:blink={session.phase === "connecting"}
      style:background={session.statusColor}
      style:box-shadow="0 0 12px {session.statusGlow}"
    ></div>

    <!-- ===== HEADER ===== -->
    <header class="header">
      <div class="logo-frame">
        <PixelIcon name="grass" size={42} />
      </div>

      <div class="title-wrap">
        <div class="app-title">MineHost</div>
        <div class="app-sub">P2P-хостинг миров · прямое подключение без сервера</div>
      </div>

      <div class="header-right">
        {#if session.mode !== "home" && session.peerCount > 0}
          <div class="tele-pill tabular" title="Средний пинг и общий трафик туннеля">
            <span class="tele-rtt" style:color={avgPing.col}>
              {session.avgRttMs ? `${session.avgRttMs} ms` : "…"}
            </span>
            <span class="tele-sep">·</span>
            <span class="tele-spd">
              ↑ {formatSpeed(session.totalTxBps)}
              <span class="tele-dim">/</span>
              ↓ {formatSpeed(session.totalRxBps)}
            </span>
            {#if session.anyVoiceActive}
              <span class="tele-voice" title="Идёт передача голоса">
                <PixelIcon name="voice" size={13} />
              </span>
            {/if}
          </div>
        {/if}

        <button
          type="button"
          class="icon-btn"
          class:muted={session.notifyMuted}
          title={session.notifyMuted
            ? "Системные уведомления выключены (нажми, чтобы включить)"
            : "Системные уведомления включены (нажми, чтобы заглушить)"}
          aria-label={session.notifyMuted ? "Включить уведомления" : "Выключить уведомления"}
          onclick={() => session.toggleNotifyMuted()}
        >
          <PixelIcon name={session.notifyMuted ? "bell-off" : "bell"} size={16} />
        </button>

        <div class="status-chip">
          <div
            class="chip-dot"
            class:blink={session.phase === "connecting"}
            style:background={session.statusColor}
            style:box-shadow="inset 1px 1px 0 rgba(255,255,255,.45), inset -1px -1px 0 rgba(0,0,0,.45), 0 0 8px {session.statusGlow}"
          ></div>
          <span style:color={session.statusColor}>{session.statusShort}</span>
        </div>
      </div>
    </header>

    <!-- ===== NAV ===== -->
    <nav class="nav" aria-label="Разделы">
      <button
        type="button"
        class="nav-btn"
        class:active={session.tab === "host"}
        onclick={() => (session.tab = "host")}
      >
        <PixelIcon name="server" size={14} />
        <span>Хостинг</span>
        <span class="kbd nav-kbd">1</span>
        <span class="nav-bar"></span>
      </button>

      <button
        type="button"
        class="nav-btn"
        class:active={session.tab === "join"}
        onclick={() => (session.tab = "join")}
      >
        <PixelIcon name="compass" size={14} />
        <span>Подключение</span>
        <span class="kbd nav-kbd">2</span>
        <span class="nav-bar"></span>
      </button>

      <button
        type="button"
        class="nav-btn"
        class:active={session.tab === "players"}
        onclick={() => (session.tab = "players")}
      >
        <PixelIcon name="players" size={14} />
        <span>Игроки</span>
        <span class="nav-badge tabular" class:on={session.peerCount > 0}>{session.peerCount}</span>
        <span class="kbd nav-kbd">3</span>
        <span class="nav-bar"></span>
      </button>

      <button
        type="button"
        class="nav-btn"
        class:active={session.tab === "diag"}
        onclick={() => (session.tab = "diag")}
      >
        <PixelIcon name="diag" size={14} />
        <span>Диагностика</span>
        {#if session.updateAvail && !session.updateReady}
          <span class="upd-dot" title="Доступно обновление {session.updateAvail}"></span>
        {/if}
        <span class="kbd nav-kbd">4</span>
        <span class="nav-bar"></span>
      </button>
    </nav>

    <!-- ===== CONTENT ===== -->
    <main class="content">
      {#if session.error}
        <div class="error-banner" role="alert">
          <span class="eb-icon">
            <PixelIcon name="warning" size={16} />
          </span>
          <span class="eb-text">{session.error}</span>
          <button
            type="button"
            class="eb-x"
            aria-label="Скрыть ошибку"
            onclick={() => (session.error = "")}
          >
            ✕
          </button>
        </div>
      {/if}

      {#if session.tab === "host"}
        <HostTab />
      {:else if session.tab === "join"}
        <JoinTab />
      {:else if session.tab === "players"}
        <PlayersTab />
      {:else}
        <DiagTab />
      {/if}
    </main>

    <!-- ===== FOOTER ===== -->
    <footer class="footer tabular">
      <div class="footer-left">
        <span>MineHost · P2P Minecraft Tunnel</span>
        {#if session.mode === "host" && session.hostPort}
          <span class="f-sep">·</span>
          <span class="f-hi">порт {session.hostPort}</span>
          {#if session.hostVoicePort}
            <span class="f-sep">·</span>
            <span class="f-voice">голос UDP {session.hostVoicePort}</span>
          {/if}
        {:else if session.mode === "guest" && session.localPort}
          <span class="f-sep">·</span>
          <span class="f-hi">127.0.0.1:{session.localPort}</span>
          {#if session.guestVoicePort}
            <span class="f-sep">·</span>
            <span class="f-voice">голос UDP {session.guestVoicePort}</span>
          {/if}
        {/if}
      </div>
      <div class="footer-right">
        <span>v{session.appVersion || "?"} · {session.footerStatus}</span>
        {#if session.mode !== "home"}
          <span class="f-sep">·</span>
          <span class="f-uptime">{session.uptime}</span>
        {/if}
      </div>
    </footer>
  </div>
</div>

<ToastStack />

<style>
  .page {
    height: 100vh;
    padding: 12px;
    display: flex;
    justify-content: center;
    overflow: hidden;
    background: var(--bg-void);
    background-image:
      linear-gradient(rgba(255, 255, 255, 0.018) 1px, transparent 1px),
      linear-gradient(90deg, rgba(255, 255, 255, 0.018) 1px, transparent 1px);
    background-size: 24px 24px;
  }
  .shell {
    height: 100%;
    width: 100%;
    max-width: 1180px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--bg-shell);
    border: 2px solid var(--border-dark);
    box-shadow:
      inset 2px 2px 0 var(--bevel-hi),
      inset -2px -2px 0 var(--bevel-lo),
      0 18px 54px rgba(0, 0, 0, 0.7);
  }
  .phase-bar {
    flex: 0 0 3px;
    height: 3px;
    width: 100%;
    transition: background-color 200ms ease;
  }

  /* ===== header ===== */
  .header {
    flex: 0 0 auto;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 14px 22px;
    border-bottom: 2px solid var(--border-dark);
    background: var(--bg-header);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.04);
  }
  .logo-frame {
    flex: 0 0 auto;
    width: 48px;
    height: 48px;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 2px solid var(--border-dark);
    background: var(--bg-inset);
    box-shadow:
      inset 2px 2px 0 var(--bevel-hi),
      inset -2px -2px 0 var(--bevel-lo);
  }
  .title-wrap {
    flex: 1 1 auto;
    min-width: 0;
  }
  .app-title {
    font-size: 16px;
    color: var(--text-main);
    text-shadow: 3px 3px 0 var(--border-dark);
    letter-spacing: 1px;
    line-height: 1.25;
  }
  .app-sub {
    font-size: 12.5px;
    color: var(--text-sub);
    margin-top: 4px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .header-right {
    flex: 0 0 auto;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .tele-pill {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 7px 12px;
    border: 2px solid var(--border-dark);
    background: var(--bg-inset);
    box-shadow:
      inset 1px 1px 0 var(--bevel-hi),
      inset -1px -1px 0 var(--border-dark);
    font-size: 12px;
    color: var(--text-sub);
    white-space: nowrap;
  }
  .tele-rtt {
    font-weight: 700;
  }
  .tele-sep,
  .tele-dim {
    color: var(--text-dim);
  }
  .tele-spd {
    color: var(--text-main);
  }
  .tele-voice {
    display: inline-flex;
    align-items: center;
    color: var(--amethyst);
    filter: drop-shadow(0 0 6px rgba(180, 120, 255, 0.7));
    animation: mh-pulse 1.2s ease-in-out infinite;
  }
  .icon-btn {
    width: 36px;
    height: 36px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    border: 2px solid var(--border-dark);
    background: var(--bg-panel);
    color: var(--text-main);
    box-shadow:
      inset 2px 2px 0 var(--bevel-hi),
      inset -2px -2px 0 var(--bevel-lo);
    transition: background-color 100ms ease, color 100ms ease;
  }
  .icon-btn:hover {
    background: var(--bg-panel-hi);
  }
  .icon-btn.muted {
    color: var(--text-dim);
    background: var(--bg-inset);
  }
  .status-chip {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 8px 12px;
    border: 2px solid var(--border-dark);
    background: var(--bg-inset);
    box-shadow:
      inset 2px 2px 0 #1b202b,
      inset -2px -2px 0 var(--border-dark);
  }
  .status-chip span {
    font-family: var(--font-pixel);
    font-size: 9px;
    text-shadow: 2px 2px 0 var(--border-dark);
  }
  .chip-dot {
    width: 11px;
    height: 11px;
    border: 1px solid var(--border-dark);
  }

  /* ===== nav ===== */
  .nav {
    flex: 0 0 auto;
    display: flex;
    align-items: stretch;
    gap: 4px;
    background: var(--bg-inset);
    border-bottom: 2px solid var(--border-dark);
    padding: 0 16px;
    overflow-x: auto;
  }
  .nav-btn {
    position: relative;
    flex: 0 0 auto;
    display: inline-flex;
    align-items: center;
    gap: 9px;
    background: transparent;
    border: none;
    cursor: pointer;
    padding: 13px 16px 11px;
    font-family: var(--font-pixel);
    font-size: 9.5px;
    color: var(--text-sub);
    text-shadow: 2px 2px 0 var(--border-dark);
    transition: color 120ms ease;
  }
  .nav-btn:hover {
    color: var(--text-main);
  }
  .nav-btn.active {
    color: #fff;
  }
  .nav-bar {
    position: absolute;
    left: 10px;
    right: 10px;
    bottom: 0;
    height: 3px;
    background: transparent;
  }
  .nav-btn.active .nav-bar {
    background: var(--emerald);
    box-shadow: 0 0 8px rgba(95, 191, 79, 0.55);
  }
  .nav-badge {
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 700;
    padding: 1px 6px;
    background: var(--bg-panel-hi);
    color: var(--text-sub);
    border: 2px solid var(--border-dark);
    line-height: 1.2;
  }
  .nav-badge.on {
    background: var(--emerald-lo);
    color: #fff;
  }
  .nav-kbd {
    font-size: 10px;
    padding: 1px 5px;
    color: var(--text-dim);
    opacity: 0.72;
  }
  .nav-btn.active .nav-kbd {
    color: var(--text-sub);
    opacity: 1;
  }
  .upd-dot {
    display: inline-block;
    width: 8px;
    height: 8px;
    background: var(--gold);
    border: 1px solid var(--border-dark);
    box-shadow: 0 0 6px rgba(243, 198, 58, 0.65);
    animation: mh-blink 1.2s infinite;
  }

  /* ===== content ===== */
  .content {
    flex: 1 1 auto;
    overflow-y: auto;
    padding: 24px 28px 28px;
  }
  .error-banner {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 20px;
    padding: 11px 14px;
    border: 2px solid var(--border-dark);
    background: #271316;
    box-shadow:
      inset 2px 2px 0 #4d2226,
      inset -2px -2px 0 var(--border-dark);
  }
  .eb-icon {
    flex: 0 0 auto;
    color: var(--redstone);
    display: inline-flex;
  }
  .eb-text {
    flex: 1 1 auto;
    min-width: 0;
    font-size: 13px;
    color: #ff9c96;
    word-break: break-word;
  }
  .eb-x {
    flex: 0 0 auto;
    cursor: pointer;
    background: transparent;
    border: none;
    color: var(--redstone);
    font-family: var(--font-pixel);
    font-size: 10px;
    padding: 4px;
  }
  .eb-x:hover {
    color: #fff;
  }

  /* ===== footer ===== */
  .footer {
    flex: 0 0 auto;
    padding: 10px 22px;
    border-top: 2px solid var(--border-dark);
    background: var(--bg-header);
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 14px;
    font-size: 12px;
    color: var(--text-dim);
  }
  .footer-left,
  .footer-right {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .f-sep {
    opacity: 0.45;
  }
  .f-hi {
    color: var(--diamond);
  }
  .f-voice {
    color: var(--amethyst);
  }
  .f-uptime {
    color: var(--text-sub);
  }

  @media (max-width: 760px) {
    .page {
      height: auto;
      min-height: 100vh;
      overflow: visible;
      padding: 8px;
    }
    .shell {
      height: auto;
      overflow: visible;
    }
    .header {
      flex-wrap: wrap;
      padding: 12px 14px;
    }
    .tele-pill {
      display: none;
    }
    .nav {
      padding: 0 8px;
    }
    .nav-kbd {
      display: none;
    }
    .content {
      overflow: visible;
      padding: 18px 14px 22px;
    }
    .footer {
      flex-direction: column;
      align-items: flex-start;
      padding: 10px 14px;
    }
  }
</style>
