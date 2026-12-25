<script>
  import SearchSnippet from './SearchSnippet.svelte'
  import TicketKey from './TicketKey.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { search as t } from '../app/strings/search.js'

  let {
    status,
    query,
    results = [],
    onretry,
    onselect,
    searchHref,
  } = $props()
</script>

<div class="popover" role="region" aria-label={t.resultsLabel}>
  {#if status === 'loading'}
    <div class="state">
      <Loading label={t.loading} />
    </div>
  {:else if status === 'error'}
    <div class="state">
      <ErrorState cause={t.error} action={{ label: t.retry, onclick: onretry }} />
    </div>
  {:else if results.length === 0}
    <p class="empty">{t.noMatch(query.trim())}</p>
  {:else}
    <ul class="list">
      {#each results as hit (hit.id)}
        <li>
          <a
            class="item"
            href={`/s/${encodeURIComponent(hit.space.key)}/${hit.ticket ? `t/${hit.ticket.number}` : `p/${hit.id}-${hit.slug}`}`}
            onclick={onselect}
          >
            <span class="top">
              <span class="title">
                {#if hit.ticket}<span class="ticket"><TicketTypeIcon type={hit.ticket.type} /><TicketKey ticketKey={hit.ticket.key} /></span>{/if}
                <SearchSnippet text={hit.title} ranges={hit.title_ranges} />
              </span>
              <span class="space">{hit.space.name}</span>
            </span>
            {#if hit.snippet?.text}
              <span class="snip"><SearchSnippet text={hit.snippet.text} ranges={hit.snippet.ranges} /></span>
            {/if}
          </a>
        </li>
      {/each}
    </ul>
  {/if}
  {#if status !== 'error'}
    <div class="foot">
      <a class="all" href={searchHref} onclick={onselect}>{t.seeAll}</a>
    </div>
  {/if}
</div>

<style>
  .popover {
    position: absolute;
    top: calc(100% + var(--s-1));
    left: 0;
    right: 0;
    z-index: 50;
    max-height: var(--search-popover-max-h);
    overflow-y: auto;
    background: var(--surface);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: var(--r-3);
    box-shadow: var(--shadow-float);
  }

  .state {
    padding: var(--s-3);
  }

  .empty {
    margin: 0;
    padding: var(--s-3);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink-muted);
  }

  .list {
    list-style: none;
    margin: 0;
    padding: var(--s-1);
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .item {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    padding: var(--s-2);
    border-radius: var(--r-1);
    color: var(--ink);
    text-decoration: none;
    transition: background-color var(--motion-fast);
  }

  .item:hover {
    background: var(--hover);
  }

  .top {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--s-2);
  }

  .title {
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
    color: var(--ink);
    overflow-wrap: anywhere;
  }

  .ticket {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
    margin-right: var(--s-1);
  }

  .space {
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
    flex-shrink: 0;
  }

  .snip {
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
    overflow-wrap: anywhere;
  }

  .foot {
    padding: var(--s-2) var(--s-3);
    border-top: 1px solid var(--line);
    background: var(--chrome);
  }

  .all {
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--action);
    text-decoration: none;
  }

  .all:hover {
    text-decoration: underline;
  }
</style>
