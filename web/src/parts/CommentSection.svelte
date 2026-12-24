<script>
  import Loading from '../ui/Loading.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import CommentThread from './CommentThread.svelte'
  import CommentComposer from './CommentComposer.svelte'
  import { comments as t } from '../app/strings/comments.js'

  // The Comments section under the page text (DESIGN 5.24). It only draws; PageComments loads
  // and saves. `onpost(parentId | null, markdown)`, `onsave(comment, markdown)` and
  // `ondelete(comment)` answer { ok, message? }.
  let {
    status = 'loading',
    threads = [],
    me = undefined,
    isSpaceAdmin = false,
    highlight = null,
    attach = undefined,
    people = undefined,
    warning = null,
    draftBase = undefined,
    loadingDelay = 300,
    onpost = undefined,
    onsave = undefined,
    ondelete = undefined,
    onretry = undefined,
  } = $props()

  const uid = $props.id()
  let text = $state('')

  let count = $derived(
    threads.reduce((n, th) => n + (th.deleted ? 0 : 1) + (th.replies ?? []).filter((r) => !r.deleted).length, 0),
  )
</script>

<section class="comments" aria-labelledby={`comments-${uid}`}>
  <h2 id={`comments-${uid}`} class="heading">
    {t.heading}
    {#if status === 'ready'}<span class="count">{count}</span>{/if}
  </h2>

  {#if status === 'loading'}
    <Loading variant="rows" label={t.loading} delay={loadingDelay} />
  {:else if status === 'error'}
    <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: onretry }} />
  {:else}
    {#if threads.length === 0}
      <p class="empty">{t.empty}</p>
    {:else}
      <ol class="list" aria-label={t.list}>
        {#each threads as thread (thread.id)}
          <CommentThread {thread} {me} {isSpaceAdmin} {highlight} {attach} {people} {warning} {draftBase} {onpost} {onsave} {ondelete} />
        {/each}
      </ol>
    {/if}
    <CommentComposer label={t.addLabel} bind:value={text} {me} {attach} {people} draftId={draftBase ? `${draftBase}:new` : undefined} onpost={(markdown) => onpost?.(null, markdown)} />
  {/if}
</section>

<style>
  .comments {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    margin-top: var(--s-7);
    padding-top: var(--s-7);
    border-top: 1px solid var(--line);
    max-width: var(--content-max);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
  }

  .count {
    margin-left: var(--s-2);
    font-size: var(--t-ui);
    font-weight: 400;
    color: var(--ink-muted);
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    margin: 0;
    padding: 0;
  }

  .empty {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink-muted);
  }
</style>
