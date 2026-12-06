<script lang="ts">
  /** Шкала качества связи: 4 столбика, залитых до `level`. */
  import { IDLE_BAR } from "$lib/format";

  let {
    level,
    col,
    title = "",
  }: {
    level: number;
    col: string;
    title?: string;
  } = $props();
</script>

<div
  class="sig"
  role="img"
  aria-label={title || `Качество связи: ${level} из 4`}
  {title}
>
  {#each [1, 2, 3, 4] as n (n)}
    <span
      class="bar"
      class:lit={n <= level}
      style:height="{5 + n * 4}px"
      style:background={n <= level ? col : IDLE_BAR}
    ></span>
  {/each}
</div>
