<script>
  import { tick } from 'svelte'
  import ChangeRow from './ChangeRow.svelte'
  import ChangeRun from './ChangeRun.svelte'
  import { recentRuns } from '../app/recentRuns.js'
  import Button from '../ui/Button.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { dayBucket } from '../app/time.js'
  import { recent as t } from '../app/strings/recent.js'

  let {
    changes = [],
    status = 'ready',
    showSpace = true,
    hasMore = false,
    loadingMore = false,
    loadMoreError = false,
    onretry = undefined,
    onshowmore = undefined,
    emptyAction = t.emptyAction,
    loadingDelay = 300,
    nowSec = undefined,
  } = $props()

  let groups = $derived.by(() => {
    const out = []
    for (const change of changes) {
      const b = dayBucket(change.at, nowSec)
      const label = b.kind === 'today' ? t.today : b.kind === 'yesterday' ? t.yesterday : b.label
      const last = out[out.length - 1]
      if (last && last.key === b.key) {
        last.items.push(change)
      } else {
        out.push({ key: b.key, label, items: [change] })
      }
    }
    return out
  })

  let root = $state(null)

  // The button goes away or is off while loading, so focus moves to the first row that is new. Older rows that
  // fold into a run add no link: then the button (or Try again) keeps it, else the last row.
  async function showMore() {
    const links = () => [...root.querySelectorAll('li a')].filter((a) => !a.closest('[hidden]'))
    const seen = new Set(links())
    await onshowmore?.()
    await tick()
    if (!root || (document.activeElement !== document.body && !root.contains(document.activeElement))) return
    const now = links()
    ;(now.find((a) => !seen.has(a)) ?? root.querySelector(':scope > :not(section) button') ?? now.at(-1))?.focus()
  }
</script>

{#if status === 'loading'}
  <Loading variant="rows" delay={loadingDelay} label={t.loading} />
{:else if status === 'error'}
  <ErrorState
    title={t.errorTitle}
    cause={t.error}
    action={onretry ? { label: t.retry, onclick: onretry } : undefined}
  />
{:else if changes.length === 0}
  <EmptyState title={t.emptyTitle} cause={t.empty} action={emptyAction} />
{:else}
  <div class="groups" bind:this={root}>
    {#each groups as group (group.key)}
      <section class="day" aria-label={group.label}>
        <h3 class="day-label">{group.label}</h3>
        <ul class="list">
          {#each recentRuns(group.items) as run (`${run[0].page_id}:${run[0].version}`)}
            <li>
              {#if run.length === 1}
                <ChangeRow change={run[0]} {showSpace} />
              {:else}
                <ChangeRun {run} {showSpace} />
              {/if}
            </li>
          {/each}
        </ul>
      </section>
    {/each}

    {#if loadMoreError}
      <ErrorState
        cause={t.loadMoreError}
        action={onshowmore ? { label: t.retry, onclick: showMore } : undefined}
      />
    {:else if hasMore}
      <div class="more">
        <Button variant="secondary" loading={loadingMore} onclick={showMore}>
          {loadingMore ? t.loadingMore : t.showMore}
        </Button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .groups {
    display: flex;
    flex-direction: column;
    gap: var(--block-gap);
  }

  .day {
    display: flex;
    flex-direction: column;
    gap: var(--group-gap);
  }

  .day-label {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    border-top: 1px solid var(--line);
  }

  .more {
    display: flex;
    justify-content: flex-start;
  }
</style>
