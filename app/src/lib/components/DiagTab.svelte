<script lang="ts">
  /**
   * Вкладка «Диагностика»: состояние NAT и сети iroh, карточки пиров с
   * мультипасом и KPI, спарклайн RTT, адреса узла и обновления.
   */
  import { relaunch } from "@tauri-apps/plugin-process";

  import PixelIcon, { type IconName } from "./PixelIcon.svelte";
  import SigBars from "./SigBars.svelte";
  import Sparkline from "./Sparkline.svelte";
  import {
    formatBytes,
    formatLoss,
    pathLabel,
    pingView,
    shortId,
  } from "$lib/format";
  import { session } from "$lib/session.svelte";
  import type { Diag, PathKind } from "$lib/types";

  // Живое обновление диагностики каждые 2с (пока не на паузе).
  $effect(() => {
    if (session.diagPaused) return;
    void session.refreshDiag();
    const t = setInterval(() => void session.refreshDiag(), 2000);
    return () => clearInterval(t);
  });

  const netReport = $derived(
    session.diags.find((d) => d.net_report != null)?.net_report ?? null,
  );
  const anyRelayed = $derived(session.diags.some((d) => d.path === "relay"));
  const selfAddrs = $derived(session.diags[0]?.self_addrs ?? []);

  function pathBadge(p: PathKind): { icon: IconName; cls: string; text: string } {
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

  function lossPercent(d: Diag): number {
    return d.sent_packets > 0 ? (d.lost_packets / d.sent_packets) * 100 : 0;
  }
</script>

<div class="diag-wrap">
  <!-- TOOLBAR -->
  <div class="diag-toolbar">
    <div class="dt-left">
      <div class="dt-label-row">
        <span class="label green">
          <PixelIcon name="diag" size={14} />
          <span>ДИАГНОСТИКА</span>
        </span>
        <span class="badge-pill" class:green={!session.diagPaused} class:yellow={session.diagPaused}>
          {session.diagPaused ? "ПАУЗА" : "LIVE · 2С"}
        </span>
      </div>
      <h2 class="h-px">Состояние туннеля и сети</h2>
    </div>

    <div class="dt-actions">
      <button
        type="button"
        class="btn-px dark sm"
        onclick={() => (session.diagPaused = !session.diagPaused)}
      >
        <PixelIcon name={session.diagPaused ? "play" : "pause"} size={12} />
        <span>{session.diagPaused ? "Продолжить" : "Пауза"}</span>
      </button>

      <button
        type="button"
        class="btn-px dark sm"
        disabled={session.mode === "home"}
        title="Переинициализировать сетевые пути iroh"
        onclick={() => session.refreshNetwork()}
      >
        <PixelIcon name="refresh" size={12} />
        <span>Обновить сеть</span>
      </button>

      <button
        type="button"
        class="btn-px cyan sm"
        onclick={() => session.copyDiagReport()}
      >
        <PixelIcon name="copy" size={12} />
        <span>Скопировать отчёт</span>
      </button>

      {#if session.updateReady}
        <button type="button" class="btn-px yellow sm" onclick={() => relaunch()}>
          <PixelIcon name="refresh" size={12} />
          <span>Перезапустить</span>
        </button>
      {:else if session.updateAvail}
        <button type="button" class="btn-px yellow sm" onclick={() => session.checkUpdate()}>
          <PixelIcon name="update" size={12} />
          <span>Установить {session.updateAvail}</span>
        </button>
      {:else}
        <button type="button" class="btn-px green sm" onclick={() => session.checkUpdate()}>
          <PixelIcon name="update" size={12} />
          <span>Обновления</span>
        </button>
      {/if}

      <button
        type="button"
        class="btn-px dark sm"
        onclick={() => (session.showRaw = !session.showRaw)}
      >
        <span>{session.showRaw ? "− JSON" : "+ JSON"}</span>
      </button>
    </div>
  </div>

  {#if session.updateMsg}
    <div class="panel-sub upd-bar">
      <PixelIcon name="update" size={14} />
      <span>{session.updateMsg}</span>
    </div>
  {/if}

  <!-- NAT & NETWORK HEALTH -->
  {#if netReport}
    <section class="panel net-card">
      <div class="section-head">
        <span class="label cyan">
          <PixelIcon name="lan" size={13} />
          <span>СЕТЬ И NAT</span>
        </span>
        {#if netReport.captive_portal}
          <span class="badge-pill red">
            <PixelIcon name="warning" size={11} />
            <span>CAPTIVE PORTAL ОБНАРУЖЕН</span>
          </span>
        {/if}
      </div>

      <div class="net-grid">
        <div class="net-tile">
          <div class="nt-k">UDP IPv4</div>
          <div class="nt-v">
            <span class="badge-pill" class:green={netReport.udp_v4} class:red={!netReport.udp_v4}>
              {netReport.udp_v4 ? "ДОСТУПЕН" : "ЗАБЛОКИРОВАН"}
            </span>
          </div>
          {#if netReport.global_v4}
            <div class="nt-sub tabular">{netReport.global_v4}</div>
          {/if}
        </div>

        <div class="net-tile">
          <div class="nt-k">UDP IPv6</div>
          <div class="nt-v">
            <span class="badge-pill" class:green={netReport.udp_v6}>
              {netReport.udp_v6 ? "ДОСТУПЕН" : "НЕТ"}
            </span>
          </div>
          {#if netReport.global_v6}
            <div class="nt-sub tabular">{netReport.global_v6}</div>
          {/if}
        </div>

        <div class="net-tile">
          <div class="nt-k">Тип NAT</div>
          <div class="nt-v">
            {#if netReport.symmetric_nat === true}
              <span class="badge-pill yellow">
                <PixelIcon name="warning" size={11} />
                <span>Симметричный NAT</span>
              </span>
            {:else if netReport.symmetric_nat === false}
              <span class="badge-pill green">
                <PixelIcon name="check" size={11} />
                <span>Конусный NAT</span>
              </span>
            {:else}
              <span class="badge-pill">Определяется…</span>
            {/if}
          </div>
          <div class="nt-sub">
            {netReport.symmetric_nat === true
              ? "Пробитие P2P затруднено"
              : netReport.symmetric_nat === false
                ? "Подходит для прямого P2P"
                : "Нет замеров NAT"}
          </div>
        </div>

        <div class="net-tile">
          <div class="nt-k">Ближайший релей</div>
          <div class="nt-v tabular">
            <span class="relay-name" title={netReport.preferred_relay ?? ""}>
              {netReport.preferred_relay ?? "—"}
            </span>
          </div>
          <div class="nt-sub tabular">
            {netReport.relay_latency_ms != null
              ? `Задержка: ${netReport.relay_latency_ms} ms`
              : "Задержка неизвестна"}
          </div>
        </div>
      </div>

      {#if anyRelayed}
        <div class="relay-tip">
          <PixelIcon name="relay" size={14} />
          <span>
            Трафик идёт через релей (обычно из-за симметричного NAT или строгого роутера у одной из
            сторон). Попробуй нажать <b>«Обновить сеть»</b> или проверь UPnP/брандмауэр.
          </span>
        </div>
      {/if}
    </section>
  {/if}

  <!-- PEER CARDS -->
  {#if session.diags.length === 0}
    <div class="dashed-box">
      {session.mode === "home"
        ? "— активной сессии нет: запусти хост или подключись к другу —"
        : "— ждём установления соединения с пиром… —"}
    </div>
  {:else}
    <div class="peers-diag-grid">
      {#each session.diags as d (d.peer_id)}
        {@const pv = pingView(d.rtt_ms)}
        {@const pb = pathBadge(d.path)}
        {@const lp = lossPercent(d)}
        {@const peerName = session.peers[d.peer_id]?.name}
        <div class="panel diag-card">
          <div class="dc-head">
            <div class="dc-title-wrap">
              {#if peerName}
                <span class="dc-peer-name">{peerName}</span>
              {/if}
              <span class="dc-id tabular" title={d.peer_id}>{shortId(d.peer_id)}</span>
            </div>

            <span class="badge-pill {pb.cls}" title={pathLabel(d.path)}>
              <PixelIcon name={pb.icon} size={11} class={d.path === "unknown" ? "spin" : ""} />
              <span>{pb.text}</span>
            </span>

            <span class="dc-fill"></span>
            <SigBars level={pv.level} col={pv.col} title={pathLabel(d.path)} />
            <span class="ping tabular" style:color={pv.col}>{pv.txt}</span>
          </div>

          <!-- 4-tile KPI strip -->
          <div class="kpi-grid tabular">
            <div class="kpi-tile">
              <span class="kpi-k">Трафик ↑ / ↓</span>
              <span class="kpi-v">{formatBytes(d.tx_bytes)} / {formatBytes(d.rx_bytes)}</span>
            </div>
            <div class="kpi-tile">
              <span class="kpi-k">Потери пакетов</span>
              <span class="kpi-v" class:warn={lp >= 1 && lp < 5} class:danger={lp >= 5}>
                {formatLoss(lp)}
                <span class="kpi-sub">({d.lost_packets}/{d.sent_packets})</span>
              </span>
            </div>
            <div class="kpi-tile">
              <span class="kpi-k">MTU / CWND</span>
              <span class="kpi-v">{d.mtu} B / {formatBytes(d.cwnd)}</span>
            </div>
            <div class="kpi-tile">
              <span class="kpi-k">Голос (кадры)</span>
              <span class="kpi-v">↑ {d.datagrams_tx} / ↓ {d.datagrams_rx}</span>
            </div>
          </div>

          <!-- Multipath table -->
          <div class="dc-sub">ПУТИ К ПИРУ ({d.paths.length})</div>
          <div class="addr-list">
            {#each d.paths as p (p.addr)}
              <div class="path-row tabular" class:sel={p.selected}>
                <span class="path-sel-dot" class:on={p.selected} title={p.selected ? "Активный путь" : "Резервный путь"}>
                  {p.selected ? "▶" : "·"}
                </span>
                <span class="badge-pill" class:yellow={p.relay} class:green={!p.relay}>
                  <PixelIcon name={p.relay ? "relay" : "direct"} size={10} />
                  <span>{p.relay ? "релей" : "прямой"}</span>
                </span>
                <span class="path-addr" title={p.addr}>{p.addr}</span>
                <span class="path-mtu">MTU {p.mtu}</span>
                <span class="path-rtt">{p.rtt_ms ? `${p.rtt_ms} ms` : "…"}</span>
              </div>
            {:else}
              {#each d.addrs as a (a)}
                <span class="addr tabular">{a}</span>
              {:else}
                <span class="addr dim">пути ещё не открыты</span>
              {/each}
            {/each}
          </div>

          <!-- Sparkline -->
          <div class="dc-sub">ИСТОРИЯ ПИНГА (~2 МИН)</div>
          <Sparkline values={session.rttHist[d.peer_id] ?? []} height={58} showStats={true} />
        </div>
      {/each}
    </div>

    <!-- Self Addresses -->
    {#if selfAddrs.length > 0}
      <div class="panel self-card">
        <div class="dc-sub first">НАШИ АДРЕСА (ЧТО ВИДИТ ПИР)</div>
        <div class="self-addrs">
          {#each selfAddrs as a (a)}
            <button
              type="button"
              class="addr-chip tabular"
              title="Нажми, чтобы скопировать адрес"
              onclick={() => session.copyAddress(a)}
            >
              <span>{a}</span>
              <PixelIcon name="copy" size={11} />
            </button>
          {/each}
        </div>
      </div>
    {/if}
  {/if}

  {#if session.showRaw}
    <div class="panel raw-card">
      <div class="dc-sub first">СЫРОЙ JSON ДИАГНОСТИКИ</div>
      <pre class="diag-pre">{session.diagRaw || "нет данных"}</pre>
    </div>
  {/if}
</div>

<style>
  .diag-wrap {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .diag-toolbar {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
  }
  .dt-label-row {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 6px;
  }
  .dt-label-row :global(.label) {
    margin-bottom: 0;
  }
  .dt-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .upd-bar {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    color: var(--text-main);
  }

  /* NAT card */
  .net-card {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }
  .section-head :global(.label) {
    margin-bottom: 0;
  }
  .net-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 10px;
  }
  .net-tile {
    padding: 11px 13px;
    border: 2px solid var(--border-dark);
    background: var(--bg-inset);
    box-shadow: inset 1px 1px 0 #1b202b;
    display: flex;
    flex-direction: column;
    gap: 7px;
    min-width: 0;
  }
  .nt-k {
    font-family: var(--font-pixel);
    font-size: 8px;
    color: var(--text-dim);
  }
  .nt-v {
    display: flex;
    align-items: center;
    min-width: 0;
  }
  .relay-name {
    font-size: 13px;
    font-weight: 600;
    color: var(--diamond);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .nt-sub {
    font-size: 11.5px;
    color: var(--text-sub);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .relay-tip {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 12px;
    border: 2px solid var(--border-dark);
    background: rgba(243, 198, 58, 0.1);
    box-shadow: inset 3px 0 0 var(--gold);
    font-size: 12.5px;
    color: #fae39c;
    line-height: 1.45;
  }
  .relay-tip b {
    color: #fff;
  }

  /* Peer diag cards */
  .peers-diag-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(360px, 1fr));
    gap: 18px;
  }
  .diag-card {
    min-width: 0;
  }
  .dc-head {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    margin-bottom: 14px;
  }
  .dc-title-wrap {
    display: inline-flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }
  .dc-peer-name {
    font-family: var(--font-pixel);
    font-size: 11px;
    color: var(--text-main);
    text-shadow: 2px 2px 0 var(--border-dark);
  }
  .dc-id {
    font-size: 12px;
    color: var(--text-sub);
  }
  .dc-fill {
    flex: 1 1 auto;
  }

  /* 4-tile KPI */
  .kpi-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 8px;
    margin-bottom: 14px;
  }
  .kpi-tile {
    padding: 9px 11px;
    border: 2px solid var(--border-dark);
    background: var(--bg-inset);
    box-shadow: inset 1px 1px 0 #1b202b;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .kpi-k {
    font-size: 11px;
    color: var(--text-dim);
  }
  .kpi-v {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-main);
  }
  .kpi-v.warn {
    color: var(--gold);
  }
  .kpi-v.danger {
    color: #ff8c86;
  }
  .kpi-sub {
    font-size: 11px;
    font-weight: 400;
    color: var(--text-dim);
  }

  .dc-sub {
    font-family: var(--font-pixel);
    font-size: 8px;
    color: var(--text-sub);
    text-shadow: 1px 1px 0 var(--border-dark);
    letter-spacing: 0.8px;
    margin: 14px 0 8px;
  }
  .dc-sub.first {
    margin-top: 0;
  }
  .addr-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .path-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    background: var(--bg-inset);
    border: 2px solid var(--border-dark);
    box-shadow: inset 1px 1px 0 #1b202b;
    padding: 6px 9px;
  }
  .path-row.sel {
    box-shadow:
      inset 3px 0 0 var(--emerald),
      inset -1px -1px 0 var(--border-dark);
    background: #101914;
  }
  .path-sel-dot {
    flex: 0 0 12px;
    text-align: center;
    color: var(--text-dim);
    font-size: 11px;
  }
  .path-sel-dot.on {
    color: var(--emerald-hi);
  }
  .path-addr {
    flex: 1 1 auto;
    min-width: 0;
    color: var(--diamond);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .path-mtu {
    flex: 0 0 auto;
    font-size: 11px;
    color: var(--text-dim);
  }
  .path-rtt {
    flex: 0 0 auto;
    color: var(--text-main);
    font-weight: 600;
    min-width: 48px;
    text-align: right;
  }
  .addr {
    font-size: 12px;
    color: var(--diamond);
    background: var(--bg-inset);
    border: 2px solid var(--border-dark);
    padding: 5px 9px;
    word-break: break-all;
  }
  .addr.dim {
    color: var(--text-dim);
  }

  /* Self addresses */
  .self-addrs {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .addr-chip {
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border: 2px solid var(--border-dark);
    background: var(--bg-inset);
    box-shadow: inset 1px 1px 0 #1b202b;
    color: var(--diamond);
    font-size: 12px;
  }
  .addr-chip:hover {
    background: var(--bg-panel-hi);
    color: #fff;
  }

  /* Raw JSON */
  .diag-pre {
    margin: 0;
    max-height: 320px;
    overflow: auto;
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.45;
    background: var(--bg-inset);
    border: 2px solid var(--border-dark);
    box-shadow: inset 2px 2px 0 #1b202b;
    color: var(--diamond);
    padding: 12px 14px;
    white-space: pre-wrap;
    word-break: break-all;
  }

  @media (max-width: 520px) {
    .peers-diag-grid {
      grid-template-columns: 1fr;
    }
    .kpi-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
