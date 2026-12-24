<script>
  import { priorityLabel, priorityName } from '../app/strings/tickets.js'

  // The priority glyph (DESIGN 4.5, 5.25). Highest and high are --del-ink, the rest --ink-muted.
  // `word` writes the priority next to the glyph (m14: a bare glyph has to be learnt). The pair is one
  // image named "Medium priority", so a screen reader hears it once, not glyph and word.
  let { priority, decorative = false, word = false } = $props()

  const PATHS = {
    highest: ['M4 7.5 L8 3.5 L12 7.5', 'M4 12.5 L8 8.5 L12 12.5'],
    high: ['M4 10 L8 6 L12 10'],
    medium: ['M3.5 6 H12.5', 'M3.5 10 H12.5'],
    low: ['M4 6 L8 10 L12 6'],
    lowest: ['M4 3.5 L8 7.5 L12 3.5', 'M4 8.5 L8 12.5 L12 8.5'],
  }

  let name = $derived(priorityLabel(priority))
</script>

{#snippet glyph(hidden)}
<svg
  class="icon"
  data-priority={priority}
  width="16"
  height="16"
  viewBox="0 0 16 16"
  fill="none"
  stroke="currentColor"
  stroke-width="1.5"
  stroke-linecap="square"
  stroke-linejoin="miter"
  role={hidden ? undefined : 'img'}
  aria-label={hidden ? undefined : name}
  aria-hidden={hidden ? 'true' : undefined}
>
  {#if !hidden}<title>{name}</title>{/if}
  {#each PATHS[priority] ?? PATHS.medium as d (d)}<path {d} />{/each}
</svg>
{/snippet}

{#if word}
  <span class="pair" role="img" aria-label={name}>
    {@render glyph(true)}<span class="word" aria-hidden="true">{priorityName(priority)}</span>
  </span>
{:else}
  {@render glyph(decorative)}
{/if}

<style>
  .pair {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
    white-space: nowrap;
  }

  .word {
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .icon {
    flex-shrink: 0;
    color: var(--ink-muted);
  }

  .icon[data-priority='highest'],
  .icon[data-priority='high'] {
    color: var(--del-ink);
  }
</style>
