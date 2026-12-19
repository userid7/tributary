<script module>
  // Icons that only a lazy chunk needs (the editor toolbar) register here, so they stay out of the first load.
  export const extraIcons = {}
</script>

<script>
  const SIZES = new Set([12, 14, 16, 18])

  const ICONS = {
    search: [
      'M11.5 7 A4.5 4.5 0 1 1 2.5 7 A4.5 4.5 0 1 1 11.5 7 Z',
      'M10.5 10.5 L14 14',
    ],
    bell: [
      'M4.5 10.5 V6.5 A3.5 3.5 0 0 1 11.5 6.5 V10.5 L13 12 H3 L4.5 10.5 Z',
      'M6.5 14 H9.5',
    ],
    eye: [
      'M1.5 8 C3.5 4.5 5.5 3.5 8 3.5 C10.5 3.5 12.5 4.5 14.5 8 C12.5 11.5 10.5 12.5 8 12.5 C5.5 12.5 3.5 11.5 1.5 8 Z',
      'M10 8 A2 2 0 1 1 6 8 A2 2 0 1 1 10 8 Z',
    ],
    'eye-off': [
      'M6.5 3.8 C7 3.6 7.5 3.5 8 3.5 C10.5 3.5 12.5 4.5 14.5 8 C13.8 9.2 13 10.2 12.1 10.9',
      'M4 5.1 C3.1 5.8 2.2 6.8 1.5 8 C3.5 11.5 5.5 12.5 8 12.5 C8.8 12.5 9.5 12.4 10.2 12.1',
      'M2.5 2.5 L13.5 13.5',
    ],
    comment: [
      'M2.5 3 H13.5 V11 H7.5 L4.5 13.5 V11 H2.5 Z',
    ],
    paperclip: [
      'M13.5 7 L8 12.5 A3.18 3.18 0 0 1 3.5 8 L9.5 2 A2.12 2.12 0 0 1 12.5 5 L6.5 11 A1.06 1.06 0 0 1 5 9.5 L10.5 4',
    ],
    clock: [
      'M14 8 A6 6 0 1 1 2 8 A6 6 0 1 1 14 8 Z',
      'M8 4.5 V8 L10.5 9.5',
    ],
    chevron: [
      'M6 4 L10 8 L6 12',
    ],
    plus: [
      'M8 3 V13',
      'M3 8 H13',
    ],
    pencil: [
      'M11 2.5 L13.5 5 L5.5 13 H3 V10.5 Z',
      'M9.5 4 L12 6.5',
    ],
    trash: [
      'M2.5 4.5 H13.5',
      'M6 4.5 V2.5 H10 V4.5',
      'M4 4.5 L4.75 13.5 H11.25 L12 4.5',
      'M6.75 7 V11',
      'M9.25 7 V11',
    ],
    gear: [
      'M10 8 A2 2 0 1 1 6 8 A2 2 0 1 1 10 8 Z',
      'M12 8 A4 4 0 1 1 4 8 A4 4 0 1 1 12 8 Z',
      'M8 1.5 V3',
      'M8 13 V14.5',
      'M1.5 8 H3',
      'M13 8 H14.5',
      'M3.4 3.4 L4.5 4.5',
      'M11.5 11.5 L12.6 12.6',
      'M12.6 3.4 L11.5 4.5',
      'M4.5 11.5 L3.4 12.6',
    ],
    sun: [
      'M11 8 A3 3 0 1 1 5 8 A3 3 0 1 1 11 8 Z',
      'M8 1.5 V2.5',
      'M8 13.5 V14.5',
      'M1.5 8 H2.5',
      'M13.5 8 H14.5',
      'M3.4 3.4 L4.2 4.2',
      'M11.8 11.8 L12.6 12.6',
      'M12.6 3.4 L11.8 4.2',
      'M4.2 11.8 L3.4 12.6',
    ],
    moon: [
      'M13 9.5 A5.5 5.5 0 1 1 6.5 3 A4.5 4.5 0 0 0 13 9.5 Z',
    ],
    more: [
      'M3.5 8 H3.6',
      'M8 8 H8.1',
      'M12.5 8 H12.6',
    ],
    check: [
      'M3 8.5 L6.5 12 L13 4.5',
    ],
    close: [
      'M3.5 3.5 L12.5 12.5',
      'M12.5 3.5 L3.5 12.5',
    ],
    copy: [
      'M5.5 5.5 H13 V13 H5.5 Z',
      'M3 10.5 V3 H10.5',
    ],
    key: [
      'M8 8 A3 3 0 1 1 2 8 A3 3 0 1 1 8 8 Z',
      'M8 8 H14',
      'M11.5 8 V10.5',
      'M14 8 V11',
    ],
  }

  let { name, size = 16 } = $props()

  let paths = $derived(ICONS[name] ?? extraIcons[name])
  let px = $derived(SIZES.has(Number(size)) ? Number(size) : 16)

  $effect(() => {
    if (import.meta.env.DEV && !paths) {
      console.warn(`Unknown icon name: "${name}"`)
    }
  })
</script>

{#if paths}
  <svg
    class="icon"
    width={px}
    height={px}
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    stroke-width="1.5"
    stroke-linecap="square"
    stroke-linejoin="miter"
    aria-hidden="true"
  >
    {#each paths as d, i (i)}
      <path {d} />
    {/each}
  </svg>
{/if}

<style>
  .icon {
    display: block;
    flex-shrink: 0;
  }
</style>
