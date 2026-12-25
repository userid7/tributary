<script>
  import Button from '../ui/Button.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { refocus } from '../app/focus.js'
  import { notifySettings as t } from '../app/strings/notifySettings.js'

  // The pages you watch, each with Unwatch (DESIGN 5.24). `status`: 'loading' | 'error' | 'ready'.
  // A page is `{ id, title, space_name, href }`.
  let { status = 'loading', pages = [], onunwatch = undefined, onretry = undefined } = $props()

  // The row goes away: focus the Unwatch that took its place, or the heading.
  async function unwatch(event, page, i) {
    const section = event.currentTarget.closest('section')
    await onunwatch?.(page)
    refocus(() => {
      const left = section.querySelectorAll('.row button')
      return left[Math.min(i, left.length - 1)] ?? section.querySelector('h2')
    })
  }
</script>

<section class="watched" aria-labelledby="watched-heading">
  <h2 id="watched-heading" class="heading" tabindex="-1">
    {t.watchedHeading}
    {#if status === 'ready'}<span class="count">{pages.length}</span>{/if}
  </h2>
  <p class="hint">{t.hint}</p>
  {#if status === 'loading'}
    <Loading variant="rows" label={t.loading} />
  {:else if status === 'error'}
    <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: onretry }} />
  {:else if pages.length === 0}
    <EmptyState title={t.emptyTitle} cause={t.empty} />
  {:else}
    <ul class="list">
      {#each pages as p, i (p.id)}
        <li class="row">
          <div class="text">
            <a class="title" href={p.href}>{p.title}</a>
            <span class="space">{p.space_name}</span>
          </div>
          <Button variant="ghost" size="mini" onclick={(e) => unwatch(e, p, i)}>
            {t.unwatch}<span class="sr-only"> {p.title}</span>
          </Button>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .watched {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
  }

  .count {
    font-size: var(--t-ui);
    font-weight: 400;
    color: var(--ink-muted);
  }

  .hint {
    margin: 0;
    color: var(--ink-muted);
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    padding: var(--row-pad-y) var(--row-pad-x);
    border-bottom: 1px solid var(--line);
  }

  .row:last-child {
    border-bottom: 0;
  }

  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .title {
    font-weight: 600;
    color: var(--action);
    text-decoration: none;
    overflow-wrap: anywhere;
  }

  .title:hover {
    text-decoration: underline;
  }

  .title:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
    border-radius: var(--r-1);
  }

  .space {
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    padding: 0;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }
</style>
