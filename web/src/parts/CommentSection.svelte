<script>
  import Loading from '../ui/Loading.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import CommentThread from './CommentThread.svelte'
  import CommentComposer from './CommentComposer.svelte'
  import Button from '../ui/Button.svelte'
  import { comments as t, inline as it } from '../app/strings/comments.js'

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
    // Comments on selected text: `quote` is the text the next comment will be on, `missing` a Set of comment
    // ids whose text is gone from the page (null until the page has been checked), `resolvable` whether this
    // person may resolve any of them.
    quote = undefined,
    onclearquote = undefined,
    missing = null,
    resolvable = false,
    onshow = undefined,
    onresolve = undefined,
    loadingDelay = 300,
    onpost = undefined,
    onsave = undefined,
    ondelete = undefined,
    onretry = undefined,
  } = $props()

  const uid = $props.id()
  let text = $state('')
  let showResolved = $state(false)
  let openThreads = $derived(threads.filter((th) => !th.resolved_at))
  let resolvedThreads = $derived(threads.filter((th) => th.resolved_at))

  let count = $derived(
    threads.reduce((n, th) => n + (th.deleted ? 0 : 1) + (th.replies ?? []).filter((r) => !r.deleted).length, 0),
  )
</script>

<section class="comments" aria-labelledby={`comments-${uid}`}>
  <h2 id={`comments-${uid}`} class="heading" tabindex="-1">
    {t.heading}
    {#if status === 'ready' && count > 0}<span class="count">{count}</span>{/if}
  </h2>

  {#if status === 'loading'}
    <Loading variant="rows" label={t.loading} delay={loadingDelay} />
  {:else if status === 'error'}
    <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: onretry }} />
  {:else}
    {#if threads.length > 0}
      {#if openThreads.length > 0}
        <ol class="list" aria-label={t.list}>
          {#each openThreads as thread (thread.id)}
            <CommentThread {thread} {me} {isSpaceAdmin} {highlight} {attach} {people} {warning} {draftBase} missing={missing?.has(thread.id) ?? false} {resolvable} {onshow} {onresolve} {onpost} {onsave} {ondelete} />
          {/each}
        </ol>
      {/if}
      {#if resolvedThreads.length > 0}
        <div class="resolved">
          <Button variant="ghost" size="mini" aria-expanded={showResolved ? 'true' : 'false'} aria-controls={`resolved-${uid}`} onclick={() => (showResolved = !showResolved)}>{it.resolvedHeading(resolvedThreads.length)}</Button>
          {#if showResolved}
            <ol id={`resolved-${uid}`} class="list" aria-label={it.resolvedHeading(resolvedThreads.length)}>
              {#each resolvedThreads as thread (thread.id)}
                <CommentThread {thread} {me} {isSpaceAdmin} {highlight} {attach} {people} {warning} {draftBase} {resolvable} {onshow} {onresolve} {onpost} {onsave} {ondelete} />
              {/each}
            </ol>
          {/if}
        </div>
      {/if}
    {/if}
    <CommentComposer label={t.addLabel} placeholder={threads.length === 0 ? t.placeholder : undefined} bind:value={text} {me} {attach} {people} {quote} {onclearquote} draftId={draftBase ? `${draftBase}:new` : undefined} onpost={(markdown) => onpost?.(null, markdown)} />
  {/if}
</section>

<style>
  .comments {
    display: flex;
    flex-direction: column;
    gap: var(--block-gap);
    padding-top: var(--section-gap);
    border-top: 1px solid var(--line);
    max-width: var(--content-max);
  }

  .heading {
    margin: 0 0 calc(var(--head-gap) - var(--block-gap));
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

  .resolved {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    align-items: flex-start;
  }

  .resolved > :global(button) {
    margin-left: calc(-1 * var(--s-2));
  }

  .resolved .list {
    align-self: stretch;
  }
</style>
