<script>
  import DataTable from './DataTable.svelte'
  import Button from './Button.svelte'
  let { empty = false } = $props()
  let confirming = $state()
  const columns = [{ key: 'name', label: 'Name' }, { key: 'role', label: 'Role' }, { key: 'act', label: 'Actions', actions: true }]
  const rows = [{ id: 1, name: 'Rina', role: 'editor' }, { id: 2, name: 'Dewi', role: 'viewer' }]
</script>

<DataTable {columns} rows={empty ? [] : rows} {confirming} label="Members">
  {#snippet cell(row, col)}
    {#if col.key === 'act'}
      <Button size="mini" onclick={() => (confirming = row.id)}>Remove {row.name}</Button>
    {:else}{row[col.key]}{/if}
  {/snippet}
  {#snippet confirmRow(row)}<p>Confirm removing {row.name}</p>{/snippet}
</DataTable>
