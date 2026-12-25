<script>
  import OnThisPage from './OnThisPage.svelte'
  import LinkedFrom from './LinkedFrom.svelte'
  import MentionedIn from './MentionedIn.svelte'
  import Watchers from './Watchers.svelte'
  import { formatSize, fileName, fileHref } from '../app/attachments.js'
  import { rail as t } from '../app/strings/rail.js'

  let {
    headings = [],
    linkedFrom = [],
    mentionedIn = [],
    watchers = null,
    attachments = [],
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
  let hasAttachments = $derived((attachments ?? []).length > 0)
  let onlyAttachments = $derived(hasAttachments && !hasHeadings && !hasBacklinks && !hasMentions && !hasWatchers)
</script>

{#if hasHeadings || hasBacklinks || hasMentions || hasAttachments || hasWatchers}
  <aside class="rail" class:only-attachments={onlyAttachments} aria-label={t.label}>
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
    {#if hasAttachments}
      <nav class="rail-attachments" aria-label={t.attachments}>
        <h2 class="rail-heading">{t.attachments}</h2>
        <p class="rail-count">{t.attachmentsCount(attachments.length)}</p>
        <ul class="rail-list">
          {#each attachments as file (file.id)}
            <li class="rail-item">
              <a class="rail-link" href={fileHref(file)}>
                <span class="rail-name">{fileName(file)}</span>
                <span class="rail-size">{formatSize(file.size)}</span>
              </a>
            </li>
          {/each}
        </ul>
      </nav>
    {/if}
    {#if hasWatchers}
      <Watchers label={t.watchers} text={t.watchersText(watchers.count, watchers.you)} />
    {/if}
  </aside>
{/if}

<style>
  .rail {
    display: flex;
    flex-direction: column;
    gap: var(--section-gap);
  }

  .rail-attachments {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .rail-heading {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .rail-count {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .rail-list {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .rail-link {
    margin-inline: calc(-1 * var(--s-2));
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--s-2);
    padding: var(--s-1) var(--s-2);
    border-radius: var(--r-1);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--action);
    text-decoration: none;
    transition: background-color var(--motion-fast), color var(--motion-fast);
  }

  .rail-link:hover {
    background: var(--hover);
    color: var(--action-hover);
    text-decoration: underline;
  }

  .rail-link:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .rail-name {
    overflow-wrap: anywhere;
  }

  .rail-size {
    font-family: var(--font-mono);
    font-size: var(--t-small);
    color: var(--ink-muted);
    flex-shrink: 0;
  }

  @media (max-width: 1179px) {
    .rail {
      padding-top: var(--section-gap);
      border-top: 1px solid var(--line);
    }

    .rail-attachments,
    .rail.only-attachments {
      display: none;
    }
  }
</style>
