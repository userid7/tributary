<script>
  import OnThisPage from './OnThisPage.svelte'
  import LinkedFrom from './LinkedFrom.svelte'
  import MentionedIn from './MentionedIn.svelte'
  import Watchers from './Watchers.svelte'
  import { rail as t } from '../app/strings/rail.js'

  let {
    headings = [],
    linkedFrom = [],
    mentionedIn = [],
    watchers = null,
    currentSpaceKey = '',
    activeId = '',
    canEdit = false,
    linkingId = null,
    linkError = '',
    onselect = undefined,
    onlinkmention = undefined,
  } = $props()

  let hasHeadings = $derived(
    (headings ?? []).some(
      (h) => (h.level === 2 || h.level === 3) && typeof h.text === 'string' && h.text.trim() !== '',
    ),
  )
  let hasBacklinks = $derived((linkedFrom ?? []).length > 0)
  let hasMentions = $derived((mentionedIn ?? []).length > 0 || Boolean(linkError))
  let hasWatchers = $derived((watchers?.count ?? 0) > 0)
</script>

{#if hasHeadings || hasBacklinks || hasMentions || hasWatchers}
  <aside class="rail" aria-label={t.label}>
    <OnThisPage {headings} {activeId} label={t.onThisPage} {onselect} />
    <LinkedFrom
      pages={linkedFrom}
      {currentSpaceKey}
      label={t.linkedFrom}
      countLabel={t.linkedCount}
    />
    <MentionedIn
      pages={mentionedIn}
      {currentSpaceKey}
      label={t.mentionedIn}
      countLabel={t.mentionedCount}
      canLink={canEdit}
      linkLabel={t.linkIt}
      linkingLabel={t.linking}
      busyId={linkingId}
      errorTitle={t.linkErrorTitle}
      error={linkError}
      onlink={onlinkmention}
    />
    {#if hasWatchers}
      <Watchers label={t.watchers} text={t.watchersText(watchers.count, watchers.you)} />
    {/if}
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
