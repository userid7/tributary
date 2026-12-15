<script>
  import Button from '../../ui/Button.svelte'
  import MoveDialog from '../../parts/MoveDialog.svelte'
  import TreePicker from '../../parts/TreePicker.svelte'
  import { move as t } from '../../app/strings/move.js'
  import { pushToast } from '../../ui/toast.svelte.js'

  const samplePages = [
    { id: 1, parent_id: null, title: 'Overview', slug: 'overview', position: 0 },
    { id: 2, parent_id: null, title: 'Guides', slug: 'guides', position: 1 },
    { id: 3, parent_id: 2, title: 'Setup', slug: 'setup', position: 0 },
    { id: 4, parent_id: 3, title: 'Windows', slug: 'windows', position: 0 },
    { id: 5, parent_id: 2, title: 'Deploy', slug: 'deploy', position: 1 },
    { id: 6, parent_id: null, title: 'Changelog', slug: 'changelog', position: 2 },
  ]

  const guidesPage = { id: 2, parent_id: null, title: 'Guides', slug: 'guides' }

  let pickedParent = $state(1)
  let readyOpen = $state(false)
  let loadingOpen = $state(false)
  let errorOpen = $state(false)
  let failOpen = $state(false)

  async function onmoveSuccess(parentId, position) {
    const label = parentId === null ? t.topLevel : samplePages.find((p) => p.id === parentId)?.title
    pushToast({ message: `Moved Guides under ${label} at position ${position}.` })
    return { ok: true }
  }

  async function onmoveFail() {
    return {
      ok: false,
      status: 422,
      message: 'A page cannot be moved under one of its own child pages.',
    }
  }
</script>

<section class="panel">
  <h2>MoveDialog and TreePicker</h2>
  <p class="note">
    TreePicker radio list (top level first, current page and subtree disabled with reasons) and
    MoveDialog states: ready, loading tree, tree error, and refused move alert. Sample content.
  </p>

  <div class="group">
    <h3>MoveDialog states</h3>
    <div class="row">
      <Button variant="secondary" onclick={() => (readyOpen = true)}>Move dialog (ready)</Button>
      <Button variant="secondary" onclick={() => (loadingOpen = true)}>Move dialog (loading)</Button>
      <Button variant="secondary" onclick={() => (errorOpen = true)}>Move dialog (tree error)</Button>
      <Button variant="secondary" onclick={() => (failOpen = true)}>Move dialog (refused on submit)</Button>
    </div>
    <MoveDialog
      bind:open={readyOpen}
      spaceKey="eng"
      page={guidesPage}
      pages={samplePages}
      onmove={onmoveSuccess}
    />
    <MoveDialog
      bind:open={loadingOpen}
      spaceKey="eng"
      page={guidesPage}
      pages={[]}
      treeStatus="loading"
      onmove={onmoveSuccess}
    />
    <MoveDialog
      bind:open={errorOpen}
      spaceKey="eng"
      page={guidesPage}
      pages={[]}
      treeStatus="error"
      onretry={() => pushToast({ message: 'Retrying page tree load.' })}
      onmove={onmoveSuccess}
    />
    <MoveDialog
      bind:open={failOpen}
      spaceKey="eng"
      page={guidesPage}
      pages={samplePages}
      onmove={onmoveFail}
    />
  </div>

  <div class="grid">
    <div class="group">
      <h3>TreePicker, ready (disabled self and subtree)</h3>
      <TreePicker
        pages={samplePages}
        currentId={2}
        bind:value={pickedParent}
        label={t.parentLabel}
        topLevelLabel={t.topLevel}
        selfReason={t.selfReason}
        childReason={t.childReason}
        loadingLabel={t.loadingTree}
        emptyLabel={t.treeEmpty}
        errorTitle={t.treeErrorTitle}
        errorCause={t.treeError}
        retryLabel={t.retry}
      />
    </div>

    <div class="group">
      <h3>TreePicker, loading</h3>
      <TreePicker
        pages={[]}
        status="loading"
        label={t.parentLabel}
        topLevelLabel={t.topLevel}
        selfReason={t.selfReason}
        childReason={t.childReason}
        loadingLabel={t.loadingTree}
        emptyLabel={t.treeEmpty}
        errorTitle={t.treeErrorTitle}
        errorCause={t.treeError}
        retryLabel={t.retry}
      />
    </div>

    <div class="group">
      <h3>TreePicker, error</h3>
      <TreePicker
        pages={[]}
        status="error"
        label={t.parentLabel}
        topLevelLabel={t.topLevel}
        selfReason={t.selfReason}
        childReason={t.childReason}
        loadingLabel={t.loadingTree}
        emptyLabel={t.treeEmpty}
        errorTitle={t.treeErrorTitle}
        errorCause={t.treeError}
        retryLabel={t.retry}
        onretry={() => pushToast({ message: 'Retrying page tree load.' })}
      />
    </div>
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
  }

  h2,
  h3 {
    margin: 0;
  }

  h3 {
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(264px, 1fr));
    gap: var(--s-4);
  }
</style>
