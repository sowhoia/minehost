<script lang="ts">
  /**
   * Вкладка «Хостинг»: выбор источника мира (LAN-радар, порт, server.jar),
   * интерактивная консоль выделенного сервера, статус, модерация и приглашение.
   */
  import { untrack } from "svelte";
  import PixelIcon from "./PixelIcon.svelte";
  import { formatSpeed } from "$lib/format";
  import { optionalPortValid, portValid, session } from "$lib/session.svelte";

  const RAM_PRESETS = [
    { label: "2G", mb: "2048" },
    { label: "4G", mb: "4096" },
    { label: "6G", mb: "6144" },
    { label: "8G", mb: "8192" },
    { label: "12G", mb: "12288" },
  ] as const;

  const MAX_PLAYER_PRESETS = [
    { label: "∞", value: 0 },
    { label: "2", value: 2 },
    { label: "4", value: 4 },
    { label: "8", value: 8 },
    { label: "16", value: 16 },
  ] as const;

  const QUICK_CMDS = ["save-all", "list", "time set day"] as const;

  let logBox = $state<HTMLDivElement | null>(null);
  let stickToBottom = $state(true);
  let cmdInput = $state("");
  let cmdCursor = $state<number | null>(null);

  const locked = $derived(session.mode !== "home" || session.busy);
  const manualPortInvalid = $derived(
    session.manualPort.trim() !== "" && !portValid(session.manualPort.trim()),
  );
  const voicePortInvalid = $derived(!optionalPortValid(session.customVoicePort));
  const totalRamGb = $derived(
    session.systemInfo?.total_ram_mb
      ? Math.round(session.systemInfo.total_ram_mb / 1024)
      : null,
  );

  // Живой LAN-радар активен, пока пользователь в простое на вкладке «LAN-мир».
  $effect(() => {
    const shouldScan = session.mode === "home" && session.hostSource === "lan" && !session.busy;
    if (!shouldScan) return;
    untrack(() => void session.startLanScan());
    return () => {
      untrack(() => void session.stopLanScan());
    };
  });

  // Умная автопрокрутка консоли: тянемся вниз, только если пользователь не листал вверх.
  $effect(() => {
    void session.serverLines.length;
    if (logBox && stickToBottom) {
      logBox.scrollTop = logBox.scrollHeight;
    }
  });

  function onLogScroll(): void {
    if (!logBox) return;
    stickToBottom = logBox.scrollHeight - logBox.scrollTop - logBox.clientHeight < 36;
  }

  function logLineClass(line: string): string {
    if (line.startsWith("> ")) return "cmd";
    if (/ERROR|Exception|FATAL|SEVERE/i.test(line)) return "err";
    if (/WARN/i.test(line)) return "warn";
    if (/Done \(|joined the game|For help|\[MineHost\]/i.test(line)) return "ok";
    return "";
  }

  async function submitCmd(): Promise<void> {
    const c = cmdInput.trim();
    if (!c) return;
    cmdInput = "";
    cmdCursor = null;
    stickToBottom = true;
    await session.sendServerCommand(c);
  }

  function onCmdKeyDown(e: KeyboardEvent): void {
    if (e.key === "Enter") {
      e.preventDefault();
      void submitCmd();
      return;
    }
    const hist = session.cmdHistory;
    if (!hist.length) return;
    if (e.key === "ArrowUp") {
      e.preventDefault();
      const next = cmdCursor === null ? hist.length - 1 : Math.max(0, cmdCursor - 1);
      cmdCursor = next;
      cmdInput = hist[next];
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      if (cmdCursor === null) return;
      if (cmdCursor >= hist.length - 1) {
        cmdCursor = null;
        cmdInput = "";
      } else {
        cmdCursor = cmdCursor + 1;
        cmdInput = hist[cmdCursor];
      }
    }
  }
</script>

{#if session.mode === "guest"}
  <div class="empty-block">
    <div class="empty-icon pulse">
      <PixelIcon name="compass" size={36} />
    </div>
    <div class="empty-title">Ты подключён к чужому миру</div>
    <div class="empty-sub">Чтобы хостить свой мир, сначала отключись от текущего.</div>
    <button type="button" class="btn-px green" onclick={() => (session.tab = "join")}>
      <PixelIcon name="compass" size={13} />
      <span>К подключению →</span>
    </button>
  </div>
{:else}
  <div class="host-grid">
    <!-- ЛЕВАЯ КОЛОНКА: выбор источника, настройки, консоль и запуск -->
    <div class="col">
      <div class="label green">
        <PixelIcon name="server" size={13} />
        <span>ИСТОЧНИК МИРА</span>
      </div>

      <div class="seg3">
        <button
          type="button"
          class="seg"
          class:on={session.hostSource === "lan"}
          disabled={locked}
          onclick={() => (session.hostSource = "lan")}
        >
          <PixelIcon name="lan" size={14} />
          <span>LAN-мир</span>
        </button>
        <button
          type="button"
          class="seg"
          class:on={session.hostSource === "port"}
          disabled={locked}
          onclick={() => (session.hostSource = "port")}
        >
          <PixelIcon name="port" size={14} />
          <span>Свой порт</span>
        </button>
        <button
          type="button"
          class="seg"
          class:on={session.hostSource === "jar"}
          disabled={locked}
          onclick={() => (session.hostSource = "jar")}
        >
          <PixelIcon name="jar" size={14} />
          <span>server.jar</span>
        </button>
      </div>

      <div class="panel src-panel">
        {#if session.hostSource === "lan"}
          <p class="hint-text src-lead">
            Открой мир в игре: <b>Esc → Open to LAN</b>. MineHost поймает его автоматически и
            проведёт друзей напрямую к тебе.
          </p>

          {#if session.lanWorlds.length > 0}
            <div class="lan-list">
              {#each session.lanWorlds as w (w.port)}
                <button
                  type="button"
                  class="lan-card"
                  disabled={locked}
                  onclick={() => session.startLanWorld(w)}
                >
                  <div class="lc-left">
                    <span class="badge-pill green">НАЙДЕН</span>
                    <div class="lc-title">{w.motd || "Локальный мир"}</div>
                    <div class="lc-port tabular">127.0.0.1:{w.port}</div>
                  </div>
                  <span class="lc-go">
                    <PixelIcon name="play" size={12} />
                    <span>Запустить</span>
                  </span>
                </button>
              {/each}
            </div>
          {:else}
            <div class="radar-box">
              <div class="radar-visual">
                {#if session.lanScanning}
                  <span class="radar-ring"></span>
                {/if}
                <span class="radar-core">
                  <PixelIcon name="lan" size={22} />
                </span>
              </div>
              <div class="radar-text">
                <div class="radar-title">
                  {session.lanScanning
                    ? "Сканируем локальную сеть…"
                    : session.mode === "host"
                      ? `Хостим мир «${session.hostWorldName || "LAN"}»`
                      : "Ожидание LAN-мира"}
                </div>
                <div class="radar-sub">
                  {session.lanScanning
                    ? "Открой мир в Minecraft через Open to LAN — он появится здесь за пару секунд."
                    : "Сканер автоматически включится после остановки хоста."}
                </div>
              </div>
            </div>
          {/if}
        {:else if session.hostSource === "port"}
          <div class="field-label">
            <PixelIcon name="port" size={12} />
            <span>Порт запущенного сервера</span>
          </div>
          <input
            class="px-input tabular"
            placeholder="25565"
            bind:value={session.manualPort}
            disabled={locked}
          />
          {#if manualPortInvalid}
            <div class="field-err">Укажи порт от 1 до 65535</div>
          {/if}

          <div class="port-extras">
            <div>
              <div class="field-label">Название мира (опционально)</div>
              <input
                class="px-input"
                placeholder="Выживание с друзьями"
                bind:value={session.customWorldName}
                disabled={locked}
              />
            </div>

            <div>
              <div class="field-label">
                <PixelIcon name="voice" size={12} />
                <span>Порт голоса UDP</span>
              </div>
              <input
                class="px-input tabular"
                placeholder="24454"
                bind:value={session.customVoicePort}
                disabled={locked}
              />
              {#if voicePortInvalid}
                <div class="field-err">Порт голоса: 1–65535 или пусто</div>
              {:else}
                <div class="field-sub">Для Simple Voice Chat (опционально)</div>
              {/if}
            </div>
          </div>
        {:else}
          <div class="jar-top">
            <button
              type="button"
              class="btn-px dark file-btn"
              disabled={locked}
              onclick={() => session.pickJar()}
            >
              <PixelIcon name="jar" size={14} />
              <span class="file-name">
                {session.jarPath ? session.jarPath.split(/[\\/]/).pop() : "Выбрать server.jar"}
              </span>
            </button>

            {#if session.systemInfo}
              <div class="sys-row">
                {#if session.systemInfo.java_version}
                  <span class="badge-pill cyan">Java {session.systemInfo.java_version}</span>
                {:else}
                  <span class="badge-pill red">
                    <PixelIcon name="warning" size={11} />
                    <span>Java не найдена</span>
                  </span>
                {/if}
                {#if totalRamGb}
                  <span class="sys-ram tabular">Доступно ОЗУ: {totalRamGb} ГБ</span>
                {/if}
              </div>
            {/if}
          </div>

          <div class="field-label">RAM, МБ</div>
          <div class="ram-row">
            <input
              class="px-input tabular ram-input"
              placeholder="4096"
              bind:value={session.ramMb}
              disabled={locked}
            />
            <div class="chip-group">
              {#each RAM_PRESETS as p (p.mb)}
                <button
                  type="button"
                  class="preset-chip tabular"
                  class:on={session.ramMb.trim() === p.mb}
                  disabled={locked}
                  onclick={() => (session.ramMb = p.mb)}
                >
                  {p.label}
                </button>
              {/each}
            </div>
          </div>

          <button
            type="button"
            role="switch"
            aria-checked={session.eula}
            class="toggle-row"
            disabled={locked}
            onclick={() => (session.eula = !session.eula)}
          >
            <span class="toggle-label">Принимаю Minecraft EULA</span>
            <span class="track" class:on={session.eula}><span class="knob"></span></span>
          </button>

          {#if session.serverLines.length > 0 || session.serverRunning}
            <div class="console-wrap">
              <div class="console-head">
                <span class="ch-title">
                  <PixelIcon name="terminal" size={13} />
                  <span>КОНСОЛЬ СЕРВЕРА</span>
                </span>
                {#if session.serverRunning}
                  <span class="badge-pill green">LIVE</span>
                {:else}
                  <span class="badge-pill">ОСТАНОВЛЕН</span>
                {/if}
              </div>

              <div class="server-logbox" bind:this={logBox} onscroll={onLogScroll}>
                {#each session.serverLines as line, i (i)}
                  <div class="log-line {logLineClass(line)}">{line}</div>
                {/each}
              </div>

              {#if session.serverRunning}
                <div class="cmd-row">
                  <span class="cmd-prompt" aria-hidden="true">&gt;</span>
                  <input
                    class="px-input cmd-input"
                    placeholder="Команда сервера (say, op, whitelist…)"
                    bind:value={cmdInput}
                    onkeydown={onCmdKeyDown}
                  />
                  <button
                    type="button"
                    class="btn-px dark sm"
                    disabled={!cmdInput.trim()}
                    onclick={() => void submitCmd()}
                  >
                    Ввод
                  </button>
                </div>

                <div class="quick-cmds">
                  {#each QUICK_CMDS as q (q)}
                    <button
                      type="button"
                      class="qcmd-chip"
                      onclick={() => void session.sendServerCommand(q)}
                    >
                      /{q}
                    </button>
                  {/each}
                </div>
              {/if}
            </div>
          {/if}
        {/if}

        {#if voicePortInvalid && session.hostSource !== "port"}
          <div class="field-err">
            Указан некорректный порт голоса ({session.customVoicePort}) — исправь во вкладке «Свой
            порт».
          </div>
        {/if}
      </div>

      <!-- Главная кнопка запуска/остановки -->
      {#if session.phase === "connecting"}
        <button type="button" class="host-toggle yellow" disabled>
          <span class="glyph">
            <PixelIcon name="spinner" size={34} class="spin" />
          </span>
          <span class="t-label">Подключение…</span>
          <span class="t-hint">Устанавливаем P2P-туннель…</span>
        </button>
      {:else if session.mode === "host"}
        <button type="button" class="host-toggle red" onclick={() => session.stopSession()}>
          <span class="glyph">
            <PixelIcon name="stop" size={32} />
          </span>
          <span class="t-label">Остановить хост</span>
          <span class="t-hint">Хост активен — друзья могут подключаться</span>
        </button>
      {:else}
        <button
          type="button"
          class="host-toggle green"
          disabled={!session.canStart}
          onclick={() => session.startFromSource()}
        >
          <span class="glyph">
            <PixelIcon name="play" size={32} />
          </span>
          <span class="t-label">Запустить хост</span>
          <span class="t-hint">
            {session.hostSource === "lan" && session.lanWorlds.length === 1
              ? `Найден мир «${session.lanWorlds[0].motd}» — нажми для мгновенного запуска`
              : "Открой мир для друзей по прямой P2P-связи"}
          </span>
        </button>
      {/if}
    </div>

    <!-- ПРАВАЯ КОЛОНКА: статус, модерация и карточка приглашения -->
    <div class="col">
      <div class="label green">
        <PixelIcon name="shield" size={13} />
        <span>СТАТУС И ДОСТУП</span>
      </div>

      <div class="panel status-panel">
        <div class="status-head">
          <div
            class="status-dot"
            class:blink={session.phase === "connecting"}
            style:background={session.statusColor}
            style:box-shadow="inset 2px 2px 0 rgba(255,255,255,.4), inset -2px -2px 0 rgba(0,0,0,.45), 0 0 10px {session.statusGlow}"
          ></div>
          <span class="status-label" style:color={session.statusColor}>{session.statusLabel}</span>
        </div>

        <div class="srow">
          <span class="sk">Мир</span>
          <span class="sv sv-world">
            {session.mode === "host" ? session.hostWorldName || "Локальный мир" : "—"}
          </span>
        </div>
        <div class="srow">
          <span class="sk">P2P-туннель</span>
          <span class="sv" style:color={session.statusColor}>{session.tunnelTxt}</span>
        </div>
        <div class="srow">
          <span class="sk">Время работы</span>
          <span class="sv tabular">{session.uptime}</span>
        </div>
        <div class="srow">
          <span class="sk">Игроков онлайн</span>
          <span class="sv tabular">
            {session.peerCount}{#if session.maxPlayers > 0} / {session.maxPlayers}{/if}
          </span>
        </div>
        {#if session.mode === "host"}
          <div class="srow">
            <span class="sk">Трафик</span>
            <span class="sv tabular">
              ↑ {formatSpeed(session.totalTxBps)} / ↓ {formatSpeed(session.totalRxBps)}
            </span>
          </div>
          {#if session.hostVoicePort > 0}
            <div class="srow">
              <span class="sk">Голос</span>
              <span class="badge-pill purple tabular">
                <PixelIcon name="voice" size={11} />
                <span>UDP {session.hostVoicePort}</span>
              </span>
            </div>
          {/if}
        {/if}

        <!-- Управление доступом -->
        <div class="access-controls">
          <div class="ac-row">
            <span class="ac-label">Лимит игроков</span>
            <div class="chip-group">
              {#each MAX_PLAYER_PRESETS as mp (mp.value)}
                <button
                  type="button"
                  class="preset-chip tabular"
                  class:on={session.maxPlayers === mp.value}
                  onclick={() => session.updateMaxPlayers(mp.value)}
                >
                  {mp.label}
                </button>
              {/each}
            </div>
          </div>

          <div class="ac-row">
            <span class="ac-label">Новые подключения</span>
            <button
              type="button"
              class="btn-px sm"
              class:yellow={session.hostLocked}
              class:dark={!session.hostLocked}
              disabled={session.mode !== "host"}
              title={session.mode !== "host"
                ? "Доступно после запуска хоста"
                : session.hostLocked
                  ? "Разрешить вход новым игрокам"
                  : "Запретить вход новым игрокам"}
              onclick={() => session.toggleHostLock()}
            >
              <PixelIcon name={session.hostLocked ? "lock" : "unlock"} size={12} />
              <span>{session.hostLocked ? "Закрыт для новых" : "Открыт"}</span>
            </button>
          </div>
        </div>
      </div>

      <div class="label yellow">
        <PixelIcon name="link" size={13} />
        <span>ССЫЛКА-ПРИГЛАШЕНИЕ</span>
      </div>

      {#if session.mode === "host" && session.inviteLink}
        <div class="panel invite-panel">
          <div class="invite-box" title={session.inviteLink}>{session.inviteLink}</div>

          <div class="invite-actions">
            <button
              type="button"
              class="btn-px copy-main"
              class:green={session.copied === "link"}
              class:yellow={session.copied !== "link"}
              onclick={() => session.copyCode()}
            >
              <PixelIcon name={session.copied === "link" ? "check" : "copy"} size={13} />
              <span>
                {session.copied === "link" ? "Скопировано!" : "Скопировать ссылку"}
              </span>
            </button>

            {#if session.inviteCode}
              <button
                type="button"
                class="btn-px"
                class:green={session.copied === "code"}
                class:dark={session.copied !== "code"}
                title="Скопировать короткий код mh:…"
                onclick={() => session.copyShortCode()}
              >
                <PixelIcon name={session.copied === "code" ? "check" : "link"} size={13} />
                <span>{session.copied === "code" ? "Готово" : "Код mh:…"}</span>
              </button>
            {/if}
          </div>

          <p class="hint-text">
            Отправь ссылку друзьям — они подключатся напрямую к твоему ПК. Действует, пока запущен
            хост.
          </p>

          <div class="rotate-row">
            <button
              type="button"
              class="btn-px sm"
              class:red={session.rotateArm}
              class:blink={session.rotateArm}
              class:dark={!session.rotateArm}
              disabled={session.busy}
              onclick={() => session.rotateCode()}
            >
              <PixelIcon name={session.rotateArm ? "warning" : "refresh"} size={12} />
              <span>
                {session.rotateArm ? "ТОЧНО СМЕНИТЬ?" : "Новый код приглашения"}
              </span>
            </button>
            <span class="rotate-hint">
              {session.rotateArm
                ? "Нажми ещё раз: старые ссылки сгорят, игроки отключатся"
                : "Сбросит старую ссылку"}
            </span>
          </div>
        </div>
      {:else}
        <div class="dashed-box">— запусти хост, чтобы получить ссылку-приглашение —</div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .host-grid {
    display: grid;
    grid-template-columns: 1.2fr 1fr;
    gap: 24px;
    align-items: start;
  }
  .col {
    min-width: 0;
  }
  .seg3 {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
    margin-bottom: 14px;
  }
  .seg {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    cursor: pointer;
    padding: 12px 8px;
    border: 2px solid var(--border-dark);
    background: var(--bg-panel);
    box-shadow:
      inset 2px 2px 0 var(--bevel-hi),
      inset -2px -2px 0 var(--bevel-lo);
    font-family: var(--font-pixel);
    font-size: 9px;
    color: var(--text-sub);
    text-shadow: 1px 1px 0 var(--border-dark);
    transition: background-color 100ms ease, color 100ms ease;
  }
  .seg:hover:not(:disabled) {
    background: var(--bg-panel-hi);
    color: var(--text-main);
  }
  .seg.on {
    background: linear-gradient(var(--emerald-hi), var(--emerald) 20%, var(--emerald-lo));
    color: #fff;
    box-shadow:
      inset 2px 2px 0 rgba(255, 255, 255, 0.28),
      inset -2px -2px 0 rgba(0, 0, 0, 0.42);
  }
  .seg:disabled {
    cursor: not-allowed;
    opacity: 0.55;
  }
  .src-panel {
    margin-bottom: 18px;
  }
  .src-lead {
    margin: 0 0 14px;
  }

  /* LAN radar */
  .lan-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .lan-card {
    width: 100%;
    text-align: left;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 14px;
    cursor: pointer;
    border: 2px solid var(--border-dark);
    background: var(--bg-inset);
    box-shadow:
      inset 2px 2px 0 #1f2b22,
      inset -2px -2px 0 var(--border-dark);
    color: var(--text-main);
    transition: border-color 100ms ease, background-color 100ms ease;
  }
  .lan-card:hover:not(:disabled) {
    background: #121c15;
    box-shadow:
      inset 2px 2px 0 #2b4430,
      0 0 0 2px var(--emerald);
  }
  .lan-card:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .lc-left {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    min-width: 0;
  }
  .lc-title {
    font-family: var(--font-pixel);
    font-size: 10.5px;
    color: var(--text-main);
    text-shadow: 2px 2px 0 var(--border-dark);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 100%;
  }
  .lc-port {
    font-size: 12px;
    color: var(--diamond);
  }
  .lc-go {
    flex: 0 0 auto;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-family: var(--font-pixel);
    font-size: 9px;
    color: var(--emerald-hi);
    text-shadow: 1px 1px 0 var(--border-dark);
  }
  .radar-box {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 14px;
    border: 2px dashed var(--bevel-hi);
    background: var(--bg-inset);
  }
  .radar-visual {
    position: relative;
    width: 44px;
    height: 44px;
    flex: 0 0 auto;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .radar-ring {
    position: absolute;
    inset: 4px;
    border: 2px solid var(--emerald);
    animation: mh-radar 1.9s ease-out infinite;
  }
  .radar-core {
    position: relative;
    z-index: 1;
    color: var(--emerald-hi);
    display: inline-flex;
  }
  .radar-text {
    min-width: 0;
  }
  .radar-title {
    font-family: var(--font-pixel);
    font-size: 9.5px;
    color: var(--text-main);
    text-shadow: 1px 1px 0 var(--border-dark);
  }
  .radar-sub {
    font-size: 12.5px;
    color: var(--text-sub);
    margin-top: 6px;
    line-height: 1.45;
  }

  /* Port options */
  .port-extras {
    display: grid;
    grid-template-columns: 1.3fr 1fr;
    gap: 12px;
    margin-top: 14px;
  }
  .port-extras :global(.field-label) {
    margin-top: 0;
  }
  .field-err {
    margin-top: 6px;
    font-size: 12px;
    color: #ff8c86;
  }
  .field-sub {
    margin-top: 5px;
    font-size: 11.5px;
    color: var(--text-dim);
  }

  /* JAR + console */
  .jar-top {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .file-btn {
    width: 100%;
    justify-content: flex-start;
  }
  .file-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sys-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }
  .sys-ram {
    font-size: 12px;
    color: var(--text-sub);
  }
  .ram-row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .ram-input {
    width: 110px;
    flex: 0 0 auto;
  }
  .chip-group {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .preset-chip {
    cursor: pointer;
    padding: 6px 9px;
    border: 2px solid var(--border-dark);
    background: var(--bg-inset);
    box-shadow:
      inset 1px 1px 0 var(--bevel-hi),
      inset -1px -1px 0 var(--border-dark);
    font-family: var(--font-pixel);
    font-size: 8.5px;
    color: var(--text-sub);
    text-shadow: 1px 1px 0 var(--border-dark);
  }
  .preset-chip:hover:not(:disabled) {
    color: var(--text-main);
    background: var(--bg-panel-hi);
  }
  .preset-chip.on {
    background: var(--emerald-lo);
    color: #fff;
    box-shadow:
      inset 1px 1px 0 var(--emerald-hi),
      inset -1px -1px 0 var(--border-dark);
  }
  .preset-chip:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  .toggle-row {
    width: 100%;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    background: transparent;
    border: none;
    padding: 14px 0 0;
  }
  .toggle-row:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  .toggle-label {
    font-family: var(--font-pixel);
    font-size: 9px;
    color: var(--text-main);
    text-shadow: 2px 2px 0 var(--border-dark);
  }
  .track {
    flex: 0 0 auto;
    width: 48px;
    height: 22px;
    border: 2px solid var(--border-dark);
    background: var(--bg-inset);
    position: relative;
    box-shadow: inset 1px 1px 0 rgba(0, 0, 0, 0.35);
  }
  .track.on {
    background: var(--emerald-lo);
  }
  .knob {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    width: 20px;
    background: var(--text-main);
    border: 1px solid var(--border-dark);
    box-shadow:
      inset 1px 1px 0 #fff,
      inset -1px -1px 0 #7b8494;
  }
  .track.on .knob {
    left: auto;
    right: 0;
  }

  .console-wrap {
    margin-top: 16px;
    border-top: 2px solid var(--border-dark);
    padding-top: 14px;
  }
  .console-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 8px;
  }
  .ch-title {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-family: var(--font-pixel);
    font-size: 8.5px;
    color: var(--text-sub);
  }
  .server-logbox {
    max-height: 170px;
    overflow-y: auto;
    font-family: var(--font-mono);
    font-size: 11.5px;
    line-height: 1.45;
    color: var(--text-sub);
    background: var(--bg-inset);
    border: 2px solid var(--border-dark);
    box-shadow:
      inset 2px 2px 0 #1b202b,
      inset -2px -2px 0 var(--border-dark);
    padding: 9px 11px;
    word-break: break-word;
  }
  .log-line {
    white-space: pre-wrap;
  }
  .log-line.err {
    color: #ff8c86;
  }
  .log-line.warn {
    color: var(--gold);
  }
  .log-line.ok {
    color: var(--emerald-hi);
  }
  .log-line.cmd {
    color: var(--diamond);
    font-weight: 600;
  }
  .cmd-row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 8px;
  }
  .cmd-prompt {
    font-family: var(--font-pixel);
    font-size: 10px;
    color: var(--emerald-hi);
  }
  .cmd-input {
    padding: 7px 10px;
    font-size: 12.5px;
  }
  .quick-cmds {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }
  .qcmd-chip {
    cursor: pointer;
    padding: 4px 8px;
    border: 2px solid var(--border-dark);
    background: var(--bg-panel-hi);
    color: var(--text-sub);
    font-family: var(--font-mono);
    font-size: 11.5px;
  }
  .qcmd-chip:hover {
    color: var(--diamond);
    background: var(--bg-inset);
  }

  /* Primary CTA */
  .host-toggle {
    width: 100%;
    cursor: pointer;
    padding: 24px 20px;
    border: 2px solid var(--border-dark);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 11px;
    box-shadow:
      inset 3px 3px 0 rgba(255, 255, 255, 0.28),
      inset -4px -4px 0 rgba(0, 0, 0, 0.42),
      0 3px 0 var(--border-dark);
    transition: transform 70ms ease, filter 100ms ease;
  }
  .host-toggle:active:not(:disabled) {
    transform: translateY(2px);
    filter: brightness(0.93);
  }
  .host-toggle.green {
    background: linear-gradient(var(--emerald-hi), var(--emerald) 18%, var(--emerald-lo));
  }
  .host-toggle.green:hover:not(:disabled) {
    filter: brightness(1.07);
  }
  .host-toggle.yellow {
    background: linear-gradient(#f8d864, var(--gold) 20%, #b08816);
    cursor: default;
  }
  .host-toggle.red {
    background: linear-gradient(#eb6b65, var(--redstone) 20%, #8f2924);
  }
  .host-toggle.red:hover {
    filter: brightness(1.07);
  }
  .host-toggle:disabled {
    opacity: 0.48;
    cursor: not-allowed;
  }
  .glyph {
    color: #fff;
    display: inline-flex;
    filter: drop-shadow(2px 2px 0 rgba(0, 0, 0, 0.5));
  }
  .t-label {
    font-family: var(--font-pixel);
    font-size: 13.5px;
    color: #fff;
    text-shadow: 2px 2px 0 rgba(0, 0, 0, 0.55);
  }
  .t-hint {
    font-size: 12.5px;
    color: rgba(255, 255, 255, 0.85);
    text-align: center;
  }

  /* Right column */
  .status-panel {
    margin-bottom: 20px;
  }
  .status-head {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 14px;
  }
  .status-dot {
    width: 15px;
    height: 15px;
    flex: 0 0 auto;
    border: 1px solid var(--border-dark);
  }
  .status-label {
    font-family: var(--font-pixel);
    font-size: 10px;
    text-shadow: 2px 2px 0 var(--border-dark);
    line-height: 1.5;
  }
  .srow {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 9px 0;
    border-top: 1px solid rgba(6, 7, 9, 0.75);
    font-size: 13px;
  }
  .srow .sk {
    color: var(--text-sub);
  }
  .srow .sv {
    color: var(--text-main);
    font-weight: 500;
    text-align: right;
  }
  .sv-world {
    max-width: 60%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .access-controls {
    margin-top: 12px;
    padding-top: 12px;
    border-top: 2px solid var(--border-dark);
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .ac-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }
  .ac-label {
    font-size: 12.5px;
    color: var(--text-sub);
  }

  /* Invite card */
  .invite-panel {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .invite-box {
    padding: 11px 13px;
    border: 2px solid var(--border-dark);
    background: var(--bg-inset);
    box-shadow:
      inset 2px 2px 0 #1b202b,
      inset -2px -2px 0 var(--border-dark);
    font-size: 13px;
    color: var(--diamond);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    user-select: all;
  }
  .invite-actions {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .copy-main {
    flex: 1 1 180px;
  }
  .invite-panel :global(.hint-text) {
    margin: 0;
  }
  .rotate-row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    padding-top: 10px;
    border-top: 1px solid rgba(6, 7, 9, 0.75);
  }
  .rotate-hint {
    font-size: 12px;
    color: var(--text-dim);
  }

  @media (max-width: 880px) {
    .host-grid {
      grid-template-columns: 1fr;
    }
    .port-extras {
      grid-template-columns: 1fr;
    }
  }
</style>
