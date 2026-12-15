<script>
  import Button from '../ui/Button.svelte'
  import { connect as t, clientName } from '../app/strings/connect.js'

  // state: 'waiting' | 'connected' | 'slow' | 'failed' | 'revoked'. `failed` can sit on top of waiting or slow.
  // The box is a live region, so a screen reader hears the change from waiting to connected.
  let { state, keyName, client = undefined, failed = false, onrestart = undefined } = $props()
</script>

<div class="box" data-state={state} role="status">
  {#if state === 'connected'}
    <p class="line">{client ? t.connected(clientName(client)) : t.connectedUnknown}</p>
  {:else if state === 'revoked'}
    <p class="line"><strong>{t.revokedTitle}</strong> {t.revoked}</p>
    <div><Button onclick={onrestart}>{t.startAgain}</Button></div>
  {:else}
    {#if state === 'slow'}
      <p class="line"><strong>{t.slowTitle}</strong> {t.slow}</p>
      <ol class="causes">
        {#each t.causes as [cause, fix] (cause)}
          <li><strong>{cause}</strong> {fix}</li>
        {/each}
      </ol>
    {:else}
      <p class="line">{t.waiting(keyName)}</p>
    {/if}
    {#if failed}
      <p class="line fail"><strong>{t.failedTitle}</strong> {t.failed}</p>
    {/if}
  {/if}
</div>

<style>
  .box {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding: var(--s-3);
    border-radius: var(--r-2);
    border: 1px solid var(--line);
    background: var(--sunken);
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .box[data-state='connected'] {
    background: var(--add-bg);
    border-color: var(--add-line);
    color: var(--add-ink);
  }

  .box[data-state='slow'] {
    background: var(--accent-tint);
    border-color: var(--accent-line);
    color: var(--accent-ink);
  }

  .box[data-state='revoked'] {
    background: var(--del-bg);
    border-color: var(--del-line);
    color: var(--del-ink);
  }

  .line,
  .causes {
    margin: 0;
  }

  .causes {
    padding-left: var(--s-4);
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .fail {
    padding: var(--s-2) var(--s-3);
    border-radius: var(--r-2);
    background: var(--del-bg);
    color: var(--del-ink);
  }
</style>
