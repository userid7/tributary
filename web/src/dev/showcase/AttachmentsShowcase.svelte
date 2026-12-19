<script>
  import Button from '../../ui/Button.svelte'
  import FileDrop from '../../ui/FileDrop.svelte'
  import ProgressBar from '../../ui/ProgressBar.svelte'
  import AttachmentList from '../../parts/AttachmentList.svelte'
  import AttachmentSection from '../../parts/AttachmentSection.svelte'
  import ImagePreviewDialog from '../../parts/ImagePreviewDialog.svelte'
  import TrashedAttachments from '../../parts/TrashedAttachments.svelte'
  import RightRail from '../../parts/RightRail.svelte'
  import { pushToast } from '../../ui/toast.svelte.js'

  const now = Math.floor(Date.now() / 1000)

  const sampleFiles = [
    {
      id: 1,
      filename: 'architecture.png',
      mime: 'image/png',
      size: 245760,
      url: '/_showcase-missing.png',
      uploaded_by: { id: 2, username: 'rina', display_name: 'Rina Putri' },
      via: 'Claude Code',
      created_at: now - 3600,
    },
    {
      id: 2,
      filename: 'rollout-plan.pdf',
      mime: 'application/pdf',
      size: 2516582,
      url: '/_showcase',
      uploaded_by: { id: 3, username: 'bayu', display_name: 'Bayu Santoso' },
      via: null,
      created_at: now - 7200,
    },
  ]

  const sampleUploads = [
    { id: 'u1', name: 'release-notes.md', loaded: 1153433, total: 2516582, state: 'uploading' },
    { id: 'u2', name: 'archive.zip', loaded: 0, total: 188743680, state: 'too_large' },
    { id: 'u3', name: 'metrics.csv', loaded: 0, total: 4096, state: 'failed' },
  ]

  const sampleTrashed = [
    {
      id: 9,
      filename: 'old-wireframe.png',
      mime: 'image/png',
      size: 81920,
      uploaded_by: { id: 2, username: 'rina', display_name: 'Rina Putri' },
      deleted_at: now - 1800,
    },
  ]

  let previewOpen = $state(false)
  let previewFile = $state(sampleFiles[0])
  let confirmingId = $state(2)
  let dropActive = $state(true)
</script>

<section class="panel">
  <h2>Attachments (DESIGN 5.24, FRONTEND 5.1)</h2>
  <p class="note">
    FileDrop, ProgressBar, AttachmentList (editor, uploads, errors, inline confirm, viewer), AttachmentSection (admin empty), ImagePreviewDialog, TrashedAttachments, and RightRail attachments. Sample data.
  </p>

  <div class="group">
    <h3>ProgressBar and FileDrop (active drop target)</h3>
    <ProgressBar
      label="Uploading release-notes.md"
      value={46}
      text="Uploading, 1.1 of 2.4 MB"
    />
    <FileDrop
      label="Drop to attach to Release checklist"
      hint="Up to 25 MB per file. Several files at once are fine."
      bind:active={dropActive}
      onfiles={(files) => pushToast({ message: `Dropped ${files.length} file(s).` })}
    >
      <p class="drop-sample">Drop files here or use Attach file in the title row.</p>
    </FileDrop>
  </div>

  <div class="group">
    <h3>AttachmentList: uploading, too large, failed, list, and inline confirm (editor)</h3>
    <AttachmentList
      files={sampleFiles}
      uploads={sampleUploads}
      canManage={true}
      maxMb={25}
      bind:confirming={confirmingId}
      onpreview={(file) => {
        previewFile = file
        previewOpen = true
      }}
      ontrash={(file) => pushToast({ message: `Moved ${file.filename} to the trash.` })}
      oncancel={(id) => pushToast({ message: `Cancelled ${id}.` })}
      onretry={(id) => pushToast({ message: `Retrying ${id}.` })}
      ondismiss={(id) => pushToast({ message: `Dismissed ${id}.` })}
    />
  </div>

  <div class="group">
    <h3>AttachmentList: viewer (no trash buttons)</h3>
    <AttachmentList
      files={sampleFiles}
      canManage={false}
      onpreview={(file) => {
        previewFile = file
        previewOpen = true
      }}
    />
  </div>

  <div class="group">
    <h3>AttachmentSection: space admin on a page with no files</h3>
    <AttachmentSection
      files={[]}
      uploads={[]}
      canManage={true}
      isSpaceAdmin={true}
      maxMb={25}
      pageTitle="Release checklist"
      trashedStatus="ready"
      trashedFiles={sampleTrashed}
      onrestore={(id) => pushToast({ message: `Restored ${id}.` })}
    />
  </div>

  <div class="group">
    <h3>ImagePreviewDialog</h3>
    <div class="row">
      <Button
        variant="secondary"
        onclick={() => {
          previewFile = sampleFiles[0]
          previewOpen = true
        }}
      >
        Open image preview
      </Button>
    </div>
    <ImagePreviewDialog file={previewFile} bind:open={previewOpen} />
  </div>

  <div class="group">
    <h3>TrashedAttachments: loading, empty, load failed, list, restoring, restore failed</h3>
    <div class="stack">
      <TrashedAttachments status="loading" />
      <TrashedAttachments status="ready" files={[]} />
      <TrashedAttachments status="error" onretry={() => pushToast({ message: 'Retrying trashed files.' })} />
      <TrashedAttachments status="ready" files={sampleTrashed} onrestore={() => pushToast({ message: 'Restored.' })} />
      <TrashedAttachments status="ready" files={sampleTrashed} restoring={9} />
      <TrashedAttachments
        status="ready"
        files={sampleTrashed}
        restoreError="Check your connection and try again."
      />
    </div>
  </div>

  <div class="group">
    <h3>RightRail: Attachments (hidden below 1180 px)</h3>
    <div class="rail-frame">
      <RightRail
        headings={[{ level: 2, text: 'Overview', id: 'overview' }]}
        attachments={sampleFiles}
        currentSpaceKey="eng"
      />
    </div>
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding: var(--s-4);
    background: var(--chrome);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  h2 {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 600;
  }

  h3 {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .note,
  .drop-sample {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .group,
  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }

  .row {
    display: flex;
    gap: var(--s-2);
  }

  .rail-frame {
    width: var(--rail-w);
    max-width: 100%;
    padding: var(--s-4);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }
</style>
