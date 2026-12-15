<script>
  // diff: { inline: [{ op, text }], lines: [{ op, text, old_no, new_no }] } from the API.
  // Everything is drawn as text (never {@html}), so a page full of markup stays harmless.
  import { diff as t } from '../app/strings/diff.js'

  let { diff, mode = 'inline' } = $props()

  const sign = { insert: '+', delete: '-', equal: ' ' }
  const hint = { insert: t.added, delete: t.removed }
  let changed = $derived(diff.inline.some((s) => s.op !== 'equal'))
</script>

{#if !changed}
  <p class="same">{t.same}</p>
{:else if mode === 'raw'}
  <div class="raw" role="group" aria-label={t.rawLabel}>
    {#each diff.lines as line}
      <div class="line {line.op}">
        <span class="no" aria-hidden="true">{line.old_no ?? ''}</span>
        <span class="no" aria-hidden="true">{line.new_no ?? ''}</span>
        <span class="sign" aria-hidden="true">{sign[line.op]}</span>
        {#if hint[line.op]}<span class="sr-only">{hint[line.op]}:</span>{/if}
        <span class="text">{line.text}</span>
      </div>
    {/each}
  </div>
{:else}
  <p class="inline" aria-label={t.inlineLabel}>{#each diff.inline as span}{#if span.op === 'insert'}<ins aria-label={`${t.added}: ${span.text}`}>{span.text}</ins>{:else if span.op === 'delete'}<del aria-label={`${t.removed}: ${span.text}`}>{span.text}</del>{:else}{span.text}{/if}{/each}</p>
{/if}

<style>
  .same {
    margin: 0;
    color: var(--ink-muted);
    font-size: var(--t-ui);
  }

  .inline {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: var(--t-body);
    line-height: var(--t-body-lh);
  }

  ins,
  del {
    border-radius: var(--r-1);
  }

  ins {
    background: var(--add-bg);
    color: var(--add-ink);
    text-decoration: underline;
  }

  del {
    background: var(--del-bg);
    color: var(--del-ink);
    text-decoration: line-through;
  }

  .raw {
    font-family: var(--font-mono);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    overflow-x: auto;
  }

  .line {
    display: grid;
    grid-template-columns: 3ch 3ch 2ch 1fr;
    gap: var(--s-1);
    padding: 0 var(--s-2);
    min-width: max-content;
  }

  .insert {
    background: var(--add-bg);
    color: var(--add-ink);
  }

  .delete {
    background: var(--del-bg);
    color: var(--del-ink);
  }

  .no {
    text-align: right;
    color: var(--ink-muted);
    user-select: none;
  }

  .text {
    white-space: pre;
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
  }
</style>
