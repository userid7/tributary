<script>
  import Tabs from '../../ui/Tabs.svelte'
  import DataTable from '../../ui/DataTable.svelte'
  import InlineConfirm from '../../ui/InlineConfirm.svelte'
  import ConfirmDialog from '../../ui/ConfirmDialog.svelte'
  import Menu from '../../ui/Menu.svelte'
  import MenuItem from '../../ui/MenuItem.svelte'
  import Popover from '../../ui/Popover.svelte'
  import Button from '../../ui/Button.svelte'
  import { pushToast } from '../../ui/toast.svelte.js'

  const items = [
    { id: 'details', label: 'Details', href: '#details' },
    { id: 'members', label: 'Members and roles', href: '#members' },
    { id: 'trash', label: 'Trash', href: '#trash' },
  ]
  let linkCurrent = $state('members')
  let panelCurrent = $state('details')

  const columns = [
    { key: 'name', label: 'Name' },
    { key: 'role', label: 'Role' },
    { key: 'act', label: 'Actions', actions: true },
  ]
  const rows = [
    { id: 1, name: 'Rina Putri', role: 'editor' },
    { id: 2, name: 'Dewi Lestari', role: 'viewer' },
    { id: 3, name: 'Sample without a role (the empty cell is left out on phones)', role: '' },
  ]
  let confirming = $state(2)

  let plainOpen = $state(false)
  let typedOpen = $state(false)
</script>

<section class="panel">
  <h2>Tabs</h2>
  <p class="note">Links mode (each tab its own URL, aria-current) and panels mode (arrow keys, Home, End, roving tab index).</p>
  <div class="group">
    <h3>Links</h3>
    <Tabs {items} current={linkCurrent} label="Space settings" />
  </div>
  <div class="group">
    <h3>Panels</h3>
    <Tabs {items} bind:current={panelCurrent} mode="panels" label="Settings sections">
      {#snippet panel(id)}<p class="note">Panel for {id}.</p>{/snippet}
    </Tabs>
  </div>
</section>

<section class="panel">
  <h2>DataTable and InlineConfirm</h2>
  <p class="note">Header row, dividers, actions on the right. Under 640 px each row is a short block: a title line with the actions at its end, then label and value lines. The second row shows its inline confirm.</p>
  <DataTable {columns} {rows} {confirming} label="Members">
    {#snippet cell(row, col)}
      {#if col.key === 'act'}
        <Button size="mini" variant="destructive" onclick={() => (confirming = row.id)}>Remove</Button>
      {:else}{row[col.key]}{/if}
    {/snippet}
    {#snippet confirmRow(row)}
      <InlineConfirm
        message={`${row.name} loses access to Engineering at once.`}
        confirmLabel="Remove member"
        onConfirm={() => { confirming = undefined; pushToast({ message: 'Member removed.' }) }}
        onCancel={() => (confirming = undefined)}
      />
    {/snippet}
  </DataTable>
  <div class="group">
    <h3>Empty</h3>
    <DataTable {columns} rows={[]} label="No members" />
  </div>
</section>

<section class="panel">
  <h2>ConfirmDialog</h2>
  <p class="note">Plain confirm, and typed confirm where the button stays disabled until the key matches exactly.</p>
  <div class="row">
    <Button variant="destructive" onclick={() => (plainOpen = true)}>Purge page</Button>
    <Button variant="destructive" onclick={() => (typedOpen = true)}>Delete space</Button>
  </div>
  <ConfirmDialog bind:open={plainOpen} title="Purge page" message="This can't be undone." confirmLabel="Purge" onConfirm={() => pushToast({ message: 'Page purged.' })} />
  <ConfirmDialog bind:open={typedOpen} title="Delete space" message="This deletes every page in Engineering and can't be undone." confirmLabel="Delete space" typeToConfirm="eng" onConfirm={() => pushToast({ message: 'Space deleted.' })} />
</section>

<section class="panel">
  <h2>Menu and Popover</h2>
  <p class="note">Menu: arrow keys, Home, End, Escape and outside click close, focus returns to the trigger. Popover: anchored panel, aligned start or end.</p>
  <div class="row">
    <Menu label="Page actions">
      <MenuItem>Rename</MenuItem>
      <MenuItem disabled>Move</MenuItem>
      <MenuItem danger>Move to trash</MenuItem>
    </Menu>
    <Menu label="Menu, aligned end" align="end" variant="ghost">
      <MenuItem>Profile</MenuItem>
      <MenuItem>Log out</MenuItem>
    </Menu>
    <Popover label="Notifications">
      <p class="note">You're all caught up.</p>
      <Button size="mini">Mark all read</Button>
    </Popover>
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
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
    align-items: center;
    gap: var(--s-2);
  }
</style>
