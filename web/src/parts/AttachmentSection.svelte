<script>
  import Button from '../ui/Button.svelte'
  import FileDrop from '../ui/FileDrop.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import AttachmentList from './AttachmentList.svelte'
  import { attachments as t } from '../app/strings/attachments.js'

  let {
    files = [],
    uploads = [],
    canManage = false,
    isSpaceAdmin = false,
    maxMb = 25,
    pageTitle = '',
    confirming = $bindable(null),
    trashingId = null,
    trashError = '',
    trashedOpen = $bindable(false),
    trashedStatus = 'idle',
    trashedFiles = [],
    restoring = null,
    restoreError = '',
    dragActive = $bindable(false),
    agentMarker = undefined,
    onupload = undefined,
    onpreview = undefined,
    ontrash = undefined,
    ontoggletrashed = undefined,
    onrestore = undefined,
    onretrytrashed = undefined,
    oncancel = undefined,
    onretry = undefined,
    ondismiss = undefined,
  } = $props()

  const uid = $props.id()
  const trashedId = `trashed-attachments-${uid}`

  let TrashedPart = $state(null)
  $effect(() => {
    if (trashedOpen && isSpaceAdmin && !TrashedPart) {
      import('./TrashedAttachments.svelte').then((m) => (TrashedPart = m.default))
    }
  })

  let hasItems = $derived(files.length > 0 || uploads.length > 0)
  let visible = $derived(hasItems || isSpaceAdmin || (dragActive && canManage))

  function toggleTrashed() {
    const next = !trashedOpen
    trashedOpen = next
    ontoggletrashed?.(next)
  }
</script>

{#if visible}
  <section class="attachments-section" aria-labelledby={`att-head-${uid}`}>
    <div class="head-row">
      <h2 id={`att-head-${uid}`} class="heading">
        {t.heading}
        {#if files.length > 0}
          <span class="count">{t.count(files.length)}</span>
        {/if}
      </h2>
    </div>

    <FileDrop
      label={t.dropTitle(pageTitle)}
      hint={t.dropHint(maxMb)}
      disabled={!canManage}
      bind:active={dragActive}
      onfiles={onupload}
    >
      {#if trashError}
        <FormAlert title={t.trashErrorTitle} message={trashError} />
      {/if}

      {#if hasItems}
        <AttachmentList
          {files}
          {uploads}
          {canManage}
          {maxMb}
          bind:confirming
          {trashingId}
          {agentMarker}
          {onpreview}
          {ontrash}
          {oncancel}
          {onretry}
          {ondismiss}
        />
      {:else if isSpaceAdmin}
        <p class="empty">{t.emptyAdmin}</p>
      {/if}
    </FileDrop>

    {#if canManage}
      <p class="hint">{t.hint(maxMb)}</p>
    {/if}

    {#if isSpaceAdmin}
      <div class="trashed-controls">
        <Button
          variant="ghost"
          size="mini"
          aria-expanded={trashedOpen}
          aria-controls={trashedId}
          onclick={toggleTrashed}
        >
          {trashedOpen ? t.hideTrashed : t.showTrashed}
        </Button>
      </div>
      {#if trashedOpen && TrashedPart}
        <div id={trashedId} class="trashed-panel">
          <TrashedPart
            status={trashedStatus === 'idle' ? 'loading' : trashedStatus}
            files={trashedFiles}
            {restoring}
            {restoreError}
            {agentMarker}
            {onrestore}
            onretry={onretrytrashed}
          />
        </div>
      {/if}
    {/if}
  </section>
{/if}

<style>
  .attachments-section {
    display: flex;
    flex-direction: column;
    gap: var(--head-gap);
    padding-top: var(--section-gap);
    border-top: 1px solid var(--line);
    max-width: var(--content-max);
  }

  .head-row {
    display: flex;
    align-items: baseline;
    gap: var(--s-2);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
    color: var(--ink);
  }

  .count {
    margin-left: var(--s-2);
    font-size: var(--t-ui);
    font-weight: 400;
    color: var(--ink-muted);
  }

  .empty,
  .hint {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .trashed-controls {
    margin-left: calc(-1 * var(--s-2));
    display: flex;
    align-items: center;
  }

  .trashed-panel {
    margin-top: var(--s-1);
  }
</style>
