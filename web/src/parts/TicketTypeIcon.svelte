<script>
  import { typeName } from '../app/strings/tickets.js'

  // The type glyph (DESIGN 4.5, 5.25): 16 px grid, 1.5 px stroke, square caps. Alone it carries the
  // type as its name; `decorative` is for a spot where the word sits right beside it.
  let { type, decorative = false } = $props()

  const PATHS = {
    task: ['M2.5 2.5 H13.5 V13.5 H2.5 Z', 'M5 8.5 L7 10.5 L11 6'],
    story: ['M4 2.5 H12 V13.5 L8 10.5 L4 13.5 Z'],
    bug: ['M5 6.5 H11 V10 A3 3 0 0 1 5 10 Z', 'M6 3 L7 5.5', 'M10 3 L9 5.5', 'M2.5 8 H5', 'M11 8 H13.5'],
    epic: ['M8 2.5 L14 6 L8 9.5 L2 6 Z', 'M2 9.5 L8 13 L14 9.5'],
    subtask: ['M2.5 2.5 H7 V7 H2.5 Z', 'M9 9 H13.5 V13.5 H9 Z', 'M4.75 7 V11.25 H9'],
  }

  let name = $derived(typeName(type))
</script>

<svg
  class="icon"
  data-type={type}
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
  {#if !decorative}<title>{name}</title>{/if}
  {#each PATHS[type] ?? PATHS.task as d (d)}<path {d} />{/each}
</svg>

<style>
  .icon {
    flex-shrink: 0;
    color: var(--ink-muted);
  }

  .icon[data-type='bug'] {
    color: var(--del-ink);
  }
</style>
