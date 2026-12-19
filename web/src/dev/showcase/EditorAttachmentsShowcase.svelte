<script>
  import { onMount } from 'svelte'
  import UploadPlaceholder from '../../editor/UploadPlaceholder.svelte'
  import EditorAttachments from '../../editor/EditorAttachments.svelte'
  import Loading from '../../ui/Loading.svelte'
  import { pushToast } from '../../ui/toast.svelte.js'
  import { toolbar, edit as e } from '../../app/strings/editor.js'

  const files = [
    { id: 1, filename: 'architecture.png', mime: 'image/png', size: 245760, url: '/_showcase-missing.png', uploaded_by: { display_name: 'Rina Putri' } },
    { id: 2, filename: 'rollout-plan.pdf', mime: 'application/pdf', size: 2516582, url: '/_showcase', uploaded_by: { display_name: 'Bayu Santoso' } },
  ]
  const attach = { spaceKey: 'showcase', pageId: 1, title: 'Release checklist', files }
  const say = (message) => () => pushToast({ message })

  // The real editor with a page to attach to, loaded the way the edit screen loads it.
  let Editor = $state(null)
  onMount(() => import('../../editor/Editor.svelte').then((m) => (Editor = m.default)))
</script>

<section class="panel">
  <h2>Attachments in the editor (DESIGN 5.24, FRONTEND 5.1)</h2>
  <p class="note">
    UploadPlaceholder (uploading, failed, too large), EditorAttachments (with files, empty) and the editor with its Attach file toolbar item, paste and drop. Sample data; uploads in the live editor need a running server.
  </p>

  <div class="group">
    <h3>UploadPlaceholder: uploading</h3>
    <UploadPlaceholder name="screenshot.png" loaded={629146} total={1048576} state="uploading" oncancel={say('Cancelled.')} />
  </div>

  <div class="group">
    <h3>UploadPlaceholder: failed</h3>
    <UploadPlaceholder name="screenshot.png" state="failed" onretry={say('Trying again.')} onremove={say('Removed.')} />
  </div>

  <div class="group">
    <h3>UploadPlaceholder: too large</h3>
    <UploadPlaceholder name="demo.mov" total={146800640} state="too_large" onremove={say('Removed.')} />
  </div>

  <div class="group">
    <h3>EditorAttachments: with files</h3>
    <EditorAttachments {files} oninsert={(f) => pushToast({ message: `Inserted ${f.filename} at your cursor.` })} />
  </div>

  <div class="group">
    <h3>EditorAttachments: no files yet</h3>
    <EditorAttachments files={[]} />
  </div>

  <div class="group">
    <h3>Editor on a saved page (Attach file on, Insert in page works)</h3>
    {#if Editor}
      <Editor markdown={'Click in the text, then Insert in page.\n'} labels={toolbar} {attach} />
    {:else}
      <Loading variant="rows" label={e.loadingEditor} />
    {/if}
  </div>

  <div class="group">
    <h3>Editor on a page not saved yet (Attach file off, with the reason)</h3>
    {#if Editor}
      <Editor markdown={'A new page has nothing to attach to yet.\n'} labels={toolbar} />
    {/if}
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-5);
    padding: var(--s-5);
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

  .note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
</style>
