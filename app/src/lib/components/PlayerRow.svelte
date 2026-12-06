<script lang="ts">
  /**
   * Строка игрока: пиксельная голова, путь до пира, трафик, потери,
   * индикатор голоса, шкала сигнала, пинг и 2-клик кнопка кика.
   */
  import PixelIcon, { type IconName } from "./PixelIcon.svelte";
  import SigBars from "./SigBars.svelte";
  import { skinFor } from "$lib/cosmetics";
  import { formatLoss, formatSpeed, pathLabel, pingView, shortId } from "$lib/format";
  import { session } from "$lib/session.svelte";
  import type { PathKind, Peer } from "$lib/types";

  let { id, peer }: { id: string; peer: Peer } = $props();

  const sk = $derived(skinFor(peer.name));
  const pv = $derived(pingView(peer.rtt_ms));

  function pathMeta(p: PathKind): { icon: IconName; cls: string; text: string } {
    switch (p) {
      case "direct":
        return { icon: "direct", cls: "green", text: "напрямую" };
      case "relay":
        return { icon: "relay", cls: "yellow", text: "релей" };
      case "mixed":
        return { icon: "mixed", cls: "cyan", text: "смешанный" };
      default:
        return { icon: "spinner", cls: "", text: "поиск…" };
    }
  }

  const pm = $derived(pathMeta(peer.path));
</script>

<div class="player-row joined">
  <div class="p-head" style:background={sk.skin} title="{peer.name} · {id}">
    <span class="ph-hair" style:background={sk.hair}></span>
    {#if sk.accent}
      <span class="ph-accent" style:background={sk.accent}></span>
    {/if}
    <span class="ph-eye l"></span>
    <span class="ph-pupil l" style:box-shadow="inset -3px 0 0 {sk.eye}"></span>
    <span class="ph-eye r"></span>
    <span class="ph-pupil r" style:box-shadow="inset 3px 0 0 {sk.eye}"></span>
    <span class="ph-mouth"></span>
  </div>

  <div class="p-info">
    <div class="p-top">
      <span class="p-name" title="{peer.name} ({id})">{peer.name}</span>
      <span class="p-id tabular" title={id}>{shortId(id)}</span>
    </div>

    <div class="p-meta">
      <span class="p-dot" aria-hidden="true"></span>

      <span class="badge-pill {pm.cls}" title={pathLabel(peer.path)}>
        <PixelIcon name={pm.icon} size={11} class={peer.path === "unknown" ? "spin" : ""} />
        <span>{pm.text}</span>
      </span>

      <span class="p-speed tabular" title="Скорость передачи / приёма">
        ↑ {formatSpeed(peer.tx_bps)} <span class="sep">/</span> ↓ {formatSpeed(peer.rx_bps)}
      </span>

      {#if peer.loss_pct >= 1}
        <span
          class="badge-pill"
          class:red={peer.loss_pct >= 5}
          class:yellow={peer.loss_pct < 5}
          title="Потери пакетов на канале"
        >
          <PixelIcon name="warning" size={11} />
          <span class="tabular">потери {formatLoss(peer.loss_pct)}</span>
        </span>
      {/if}

      {#if peer.voice_active}
        <span class="badge-pill purple voice-live" title="Активен голосовой чат">
          <PixelIcon name="voice" size={11} />
          <span>голос</span>
        </span>
      {/if}
    </div>
  </div>

  <div class="p-right">
    <SigBars level={pv.level} col={pv.col} title={pathLabel(peer.path)} />
    <div class="ping tabular" style:color={pv.col}>{pv.txt}</div>

    {#if session.mode === "host"}
      <button
        type="button"
        class="kick-btn"
        class:armed={session.kickArm === id}
        title="Выгнать до конца сессии"
        onclick={() => session.kickPeer(id)}
      >
        <PixelIcon name="kick" size={12} />
        <span>{session.kickArm === id ? "ТОЧНО?" : "КИК"}</span>
      </button>
    {/if}
  </div>
</div>

<style>
  .player-row {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 15px;
    border: 2px solid var(--border-dark);
    background: var(--bg-panel);
    box-shadow:
      inset 2px 2px 0 var(--bevel-hi),
      inset -2px -2px 0 var(--bevel-lo);
  }
  .player-row.joined {
    animation: mh-join 0.24s both;
  }
  .p-head {
    width: 46px;
    height: 46px;
    flex: 0 0 auto;
    position: relative;
    image-rendering: pixelated;
    border: 2px solid var(--border-dark);
    box-shadow: inset -3px -3px 0 rgba(0, 0, 0, 0.24);
  }
  .ph-hair {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 14px;
  }
  .ph-accent {
    position: absolute;
    top: 3px;
    right: 3px;
    width: 6px;
    height: 6px;
    border: 1px solid rgba(0, 0, 0, 0.55);
  }
  .ph-eye,
  .ph-pupil {
    position: absolute;
    top: 18px;
    width: 7px;
    height: 7px;
  }
  .ph-eye {
    background: #fff;
  }
  .ph-eye.l,
  .ph-pupil.l {
    left: 8px;
  }
  .ph-eye.r,
  .ph-pupil.r {
    right: 8px;
  }
  .ph-mouth {
    position: absolute;
    bottom: 7px;
    left: 14px;
    right: 14px;
    height: 4px;
    background: rgba(0, 0, 0, 0.32);
  }
  .p-info {
    flex: 1 1 auto;
    min-width: 0;
  }
  .p-top {
    display: flex;
    align-items: baseline;
    gap: 10px;
    min-width: 0;
  }
  .p-name {
    font-family: var(--font-pixel);
    font-size: 11.5px;
    color: var(--text-main);
    text-shadow: 2px 2px 0 var(--border-dark);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .p-id {
    font-size: 11px;
    color: var(--text-dim);
    flex-shrink: 0;
  }
  .p-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 8px;
  }
  .p-dot {
    width: 8px;
    height: 8px;
    background: var(--emerald);
    border: 1px solid var(--border-dark);
    box-shadow: 0 0 6px rgba(95, 191, 79, 0.7);
    flex-shrink: 0;
  }
  .p-speed {
    font-size: 12px;
    color: var(--text-sub);
    white-space: nowrap;
  }
  .p-speed .sep {
    color: var(--text-dim);
  }
  .voice-live {
    box-shadow:
      inset 1px 1px 0 rgba(255, 255, 255, 0.2),
      0 0 10px rgba(180, 120, 255, 0.45);
    animation: mh-pulse 1.3s ease-in-out infinite;
  }
  .p-right {
    flex: 0 0 auto;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .kick-btn {
    flex: 0 0 auto;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    padding: 8px 11px;
    border: 2px solid var(--border-dark);
    background: #271316;
    box-shadow:
      inset 1px 1px 0 #4d2226,
      inset -1px -1px 0 var(--border-dark);
    font-family: var(--font-pixel);
    font-size: 8.5px;
    color: #ff8c86;
    text-shadow: 1px 1px 0 var(--border-dark);
  }
  .kick-btn:hover {
    background: #38191e;
    color: #fff;
  }
  .kick-btn.armed {
    background: var(--redstone);
    color: #fff;
    animation: mh-blink 0.6s infinite;
  }

  @media (max-width: 700px) {
    .player-row {
      flex-wrap: wrap;
    }
    .p-right {
      width: 100%;
      justify-content: flex-end;
    }
  }
</style>
