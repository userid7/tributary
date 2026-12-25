<script>
  import Select from '../ui/Select.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { hasSearchTerm } from '../app/searchRanges.js'
  import { search as t } from '../app/strings/search.js'

  // Lazy-loaded so ActorLine, Avatar, Tag and pages strings stay out of Search's first load.
  const resultPart = import('./SearchResult.svelte')
  const pagesStrings = import('../app/strings/pages.js')

  let {
    status = 'idle',
    query = '',
    space = '',
    spaces = [],
    results = [],
    comments = [],
    hasMore = false,
    suggestion = null,
    partial = false,
    loadingDelay = 300,
    onspacechange = undefined,
    onclearspace = undefined,
    onretry = undefined,
  } = $props()

  let suggestHref = $derived(
    `/search?${new URLSearchParams({ q: suggestion ?? '', ...(space ? { space } : {}) })}`,
  )

  let spaceOptions = $derived([
    { value: '', label: t.allSpaces },
    ...spaces.map((s) => ({ value: s.key, label: s.name })),
  ])
</script>

<div class="results-wrap">
  <div class="bar">
    <p class="count">
      {#if status === 'ready' && hasSearchTerm(query) && !(results.length === 0 && comments.length > 0)}
        {t.count(results.length, hasMore)}
      {/if}
    </p>
    {#if spaces.length > 1}
      <div class="filter">
        <Select
          label={t.spaceLabel}
          value={space}
          options={spaceOptions}
          onchange={(e) => onspacechange?.(e.currentTarget.value)}
        />
      </div>
    {/if}
  </div>

  {#if status === 'ready' && results.length > 0 && partial}
    <p class="notice" role="status">{t.partial}</p>
  {/if}

  {#if status === 'idle'}
    <EmptyState title={t.promptTitle} cause={t.prompt} />
  {:else if status === 'loading'}
    <Loading variant="rows" label={t.loading} delay={loadingDelay} />
  {:else if status === 'error'}
    <ErrorState
      title={t.errorTitle}
      cause={t.error}
      action={onretry ? { label: t.retry, onclick: onretry } : undefined}
    />
  {:else if results.length === 0 && comments.length === 0}
    <EmptyState
      title={t.noMatchTitle}
      cause={space ? t.noMatchInSpace(query.trim()) : t.noMatch(query.trim())}
      action={space && onclearspace ? { label: t.searchAllSpaces, onclick: onclearspace } : undefined}
    />
    {#if suggestion}
      <p class="notice" role="status">
        <a class="suggest" href={suggestHref}>{t.searchInstead(suggestion)}</a>
      </p>
    {/if}
  {:else}
    {#if results.length > 0}
      {#await Promise.all([resultPart, pagesStrings]) then [{ default: SearchResult }, { actor }]}
        <ol class="list">
          {#each results as result (result.id)}
            <li>
              <SearchResult
                {result}
                createdPrefix={actor.created}
                editedPrefix={actor.edited}
              />
            </li>
          {/each}
        </ol>
      {/await}
    {/if}
    {#if comments.length > 0}
      {#await import('./SearchCommentHits.svelte') then { default: SearchCommentHits }}
        <SearchCommentHits {comments} />
      {/await}
    {/if}
  {/if}
</div>

<style>
  .results-wrap {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: var(--s-3);
    padding-bottom: var(--s-3);
    border-bottom: 1px solid var(--line);
  }

  /* Nothing to say yet and one space: no empty ruled strip. */
  .bar:has(.count:empty):not(:has(.filter)) {
    display: none;
  }

  .count {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink-muted);
  }

  .notice {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink);
  }

  .suggest {
    color: var(--action);
    text-decoration: underline;
  }

  .suggest:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
    border-radius: var(--r-1);
  }

  @media (pointer: coarse) {
    .suggest {
      display: inline-flex;
      align-items: center;
      min-height: var(--touch-target);
    }
  }

  .filter {
    min-width: var(--menu-min-w);
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
  }
</style>
