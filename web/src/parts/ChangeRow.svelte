<script>
  import ActorLine from './ActorLine.svelte'
  import TicketKey from './TicketKey.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import { session } from '../app/session.svelte.js'
  import { relativeTime, exactTime } from '../app/time.js'
  import { recent as t } from '../app/strings/recent.js'

  // One recent change row: page title link, muted space name, optional summary, and ActorLine (DESIGN 5.15).
  // A ticket shows its type icon and key before the title and links to /s/<space>/t/<n> (review2 n7).
  // `inRun`: inside an opened run the header already says who and when, so only the short time stays (S16).
  let { change, showSpace = true, inRun = false } = $props()

  // A compact line drops "Created by", so a new page or ticket says so here (DESIGN 5.3).
  let summary = $derived(change.summary || (change.version === 1 ? (change.ticket ? t.newTicket : t.newPage) : ''))

  let href = $derived(
    change.ticket
      ? `/s/${encodeURIComponent(change.space_key)}/t/${change.ticket.number}`
      : `/s/${encodeURIComponent(change.space_key)}/p/${change.page_id}-${change.slug}`,
  )
</script>

<div class="row">
  <div class="head">
    {#if change.ticket}
      <span class="ticket"><TicketTypeIcon type={change.ticket.type} /><TicketKey ticketKey={change.ticket.key} /></span>
    {/if}
    <a class="title" {href}>{change.title}</a>
    {#if showSpace}
      <span class="space">{t.inSpace(change.space_name)}</span>
    {/if}
  </div>
  {#if summary}
    <p class="summary" title={summary}>{summary}</p>
  {/if}
  {#if inRun}
    <time class="time" datetime={new Date(change.at * 1000).toISOString()} title={exactTime(change.at)}>{relativeTime(change.at, { short: true })}</time>
  {:else}
    <ActorLine
      prefix={change.version === 1 ? t.created : t.edited}
      name={change.actor}
      via={change.via ?? undefined}
      isMe={Boolean(session.user?.display_name && change.actor === session.user.display_name)}
      version={change.version}
      at={change.at}
      compact
    />
  {/if}
</div>

<style>
  .row {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    padding: var(--s-3) 0;
    border-bottom: 1px solid var(--line);
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--s-2);
  }

  .ticket {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
  }

  .title {
    font-weight: 600;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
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

  .time {
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .summary {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
