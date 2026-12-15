<script>
  import Button from '../../ui/Button.svelte'
  import AgentScope from '../../parts/AgentScope.svelte'
  import ConnectFlow from '../../parts/ConnectFlow.svelte'
  import ConnectionCheck from '../../parts/ConnectionCheck.svelte'

  // Sample content for the Showcase only. The flow runs for real against these fakes.
  const noop = () => {}
  const secret = `trib_${'0123456789abcdef'.repeat(4)}`
  const labels = { ok: 'Create works', taken: 'Name already taken', fail: 'Create fails' }
  const polls = { first: 'First call arrives', never: 'No call ever', lost: 'Check fails', revoked: 'Key revoked' }
  let create = $state('ok')
  let poll = $state('first')
  let run = $state(0)
  let calls = 0

  async function oncreate(name) {
    calls = 0
    if (create === 'taken') return { ok: false, status: 422, message: 'You already have a key with that name. Choose another name.' }
    if (create === 'fail') return { ok: false, status: 0, message: 'Network request failed' }
    return { ok: true, data: { token: { id: 9, name }, secret } }
  }
  async function list() {
    calls += 1
    if (poll === 'lost') return { ok: false, status: 0, message: 'Network request failed' }
    const used = poll === 'first' && calls > 1
    const tokens = poll === 'revoked' ? [] : [{ id: 9, last_used_at: used ? 1 : null, client_last_seen: used ? 'claude-code' : null }]
    return { ok: true, data: { tokens } }
  }
  function choose(which, key) {
    if (which === 'create') create = key
    else poll = key
    run += 1
  }
</script>

<section class="panel">
  <h2>Connect an agent</h2>
  <p class="note">The live flow with fake create and check calls: pick an outcome, then walk the four steps. The check runs every second and the slow state starts after 8 seconds here. Sample content.</p>

  <div class="row">
    {#each Object.entries(labels) as [k, label] (k)}
      <Button variant={create === k ? 'primary' : 'secondary'} onclick={() => choose('create', k)}>{label}</Button>
    {/each}
  </div>
  <div class="row">
    {#each Object.entries(polls) as [k, label] (k)}
      <Button variant={poll === k ? 'primary' : 'secondary'} onclick={() => choose('poll', k)}>{label}</Button>
    {/each}
  </div>
  {#key run}
    <ConnectFlow person="Alex (sample)" base="https://wiki.example.com" create={oncreate} {list} pollMs={1000} slowMs={8000} />
  {/key}

  <h3>Agent scope</h3>
  <AgentScope />

  <h3>Connection check, every state</h3>
  <ConnectionCheck state="waiting" keyName="Claude Code (sample)" />
  <ConnectionCheck state="connected" keyName="Claude Code (sample)" client="claude-code" />
  <ConnectionCheck state="connected" keyName="Other (sample)" client="some-client" />
  <ConnectionCheck state="slow" keyName="Claude Code (sample)" />
  <ConnectionCheck state="waiting" keyName="Claude Code (sample)" failed />
  <ConnectionCheck state="revoked" keyName="Claude Code (sample)" onrestart={noop} />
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

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }
</style>
