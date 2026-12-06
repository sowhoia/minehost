<script lang="ts">
  /** Вкладка «Игроки»: онлайн-игроки, управление доступом и бан-лист сессии. */
  import PixelIcon from "./PixelIcon.svelte";
  import PlayerRow from "./PlayerRow.svelte";
  import { formatSpeed, shortId } from "$lib/format";
  import { session } from "$lib/session.svelte";

  $effect(() => {
    if (session.mode === "host") {
      void session.refreshBlocked();
    }
  });
</script>

<div class="players-head">
  <div class="ph-left">
    <div class="label green">
      <PixelIcon name="players" size={14} />
      <span>{session.mode === "guest" ? "ТВОЁ ПОДКЛЮЧЕНИЕ" : "ПОДКЛЮЧЁННЫЕ ИГРОКИ"}</span>
    </div>
    <h2 class="h-px">
      {session.mode === "guest"
        ? session.worldName || "Мир друга"
        : session.hostWorldName || "Твой мир"}
    </h2>
    {#if session.mode !== "home" && session.peerCount > 0}
      <div class="ph-sub tabular">
        Общий трафик: <b>↑ {formatSpeed(session.totalTxBps)}</b> /
        <b>↓ {formatSpeed(session.totalRxBps)}</b>
      </div>
    {/if}
  </div>

  <div class="ph-right">
    {#if session.mode === "host"}
      <button
        type="button"
        class="btn-px sm"
        class:yellow={session.hostLocked}
        class:dark={!session.hostLocked}
        onclick={() => session.toggleHostLock()}
      >
        <PixelIcon name={session.hostLocked ? "lock" : "unlock"} size={13} />
        <span>{session.hostLocked ? "Вход закрыт" : "Вход открыт"}</span>
      </button>
    {/if}

    <div class="players-count">
      <div class="pc-num tabular" style:color={session.statusColor}>
        {session.peerCount}{#if session.mode === "host" && session.maxPlayers > 0}<span
            class="pc-max">/{session.maxPlayers}</span
          >{/if}
      </div>
      <div class="pc-sub">в сети</div>
    </div>
  </div>
</div>

{#if session.mode === "home"}
  <div class="empty-block">
    <div class="off-dot"></div>
    <div class="empty-title">Хост не запущен</div>
    <div class="empty-sub">Запусти свой мир или подключись к другу, чтобы видеть игроков.</div>
    <button type="button" class="btn-px green" onclick={() => (session.tab = "host")}>
      <PixelIcon name="server" size={13} />
      <span>К запуску хоста →</span>
    </button>
  </div>
{:else if session.peerCount === 0}
  <div class="empty-block">
    <div class="empty-icon pulse">
      <PixelIcon name="pickaxe" size={34} />
    </div>
    <div class="empty-title">Ожидание подключений…</div>
    <div class="empty-sub">
      {session.mode === "host"
        ? "Хост запущен. Отправь ссылку-приглашение друзьям — они появятся здесь."
        : "Туннель готов — ждём данные от хоста."}
    </div>
  </div>
{:else}
  <div class="players-list">
    {#each Object.entries(session.peers) as [id, p] (id)}
      <PlayerRow {id} peer={p} />
    {/each}
  </div>
{/if}

{#if session.mode === "host" && session.blockedPeers.length > 0}
  <section class="blocked-section">
    <div class="label red">
      <PixelIcon name="shield" size={14} />
      <span>ЗАБЛОКИРОВАННЫЕ ИГРОКИ ({session.blockedPeers.length})</span>
    </div>
    <div class="panel blocked-list">
      {#each session.blockedPeers as bp (bp.id)}
        <div class="blocked-row">
          <div class="br-info">
            <span class="br-name">{bp.name}</span>
            <span class="br-id tabular" title={bp.id}>{shortId(bp.id)}</span>
          </div>
          <button
            type="button"
            class="btn-px dark sm"
            onclick={() => session.unbanPeer(bp.id)}
          >
            <PixelIcon name="unlock" size={12} />
            <span>Разбанить</span>
          </button>
        </div>
      {/each}
    </div>
  </section>
{/if}

<style>
  .players-head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
    margin-bottom: 22px;
  }
  .ph-sub {
    margin-top: 6px;
    font-size: 12.5px;
    color: var(--text-sub);
  }
  .ph-sub b {
    color: var(--text-main);
    font-weight: 600;
  }
  .ph-right {
    display: flex;
    align-items: center;
    gap: 18px;
  }
  .players-count {
    text-align: right;
  }
  .pc-num {
    font-family: var(--font-pixel);
    font-size: 20px;
    text-shadow: 2px 2px 0 var(--border-dark);
    line-height: 1.2;
  }
  .pc-max {
    font-size: 13px;
    color: var(--text-dim);
  }
  .pc-sub {
    font-size: 12px;
    color: var(--text-sub);
    margin-top: 4px;
  }

  .blocked-section {
    margin-top: 28px;
  }
  .blocked-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px;
  }
  .blocked-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 12px;
    border: 2px solid var(--border-dark);
    background: var(--bg-inset);
    box-shadow: inset 1px 1px 0 #1b202b;
  }
  .br-info {
    display: flex;
    align-items: baseline;
    gap: 10px;
    min-width: 0;
  }
  .br-name {
    font-family: var(--font-pixel);
    font-size: 10.5px;
    color: var(--text-main);
    text-shadow: 2px 2px 0 var(--border-dark);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .br-id {
    font-size: 11.5px;
    color: var(--text-dim);
  }
</style>
