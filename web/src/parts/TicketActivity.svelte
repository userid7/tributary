<script>
  import Avatar from '../ui/Avatar.svelte'
  import Loading from '../ui/Loading.svelte'
  import Button from '../ui/Button.svelte'
  import { relativeTime, exactTime } from '../app/time.js'
  import { activity as t } from '../app/strings/ticketView.js'

  // The ticket's activity (DESIGN 5.25, streams motif §3): field events, versions and comments on one
  // line, newest first. `items` come from `mergeActivity`; `status` is loading, ready or partial (the
  // versions or comments could not be read, so only some sources are shown).
  let { items, status = 'ready' } = $props()

  const uid = $props.id()
  let all = $state(false)
  let shown = $derived(all ? items : items.slice(0, 3)) // the newest three (DESIGN 7.1 P5)

  let Marker = $state(null)
  $effect(() => {
    if (!Marker && items.some((i) => i.via)) import('./AgentMarker.svelte').then((m) => (Marker = m.default))
  })
</script>

<section class="activity" aria-labelledby="activity-heading">
  <h2 id="activity-heading" class="heading">{t.heading}</h2>
  {#if status === 'loading'}
    <Loading label={t.loading} />
  {/if}
  {#if status === 'partial'}<p class="note" role="status">{t.error}</p>{/if}
  {#if items.length === 0 && status !== 'loading'}
    <p class="note">{t.empty}</p>
  {:else}
    <ol class="list" id={`activity-${uid}`}>
      {#each shown as item (item.id)}
        <li class="item" data-kind={item.kind}>
          <Avatar name={item.who} decorative />
          <p class="text">
            <span class="who">{item.who}</span>
            {#if item.via && Marker}<Marker keyName={item.via} owner={item.who} />{/if}
            {#if item.href}<a href={item.href}>{item.text}</a>{:else}{item.text}{/if}
            <time class="when" datetime={new Date(item.at * 1000).toISOString()} title={exactTime(item.at)}>{relativeTime(item.at)}</time>
          </p>
        </li>
      {/each}
    </ol>
    {#if items.length > 3}
      <div>
        <Button variant="ghost" size="mini" aria-expanded={all ? 'true' : 'false'} aria-controls={`activity-${uid}`} onclick={() => (all = !all)}>{all ? t.showLess : t.showAll(items.length)}</Button>
      </div>
    {/if}
  {/if}
</section>

<style>
  .activity {
    display: flex;
    flex-direction: column;
    gap: var(--group-gap);
  }

  .activity > :global(div > button) {
    margin-left: calc(-1 * var(--s-2));
  }

  .heading {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .note {
    margin: 0;
    font-size: var(--t-ui);
    color: var(--ink-muted);
  }

  .list {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .list::before {
    content: '';
    position: absolute;
    top: var(--s-2);
    bottom: var(--s-2);
    left: calc(var(--avatar-sm) / 2 - 1px);
    width: 1px;
    background: var(--line);
  }

  .item {
    position: relative;
    display: flex;
    gap: var(--s-3);
    align-items: flex-start;
  }

  .text {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    overflow-wrap: anywhere;
  }

  .who {
    font-weight: 600;
  }

  .when {
    margin-left: var(--s-1);
    color: var(--ink-muted);
    font-size: var(--t-small);
  }

  a {
    color: var(--action);
  }
</style>
