<script>
  import Button from '../../ui/Button.svelte'
  import CreateGroupDialog from '../../parts/CreateGroupDialog.svelte'
  import SpaceMembers from '../../parts/SpaceMembers.svelte'

  // Sample content for the Showcase only.
  let dialogOpen = $state(false)

  const members = [
    { username: 'alex', display_name: 'Alex (sample)', role: 'admin', direct: 'admin', groups: [] },
    { username: 'blake', display_name: 'Blake (sample)', role: 'editor', direct: 'viewer', groups: [{ name: 'Platform', role: 'editor' }] },
    { username: 'casey', display_name: 'Casey (sample)', role: 'viewer', direct: null, groups: [{ name: 'Readers', role: 'viewer' }] },
  ]
  const spaceGroups = [
    { id: 1, name: 'Platform', description: 'Core infrastructure', role: 'editor', member_count: 2 },
    { id: 2, name: 'Readers', description: '', role: 'viewer', member_count: 1 },
  ]
  const availableGroups = [{ id: 3, name: 'Security', description: '', member_count: 3 }]

  const ok = async () => ({ ok: true })
  async function oncreate(name) {
    if (name.toLowerCase() === 'platform') {
      return { ok: false, status: 422, message: 'A group with that name already exists.' }
    }
    return { ok: true, data: { group: { id: 99, name } } }
  }
</script>

<section class="panel">
  <h2>Groups and space group roles</h2>
  <p class="note">Create group dialog and space members with group rows (DESIGN 5.19). Sample content. Entering "Platform" shows the duplicate error.</p>

  <div class="group">
    <h3>CreateGroupDialog</h3>
    <div>
      <Button variant="secondary" onclick={() => (dialogOpen = true)}>Create group</Button>
    </div>
    <CreateGroupDialog bind:open={dialogOpen} {oncreate} />
  </div>

  <div class="group">
    <h3>SpaceMembers with group rows and add-group form</h3>
    <SpaceMembers
      {members}
      {spaceGroups}
      {availableGroups}
      spaceName="Engineering"
      onadd={ok}
      onrole={ok}
      onremove={ok}
      onGroupAdd={ok}
      onGroupRole={ok}
      onGroupRemove={ok}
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
