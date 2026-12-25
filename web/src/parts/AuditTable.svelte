<script>
  import Avatar from '../ui/Avatar.svelte'
  import DataTable from '../ui/DataTable.svelte'
  import Icon from '../ui/Icon.svelte'
  import AgentMarker from './AgentMarker.svelte'
  import { session } from '../app/session.svelte.js'
  import { relativeTime, exactTime } from '../app/time.js'
  import { actionLabel, diffRows, summarizeEvent, table as t } from '../app/strings/auditTable.js'

  let { events = [], showSpace = true, label = t.label } = $props()

  let expandedIds = $state([])

  let columns = $derived([
    { key: 'at', label: t.columns.at },
    { key: 'actor', label: t.columns.actor },
    { key: 'action', label: t.columns.action },
    ...(showSpace ? [{ key: 'space', label: t.columns.space }] : []),
    { key: 'target', label: t.columns.target },
    { key: 'summary', label: t.columns.summary },
    { key: 'ip', label: t.columns.ip },
  ])

  function toggle(id) {
    if (expandedIds.includes(id)) {
      expandedIds = expandedIds.filter((x) => x !== id)
    } else {
      expandedIds = [...expandedIds, id]
    }
  }

  const isoOf = (unix) => (unix ? new Date(unix * 1000).toISOString() : '')
</script>

<div class="audit">
<DataTable {columns} rows={events} rowKey="id" {label} expanded={expandedIds}>
  {#snippet cell(row, col)}
    {#if col.key === 'at'}
      <time class="when" datetime={isoOf(row.at)} title={exactTime(row.at)}>{relativeTime(row.at)}</time>
    {:else if col.key === 'actor'}
      {#if row.actor?.username}
        <span class="actor">
          <span class="person">
            <Avatar name={row.actor.display_name || row.actor.username} size={24} decorative />
            <span class="actor-name" title={row.actor.display_name || row.actor.username}>{row.actor.display_name || row.actor.username}</span>
          </span>
          {#if row.actor.via && row.actor.via !== 'web'}
            <AgentMarker
              keyName={row.actor.via}
              owner={row.actor.display_name || row.actor.username}
              isMe={Boolean(session.user?.username && row.actor.username === session.user.username)}
              client={row.actor.client ?? undefined}
              compact
            />
          {/if}
        </span>
      {:else if row.actor?.via === 'cli'}
        <span class="muted">{t.cliActor}</span>
      {:else}
        <span class="muted">{t.unknownActor}</span>
      {/if}
    {:else if col.key === 'action'}
      {@const open = expandedIds.includes(row.id)}
      <button
        type="button"
        class="event-btn"
        aria-expanded={open}
        aria-controls={`audit-detail-${row.id}`}
        onclick={() => toggle(row.id)}
      >
        <span class="chev" data-open={open ? 'true' : undefined} aria-hidden="true">
          <Icon name="chevron" size={12} />
        </span>
        <span class="event-copy">
          {#if actionLabel(row.action) !== row.action}
            <span class="event-label">{actionLabel(row.action)}</span>
          {:else}
            <span class="mono">{#each row.action.split(/(?<=[._])/) as part}{part}<wbr />{/each}</span>
          {/if}
        </span>
      </button>
    {:else if col.key === 'space'}
      {#if row.space}
        <a class="space-link" href={`/s/${encodeURIComponent(row.space.key)}`}>{row.space.name || row.space.key}</a>
      {:else}
        <span class="sr-only">{t.none}</span>
      {/if}
    {:else if col.key === 'target'}
      {#if row.target}
        <span class="target">
          <span class="muted">{row.target.type}</span>
          {#if row.target.label}
            <span class="mono long">{row.target.label}</span>
          {/if}
        </span>
      {:else}
        <span class="sr-only">{t.none}</span>
      {/if}
    {:else if col.key === 'summary'}
      {@const line = summarizeEvent(row)}
      {#if line}
        <span class="summary long">{line}</span>
      {:else}
        <span class="sr-only">{t.none}</span>
      {/if}
    {:else if col.key === 'ip'}
      {#if row.ip}<span class="mono long">{row.ip}</span>{:else}<span class="sr-only">{t.none}</span>{/if}
    {/if}
  {/snippet}

  {#snippet detailRow(row)}
    {@const diffs = diffRows(row)}
    <div class="detail-panel" id={`audit-detail-${row.id}`}>
      <dl class="meta">
        <div class="meta-item">
          <dt>{t.detail.time}</dt>
          <dd><time datetime={isoOf(row.at)} title={isoOf(row.at)}>{exactTime(row.at)}</time></dd>
        </div>
        {#if actionLabel(row.action) !== row.action}
          <div class="meta-item">
            <dt>{t.detail.code}</dt>
            <dd class="mono">{row.action}</dd>
          </div>
        {/if}
        {#if row.ip}
          <div class="meta-item">
            <dt>{t.detail.ip}</dt>
            <dd class="mono">{row.ip}</dd>
          </div>
        {/if}
        <div class="meta-item">
          <dt>{t.detail.through}</dt>
          <dd>{t.viaLabel(row.actor?.via)}</dd>
        </div>
        {#if row.actor?.client}
          <div class="meta-item">
            <dt>{t.detail.client}</dt>
            <dd class="mono">{row.actor.client}</dd>
          </div>
        {/if}
      </dl>

      {#if diffs.length > 0}
        <div class="diff-grid" role="table" aria-label={t.detail.changesLabel}>
          <div class="diff-head" role="row">
            <span role="columnheader">{t.detail.field}</span>
            <span role="columnheader">{t.detail.before}</span>
            <span role="columnheader">{t.detail.after}</span>
          </div>
          {#each diffs as item (item.field)}
            <div class="diff-row" role="row">
              <span class="diff-field mono" role="cell">{item.field}</span>
              <span class="diff-val" role="cell">
                {#if item.hasBefore}
                  <del class="del"><span class="sr">{t.detail.removedPrefix} </span>{item.before}</del>
                {:else}
                  <span class="muted">{t.detail.emptyVal}</span>
                {/if}
              </span>
              <span class="diff-val" role="cell">
                {#if item.hasAfter}
                  <ins class="ins"><span class="sr">{t.detail.addedPrefix} </span>{item.after}</ins>
                {:else}
                  <span class="muted">{t.detail.emptyVal}</span>
                {/if}
              </span>
            </div>
          {/each}
        </div>
      {:else}
        <p class="no-diff">{t.detail.none}</p>
      {/if}
    </div>
  {/snippet}
</DataTable>
</div>

<style>
  .when {
    white-space: nowrap;
    font-size: var(--t-small);
  }

  .actor {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--s-1);
  }

  .person {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }

  .actor-name {
    max-width: var(--audit-name-max);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
  }

  /* Text wraps at spaces. A word breaks only when it alone is wider than the column (a path, an id). */
  .long {
    display: inline-block;
    min-width: var(--audit-text-min);
    overflow-wrap: anywhere;
  }

  .event-btn {
    display: inline-flex;
    align-items: flex-start;
    gap: var(--s-2);
    padding: var(--s-1) 0;
    border: 0;
    background: transparent;
    color: var(--ink);
    text-align: left;
    cursor: pointer;
    font: inherit;
  }

  @media (pointer: coarse) {
    .event-btn {
      min-height: var(--touch-target);
    }
  }

  .event-btn:hover .event-label {
    color: var(--action);
  }

  .event-btn:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
    border-radius: var(--r-1);
  }

  .chev {
    display: inline-flex;
    margin-top: var(--s-1);
    color: var(--ink-muted);
    transition: transform var(--motion-fast);
  }

  .chev[data-open='true'] {
    transform: rotate(90deg);
  }

  .event-copy {
    display: flex;
    flex-direction: column;
  }

  .event-label {
    font-weight: 600;
  }

  .space-link {
    display: block;
    font-weight: 600;
    text-decoration: none;
  }

  .space-link:hover {
    text-decoration: underline;
  }

  .target {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    column-gap: var(--s-2);
  }

  .summary {
    font-size: var(--t-small);
  }

  .mono {
    font-family: var(--font-mono);
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .muted {
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  /* An empty cell says "none" to a screen reader and shows nothing. */
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
  }

  .detail-panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding: var(--s-3) var(--s-4);
    background: var(--sunken);
    border-top: 1px solid var(--line);
  }

  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-4);
    margin: 0;
  }

  .meta-item {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .meta-item dt {
    font-size: var(--t-small);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .meta-item dd {
    margin: 0;
    font-size: var(--t-small);
  }

  .diff-grid {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line);
    border-radius: var(--r-1);
    background: var(--surface);
  }

  .diff-head,
  .diff-row {
    display: grid;
    grid-template-columns: minmax(120px, 1fr) minmax(140px, 2fr) minmax(140px, 2fr);
    gap: var(--s-3);
    padding: var(--s-2) var(--s-3);
    align-items: baseline;
  }

  .diff-head {
    background: var(--chrome);
    border-bottom: 1px solid var(--line);
    font-size: var(--t-small);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .diff-row + .diff-row {
    border-top: 1px solid var(--line);
  }

  .diff-val {
    overflow-wrap: anywhere;
    font-size: var(--t-small);
  }

  .del {
    padding: 0 var(--s-1);
    background: var(--del-bg);
    color: var(--del-ink);
    border-radius: var(--r-1);
    text-decoration: line-through;
  }

  .ins {
    padding: 0 var(--s-1);
    background: var(--add-bg);
    color: var(--add-ink);
    border-radius: var(--r-1);
    text-decoration: underline;
  }

  .no-diff {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  /* Narrow desktop and tablet: the IP address (the last column) stays in the row's details, so the table needs no sideways scroll. */
  @media (min-width: 640px) and (max-width: 1279px) {
    .audit :global(th:last-child),
    .audit :global(td:last-child:not([colspan])) {
      display: none;
    }

    .audit :global(th),
    .audit :global(td:not([colspan])) {
      padding-inline: var(--s-2);
    }
  }

  @media (max-width: 639px) {
    .diff-head {
      display: none;
    }

    .diff-row {
      grid-template-columns: 1fr;
      gap: var(--s-1);
    }
  }
</style>
