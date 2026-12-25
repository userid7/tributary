<script>
  import ActorLine from './ActorLine.svelte'
  import ChangeRow from './ChangeRow.svelte'
  import Button from '../ui/Button.svelte'
  import { session } from '../app/session.svelte.js'
  import { runSummary } from '../app/recentRuns.js'
  import { recent as t } from '../app/strings/recent.js'

  // Several changes by one person in an hour as one row (DESIGN 7.1 S16). "Show all" opens the usual rows.
  let { run, showSpace = true, open = $bindable(false) } = $props()

  const uid = $props.id()
  const listId = `run-${uid}`
  let newest = $derived(run[0])
  let summary = $derived(runSummary(run))
  // What changed, newest first, each page once: three titles, the rest counted.
  let titles = $derived([...new Map(run.map((c) => [c.page_id, c.title])).values()])
  let named = $derived(t.runTitles(titles.slice(0, 3), titles.length - 3))
</script>

<div class="run">
  <ActorLine
    name={newest.actor}
    via={newest.via ?? undefined}
    isMe={Boolean(session.user?.display_name && newest.actor === session.user.display_name)}
    at={newest.at}
    compact
  />
  <div class="what">
    <span>{t.run(summary.verb, summary.noun, summary.count)}</span>
    <Button variant="ghost" size="mini" aria-expanded={open} aria-controls={listId} onclick={() => (open = !open)}>
      {t.showAll(summary.count)}
    </Button>
  </div>
  <p class="titles" title={named}>{named}</p>
</div>
<ul class="rows" id={listId} hidden={!open}>
  {#if open}
    {#each run as change (`${change.page_id}:${change.version}`)}
      <li><ChangeRow {change} {showSpace} inRun /></li>
    {/each}
  {/if}
</ul>

<style>
  .run {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    padding: var(--s-3) 0;
    border-bottom: 1px solid var(--line);
  }

  .what {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .titles {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rows {
    list-style: none;
    margin: 0;
    padding: 0 0 0 var(--s-5);
  }
</style>
