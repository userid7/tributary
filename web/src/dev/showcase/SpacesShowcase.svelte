<script>
  import SpaceList from '../../parts/SpaceList.svelte'
  import SpaceHome from '../../parts/SpaceHome.svelte'
  import CreateSpaceDialog from '../../parts/CreateSpaceDialog.svelte'
  import Button from '../../ui/Button.svelte'

  // Sample content, not real spaces.
  const spaces = [
    { key: 'eng', name: 'Engineering', description: '', role: 'admin' },
    { key: 'ops', name: 'Operations', description: '', role: 'editor' },
    { key: 'hr', name: 'People', description: '', role: 'viewer' },
  ]
  const described = { key: 'eng', name: 'Engineering', description: 'How we build and run the product.' }

  let open = $state(false)
  let lastCreate = $state('')
  async function oncreate(key, name) {
    lastCreate = `${name} (${key})`
    return key === 'taken'
      ? { ok: false, status: 422, message: 'That key is already taken. Choose another.' }
      : { ok: true }
  }
</script>

<section class="panel">
  <h2>Spaces</h2>
  <p class="note">Home space list, space home in each role and state, and the create dialog. Sample content. In the dialog, the key "taken" shows the duplicate message.</p>

  <div class="group">
    <h3>SpaceList (admin, editor, viewer)</h3>
    <SpaceList {spaces} label="Sample spaces" />
  </div>

  <div class="group">
    <h3>SpaceHome, editor, with description</h3>
    <SpaceHome space={{ ...described, role: 'editor' }} />
  </div>

  <div class="group">
    <h3>SpaceHome, admin, tickets off (Space settings in the header row, Turn on tickets: in this showcase there is no server, so pressing it shows the failure line)</h3>
    <SpaceHome space={{ ...described, role: 'admin', tickets_enabled: false }} />
  </div>

  <div class="group">
    <h3>SpaceHome, viewer, no description</h3>
    <SpaceHome space={{ ...described, description: '', role: 'viewer' }} />
  </div>

  <div class="group">
    <h3>CreateSpaceDialog</h3>
    <Button variant="secondary" onclick={() => (open = true)}>Create space</Button>
    {#if lastCreate}<p class="note">Submitted {lastCreate}.</p>{/if}
    <CreateSpaceDialog bind:open {oncreate} />
  </div>
</section>

<style>
  .panel {
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
  }

  .note {
    color: var(--ink-muted);
    font-size: var(--t-ui);
  }

  .group {
    margin-top: var(--s-5);
  }
</style>
