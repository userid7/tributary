<script>
  import Avatar from '../ui/Avatar.svelte'
  import AgentMarker from './AgentMarker.svelte'
  import { session } from '../app/session.svelte.js'
  import { relativeTime, exactTime } from '../app/time.js'
  import { compareRange, rowHref } from '../app/inbox.js'
  import { inbox as t } from '../app/strings/inbox.js'

  // One inbox row (DESIGN 5.24): marker, avatar, sentence, one-line snippet, time. The page title is the link;
  // it opens the comment anchor or the version diff, and `onopen(n)` marks the row read.
  let { n, compact = false, onopen = undefined } = $props()

  let unread = $derived(n.read_at == null)
  let range = $derived(n.kind === 'edit' ? compareRange(n) : null)
  let snippet = $derived(n.snippet ?? (range ? t.compare(range.from, range.to) : ''))
  let name = $derived(n.actor.display_name)
</script>

<div class="row" data-unread={unread ? 'true' : undefined}>
  <span class="dot" aria-hidden="true"></span>
  <Avatar {name} decorative />
  <div class="body">
    <p class="sentence">
      {#if unread}<span class="sr-only">{t.unread}</span>{/if}
      <span class="actor">{name}</span>{#if n.via}<span class="mark"><AgentMarker keyName={n.via} owner={name} isMe={n.actor.username === session.user?.username} /></span>{/if}{t.head(n)}<a class="link" href={rowHref(n)} onclick={() => onopen?.(n)}>{n.page.title}</a>{t.tail(n)}
    </p>
    {#if snippet && !compact}<p class="snippet">{snippet}</p>{/if}
  </div>
  <time class="time" datetime={new Date(n.created_at * 1000).toISOString()} title={exactTime(n.created_at)}>
    {relativeTime(n.created_at)}
  </time>
</div>

<style>
  .row {
    position: relative;
    display: grid;
    grid-template-columns: var(--s-2) var(--avatar-sm) minmax(0, 1fr) auto;
    align-items: start;
    gap: var(--s-3);
    padding: var(--item-pad-y) var(--row-pad-x);
    border-bottom: 1px solid var(--line);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .row[data-unread='true'] {
    background: var(--accent-tint);
    font-weight: 600;
  }

  .dot {
    width: var(--s-2);
    height: var(--s-2);
    margin-top: var(--s-2);
    border-radius: var(--r-1);
  }

  .row[data-unread='true'] .dot {
    background: var(--accent);
  }

  .body {
    min-width: 0;
  }

  .sentence,
  .snippet {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .actor {
    font-weight: 600;
  }

  .mark {
    position: relative;
    z-index: 1;
    margin-left: var(--s-1);
  }

  .link {
    font-weight: 600;
    color: var(--action);
    text-decoration: none;
  }

  .link:hover {
    text-decoration: underline;
  }

  .link:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
    border-radius: var(--r-1);
  }

  /* The whole row is the target, so a tap anywhere opens it (the key mark sits above it). */
  .link::after {
    content: '';
    position: absolute;
    inset: 0;
  }

  .snippet {
    margin-top: var(--s-1);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 400;
    color: var(--ink-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .time {
    font-size: var(--t-small);
    line-height: var(--t-ui-lh);
    font-weight: 400;
    color: var(--ink-muted);
    white-space: nowrap;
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

  @media (max-width: 639px) {
    .row {
      grid-template-columns: var(--s-2) var(--avatar-sm) minmax(0, 1fr);
    }

    .time {
      grid-column: 3;
    }
  }
</style>
