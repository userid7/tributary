<script>
  import SpaceDetails from '../../parts/SpaceDetails.svelte'
  import SpaceMembers from '../../parts/SpaceMembers.svelte'

  // Sample content, not real people.
  const space = { key: 'eng', name: 'Engineering', description: 'How we build and run the product.', role: 'admin' }
  const members = [
    { username: 'alex', display_name: 'Alex (sample)', role: 'admin', direct: 'admin', groups: [] },
    { username: 'blake', display_name: 'Blake (sample)', role: 'editor', direct: 'viewer', groups: [{ name: 'Platform', role: 'editor' }] },
    { username: 'casey', display_name: 'Casey (sample)', role: 'viewer', direct: null, groups: [{ name: 'Readers', role: 'viewer' }] },
  ]
  const ok = async () => ({ ok: true })
  const invalid = async () => ({ ok: false, status: 422, code: 'invalid', message: 'No active user has that username.' })
  const failed = async () => ({ ok: false, status: 0, code: 'network', message: 'offline' })
</script>

<section class="panel">
  <h2>Space settings</h2>
  <p class="note">Details and Members tabs of a space (DESIGN 5.16, 5.19). Sample content. In the add form, any username shows the unknown-user message.</p>

  <div class="group">
    <h3>SpaceDetails, space admin</h3>
    <SpaceDetails {space} canEdit={true} onsave={ok} />
  </div>

  <div class="group">
    <h3>SpaceDetails, save fails (offline)</h3>
    <SpaceDetails {space} canEdit={true} onsave={failed} />
  </div>

  <div class="group">
    <h3>SpaceDetails, viewer or editor: read-only, no controls</h3>
    <SpaceDetails space={{ ...space, role: 'viewer' }} canEdit={false} onsave={ok} />
  </div>

  <div class="group">
    <h3>SpaceMembers, with a group row, a group-only row and Remove</h3>
    <SpaceMembers {members} spaceName={space.name} onadd={invalid} onrole={ok} onremove={ok} />
  </div>

  <div class="group">
    <h3>SpaceMembers, last-admin refusal</h3>
    <SpaceMembers
      members={members.slice(0, 1)}
      spaceName={space.name}
      alert={{ title: 'Nothing changed.', message: 'This space needs at least one admin.' }}
      onadd={ok}
      onrole={ok}
      onremove={ok}
    />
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
