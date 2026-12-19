<script>
  import { onDestroy, onMount } from 'svelte'
  import Avatar from '../ui/Avatar.svelte'
  import Button from '../ui/Button.svelte'
  import FileDrop from '../ui/FileDrop.svelte'
  import Icon from '../ui/Icon.svelte'
  import ProgressBar from '../ui/ProgressBar.svelte'
  import Textarea from '../ui/Textarea.svelte'
  import { bytesToMaxMb, formatMbProgress, formatSize } from '../app/attachments.js'
  import { comments as t } from '../app/strings/comments.js'

  // The comment box: top level and reply boxes (DESIGN 5.24). `onpost(markdown)` answers
  // { ok, message? }; on ok the box empties, otherwise the text stays and `message` (or the
  // default) shows under the button. Editors and admins pass `attach` ({ spaceKey, pageId, title,
  // maxBytes, onattached(attachment) }) and can attach files: they go to the page through the shared
  // upload queue, which loads with the first file. Without `attach` (a viewer) there is no button.
  let {
    label,
    value = $bindable(''),
    me = undefined,
    postLabel = t.post,
    cancelLabel = undefined,
    attach = undefined,
    uploads = $bindable([]), // unfinished uploads; the Showcase presets them
    note = $bindable(''),
    autofocus = false,
    onpost = undefined,
    oncancel = undefined,
  } = $props()

  let busy = $state(false)
  let emptyError = $state('')
  let failed = $state('')
  let element = $state(undefined)
  let fileInput = $state(null)
  let dragActive = $state(false)
  let queue = null
  const watching = new Map()

  let maxMb = $derived(bytesToMaxMb(attach?.maxBytes))

  onMount(() => {
    if (autofocus) {
      element?.focus()
      element?.setSelectionRange(element.value.length, element.value.length)
    }
  })

  function appendLink(att) {
    const name = att.filename.replace(/[[\]]/g, '\\$&')
    value = `${value && !/\s$/.test(value) ? `${value}\n` : value}[${name}](${att.url})`
    note = t.attached(att.filename)
    attach?.onattached?.(att)
  }

  function follow(id) {
    watching.set(
      id,
      queue.subscribeUpload(id, (snap) => {
        if (snap.state === 'uploading' || snap.state === 'too_large' || snap.state === 'failed') {
          uploads = uploads.some((u) => u.id === id) ? uploads.map((u) => (u.id === id ? snap : u)) : [...uploads, snap]
          return
        }
        uploads = uploads.filter((u) => u.id !== id)
        watching.get(id)?.()
        watching.delete(id)
        if (snap.state === 'done' && snap.attachment) appendLink(snap.attachment)
      }),
    )
  }

  async function receive(files) {
    if (!attach || files.length === 0) return
    queue ??= await import('../app/uploads.svelte.js')
    note = ''
    failed = ''
    for (const snap of queue.enqueueFiles(attach.spaceKey, attach.pageId, files, { maxBytes: attach.maxBytes })) follow(snap.id)
  }

  function pick(event) {
    const files = Array.from(event.currentTarget.files ?? [])
    event.currentTarget.value = ''
    receive(files)
  }

  function dismiss(id) {
    queue?.dismissUpload(id)
    watching.get(id)?.()
    watching.delete(id)
    uploads = uploads.filter((u) => u.id !== id)
  }

  onDestroy(() => {
    for (const stop of watching.values()) stop()
  })

  async function post() {
    if (busy) return
    failed = ''
    const waiting = uploads.find((u) => u.state === 'uploading')
    if (waiting) {
      failed = t.waitForUpload(waiting.name)
      return
    }
    if (!value.trim()) {
      emptyError = t.emptyError
      return
    }
    emptyError = ''
    busy = true
    const res = await onpost?.(value)
    busy = false
    if (res?.ok) value = ''
    else failed = res?.message || t.postFailed
  }

  function onkeydown(event) {
    if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
      event.preventDefault()
      post()
    }
  }
</script>

<div class="composer">
  <Avatar name={me?.display_name ?? ''} size={30} decorative />
  <div class="col">
    <FileDrop
      label={t.dropTitle(attach?.title ?? '')}
      hint={t.dropHint(maxMb)}
      variant="overlay"
      disabled={!attach}
      bind:active={dragActive}
      onfiles={receive}
      ondisabledrop={() => (note = t.viewerDrop)}
    >
      <Textarea
        {label}
        bind:value
        bind:element
        hint={attach ? t.hint : t.hintViewer}
        error={emptyError || undefined}
        readonly={busy}
        oninput={() => (emptyError = '')}
        {onkeydown}
      />
    </FileDrop>
    {#each uploads as upload (upload.id)}
      {#if upload.state === 'uploading'}
        <div class="upload">
          <ProgressBar
            label={t.uploading(upload.name, formatMbProgress(upload.loaded), formatMbProgress(upload.total))}
            value={upload.total ? (upload.loaded / upload.total) * 100 : 0}
            text={t.uploading(upload.name, formatMbProgress(upload.loaded), formatMbProgress(upload.total))}
          />
          <Button variant="ghost" size="mini" onclick={() => (queue?.cancelUpload(upload.id), (uploads = uploads.filter((u) => u.id !== upload.id)))}>{t.cancelUpload}</Button>
        </div>
      {:else}
        <div class="upload problem" role="alert">
          <p class="problem-text">
            {#if upload.state === 'too_large'}
              <strong>{t.tooLarge(upload.name, formatSize(upload.total))}</strong> {t.tooLargeBody(maxMb)}
            {:else}
              <strong>{t.uploadFailed(upload.name)}</strong> {t.uploadFailedBody}
            {/if}
          </p>
          <span class="problem-actions">
            {#if upload.state === 'failed'}
              <Button variant="secondary" size="mini" onclick={() => queue?.retryUpload(upload.id)}>{t.uploadRetry}</Button>
            {/if}
            <Button variant="ghost" size="mini" onclick={() => dismiss(upload.id)}>{t.dismiss}</Button>
          </span>
        </div>
      {/if}
    {/each}
    {#if note}<p class="note" role="status">{note}</p>{/if}
    <div class="actions">
      {#if attach}
        <input bind:this={fileInput} type="file" multiple hidden onchange={pick} />
        <Button variant="ghost" onclick={() => fileInput.click()}><Icon name="paperclip" />{t.attachFile}</Button>
      {/if}
      <Button variant="secondary" loading={busy} onclick={post}>{busy ? t.posting : postLabel}</Button>
      {#if cancelLabel}
        <Button variant="ghost" disabled={busy} onclick={() => oncancel?.()}>{cancelLabel}</Button>
      {/if}
    </div>
    {#if failed}<p class="failed" role="alert">{failed}</p>{/if}
  </div>
</div>

<style>
  .composer {
    display: flex;
    gap: var(--s-3);
  }

  .col {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }

  .upload {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
  }

  .upload > :global(:first-child) {
    flex: 1;
    min-width: var(--menu-min-w);
  }

  .problem {
    padding: var(--s-3);
    background: var(--del-bg);
    border-radius: var(--r-2);
  }

  .problem-text {
    flex: 1;
    min-width: var(--menu-min-w);
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--del-ink);
  }

  .problem-actions {
    display: flex;
    gap: var(--s-1);
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .failed {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--del-ink);
  }
</style>
