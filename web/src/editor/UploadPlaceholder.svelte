<script>
  import Button from '../ui/Button.svelte'
  import ProgressBar from '../ui/ProgressBar.svelte'
  import { formatSize, formatMbProgress } from '../app/attachments.js'
  import { attachments as t } from '../app/strings/attachments.js'

  // The block that stands in the text while a file uploads (DESIGN 5.24, "Attachments in the editor").
  let {
    name,
    loaded = 0,
    total = 0,
    state = 'uploading',
    maxMb = 25,
    oncancel = undefined,
    onretry = undefined,
    onremove = undefined,
  } = $props()

  let percent = $derived(total > 0 ? Math.round((loaded / total) * 100) : 0)
</script>

{#if state === 'uploading'}
  <div class="block" data-state="uploading">
    <ProgressBar
      label={t.uploadingLabel(name)}
      value={percent}
      text={t.editorUploading(name, formatMbProgress(loaded), formatMbProgress(total))}
    />
    <div class="actions">
      <Button variant="ghost" size="mini" onclick={() => oncancel?.()}>{t.cancelUpload}</Button>
    </div>
  </div>
{:else}
  <div class="block" data-state={state} role="alert">
    <p class="msg">
      {#if state === 'too_large'}
        <strong>{t.tooLargeTitle(name, formatSize(total))}</strong>
        {t.editorTooLargeBody(maxMb)}
      {:else}
        <strong>{t.failedTitle(name)}</strong>
        {t.editorFailedBody}
      {/if}
    </p>
    <div class="actions">
      {#if state === 'failed'}
        <Button variant="secondary" size="mini" onclick={() => onretry?.()}>{t.retry}</Button>
      {/if}
      <Button variant="ghost" size="mini" onclick={() => onremove?.()}>{t.remove}</Button>
    </div>
  </div>
{/if}

<style>
  .block {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    margin: var(--s-4) 0;
    padding: var(--s-3);
    border-radius: var(--r-2);
    background: var(--sunken);
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .block[data-state='failed'],
  .block[data-state='too_large'] {
    background: var(--del-bg);
    color: var(--del-ink);
  }

  .msg {
    margin: 0;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }
</style>
