<script>
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { api } from '../app/api.js'
  import { settings as t } from '../app/strings/settings.js'
  import SpaceMembers from './SpaceMembers.svelte'

  // Loads and changes the member list of one space. onchanged() lets the screen re-read the
  // space afterwards: you may just have lowered your own role. It resolves true while you are still an admin.
  let { spaceKey, spaceName, onchanged } = $props()

  let members = $state(null)
  let failed = $state(false)
  let alert = $state(undefined)
  // Bumped after every reload so the rows start from the server's values again.
  let epoch = $state(0)

  const base = $derived(`/api/spaces/${encodeURIComponent(spaceKey)}/members`)
  const url = (username) => `${base}/${encodeURIComponent(username)}`

  async function load() {
    const res = await api.get(base)
    failed = !res.ok
    if (res.ok) members = res.data.members
    epoch += 1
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
    if (await onchanged()) await load()
    return res
  }

  const onrole = async (username, role) => changed(await api.put(url(username), { role }), t.changed)
  const onremove = async (username) => changed(await api.delete(url(username)), t.removed)
  const onadd = async (username, role) => {
    const res = await api.put(url(username), { role })
    return res.ok ? changed(res, t.added(username)) : res
  }
</script>

{#if failed}
  <ErrorState title={t.errorTitle} cause={t.loadFailed} action={{ label: t.retry, onclick: load }} />
{:else if members}
  {#key epoch}
    <SpaceMembers {members} {spaceName} {alert} {onadd} {onrole} {onremove} />
  {/key}
{:else}
  <Loading variant="rows" label={t.loading} />
{/if}
