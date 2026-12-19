<script>
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import InlineConfirm from '../ui/InlineConfirm.svelte'
  import ProgressBar from '../ui/ProgressBar.svelte'
  import { relativeTime, exactTime } from '../app/time.js'
  import {
    fileName,
    fileHref,
    uploaderName,
    fileExtension,
    isImageAttachment,
    formatSize,
    formatMbProgress,
  } from '../app/attachments.js'
  import { attachments as t } from '../app/strings/attachments.js'

  let {
    files = [],
    uploads = [],
    canManage = false,
    maxMb = 25,
    confirming = $bindable(null),
    trashingId = null,
    agentMarker = undefined,
    onpreview = undefined,
    ontrash = undefined,
    oncancel = undefined,
    onretry = undefined,
    ondismiss = undefined,
  } = $props()

  function pct(upload) {
    if (!upload.total || upload.total <= 0) return 0
    return Math.round((upload.loaded / upload.total) * 100)
  }

  function handleFileClick(event, file) {
    if (!isImageAttachment(file) || !onpreview) return
    event.preventDefault()
    onpreview(file)
  }
</script>

{#if uploads.length > 0 || files.length > 0}
  <ul class="list" aria-label={t.heading}>
    {#each uploads as upload (upload.id)}
      {#if upload.state === 'uploading'}
        <li class="row upload-row">
          <span class="ext-tile" aria-hidden="true">{fileExtension(upload.name)}</span>
          <div class="info">
            <span class="upload-name">{upload.name}</span>
            <ProgressBar
              label={t.uploadingLabel(upload.name)}
              value={pct(upload)}
              text={t.uploadingProgress(formatMbProgress(upload.loaded), formatMbProgress(upload.total))}
            />
          </div>
          <div class="actions">
            <Button variant="ghost" size="mini" onclick={() => oncancel?.(upload.id)}>
              {t.cancelUpload}
            </Button>
          </div>
        </li>
      {:else}
        <li class="row error-row" role="alert">
          <span class="warn-tile" aria-hidden="true">
            <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter">
              <path d="M8 2L14.5 13.5H1.5L8 2Z" />
              <path d="M8 6.5V9.5" />
              <path d="M8 11.5V11.8" />
            </svg>
          </span>
          <div class="info">
            <p class="err-msg">
              {#if upload.state === 'too_large'}
                <strong>{t.tooLargeTitle(upload.name, formatSize(upload.total))}</strong>
                {t.tooLargeBody(maxMb)}
              {:else}
                <strong>{t.failedTitle(upload.name)}</strong>
                {t.failedBody}
              {/if}
            </p>
          </div>
          <div class="actions">
            {#if upload.state === 'failed'}
              <Button variant="secondary" size="mini" onclick={() => onretry?.(upload.id)}>
                {t.retry}
              </Button>
            {/if}
            <Button variant="ghost" size="mini" onclick={() => ondismiss?.(upload.id)}>
              {t.dismiss}
            </Button>
          </div>
        </li>
      {/if}
    {/each}

    {#each files as file (file.id)}
      {@const name = fileName(file)}
      {@const href = fileHref(file)}
      {@const uploader = uploaderName(file)}
      {@const image = isImageAttachment(file)}
      <li class="row-wrap">
        <div class="row">
          <span class="ext-tile" aria-hidden="true">{fileExtension(name)}</span>
          <div class="info">
            <a class="file-link" {href} onclick={(e) => handleFileClick(e, file)}>
              {name}
            </a>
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
          </div>
          <div class="actions">
            {#if image && onpreview}
              <Button variant="ghost" size="mini" onclick={() => onpreview(file)}>
                {t.preview}<span class="sr"> {name}</span>
              </Button>
            {/if}
            {#if canManage}
              <IconButton
                icon="trash"
                size={14}
                label={t.trashLabel(name)}
                disabled={trashingId === file.id}
                onclick={() => (confirming = file.id)}
              />
            {/if}
          </div>
        </div>
        {#if canManage && confirming === file.id}
          <div class="confirm-strip">
            <InlineConfirm
              message={t.confirmTrash(name)}
              confirmLabel={t.confirmTrashButton}
              cancelLabel={t.cancel}
              onConfirm={() => {
                confirming = null
                ontrash?.(file)
              }}
              onCancel={() => (confirming = null)}
            />
          </div>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    background: var(--surface);
    overflow: hidden;
  }

  .list > li + li {
    border-top: 1px solid var(--line);
  }

  .row-wrap {
    display: flex;
    flex-direction: column;
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    padding: var(--s-3);
  }

  .ext-tile,
  .warn-tile {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: calc(var(--s-5) + var(--s-4));
    height: calc(var(--s-5) + var(--s-4));
    border-radius: var(--r-1);
    flex-shrink: 0;
  }

  .ext-tile {
    background: var(--sunken);
    color: var(--ink-muted);
    font-family: var(--font-mono);
    font-size: var(--t-small);
    font-weight: 600;
  }

  .warn-tile {
    background: var(--del-bg);
    color: var(--del-ink);
  }

  .info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .file-link {
    align-self: flex-start;
    color: var(--action);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 500;
    text-decoration: none;
    overflow-wrap: anywhere;
    border-radius: var(--r-1);
  }

  .file-link:hover {
    color: var(--action-hover);
    text-decoration: underline;
  }

  .file-link:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .upload-name {
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 500;
    color: var(--ink);
    overflow-wrap: anywhere;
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

  .err-msg {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--del-ink);
  }

  .actions {
    display: flex;
    align-items: center;
    gap: var(--s-1);
    flex-shrink: 0;
  }

  .confirm-strip {
    border-top: 1px solid var(--line);
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  @media (max-width: 639px) {
    .row {
      flex-wrap: wrap;
      align-items: flex-start;
    }

    .actions {
      width: 100%;
      justify-content: flex-start;
      padding-left: calc(var(--s-5) + var(--s-4) + var(--s-3));
    }
  }
</style>
