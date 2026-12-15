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
    hasMore = false,
    loadingDelay = 300,
    onspacechange = undefined,
    onclearspace = undefined,
    onretry = undefined,
  } = $props()

  let spaceOptions = $derived([
    { value: '', label: t.allSpaces },
    ...spaces.map((s) => ({ value: s.key, label: s.name })),
  ])
</script>

<div class="results-wrap">
  <div class="bar">
    <p class="count">
      {#if status === 'ready' && hasSearchTerm(query)}
        {t.count(results.length, hasMore)}
      {/if}
    </p>
    <div class="filter">
      <Select
        label={t.spaceLabel}
        value={space}
        options={spaceOptions}
        onchange={(e) => onspacechange?.(e.currentTarget.value)}
      />
    </div>
  </div>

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
  {:else if results.length === 0}
    <EmptyState
      title={t.noMatchTitle}
      cause={space ? t.noMatchInSpace(query.trim()) : t.noMatch(query.trim())}
      action={space && onclearspace ? { label: t.searchAllSpaces, onclick: onclearspace } : undefined}
    />
  {:else}
    {#await Promise.all([resultPart, pagesStrings]) then [{ default: SearchResult }, { actor }]}
      <ol class="list">
        {#each results as result (result.id)}
          <li>
            <SearchResult
              {result}
              createdPrefix={actor.created}
              editedPrefix={actor.edited}
              viaLabel={actor.via}
            />
          </li>
        {/each}
      </ol>
    {/await}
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

  .count {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink-muted);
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
