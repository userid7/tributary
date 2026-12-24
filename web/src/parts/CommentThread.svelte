<script>
  import Button from '../ui/Button.svelte'
  import CommentItem from './CommentItem.svelte'
  import CommentComposer from './CommentComposer.svelte'
  import { comments as t } from '../app/strings/comments.js'

  // A top comment and its replies, one level deep (DESIGN 5.24). The reply box lives here; the
  // callbacks take the comment they are about and answer { ok, message? }.
  let {
    thread,
    me = undefined,
    isSpaceAdmin = false,
    highlight = null,
    attach = undefined,
    people = undefined,
    warning = null,
    draftBase = undefined,
    missing = false,
    resolvable = false,
    onshow = undefined,
    onresolve = undefined,
    onpost = undefined,
    onsave = undefined,
    ondelete = undefined,
  } = $props()

  let replying = $state(null) // { label, text }
  let text = $state('')

  let replies = $derived(thread.replies ?? [])

  // A reply on a reply answers in the same thread and starts with the person's @name.
  function openReply(target) {
    const isReply = target.parent_id !== null && target.parent_id !== undefined
    const label = target.deleted ? t.replyInThread : t.replyBoxLabel(target.author?.display_name ?? '')
    const prefill = isReply && target.author ? `@${target.author.username} ` : ''
    if (!replying || !text.trim()) text = prefill
    replying = { label }
  }

  async function post(markdown) {
    const res = await onpost?.(thread.id, markdown)
    if (res?.ok) replying = null
    return res
  }
</script>

<li class="thread">
  <CommentItem
    comment={thread}
    {me}
    {isSpaceAdmin}
    hasReplies={replies.length > 0}
    {draftBase}
    highlighted={highlight === thread.id}
    {missing}
    {resolvable}
    onshow={() => onshow?.(thread.id)}
    onresolve={onresolve ? (resolved) => onresolve(thread, resolved) : undefined}
    onreply={openReply}
    onsave={(markdown) => onsave?.(thread, markdown)}
    ondelete={() => ondelete?.(thread)}
  />
  {#if replies.length > 0 || replying || thread.deleted}
    <div class="replies">
      {#each replies as reply (reply.id)}
        <CommentItem
          comment={reply}
          {me}
          {isSpaceAdmin}
          {draftBase}
          highlighted={highlight === reply.id}
          onreply={openReply}
          onsave={(markdown) => onsave?.(reply, markdown)}
          ondelete={() => ondelete?.(reply)}
        />
      {/each}
      {#if replying}
        <CommentComposer
          label={replying.label}
          bind:value={text}
          {me}
          {attach}
          {people}
          draftId={draftBase ? `${draftBase}:${thread.id}` : undefined}
          postLabel={t.postReply}
          cancelLabel={t.cancel}
          autofocus
          onpost={post}
          oncancel={() => {
            replying = null
            text = ''
          }}
        />
      {:else if thread.deleted}
        <div class="reply-link">
          <Button variant="ghost" size="mini" onclick={() => openReply(thread)}>{t.replyInThread}</Button>
        </div>
      {/if}
    </div>
  {/if}
  {#if warning && (warning.commentId === thread.id || replies.some((r) => r.id === warning.commentId))}
    <div class="warning">
      {#await import('./MentionWarning.svelte') then { default: MentionWarning }}
        <MentionWarning people={warning.people} spaceName={people?.spaceName ?? ''} context="comment" done />
      {/await}
    </div>
  {/if}
</li>

<style>
  .thread {
    list-style: none;
  }

  .replies {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    margin-left: calc(var(--s-2) + var(--avatar-md) / 2);
    padding-left: var(--s-5);
    border-left: 1px solid var(--line);
  }

  .warning {
    margin-top: var(--s-2);
    padding-left: calc(var(--avatar-md) + var(--s-3) + var(--s-2));
  }

  .reply-link {
    padding-left: var(--s-2);
  }
</style>
