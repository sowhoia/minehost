<script lang="ts">
  /**
   * Пиксельный спарклайн истории RTT с пороговыми линиями (55 / 110 / 185 мс)
   * и опциональной сводкой мин/сред/макс/джиттер.
   */
  import { rttBarHeight, rttColor, rttStats } from "$lib/format";

  let {
    values,
    height = 56,
    showStats = true,
  }: {
    values: number[];
    height?: number;
    showStats?: boolean;
  } = $props();

  const stats = $derived(rttStats(values));
</script>

<div class="spark-wrap">
  <div class="spark-box" style:height="{height}px">
    <!-- Пороги по шкале 0..250 мс: 55ms = 22%, 110ms = 44%, 185ms = 74% -->
    <span class="thresh t55" title="55 ms — отличный пинг"></span>
    <span class="thresh t110" title="110 ms — граница комфорта"></span>
    <span class="thresh t185" title="185 ms — заметные задержки"></span>

    {#if values.length > 0}
      <div class="bars">
        {#each values as v, i (i)}
          <span
            class="bar"
            title="{v} ms"
            style:height="{rttBarHeight(v)}%"
            style:background={rttColor(v)}
          ></span>
        {/each}
      </div>
    {:else}
      <div class="spark-empty">ожидание замеров пинга…</div>
    {/if}
  </div>

  {#if showStats && stats}
    <div class="spark-stats tabular">
      <span class="st">
        <span class="st-k">мин</span>
        <span class="st-v" style:color={rttColor(stats.min)}>{stats.min} ms</span>
      </span>
      <span class="st">
        <span class="st-k">сред</span>
        <span class="st-v" style:color={rttColor(stats.avg)}>{stats.avg} ms</span>
      </span>
      <span class="st">
        <span class="st-k">макс</span>
        <span class="st-v" style:color={rttColor(stats.max)}>{stats.max} ms</span>
      </span>
      <span class="st">
        <span class="st-k">джиттер</span>
        <span class="st-v dim">±{stats.jitter} ms</span>
      </span>
    </div>
  {/if}
</div>

<style>
  .spark-wrap {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .spark-box {
    position: relative;
    padding: 6px 8px 4px;
    background: var(--bg-inset);
    border: 2px solid var(--border-dark);
    box-shadow:
      inset 2px 2px 0 #1b202b,
      inset -2px -2px 0 var(--border-dark);
    overflow: hidden;
  }
  .thresh {
    position: absolute;
    left: 0;
    right: 0;
    border-top: 1px dashed rgba(148, 157, 174, 0.16);
    pointer-events: none;
    z-index: 0;
  }
  .thresh.t55 {
    bottom: 22%;
    border-top-color: rgba(95, 191, 79, 0.18);
  }
  .thresh.t110 {
    bottom: 44%;
    border-top-color: rgba(243, 198, 58, 0.22);
  }
  .thresh.t185 {
    bottom: 74%;
    border-top-color: rgba(224, 82, 76, 0.24);
  }
  .bars {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: flex-end;
    gap: 2px;
    height: 100%;
    width: 100%;
  }
  .bar {
    flex: 1 1 auto;
    min-width: 2px;
    max-width: 9px;
    image-rendering: pixelated;
    box-shadow: inset 1px 1px 0 rgba(255, 255, 255, 0.2);
  }
  .spark-empty {
    position: relative;
    z-index: 1;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    color: var(--text-dim);
  }
  .spark-stats {
    display: flex;
    flex-wrap: wrap;
    gap: 12px 18px;
    font-size: 12px;
    padding: 0 2px;
  }
  .st {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
  }
  .st-k {
    color: var(--text-dim);
  }
  .st-v {
    font-weight: 600;
    color: var(--text-main);
  }
  .st-v.dim {
    color: var(--text-sub);
  }
</style>
