<script>
  import OnThisPage from './OnThisPage.svelte'
  import LinkedFrom from './LinkedFrom.svelte'
  import { rail as t } from '../app/strings/rail.js'

  let {
    headings = [],
    linkedFrom = [],
    currentSpaceKey = '',
    activeId = '',
    onselect = undefined,
  } = $props()

  let hasHeadings = $derived(
    (headings ?? []).some(
      (h) => (h.level === 2 || h.level === 3) && typeof h.text === 'string' && h.text.trim() !== '',
    ),
  )
  let hasBacklinks = $derived((linkedFrom ?? []).length > 0)
</script>

{#if hasHeadings || hasBacklinks}
  <aside class="rail" aria-label={t.label}>
    <OnThisPage {headings} {activeId} label={t.onThisPage} {onselect} />
    <LinkedFrom
      pages={linkedFrom}
      {currentSpaceKey}
      label={t.linkedFrom}
      countLabel={t.linkedCount}
    />
  </aside>
{/if}

<style>
  .rail {
    display: flex;
    flex-direction: column;
    gap: var(--s-6);
  }

  @media (max-width: 1179px) {
    .rail {
      padding-top: var(--s-5);
      border-top: 1px solid var(--line);
    }
  }
</style>
