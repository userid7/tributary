<script>
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { api } from '../app/api.js'
  import { settings as t } from '../app/strings/settings.js'
  import { refocus } from '../app/focus.js'
  import SpaceMembers from './SpaceMembers.svelte'

  // Loads and changes the member list and group roles of one space. onchanged() lets the screen
  // re-read the space afterwards: you may just have lowered your own role.
  let { spaceKey, spaceName, onchanged } = $props()

  let members = $state(null)
  let spaceGroups = $state([])
  let availableGroups = $state([])
  let failed = $state(false)
  let alert = $state(undefined)
  // Bumped after a refused change so the rows start from the server's values again. A change that
  // worked keeps the rows, so focus stays on the select or field that made it.
  let epoch = $state(0)

  const membersBase = $derived(`/api/spaces/${encodeURIComponent(spaceKey)}/members`)
  const groupsBase = $derived(`/api/spaces/${encodeURIComponent(spaceKey)}/groups`)
  const memberUrl = (username) => `${membersBase}/${encodeURIComponent(username)}`
  const groupUrl = (groupId) => `${groupsBase}/${encodeURIComponent(groupId)}`

  async function load(keep = false) {
    const [mRes, gRes] = await Promise.all([api.get(membersBase), api.get(groupsBase)])
    failed = !mRes.ok || !gRes.ok
    if (mRes.ok && gRes.ok) {
      members = mRes.data.members
      spaceGroups = gRes.data.groups
      availableGroups = gRes.data.available_groups ?? []
    }
    if (!keep) epoch += 1
  }

  $effect(() => {
    load()
  })

  async function changed(res, message) {
    if (res.ok) {
      alert = undefined
      pushToast({ message })
    } else {
      alert = { title: t.failTitle, message: res.code === 'invalid' ? res.message : t.fail }
    }
    const label = document.activeElement?.labels?.[0]?.textContent
    if (await onchanged()) await load(res.ok)
    // A refused role change rebuilt the rows: back to the same select.
    if (label) refocus(() => [...document.querySelectorAll('select')].find((s) => s.labels[0]?.textContent === label))
    return res
  }

  const onrole = async (username, role) => changed(await api.put(memberUrl(username), { role }), t.changed)
  const onremove = async (username) => changed(await api.delete(memberUrl(username)), t.removed)
  const onadd = async (username, role) => {
    const res = await api.put(memberUrl(username), { role })
    return res.ok ? changed(res, t.added(username)) : res
  }

  const onGroupRole = async (groupId, role) => changed(await api.put(groupUrl(groupId), { role }), t.changed)
  const onGroupRemove = async (groupId) => changed(await api.delete(groupUrl(groupId)), t.removed)
  const onGroupAdd = async (groupId, groupName, role) => {
    const res = await api.put(groupUrl(groupId), { role })
    return res.ok ? changed(res, t.added(groupName)) : res
  }
</script>

{#if failed}
  <ErrorState title={t.errorTitle} cause={t.loadFailed} action={{ label: t.retry, onclick: () => load() }} />
{:else if members}
  {#key epoch}
    <SpaceMembers
      {members}
      {spaceGroups}
      {availableGroups}
      {spaceName}
      {alert}
      {onadd}
      {onrole}
      {onremove}
      {onGroupAdd}
      {onGroupRole}
      {onGroupRemove}
    />
  {/key}
{:else}
  <Loading variant="rows" label={t.loading} />
{/if}
