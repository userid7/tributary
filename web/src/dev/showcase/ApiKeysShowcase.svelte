<script>
  import ApiKeysPanel from '../../parts/ApiKeysPanel.svelte'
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
</script>

<section class="panel">
  <h2>API keys</h2>
  <p class="note">The Profile section in every state. Sample content.</p>

  <div class="group">
    <h3>No sign-in (keys come from the command line)</h3>
    <ApiKeysPanel status="no_login" username="owner" />
  </div>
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
</style>
