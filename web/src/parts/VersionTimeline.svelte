<script>
  import ActorLine from './ActorLine.svelte'
  import { session } from '../app/session.svelte.js'
  import { actor } from '../app/strings/pages.js'
  import { history as t } from '../app/strings/history.js'

  let {
    versions = [],
    diffBase,
    selected = $bindable([]),
    statusText = undefined,
    endText = undefined,
  } = $props()

  function toggle(ver) {
    if (selected.includes(ver)) {
      selected = selected.filter((x) => x !== ver)
    } else if (selected.length < 2) {
      selected = [...selected, ver]
    } else {
      // Third tick drops the oldest selection.
      selected = [selected[1], ver]
    }
  }
</script>

{#if statusText}
  <p class="hint" aria-live="polite">{statusText}</p>
{/if}

<ol class="timeline" aria-label={t.listLabel}>
  {#each versions as v (v.version)}
    <li class="entry" data-agent={v.via ? 'true' : undefined}>
      <div class="stream" aria-hidden="true">
        <span class="trunk"></span>
        {#if v.via}<span class="branch"></span>{/if}
        <span class="node"></span>
      </div>
      <label class="pick">
        <input
          type="checkbox"
          class="checkbox"
          checked={selected.includes(v.version)}
          aria-label={t.selectVersion(v.version)}
          onchange={() => toggle(v.version)}
        />
      </label>
      <div class="content">
        <ActorLine
          prefix={v.version === 1 ? actor.created : actor.edited}
          name={v.author}
          via={v.via ?? undefined}
          isMe={Boolean(session.user?.display_name && v.author === session.user.display_name)}
          version={v.version}
          versionHref={`${diffBase}?to=${v.version}`}
          at={v.created_at}
          compact
        />
        {#if v.summary}
          <p class="summary">{v.summary}</p>
        {/if}
      </div>
    </li>
  {/each}
</ol>

{#if endText}
  <p class="end">{endText}</p>
{/if}

<style>
  .timeline {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }

  .entry {
    display: flex;
    align-items: flex-start;
    gap: var(--s-2);
    position: relative;
    padding: var(--s-2) 0;
  }

  .stream {
    position: relative;
    width: var(--s-6);
    align-self: stretch;
    flex-shrink: 0;
  }

  .trunk {
    position: absolute;
    left: var(--s-2);
    top: calc(-1 * var(--s-2));
    bottom: calc(-1 * var(--s-2));
    width: 1px;
    background: var(--line);
  }

  .entry:first-child .trunk {
    top: var(--s-3);
  }

  .entry:last-child .trunk {
    bottom: calc(100% - var(--s-3));
  }

  .branch {
    position: absolute;
    left: var(--s-2);
    top: var(--s-3);
    width: var(--s-3);
    height: 1px;
    background: var(--line);
  }

  .node {
    position: absolute;
    left: calc(var(--s-2) - (var(--dot) - 1px) / 2);
    top: calc(var(--s-3) - (var(--dot) - 1px) / 2);
    width: var(--dot);
    height: var(--dot);
    background: var(--surface);
    border: 1px solid var(--line-strong);
  }

  .entry[data-agent='true'] .node {
    left: calc(var(--s-2) + var(--s-3) - (var(--dot) - 1px) / 2);
    border-color: var(--action);
  }

  .pick {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: var(--s-6);
    cursor: pointer;
    flex-shrink: 0;
  }

  .checkbox {
    width: var(--target-min);
    height: var(--target-min);
    margin: 0;
    accent-color: var(--action);
    cursor: pointer;
  }

  .checkbox:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .content {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    padding-top: var(--s-0);
  }

  .summary {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink);
  }

  .hint,
  .end {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  @media (pointer: coarse) {
    .pick {
      min-width: var(--touch-target);
      min-height: var(--touch-target);
    }
  }
</style>
