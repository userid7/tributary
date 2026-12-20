<script>
  import { priorityLabel, priorityName } from '../app/strings/tickets.js'

  // The priority glyph (DESIGN 4.5, 5.25). Highest and high are --del-ink, the rest --ink-muted.
  let { priority, decorative = false } = $props()

  const PATHS = {
    highest: ['M4 7.5 L8 3.5 L12 7.5', 'M4 12.5 L8 8.5 L12 12.5'],
    high: ['M4 10 L8 6 L12 10'],
    medium: ['M3.5 6 H12.5', 'M3.5 10 H12.5'],
    low: ['M4 6 L8 10 L12 6'],
    lowest: ['M4 3.5 L8 7.5 L12 3.5', 'M4 8.5 L8 12.5 L12 8.5'],
  }

  let name = $derived(priorityLabel(priority))
</script>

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
  role={decorative ? undefined : 'img'}
  aria-label={decorative ? undefined : name}
  aria-hidden={decorative ? 'true' : undefined}
>
  {#if !decorative}<title>{priorityName(priority)} priority</title>{/if}
  {#each PATHS[priority] ?? PATHS.medium as d (d)}<path {d} />{/each}
</svg>

<style>
  .icon {
    flex-shrink: 0;
    color: var(--ink-muted);
  }

  .icon[data-priority='highest'],
  .icon[data-priority='high'] {
    color: var(--del-ink);
  }
</style>
