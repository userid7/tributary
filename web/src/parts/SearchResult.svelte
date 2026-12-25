<script>
  import SearchSnippet from './SearchSnippet.svelte'
  import ActorLine from './ActorLine.svelte'
  import TicketKey from './TicketKey.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import { session } from '../app/session.svelte.js'

  let { result, createdPrefix, editedPrefix } = $props()

  // A ticket shows its type icon and key before the title and opens the ticket screen (review2 n7).
  let href = $derived(
    result.ticket
      ? `/s/${encodeURIComponent(result.space.key)}/t/${result.ticket.number}`
      : `/s/${encodeURIComponent(result.space.key)}/p/${result.id}-${result.slug}`,
  )
</script>

<article class="hit">
  <h2 class="title">
    {#if result.ticket}
      <span class="ticket"><TicketTypeIcon type={result.ticket.type} /><TicketKey ticketKey={result.ticket.key} /></span>
    {/if}
    <a class="link" {href}><SearchSnippet text={result.title} ranges={result.title_ranges} /></a>
  </h2>
  <p class="meta">{result.space.name}</p>
  {#if result.snippet?.text}
    <p class="snippet"><SearchSnippet text={result.snippet.text} ranges={result.snippet.ranges} /></p>
  {/if}
  <ActorLine
    prefix={result.version === 1 ? createdPrefix : editedPrefix}
    name={result.updated_by}
    via={result.updated_via ?? undefined}
    isMe={Boolean(session.user?.display_name && result.updated_by === session.user.display_name)}
    version={result.version}
    at={result.updated_at}
    compact
  />
</article>

<style>
  .hit {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    padding: var(--item-pad-y) 0;
    border-bottom: 1px solid var(--line);
  }

  .title {
    margin: 0;
    font-size: var(--t-h4);
    line-height: var(--t-h4-lh);
    font-weight: 600;
    overflow-wrap: anywhere;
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

  .link {
    color: var(--action);
    text-decoration: none;
  }

  .link:hover {
    text-decoration: underline;
  }

  @media (pointer: coarse) {
    .link {
      position: relative;
    }

    .link::after {
      content: '';
      position: absolute;
      top: 50%;
      left: 50%;
      width: max(100%, var(--touch-target));
      height: max(100%, var(--touch-target));
      transform: translate(-50%, -50%);
    }
  }

  .meta {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .snippet {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink);
    overflow-wrap: anywhere;
  }
</style>
