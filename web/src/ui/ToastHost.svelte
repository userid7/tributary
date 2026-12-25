<script>
  import Toast from './Toast.svelte'
  import { toasts, dismissToast, holdToast } from './toast.svelte.js'
</script>

<div class="host" aria-live="polite" aria-atomic="false">
  {#each toasts as item (item.id)}
    <Toast
      message={item.message}
      action={item.action}
      focus={item.focus}
      onescape={item.onescape}
      onhold={(held) => holdToast(item.id, held)}
      ondismiss={() => dismissToast(item.id)}
    />
  {/each}
</div>

<style>
  .host {
    position: fixed;
    bottom: var(--s-5);
    left: 50%;
    transform: translateX(-50%);
    z-index: 100;
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: var(--s-2);
    width: max-content;
    max-width: calc(100vw - var(--s-6));
  }
</style>
