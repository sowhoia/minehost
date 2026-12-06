<script lang="ts">
  /** Стек всплывающих уведомлений в правом нижнем углу экрана. */
  import PixelIcon, { type IconName } from "./PixelIcon.svelte";
  import { session } from "$lib/session.svelte";
  import type { ToastKind } from "$lib/types";

  function iconFor(kind: ToastKind): IconName {
    switch (kind) {
      case "success":
        return "check";
      case "warn":
      case "error":
        return "warning";
      default:
        return "bell";
    }
  }
</script>

{#if session.toasts.length > 0}
  <div class="toast-stack" role="status" aria-live="polite">
    {#each session.toasts as t (t.id)}
      <div class="toast {t.kind}">
        <span class="t-accent" aria-hidden="true"></span>
        <span class="t-icon">
          <PixelIcon name={iconFor(t.kind)} size={14} />
        </span>
        <span class="t-text">{t.text}</span>
        <button
          type="button"
          class="t-close"
          aria-label="Закрыть уведомление"
          onclick={() => session.dismissToast(t.id)}
        >
          ✕
        </button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .toast-stack {
    position: fixed;
    right: 20px;
    bottom: 20px;
    z-index: 200;
    pointer-events: none;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 8px;
    max-width: 340px;
  }
  .toast {
    pointer-events: auto;
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px 10px 14px;
    border: 2px solid var(--border-dark);
    background: var(--bg-panel-hi);
    box-shadow:
      inset 2px 2px 0 var(--bevel-hi),
      inset -2px -2px 0 var(--bevel-lo),
      0 8px 22px rgba(0, 0, 0, 0.55);
    color: var(--text-main);
    font-size: 12.5px;
    line-height: 1.35;
    animation: mh-toast-in 160ms ease both;
  }
  .t-accent {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 3px;
    background: var(--diamond);
  }
  .toast.success .t-accent {
    background: var(--emerald);
  }
  .toast.warn .t-accent {
    background: var(--gold);
  }
  .toast.error .t-accent {
    background: var(--redstone);
  }
  .t-icon {
    display: inline-flex;
    align-items: center;
    color: var(--diamond);
    flex-shrink: 0;
  }
  .toast.success .t-icon {
    color: var(--emerald-hi);
  }
  .toast.warn .t-icon {
    color: var(--gold);
  }
  .toast.error .t-icon {
    color: var(--redstone);
  }
  .t-text {
    flex: 1 1 auto;
    min-width: 0;
    word-break: break-word;
  }
  .t-close {
    flex: 0 0 auto;
    cursor: pointer;
    background: transparent;
    border: none;
    padding: 2px 4px;
    color: var(--text-dim);
    font-size: 11px;
    line-height: 1;
  }
  .t-close:hover {
    color: var(--text-main);
  }
</style>
