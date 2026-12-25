<script>
  import { onDestroy, tick } from 'svelte'
  import Avatar from '../ui/Avatar.svelte'
  import Button from '../ui/Button.svelte'
  import Textarea from '../ui/Textarea.svelte'
  import InlineConfirm from '../ui/InlineConfirm.svelte'
  import AgentMarker from './AgentMarker.svelte'
  import InlineQuote from './InlineQuote.svelte'
  import DraftNotice from './DraftNotice.svelte'
  import { draftSession } from '../app/draftSession.svelte.js'
  import { askToLeave } from '../app/leave.js'
  import { relativeTime, exactTime } from '../app/time.js'
  import { markMentions } from '../app/mentions.js'
  import { comments as t, inline as it } from '../app/strings/comments.js'

  // One comment (DESIGN 5.24). `onsave(markdown)` and `ondelete()` answer { ok, message? }, so the
  // item keeps its own editing, saving, failed and confirm states.
  let {
    comment,
    me = undefined,
    isSpaceAdmin = false,
    hasReplies = false,
    highlighted = false,
    draftBase = undefined,
    // A comment on selected text: `comment.anchor` {quote, prefix, suffix}. `missing`: its text is gone from the
    // page. `resolvable`: this person may resolve it (editors; its author is always allowed). `onshow()` scrolls
    // to its mark; `onresolve(resolved)` answers { ok, message? }.
    missing = false,
    resolvable = false,
    onshow = undefined,
    onresolve = undefined,
    onreply = undefined,
    onsave = undefined,
    ondelete = undefined,
  } = $props()

  let isMine = $derived(Boolean(me && comment.author && comment.author.id === me.id))
  let canEdit = $derived(isMine)
  let canDelete = $derived(isMine || isSpaceAdmin)
  let name = $derived(comment.author?.display_name ?? '')

  let editing = $state(false)
  let draft = $state('')
  let saving = $state(false)
  let saveError = $state('')
  let confirming = $state(false)
  let deleting = $state(false)
  let deleteError = $state('')
  let body = $state(null)
  let row = $state(null)
  let field = $state(null)
  let resolving = $state(false)
  let resolveError = $state('')
  let canResolve = $derived(Boolean(comment.anchor && onresolve && (resolvable || isMine)))

  // The thread leaves this list when it is resolved (or reopened), taking the focused button with it: focus
  // goes to the next thread's first control, or to the Comments heading when there is none (DESIGN 5.24).
  async function toggleResolve(event) {
    const item = event.target.closest('li.thread')
    const next = item?.nextElementSibling
    const heading = item?.closest('section')?.querySelector('h2')
    resolving = true
    resolveError = ''
    const res = await onresolve(!comment.resolved_at)
    resolving = false
    if (!res?.ok) return (resolveError = res?.message ?? '')
    await tick()
    ;(next?.isConnected ? next.querySelector('button, a[href]') : heading)?.focus()
  }

  $effect(() => {
    comment.html
    markMentions(body, me?.username)
  })

  // An edit in progress is kept as a draft on this device ("<page id>:edit-<comment id>") and asks
  // before the page is left (DESIGN 5.6).
  let ds = $state.raw(null)
  const changed = () => draft !== (comment.markdown ?? '')

  async function startEdit() {
    draft = comment.markdown ?? ''
    saveError = ''
    editing = true
    ds?.stop()
    ds = me?.username && draftBase
      ? draftSession({
          user: me.username,
          kind: 'comment',
          id: `${draftBase}:edit-${comment.id}`,
          isDirty: () => editing && changed(),
          snapshot: () => ({ text: draft }),
          same: (d) => d.text === draft,
        })
      : null
    await tick()
    field?.focus()
  }

  function closeEdit() {
    editing = false
    ds?.stop()
    ds = null
    // Focus goes back to the comment that changed, not to <body>.
    tick().then(() => row?.focus())
  }

  // Cancel with a changed text asks first; the text stays as a draft.
  function cancelEdit() {
    if (ds && changed()) askToLeave(closeEdit)
    else closeEdit()
  }

  onDestroy(() => ds?.stop())

  async function save() {
    if (saving) return
    if (!changed()) return closeEdit() // nothing to save, so the comment is not marked "Edited"
    if (!draft.trim()) {
      saveError = t.emptyError
      field?.focus()
      return
    }
    saving = true
    saveError = ''
    const res = await onsave?.(draft)
    saving = false
    if (res?.ok) {
      ds?.done()
      ds = null
      closeEdit()
    }
    else saveError = res?.message || t.saveFailed
  }

  function onkeydown(event) {
    if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
      event.preventDefault()
      save()
    }
  }

  async function remove() {
    deleting = true
    deleteError = ''
    const res = await ondelete?.()
    deleting = false
    if (res?.ok) confirming = false
    else deleteError = res?.message || t.deleteFailed
  }

  let confirmMessage = $derived(
    isMine ? (hasReplies ? t.confirmOwnWithReplies : t.confirmOwn) : t.confirmAdmin(name),
  )
</script>

{#if comment.deleted}
  <div class="item" id={`comment-${comment.id}`} data-deleted="true">
    <span class="ghost-avatar" aria-hidden="true"></span>
    <p class="gone">{t.deleted}</p>
  </div>
{:else}
  <div class="item" bind:this={row} id={`comment-${comment.id}`} tabindex="-1" data-highlighted={highlighted ? 'true' : undefined}>
    <Avatar {name} size={30} decorative />
    <div class="main">
      <p class="head">
        <span class="who">{name}</span>
        {#if comment.via}<AgentMarker keyName={comment.via} owner={name} isMe={isMine} />{/if}
        <span aria-hidden="true">·</span>
        <time datetime={new Date(comment.created_at * 1000).toISOString()} title={exactTime(comment.created_at)}>
          <span class="time-screen">{relativeTime(comment.created_at)}</span><span class="time-print">{exactTime(comment.created_at)}</span>
        </time>
        {#if comment.edited_at}
          <span aria-hidden="true">·</span>
          <span title={exactTime(comment.edited_at)}>{t.edited}</span>
        {/if}
      </p>

      {#if comment.anchor}
        <InlineQuote text={comment.anchor.quote} />
        {#if missing}<p class="changed">{it.changed}</p>{/if}
      {/if}

      {#if editing}
        <div class="edit">
          {#if ds?.offered}
            <DraftNotice at={ds.offered.savedAt} onrestore={() => (draft = ds.restore().text)} ondiscard={() => ds.discard()} />
          {/if}
          <Textarea label={t.editOwn} bind:value={draft} bind:element={field} {onkeydown} oninput={() => ds?.mark()} readonly={saving} error={saveError || undefined} />
          <div class="actions">
            <Button variant="secondary" size="mini" loading={saving} onclick={save}>{saving ? t.saving : t.save}</Button>
            <Button variant="ghost" size="mini" disabled={saving} onclick={cancelEdit}>{t.cancel}</Button>
          </div>
        </div>
      {:else}
        <div class="content body" bind:this={body}>{@html comment.html}</div>
        <div class="actions">
          <Button variant="ghost" size="mini" onclick={() => onreply?.(comment)}>{t.reply}<span class="sr">{t.replyFor(name)}</span></Button>
          {#if comment.anchor && !missing && !comment.resolved_at && onshow}
            <Button variant="ghost" size="mini" onclick={onshow}>{it.showInPage}</Button>
          {/if}
          {#if canResolve}
            <Button variant="ghost" size="mini" loading={resolving} onclick={toggleResolve}>{comment.resolved_at ? it.reopen : it.resolve}<span class="sr">{it.resolveFor}</span></Button>
          {/if}
          {#if canEdit}
            <Button variant="ghost" size="mini" onclick={startEdit}>{t.edit}<span class="sr">{t.editFor}</span></Button>
          {/if}
          {#if canDelete}
            <Button variant="ghost" size="mini" onclick={() => (confirming = true)}>{t.delete}<span class="sr">{t.deleteFor(isMine, name)}</span></Button>
          {/if}
        </div>
      {/if}

      {#if resolveError}<p class="error" role="alert">{resolveError}</p>{/if}

      {#if confirming}
        <InlineConfirm
          message={confirmMessage}
          confirmLabel={deleting ? t.saving : t.confirmDelete}
          cancelLabel={t.cancel}
          onConfirm={remove}
          onCancel={() => (confirming = false)}
        />
        {#if deleteError}<p class="error" role="alert">{deleteError}</p>{/if}
      {/if}
    </div>
  </div>
{/if}

<style>
  .item {
    display: flex;
    gap: var(--s-3);
    padding: var(--s-2) var(--s-2);
    border-radius: var(--r-2);
  }

  .item:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .changed {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .item[data-highlighted='true'] {
    background: var(--sel-bg);
  }

  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .who {
    font-weight: 600;
    color: var(--ink);
  }

  .body {
    font-size: var(--t-body);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-1);
    margin-left: calc(var(--s-2) * -1);
  }

  .edit {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .edit .actions {
    margin-left: 0;
  }

  /* "Edit" is a short word: the button alone is 43 px wide on touch. */
  @media (pointer: coarse) {
    .actions > :global(button) {
      min-width: var(--touch-target);
    }
  }

  .ghost-avatar {
    flex-shrink: 0;
    width: var(--avatar-md);
    height: var(--avatar-md);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .gone {
    margin: 0;
    align-self: center;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink-muted);
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .error {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--del-ink);
  }
</style>
