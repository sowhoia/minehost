<script lang="ts">
  /**
   * Вкладка «Подключение»: ввод кода с проверкой формата, краткий гайд,
   * закрепляемые недавние миры с 6 биомами и живая панель активного гостя.
   */
  import PixelIcon from "./PixelIcon.svelte";
  import PlayerRow from "./PlayerRow.svelte";
  import Sparkline from "./Sparkline.svelte";
  import { biomeFor } from "$lib/cosmetics";
  import { ago, extractInviteToken } from "$lib/format";
  import { session } from "$lib/session.svelte";

  const parsedToken = $derived(extractInviteToken(session.joinCode));
  const peerEntries = $derived(Object.entries(session.peers));
  const hostEntry = $derived(peerEntries[0] ?? null);
  const hostRttHist = $derived(hostEntry ? (session.rttHist[hostEntry[0]] ?? []) : []);
  const directAddr = $derived(session.localPort ? `127.0.0.1:${session.localPort}` : "");

  function shareUrlFor(code: string): string {
    return code.startsWith("minehost://") ? code : `minehost://join/${code}`;
  }
</script>

{#if session.mode === "guest"}
  <div class="guest-grid">
    <!-- ЛЕВАЯ КОЛОНКА: статус мира, Direct Connect, голос, отключение -->
    <div class="col">
      <div class="label green">
        <PixelIcon name="compass" size={13} />
        <span>ТЕКУЩЕЕ ПОДКЛЮЧЕНИЕ</span>
      </div>
      <h2 class="h-px">{session.worldName || "Мир друга"}</h2>

      {#if session.linkState === "reconnecting"}
        <div class="status-alert warn">
          <div class="sa-body">
            <PixelIcon name="warning" size={16} />
            <span>{session.statusLine || "Переподключаемся к хосту…"}</span>
          </div>
          <button
            type="button"
            class="btn-px yellow sm"
            onclick={() => session.reconnectNow()}
          >
            <PixelIcon name="refresh" size={12} />
            <span>Переподключиться сейчас</span>
          </button>
        </div>
      {:else if !session.mcOnline}
        <div class="status-alert danger">
          <div class="sa-body">
            <PixelIcon name="warning" size={16} />
            <span>
              {session.statusLine || "Хост закрыл мир Minecraft — туннель ждёт возвращения"}
            </span>
          </div>
        </div>
      {:else}
        <div class="status-alert ok">
          <div class="sa-body">
            <PixelIcon name="check" size={16} />
            <span>
              {session.statusLine || "Туннель активен — мир доступен в LAN-списке Minecraft"}
            </span>
          </div>
        </div>
      {/if}

      {#if directAddr}
        <div class="panel dc-panel">
          <div class="dc-label">ЗАПАСНОЙ ВХОД · DIRECT CONNECT</div>
          <div class="dc-row">
            <span class="dc-addr tabular">{directAddr}</span>
            <button
              type="button"
              class="btn-px sm"
              class:green={session.copied === "addr"}
              class:cyan={session.copied !== "addr"}
              onclick={() => session.copyAddress(directAddr)}
            >
              <PixelIcon name={session.copied === "addr" ? "check" : "copy"} size={12} />
              <span>{session.copied === "addr" ? "Скопировано" : "Копировать"}</span>
            </button>
          </div>
          <p class="hint-text dim">
            Если мир не появился в списке LAN: <b>Multiplayer → Direct Connect</b> и вставь этот
            адрес.
          </p>
        </div>
      {/if}

      {#if session.guestVoicePort}
        <div class="voice-card">
          <span class="vc-icon">
            <PixelIcon name="voice" size={16} />
          </span>
          <div class="vc-text">
            <div class="vc-title">Голосовой туннель UDP активен</div>
            <div class="vc-sub tabular">
              Simple Voice Chat · локальный порт {session.guestVoicePort}
            </div>
          </div>
        </div>
      {/if}

      <button
        type="button"
        class="btn-px red wide tall disconnect-btn"
        onclick={() => session.stopSession()}
      >
        <PixelIcon name="stop" size={14} />
        <span>Отключиться от мира</span>
      </button>
    </div>

    <!-- ПРАВАЯ КОЛОНКА: живой хост и график пинга -->
    <div class="col">
      <div class="label cyan">
        <PixelIcon name="diag" size={13} />
        <span>СВЯЗЬ С ХОСТОМ</span>
      </div>

      <div class="host-telemetry">
        {#if hostEntry}
          <PlayerRow id={hostEntry[0]} peer={hostEntry[1]} />
        {:else}
          <div class="dashed-box">Устанавливаем прямое P2P-соединение с хостом…</div>
        {/if}

        <div class="panel spark-panel">
          <div class="sp-title">ПИНГ ДО ХОСТА (ПОСЛЕДНИЕ ~2 МИН)</div>
          <Sparkline values={hostRttHist} height={76} showStats={true} />
        </div>
      </div>
    </div>
  </div>
{:else if session.mode === "host"}
  <div class="empty-block">
    <div class="empty-icon pulse">
      <PixelIcon name="server" size={32} />
    </div>
    <div class="empty-title">Сейчас ты хостишь мир</div>
    <div class="empty-sub">Чтобы подключиться к другу, сначала останови свой хост.</div>
    <button type="button" class="btn-px green" onclick={() => (session.tab = "host")}>
      <PixelIcon name="server" size={13} />
      <span>К хостингу →</span>
    </button>
  </div>
{:else}
  <!-- IDLE: форма подключения + гайд -->
  <div class="join-top-grid">
    <div class="panel join-form">
      <div class="label green">
        <PixelIcon name="compass" size={13} />
        <span>ПОДКЛЮЧИТЬСЯ К ДРУГУ</span>
      </div>
      <h2 class="h-px">Вставь код приглашения</h2>

      <div class="field-label">Твой ник</div>
      <input
        class="px-input"
        placeholder="Player"
        bind:value={session.playerName}
        disabled={session.busy}
      />

      <div class="field-label">
        <PixelIcon name="link" size={12} />
        <span>Ссылка или код приглашения</span>
      </div>
      <div class="input-wrap">
        <input
          class="px-input"
          placeholder="minehost://join/mh:… или mh:…"
          bind:value={session.joinCode}
          disabled={session.busy}
          onkeydown={(e) => {
            if (e.key === "Enter" && !session.busy && session.joinCode.trim()) {
              void session.joinHost();
            }
          }}
        />
        <button
          type="button"
          class="btn-px dark sm paste-btn"
          disabled={session.busy}
          title="Вставить из буфера обмена"
          onclick={() => session.pasteJoinCode()}
        >
          <PixelIcon name="paste" size={12} />
          <span>Вставить</span>
        </button>
      </div>

      <div class="token-status">
        {#if session.joinCode.trim() && parsedToken}
          <span class="badge-pill green">
            <PixelIcon name="check" size={11} />
            <span>Код распознан</span>
          </span>
        {:else if session.joinCode.trim()}
          <span class="token-warn">Ожидается ссылка minehost://join/mh:… или код mh:…</span>
        {:else}
          <span class="token-hint">Можно вставить целое сообщение — MineHost сам найдёт код.</span>
        {/if}
      </div>

      <button
        type="button"
        class="btn-px green wide tall join-cta"
        disabled={session.busy || !session.joinCode.trim()}
        onclick={() => session.joinHost()}
      >
        <PixelIcon
          name={session.busy ? "spinner" : "play"}
          size={14}
          class={session.busy ? "spin" : ""}
        />
        <span>{session.busy ? "Подключение…" : "Подключиться к миру"}</span>
      </button>
    </div>

    <div class="panel guide-card">
      <div class="label cyan">
        <PixelIcon name="pickaxe" size={13} />
        <span>КАК ПОДКЛЮЧИТЬСЯ</span>
      </div>

      <ol class="guide-steps">
        <li>
          <span class="step-num">1</span>
          <div>
            <div class="step-title">Вставь ссылку от друга</div>
            <div class="step-sub">
              Подойдёт ссылка <code>minehost://…</code> или короткий код <code>mh:…</code>.
            </div>
          </div>
        </li>
        <li>
          <span class="step-num">2</span>
          <div>
            <div class="step-title">Открой Multiplayer</div>
            <div class="step-sub">
              Мир появится в самом низу списка как локальная LAN-игра — без IP и Hamachi.
            </div>
          </div>
        </li>
        <li>
          <span class="step-num">3</span>
          <div>
            <div class="step-title">Зайди в мир — голос работает сам</div>
            <div class="step-sub">
              Если у хоста включён Simple Voice Chat, голосовой UDP-туннель поднимется
              автоматически.
            </div>
          </div>
        </li>
      </ol>
    </div>
  </div>

  <!-- НЕДАВНИЕ МИРЫ -->
  {#if session.sortedRecents.length > 0}
    <div class="recents-head">
      <div class="label yellow">
        <PixelIcon name="pickaxe" size={13} />
        <span>НЕДАВНИЕ МИРЫ ({session.sortedRecents.length})</span>
      </div>
    </div>

    <div class="worlds-grid">
      {#each session.sortedRecents as r (r.code)}
        {@const b = biomeFor(r.code)}
        <div class="world-card" class:pinned={r.pinned}>
          <!-- Кнопки действий НЕ вложены в кнопку запуска (валидный HTML) -->
          <div class="wc-actions">
            <button
              type="button"
              class="wc-act"
              class:active={r.pinned}
              title={r.pinned ? "Открепить мир" : "Закрепить наверху"}
              aria-label={r.pinned ? "Открепить мир" : "Закрепить мир"}
              onclick={() => session.togglePinRecent(r.code)}
            >
              <PixelIcon name={r.pinned ? "pin-filled" : "pin"} size={12} />
            </button>
            <button
              type="button"
              class="wc-act"
              title="Скопировать ссылку приглашения"
              aria-label="Скопировать ссылку"
              onclick={() =>
                session.copyText(shareUrlFor(r.code), "link", "Ссылка мира скопирована")}
            >
              <PixelIcon name="copy" size={12} />
            </button>
            <button
              type="button"
              class="wc-act danger"
              title="Удалить из недавних"
              aria-label="Удалить из недавних"
              onclick={() => session.removeRecent(r.code)}
            >
              <PixelIcon name="trash" size={12} />
            </button>
          </div>

          {#if r.pinned}
            <span class="wc-pin-tag">
              <PixelIcon name="pin-filled" size={10} />
              <span>ЗАКРЕПЛЁН</span>
            </span>
          {/if}

          <div
            class="wc-preview"
            style:background="linear-gradient(180deg, {b.skyTop}, {b.sky})"
          >
            <span
              class="wc-sun"
              style:background={b.sun}
              style:box-shadow="inset 2px 2px 0 rgba(255,255,255,.45), 0 0 14px {b.sun}"
            ></span>
            <span class="wc-cloud c1"></span>
            <span class="wc-cloud c2"></span>
            {#if b.tree}
              <span class="wc-tree">
                <span class="wc-canopy" style:background={b.tree}></span>
                {#if b.accent}
                  <span class="wc-blossom" style:background={b.accent}></span>
                {/if}
                <span class="wc-trunk"></span>
              </span>
            {/if}
            <span
              class="wc-ground"
              style:background={b.dirt}
              style:box-shadow="inset 0 6px 0 {b.grass}, inset 0 10px 0 {b.grassHi}"
            ></span>
            <span class="wc-tex"></span>
          </div>

          <div class="wc-body">
            <div class="wc-name" title={r.world}>{r.world}</div>
            <div class="wc-meta">
              <span>{ago(r.at)}</span>
              <span class="wc-pick">
                <PixelIcon name="pickaxe" size={13} />
              </span>
            </div>
          </div>

          <button
            type="button"
            class="wc-footer"
            disabled={session.busy}
            onclick={() => session.joinRecent(r.code)}
          >
            <PixelIcon name="play" size={11} />
            <span>Подключиться →</span>
          </button>
        </div>
      {/each}
    </div>
  {/if}
{/if}

<style>
  /* ===== Idle: top grid ===== */
  .join-top-grid {
    display: grid;
    grid-template-columns: 1.35fr 1fr;
    gap: 22px;
    align-items: stretch;
    margin-bottom: 26px;
  }
  .join-form {
    display: flex;
    flex-direction: column;
  }
  .paste-btn {
    height: 42px;
    flex: 0 0 auto;
  }
  .token-status {
    min-height: 26px;
    margin-top: 10px;
    display: flex;
    align-items: center;
  }
  .token-warn {
    font-size: 12px;
    color: var(--gold);
  }
  .token-hint {
    font-size: 12px;
    color: var(--text-dim);
  }
  .join-cta {
    margin-top: 16px;
  }

  /* Guide card */
  .guide-card {
    display: flex;
    flex-direction: column;
  }
  .guide-steps {
    list-style: none;
    margin: 4px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .guide-steps li {
    display: flex;
    align-items: flex-start;
    gap: 12px;
  }
  .step-num {
    flex: 0 0 auto;
    width: 26px;
    height: 26px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 2px solid var(--border-dark);
    background: var(--bg-inset);
    box-shadow: inset 1px 1px 0 var(--bevel-hi);
    font-family: var(--font-pixel);
    font-size: 9.5px;
    color: var(--diamond);
  }
  .step-title {
    font-family: var(--font-pixel);
    font-size: 9.5px;
    color: var(--text-main);
    text-shadow: 1px 1px 0 var(--border-dark);
    line-height: 1.45;
  }
  .step-sub {
    font-size: 12.5px;
    color: var(--text-sub);
    margin-top: 5px;
    line-height: 1.45;
  }
  .step-sub code {
    color: var(--diamond);
    background: var(--bg-inset);
    padding: 1px 5px;
    border: 1px solid var(--border-dark);
    font-size: 11.5px;
  }

  /* ===== Recents grid ===== */
  .recents-head {
    margin-bottom: 4px;
  }
  .worlds-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 16px;
  }
  .world-card {
    position: relative;
    border: 2px solid var(--border-dark);
    background: var(--bg-panel);
    box-shadow:
      inset 2px 2px 0 var(--bevel-hi),
      inset -2px -2px 0 var(--bevel-lo);
    overflow: hidden;
    display: flex;
    flex-direction: column;
    transition: box-shadow 120ms ease;
  }
  .world-card:hover {
    box-shadow:
      inset 2px 2px 0 #3d4556,
      inset -2px -2px 0 var(--bevel-lo),
      0 0 0 2px var(--emerald);
  }
  .world-card.pinned {
    box-shadow:
      inset 2px 2px 0 var(--bevel-hi),
      inset -2px -2px 0 var(--bevel-lo),
      0 0 0 1px rgba(243, 198, 58, 0.45);
  }
  .wc-pin-tag {
    position: absolute;
    top: 8px;
    left: 8px;
    z-index: 2;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 7px;
    border: 2px solid var(--border-dark);
    background: rgba(13, 16, 21, 0.85);
    color: var(--gold);
    font-family: var(--font-pixel);
    font-size: 7.5px;
  }
  .wc-actions {
    position: absolute;
    top: 8px;
    right: 8px;
    z-index: 2;
    display: flex;
    gap: 4px;
  }
  .wc-act {
    width: 26px;
    height: 26px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    border: 2px solid var(--border-dark);
    background: rgba(13, 16, 21, 0.86);
    color: var(--text-sub);
    padding: 0;
  }
  .wc-act:hover {
    background: var(--bg-panel-hi);
    color: var(--text-main);
  }
  .wc-act.active {
    color: var(--gold);
  }
  .wc-act.danger:hover {
    color: #ff8c86;
    background: #2c1417;
  }

  .wc-preview {
    position: relative;
    height: 98px;
    overflow: hidden;
  }
  .wc-sun {
    position: absolute;
    top: 14px;
    right: 22px;
    width: 18px;
    height: 18px;
    image-rendering: pixelated;
  }
  .wc-cloud {
    position: absolute;
    background: rgba(255, 255, 255, 0.18);
  }
  .wc-cloud.c1 {
    top: 26px;
    left: 18px;
    width: 28px;
    height: 7px;
  }
  .wc-cloud.c2 {
    top: 36px;
    left: 36px;
    width: 18px;
    height: 6px;
    background: rgba(255, 255, 255, 0.12);
  }
  .wc-tree {
    position: absolute;
    left: 24px;
    bottom: 28px;
    width: 24px;
    height: 36px;
    pointer-events: none;
  }
  .wc-canopy {
    position: absolute;
    top: 0;
    left: 0;
    width: 24px;
    height: 18px;
    border: 2px solid rgba(0, 0, 0, 0.35);
    box-shadow: inset 3px 3px 0 rgba(255, 255, 255, 0.14);
  }
  .wc-blossom {
    position: absolute;
    top: 4px;
    right: 4px;
    width: 4px;
    height: 4px;
  }
  .wc-trunk {
    position: absolute;
    bottom: 0;
    left: 9px;
    width: 6px;
    height: 18px;
    background: #5b3b22;
    border-left: 1px solid rgba(0, 0, 0, 0.4);
    border-right: 1px solid rgba(0, 0, 0, 0.4);
  }
  .wc-ground {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 30px;
  }
  .wc-tex {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 7px;
    background: repeating-linear-gradient(
      90deg,
      rgba(0, 0, 0, 0.18) 0 8px,
      transparent 8px 16px
    );
  }
  .wc-body {
    padding: 13px 14px 12px;
    flex: 1 1 auto;
  }
  .wc-name {
    font-family: var(--font-pixel);
    font-size: 11px;
    color: var(--text-main);
    text-shadow: 2px 2px 0 var(--border-dark);
    line-height: 1.45;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wc-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 9px;
    font-size: 12px;
    color: var(--text-sub);
  }
  .wc-pick {
    color: var(--text-dim);
    display: inline-flex;
  }
  .wc-footer {
    width: 100%;
    cursor: pointer;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 11px 14px;
    border: none;
    border-top: 2px solid var(--border-dark);
    background: var(--bg-inset);
    font-family: var(--font-pixel);
    font-size: 9px;
    color: var(--emerald-hi);
    text-shadow: 1px 1px 0 var(--border-dark);
    text-align: left;
    transition: background-color 100ms ease, color 100ms ease;
  }
  .wc-footer:hover:not(:disabled) {
    background: #142217;
    color: #fff;
  }
  .wc-footer:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  /* ===== Active guest dashboard ===== */
  .guest-grid {
    display: grid;
    grid-template-columns: 1.1fr 1fr;
    gap: 24px;
    align-items: start;
  }
  .col {
    min-width: 0;
  }
  .status-alert {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 13px 15px;
    border: 2px solid var(--border-dark);
    margin: 12px 0 18px;
    font-size: 13px;
    line-height: 1.45;
  }
  .status-alert.ok {
    background: rgba(95, 191, 79, 0.12);
    box-shadow: inset 3px 0 0 var(--emerald);
    color: #c8f5bf;
  }
  .status-alert.warn {
    background: rgba(243, 198, 58, 0.12);
    box-shadow: inset 3px 0 0 var(--gold);
    color: #fae39c;
  }
  .status-alert.danger {
    background: rgba(224, 82, 76, 0.14);
    box-shadow: inset 3px 0 0 var(--redstone);
    color: #ffaaa5;
  }
  .sa-body {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }

  .dc-panel {
    margin-bottom: 16px;
  }
  .dc-label {
    font-family: var(--font-pixel);
    font-size: 8.5px;
    color: var(--text-sub);
    margin-bottom: 10px;
  }
  .dc-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 9px 12px;
    border: 2px solid var(--border-dark);
    background: var(--bg-inset);
    box-shadow: inset 2px 2px 0 #1b202b;
  }
  .dc-addr {
    font-size: 14px;
    font-weight: 600;
    color: var(--diamond);
    user-select: all;
  }

  .voice-card {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    margin-bottom: 16px;
    border: 2px solid var(--border-dark);
    background: rgba(180, 120, 255, 0.1);
    box-shadow:
      inset 3px 0 0 var(--amethyst),
      inset -2px -2px 0 var(--border-dark);
  }
  .vc-icon {
    color: var(--amethyst);
    display: inline-flex;
  }
  .vc-title {
    font-family: var(--font-pixel);
    font-size: 9px;
    color: var(--text-main);
  }
  .vc-sub {
    font-size: 12px;
    color: var(--text-sub);
    margin-top: 4px;
  }
  .disconnect-btn {
    margin-top: 4px;
  }

  .host-telemetry {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .sp-title {
    font-family: var(--font-pixel);
    font-size: 8.5px;
    color: var(--text-sub);
    margin-bottom: 10px;
    letter-spacing: 0.6px;
  }

  @media (max-width: 880px) {
    .join-top-grid,
    .guest-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
