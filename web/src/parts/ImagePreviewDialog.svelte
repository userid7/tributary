<script>
  import Dialog from '../ui/Dialog.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import { relativeTime, exactTime } from '../app/time.js'
  import { fileName, fileHref, uploaderName, formatSize } from '../app/attachments.js'
  import { attachments as t } from '../app/strings/attachments.js'

  let {
    file = null,
    open = $bindable(false),
    agentMarker = undefined,
    ondownload = undefined,
  } = $props()

  let loadError = $state(false)

  let name = $derived(fileName(file))
  let href = $derived(fileHref(file))
  let uploader = $derived(uploaderName(file))

  $effect(() => {
    file
    open
    loadError = false
  })
</script>

<div class="preview-dialog">
  <Dialog bind:open title={name} closeLabel={t.close}>
    {#if file}
      {#if loadError}
        <ErrorState cause={t.previewError} />
      {:else}
        <div class="frame">
          <img
            class="image"
            src={href}
            alt={name}
            onerror={() => (loadError = true)}
          />
        </div>
      {/if}
      <div class="meta">
        <span class="size">{formatSize(file.size)}</span>
        {#if uploader}
          <span aria-hidden="true">·</span>
          <span class="uploader">
            {uploader}{#if file.via && agentMarker}{@render agentMarker(file)}{/if}
          </span>
        {/if}
        {#if file.created_at}
          <span aria-hidden="true">·</span>
          <time datetime={new Date(file.created_at * 1000).toISOString()} title={exactTime(file.created_at)}>
            {relativeTime(file.created_at)}
          </time>
        {/if}
      </div>
    {/if}
    {#snippet footer()}
      {#if file}
        <a
          class="download"
          {href}
          download={name}
          onclick={() => ondownload?.(file)}
        >
          {t.download}
        </a>
      {/if}
    {/snippet}
  </Dialog>
</div>

<style>
  .preview-dialog :global(.dialog) {
    max-width: calc(var(--content-max) - var(--s-8) - var(--s-4));
  }

  .preview-dialog :global(.title) {
    font-family: var(--font-mono);
    overflow-wrap: anywhere;
  }

  .frame {
    display: flex;
    justify-content: center;
    background: var(--sunken);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    overflow: hidden;
  }

  .image {
    display: block;
    width: 100%;
    max-height: 60vh;
    object-fit: contain;
  }

  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .size {
    font-family: var(--font-mono);
  }

  .uploader {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
  }

  .download {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: var(--btn-h);
    padding: 0 var(--s-3);
    border-radius: var(--r-2);
    border: 1px solid var(--line-strong);
    background: var(--surface);
    color: var(--ink);
    font-family: var(--font-sans);
    font-size: var(--t-ui);
    line-height: 1;
    font-weight: 600;
    text-decoration: none;
    transition: background-color var(--motion-fast);
  }

  .download:hover {
    background: var(--hover);
  }

  .download:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  @media (pointer: coarse) {
    .download {
      min-height: var(--touch-target);
    }
  }
</style>
