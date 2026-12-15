<script>
  import ApiKeysPanel from './ApiKeysPanel.svelte'
  import CreateKeyDialog from './CreateKeyDialog.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { api } from '../app/api.js'
  import { keys as t } from '../app/strings/apikeys.js'

  // Profile's API keys section: loads, creates and revokes. Ticket 12 puts the Connect an agent page behind `onconnect`.
  let { person = 'You' } = $props()

  let status = $state('loading')
  let tokens = $state([])
  let alert = $state(undefined)
  let confirming = $state(undefined)
  let revokingId = $state(null)
  let creating = $state(false)
  let seq = 0

  async function load() {
    const id = ++seq
    status = 'loading'
    const res = await api.get('/api/me/tokens')
    if (id !== seq) return
    if (res.ok) {
      tokens = res.data.tokens
      status = 'ready'
    } else {
      status = 'error'
    }
  }

  async function revoke(row) {
    alert = undefined
    revokingId = row.id
    const res = await api.delete(`/api/me/tokens/${row.id}`)
    revokingId = null
    if (res.ok || res.status === 404) {
      tokens = tokens.filter((x) => x.id !== row.id)
      if (res.ok) pushToast({ message: t.revoked(row.name) })
    } else {
      alert = { title: t.revokeFailTitle, message: t.revokeFail }
    }
  }

  const create = (name) => api.post('/api/me/tokens', { name })

  load()
</script>

<ApiKeysPanel
  {status}
  {tokens}
  {alert}
  bind:confirming
  {revokingId}
  onconnect={() => (creating = true)}
  onretry={load}
  onrevoke={revoke}
/>
<CreateKeyDialog bind:open={creating} {person} oncreate={create} ondone={load} />
