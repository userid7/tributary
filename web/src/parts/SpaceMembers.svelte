<script>
  import Button from '../ui/Button.svelte'
  import DataTable from '../ui/DataTable.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import InlineConfirm from '../ui/InlineConfirm.svelte'
  import Select from '../ui/Select.svelte'
  import Tag from '../ui/Tag.svelte'
  import PeoplePicker from './PeoplePicker.svelte'
  import { members as t, grants, roleOptions } from '../app/strings/members.js'
  import { refocus } from '../app/focus.js'
  import { roles } from '../app/strings/spaces.js'

  // Space admins only: the screen never renders this for anyone else.
  let {
    members,
    spaceGroups = [],
    availableGroups = [],
    spaceName,
    alert = undefined,
    onadd,
    onrole,
    onremove,
    onGroupAdd = undefined,
    onGroupRole = undefined,
    onGroupRemove = undefined,
  } = $props()

  let username = $state('')
  let newRole = $state('viewer')
  let addError = $state(undefined)
  let adding = $state(false)

  let selectedGroupId = $state('')
  let newGroupRole = $state('viewer')
  let addGroupError = $state(undefined)
  let addingGroup = $state(false)

  let confirming = $state(undefined)
  let addHeading = $state(null)

  const columns = [
    { key: 'person', label: t.person },
    { key: 'access', label: t.access },
    { key: 'direct', label: t.direct },
    { key: 'actions', label: t.actions, actions: true },
  ]

  let rows = $derived([
    ...members.map((m) => ({ key: `u:${m.username}`, kind: 'user', ...m })),
    ...spaceGroups.map((g) => ({ key: `g:${g.id}`, kind: 'group', ...g })),
  ])

  let groupOptions = $derived(availableGroups.map((g) => ({ value: String(g.id), label: g.name })))

  $effect(() => {
    if (!selectedGroupId || !availableGroups.some((g) => String(g.id) === selectedGroupId)) {
      selectedGroupId = availableGroups[0] ? String(availableGroups[0].id) : ''
    }
  })

  async function submit(event) {
    event.preventDefault()
    if (adding) return
    addError = username.trim() ? undefined : t.usernameMissing
    if (addError) return
    adding = true
    const form = event.target
    const res = await onadd(username.trim(), newRole)
    adding = false
    if (res.ok) username = ''
    else addError = res.code === 'invalid' ? res.message : t.fail
    refocus(() => form.querySelector('input'))
  }

  async function submitGroup(event) {
    event.preventDefault()
    if (addingGroup || !onGroupAdd) return
    const target = availableGroups.find((g) => String(g.id) === selectedGroupId)
    addGroupError = target ? undefined : t.groupMissing
    if (addGroupError) return
    addingGroup = true
    const form = event.target
    const res = await onGroupAdd(target.id, target.name, newGroupRole)
    addingGroup = false
    if (!res.ok) addGroupError = res.code === 'invalid' ? res.message : t.fail
    // The last group added removes the select: the heading then.
    refocus(() => form.querySelector('select') ?? form.querySelector('h2'))
  }

  function consequence(row) {
    if (row.kind === 'group') {
      return t.removeGroupConfirm(row.name, spaceName)
    }
    const order = roleOptions.map((o) => o.value)
    const best = [...row.groups].sort((a, b) => order.indexOf(b.role) - order.indexOf(a.role))[0]
    return best ? t.keepGroup(best.role, best.name) : t.loseAccess(spaceName)
  }

  async function confirmRemove(row) {
    confirming = undefined
    if (row.kind === 'group') {
      await onGroupRemove?.(row.id)
    } else {
      await onremove(row.username)
    }
    refocus(() => addHeading)
  }
</script>

<div class="members">
  <ul class="explain">
    {#each t.explain as [role, text] (role)}
      <li><strong>{role}</strong> {text}</li>
    {/each}
  </ul>

  {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}

  <DataTable {columns} {rows} rowKey="key" label={t.tableLabel} {confirming}>
    {#snippet cell(row, col)}
      {#if row.kind === 'user'}
        {#if col.key === 'person'}
          <span class="name">{row.display_name}</span>
          <span class="muted mono">{row.username}</span>
        {:else if col.key === 'access'}
          <span class="role">{roles[row.role]}</span>
          <span class="muted">{grants(row)}</span>
        {:else if col.key === 'direct'}
          {#if row.direct}
            <span class="pick">
              <Select
                label={t.roleFor(row.display_name)}
                options={roleOptions}
                value={row.direct}
                onchange={(e) => onrole(row.username, e.currentTarget.value)}
              />
            </span>
          {:else}
            <span class="muted">{t.groupOnly}</span>
          {/if}
        {:else if row.direct}
          <Button size="mini" onclick={() => (confirming = row.key)}>{t.remove}<span class="sr"> {row.display_name}</span></Button>
        {/if}
      {:else}
        {#if col.key === 'person'}
          <span class="group-cell">
            <span class="group-name">{row.name}</span>
            <Tag text={t.groupTag} mono />
          </span>
        {:else if col.key === 'access'}
          <span class="role">{roles[row.role]}</span>
          <span class="muted">{t.groupAccess(row.member_count)}</span>
        {:else if col.key === 'direct'}
          <span class="pick">
            <Select
              label={t.roleFor(row.name)}
              options={roleOptions}
              value={row.role}
              onchange={(e) => onGroupRole?.(row.id, e.currentTarget.value)}
            />
          </span>
        {:else}
          <Button size="mini" onclick={() => (confirming = row.key)}>{t.remove}<span class="sr"> {row.name}</span></Button>
        {/if}
      {/if}
    {/snippet}
    {#snippet confirmRow(row)}
      <InlineConfirm
        message={consequence(row)}
        confirmLabel={t.confirmRemove}
        cancelLabel={t.cancel}
        onConfirm={() => confirmRemove(row)}
        onCancel={() => (confirming = undefined)}
      />
    {/snippet}
  </DataTable>

  <form class="add" onsubmit={submit} novalidate>
    <h2 class="add-heading" tabindex="-1" bind:this={addHeading}>{t.addHeading}</h2>
    <div class="fields">
      <PeoplePicker label={t.username} hint={t.usernameHint} bind:value={username} error={addError} />
      <Select label={t.role} options={roleOptions} value={newRole} onchange={(e) => (newRole = e.currentTarget.value)} />
      <Button type="submit" variant="primary" loading={adding}>{adding ? t.adding : t.add}</Button>
    </div>
  </form>

  <form class="add" onsubmit={submitGroup} novalidate>
    <h2 class="add-heading" tabindex="-1">{t.addGroupHeading}</h2>
    {#if availableGroups.length > 0}
      <div class="fields">
        <Select label={t.group} options={groupOptions} bind:value={selectedGroupId} error={addGroupError} />
        <Select
          label={t.groupRole}
          options={roleOptions}
          value={newGroupRole}
          onchange={(e) => (newGroupRole = e.currentTarget.value)}
        />
        <Button type="submit" variant="secondary" loading={addingGroup}>{addingGroup ? t.adding : t.addGroup}</Button>
      </div>
    {:else}
      <p class="muted">{spaceGroups.length > 0 ? t.allGroupsAdded : t.noGroupsAvailable}</p>
    {/if}
  </form>
</div>

<style>
  .members {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .explain {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .name,
  .role,
  .group-name {
    display: block;
    font-weight: 600;
  }

  .group-cell {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }

  .muted {
    display: block;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .mono {
    font-family: var(--font-mono);
  }

  /* The select keeps its label for screen readers and hides it from the eye: the column says it. */
  .sr,
  .pick :global(.label) {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .add-heading {
    margin: 0 0 var(--s-2);
    font-size: var(--t-h4);
    line-height: var(--t-h4-lh);
    font-weight: 600;
  }

  .fields {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--s-3);
  }
</style>
