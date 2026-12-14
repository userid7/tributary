<script>
  import Button from '../ui/Button.svelte'
  import DataTable from '../ui/DataTable.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import InlineConfirm from '../ui/InlineConfirm.svelte'
  import Input from '../ui/Input.svelte'
  import Select from '../ui/Select.svelte'
  import { members as t, grants, roleOptions } from '../app/strings/members.js'
  import { roles } from '../app/strings/spaces.js'

  // Space admins only: the screen never renders this for anyone else.
  // onadd(username, role), onrole(username, role) and onremove(username) resolve to api results.
  let { members, spaceName, alert = undefined, onadd, onrole, onremove } = $props()

  let username = $state('')
  let newRole = $state('viewer')
  let addError = $state(undefined)
  let adding = $state(false)
  let confirming = $state(undefined)

  const columns = [
    { key: 'person', label: t.person },
    { key: 'access', label: t.access },
    { key: 'direct', label: t.direct },
    { key: 'actions', label: t.actions },
  ]

  async function submit(event) {
    event.preventDefault()
    if (adding) return
    addError = username.trim() ? undefined : t.usernameMissing
    if (addError) return
    adding = true
    const res = await onadd(username.trim(), newRole)
    adding = false
    if (res.ok) username = ''
    else addError = res.code === 'invalid' ? res.message : t.fail
  }

  function consequence(m) {
    const order = roleOptions.map((o) => o.value)
    const best = [...m.groups].sort((a, b) => order.indexOf(b.role) - order.indexOf(a.role))[0]
    return best ? t.keepGroup(best.role, best.name) : t.loseAccess(spaceName)
  }

  async function confirmRemove(m) {
    confirming = undefined
    await onremove(m.username)
  }
</script>

<div class="members">
  <ul class="explain">
    {#each t.explain as [role, text] (role)}
      <li><strong>{role}</strong> {text}</li>
    {/each}
  </ul>

  {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}

  <DataTable {columns} rows={members} rowKey="username" label={t.tableLabel} {confirming}>
    {#snippet cell(m, col)}
      {#if col.key === 'person'}
        <span class="name">{m.display_name}</span>
        <span class="muted mono">{m.username}</span>
      {:else if col.key === 'access'}
        <span class="role">{roles[m.role]}</span>
        <span class="muted">{grants(m)}</span>
      {:else if col.key === 'direct'}
        {#if m.direct}
          <span class="pick">
            <Select
              label={t.roleFor(m.display_name)}
              options={roleOptions}
              value={m.direct}
              onchange={(e) => onrole(m.username, e.currentTarget.value)}
            />
          </span>
        {:else}
          <span class="muted">{t.groupOnly}</span>
        {/if}
      {:else if m.direct}
        <Button size="mini" onclick={() => (confirming = m.username)}>{t.remove}<span class="sr"> {m.display_name}</span></Button>
      {/if}
    {/snippet}
    {#snippet confirmRow(m)}
      <InlineConfirm
        message={consequence(m)}
        confirmLabel={t.confirmRemove}
        cancelLabel={t.cancel}
        onConfirm={() => confirmRemove(m)}
        onCancel={() => (confirming = undefined)}
      />
    {/snippet}
  </DataTable>

  <form class="add" onsubmit={submit} novalidate>
    <h2 class="add-heading">{t.addHeading}</h2>
    <div class="fields">
      <Input label={t.username} hint={t.usernameHint} bind:value={username} error={addError} autocomplete="off" />
      <Select label={t.role} options={roleOptions} value={newRole} onchange={(e) => (newRole = e.currentTarget.value)} />
      <Button type="submit" variant="primary" loading={adding}>{adding ? t.adding : t.add}</Button>
    </div>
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
  .role {
    display: block;
    font-weight: 600;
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
