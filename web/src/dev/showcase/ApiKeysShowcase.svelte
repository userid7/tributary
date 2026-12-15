<script>
  import Button from '../../ui/Button.svelte'
  import ApiKeysPanel from '../../parts/ApiKeysPanel.svelte'
  import CreateKeyDialog from '../../parts/CreateKeyDialog.svelte'
  import { keys as t } from '../../app/strings/apikeys.js'

  // Sample content for the Showcase only.
  const noon = Math.floor(Date.now() / 1000) - 3600
  const tokens = [
    { id: 2, name: 'Codex (sample)', created_at: noon - 86400 * 9, last_used_at: null, client_last_seen: null },
    { id: 1, name: 'Claude Code (sample)', created_at: noon - 86400 * 30, last_used_at: noon - 120, client_last_seen: 'claude-code' },
  ]
  const noop = () => {}
  let confirming = $state(undefined)
  const askOpen = 1

  let scenario = $state('ok')
  let dialogOpen = $state(false)
  const labels = { ok: 'Create a key', taken: 'Name already taken', slow: 'Creating (never finishes)', fail: 'Create fails' }

  async function oncreate(name) {
    if (scenario === 'taken') {
      return { ok: false, status: 422, message: 'You already have a key with that name. Choose another name.' }
    }
    if (scenario === 'slow') return new Promise(() => {})
    if (scenario === 'fail') return { ok: false, status: 0, message: 'Network request failed' }
    return { ok: true, data: { token: { id: 9, name }, secret: `trib_${'0123456789abcdef'.repeat(4)}` } }
  }
  function open(kind) {
    scenario = kind
    dialogOpen = true
  }
</script>

<section class="panel">
  <h2>API keys</h2>
  <p class="note">The Profile section in every state, and the create key dialog with its secret reveal. Sample content.</p>

  <div class="group">
    <h3>Loading</h3>
    <ApiKeysPanel status="loading" onconnect={noop} onretry={noop} onrevoke={noop} />
  </div>
  <div class="group">
    <h3>Load failed</h3>
    <ApiKeysPanel status="error" onconnect={noop} onretry={noop} onrevoke={noop} />
  </div>
  <div class="group">
    <h3>Empty</h3>
    <ApiKeysPanel status="ready" tokens={[]} onconnect={noop} onretry={noop} onrevoke={noop} />
  </div>
  <div class="group">
    <h3>Keys (revoke with the inline confirm)</h3>
    <ApiKeysPanel status="ready" {tokens} bind:confirming onconnect={noop} onretry={noop} onrevoke={noop} />
  </div>
  <div class="group">
    <h3>Revoke confirm open</h3>
    <ApiKeysPanel status="ready" {tokens} confirming={askOpen} onconnect={noop} onretry={noop} onrevoke={noop} />
  </div>
  <div class="group">
    <h3>Revoking</h3>
    <ApiKeysPanel status="ready" {tokens} revokingId={1} onconnect={noop} onretry={noop} onrevoke={noop} />
  </div>
  <div class="group">
    <h3>Revoke failed</h3>
    <ApiKeysPanel
      status="ready"
      {tokens}
      alert={{ title: t.revokeFailTitle, message: t.revokeFail }}
      onconnect={noop}
      onretry={noop}
      onrevoke={noop}
    />
  </div>

  <div class="group">
    <h3>CreateKeyDialog</h3>
    <div class="row">
      {#each Object.entries(labels) as [kind, label] (kind)}
        <Button variant="secondary" onclick={() => open(kind)}>{label}</Button>
      {/each}
    </div>
    <CreateKeyDialog bind:open={dialogOpen} person="Alex (sample)" {oncreate} />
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

  .note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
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
</style>
