<script>
  import { onDestroy, onMount, tick, untrack } from 'svelte'
  import Avatar from '../ui/Avatar.svelte'
  import DraftNotice from './DraftNotice.svelte'
  import Button from '../ui/Button.svelte'
  import FileDrop from '../ui/FileDrop.svelte'
  import Icon from '../ui/Icon.svelte'
  import ProgressBar from '../ui/ProgressBar.svelte'
  import InlineQuote from './InlineQuote.svelte'
  import Textarea from '../ui/Textarea.svelte'
  import { bytesToMaxMb, formatMbProgress, formatSize } from '../app/attachments.js'
  import { draftSession } from '../app/draftSession.svelte.js'
  import { askToLeave } from '../app/leave.js'
  import { mentionToken, applyMention } from '../app/mentions.js'
  import { comments as t, inline as it } from '../app/strings/comments.js'

  // The comment box: top level and reply boxes (DESIGN 5.24). `onpost(markdown)` answers
  // { ok, message? }; on ok the box empties, otherwise the text stays and `message` (or the
  // default) shows under the button. Editors and admins pass `attach` ({ spaceKey, pageId, title,
  // maxBytes, onattached(attachment) }) and can attach files: they go to the page through the shared
  // upload queue, which loads with the first file. Without `attach` (a viewer) there is no button.
  // `people` ({ search(query) -> { ok, people }, spaceName }) turns on the @ picker, which loads with
  // the first @ typed. `draftId` ("<page id>:new", or "<page id>:<parent comment id>" for a reply) keeps
  // what is typed as a draft on this device, offered back with Restore and Discard, and asks before
  // the page is left with text in the box (DESIGN 5.6); without it (or without `me`) there are no drafts.
  let {
    label,
    value = $bindable(''),
    me = undefined,
    postLabel = t.post,
    cancelLabel = undefined,
    attach = undefined,
    people = undefined,
    uploads = $bindable([]), // unfinished uploads; the Showcase presets them
    note = $bindable(''),
    autofocus = false,
    placeholder = undefined,
    draftId = undefined,
    quote = undefined, // the text this comment is on (a comment on selected text); the box opens with it
    onclearquote = undefined,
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

  const uid = $props.id()
  const pickerId = `mention-${uid}`
  let Picker = $state(null)
  let Warning = $state(null)
  let token = $state(null) // the @word under the caret
  let found = $state([])
  let pickerStatus = $state('ready')
  let shown = $state(false)
  let active = $state(0)
  let dismissed = $state(-1) // Escape closes the picker for the @ it was on
  let blind = $state([]) // picked people who cannot see the space
  let seq = 0
  let slow

  // What the box held when it opened (a reply starts with the person's @name): only more than that is work to keep.
  const start = untrack(() => value)
  const unsent = () => value.trim() !== '' && value !== start
  const ds = untrack(() => draftId && me?.username)
    ? draftSession({
        user: untrack(() => me.username),
        kind: 'comment',
        id: untrack(() => draftId),
        isDirty: unsent,
        snapshot: () => ({ text: value }),
        same: (d) => d.text === value,
      })
    : null
  let seen = start
  $effect(() => {
    const now = value
    if (now === seen) return
    seen = now
    untrack(() => ds?.mark())
  })
  onDestroy(() => ds?.stop())

  function restore() {
    value = ds.restore().text
    element?.focus()
  }

  // Cancel on a reply box with typed text asks first; the text stays as a draft.
  function cancel() {
    if (ds && unsent()) askToLeave(() => oncancel?.())
    else oncancel?.()
  }

  let open = $derived(Boolean(people && token && shown && token.start !== dismissed))
  let blindNow = $derived(blind.filter((b) => value.toLowerCase().includes(`@${b.username.toLowerCase()}`)))
  let maxMb = $derived(bytesToMaxMb(attach?.maxBytes))

  $effect(() => {
    if (quote) {
      element?.scrollIntoView?.({ block: 'center' })
      element?.focus()
    }
  })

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

  async function search(query) {
    const mine = ++seq
    clearTimeout(slow)
    slow = setTimeout(() => {
      if (mine === seq) {
        pickerStatus = 'loading'
        shown = true
      }
    }, 300)
    const res = await people.search(query)
    if (mine !== seq) return
    clearTimeout(slow)
    found = res.ok ? res.people : []
    pickerStatus = res.ok ? 'ready' : 'error'
    active = 0
    shown = true
  }

  // Looks at the @word under the caret; a new word (or more of it) asks the server again.
  function sync() {
    if (!people || !element) return
    const next = mentionToken(value, element.selectionStart ?? value.length)
    if (!next) {
      token = null
      shown = false
      seq++
      clearTimeout(slow)
      return
    }
    const same = token && token.start === next.start && token.query === next.query
    token = next
    if (same) return
    if (!Picker) import('./MentionPicker.svelte').then((m) => (Picker = m.default))
    search(next.query)
  }

  async function choose(person) {
    const done = applyMention(value, token, person.username)
    value = done.text
    if (!person.can_see && !blind.some((b) => b.username === person.username)) {
      blind = [...blind, { username: person.username, display_name: person.display_name }]
      if (!Warning) import('./MentionWarning.svelte').then((m) => (Warning = m.default))
    }
    token = null
    shown = false
    seq++
    await tick()
    element.focus()
    element.setSelectionRange(done.caret, done.caret)
  }

  onDestroy(() => {
    clearTimeout(slow)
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
      element?.focus()
      return
    }
    emptyError = ''
    busy = true
    const res = await onpost?.(value)
    busy = false
    if (res?.ok) {
      value = ''
      ds?.clear()
    }
    else failed = res?.message || t.postFailed
  }

  function onkeydown(event) {
    if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
      event.preventDefault()
      post()
    } else if (open) {
      const rows = found.length
      if ((event.key === 'ArrowDown' || event.key === 'ArrowUp') && rows) {
        event.preventDefault()
        active = (active + (event.key === 'ArrowDown' ? 1 : -1) + rows) % rows
      } else if ((event.key === 'Enter' || event.key === 'Tab') && rows) {
        event.preventDefault()
        choose(found[active])
      } else if (event.key === 'Escape') {
        event.preventDefault()
        event.stopPropagation()
        dismissed = token.start
      }
    }
  }
</script>

{#snippet hint()}
  {t.hint}
  {#if attach}<span class="keys-only">{t.hintDrop}</span>{/if}
  <span class="keys-only">{t.hintKeys}</span>
{/snippet}

<div class="composer">
  <span class="face"><Avatar name={me?.display_name ?? ''} size={30} decorative /></span>
  <div class="col">
    {#if ds?.offered}<DraftNotice at={ds.offered.savedAt} onrestore={restore} ondiscard={() => ds.discard()} />{/if}
    {#if quote}
      <InlineQuote text={quote} caption={it.commentingOn}>
        <span class="remove"><Button variant="ghost" size="mini" onclick={onclearquote}>{it.removeQuote}</Button></span>
      </InlineQuote>
    {/if}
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
        {placeholder}
        bind:value
        bind:element
        {hint}
        error={emptyError || undefined}
        readonly={busy}
        oninput={() => {
          emptyError = ''
          sync()
        }}
        onkeyup={sync}
        onclick={sync}
        {onkeydown}
        activedescendant={open && found.length ? `${pickerId}-${active}` : undefined}
        controls={open && found.length ? pickerId : undefined}
      />
      {#if open && Picker}
        <Picker
          id={pickerId}
          query={token.query}
          people={found}
          status={pickerStatus}
          {active}
          spaceName={people.spaceName}
          onpick={choose}
        />
      {/if}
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
    {#if blindNow.length > 0 && Warning}
      <Warning people={blindNow} spaceName={people?.spaceName ?? ''} context="comment" />
    {/if}
    {#if note}<p class="note" role="status">{note}</p>{/if}
    <div class="actions">
      {#if attach}
        <input bind:this={fileInput} type="file" multiple hidden onchange={pick} />
        <Button variant="ghost" onclick={() => fileInput.click()}><Icon name="paperclip" />{t.attachFile}</Button>
      {/if}
      <Button variant="secondary" loading={busy} onclick={post}>{busy ? t.posting : postLabel}</Button>
      {#if cancelLabel}
        <Button variant="ghost" disabled={busy} onclick={cancel}>{cancelLabel}</Button>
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
    justify-content: flex-end;
    gap: var(--s-2);
  }

  /* The field is full width on a phone (DESIGN 7.1 P6). */
  @media (max-width: 1023px) {
    .face {
      display: none;
    }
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

  .remove {
    align-self: flex-start;
    margin-left: calc(var(--s-2) * -1);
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
