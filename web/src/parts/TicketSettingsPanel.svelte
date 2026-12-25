<script>
  import Switch from '../ui/Switch.svelte'
  import Input from '../ui/Input.svelte'
  import Button from '../ui/Button.svelte'
  import Loading from '../ui/Loading.svelte'
  import ReadonlyField from '../ui/ReadonlyField.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import StatusManager from './StatusManager.svelte'
  import CustomFieldsManager from './CustomFieldsManager.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { api } from '../app/api.js'
  import { fetchFields } from '../app/ticketLookups.js'
  import { refocus } from '../app/focus.js'
  import { ts as t } from '../app/strings/ticketSettings.js'
  import { cf } from '../app/strings/ticketFields.js'

  // Space settings, Tickets tab (admins): on or off, the prefix, and the statuses. Loads its own data.
  let { spaceKey } = $props()

  let status = $state('loading')
  let enabled = $state(false)
  let prefix = $state('')
  let savedPrefix = $state(null)
  let hasTickets = $state(false)
  let statuses = $state([])
  let fields = $state([])
  let fieldsFailed = $state(false)
  let prefixError = $state(undefined)
  let switchAlert = $state(undefined)
  let prefixBusy = $state(false)

  let base = $derived(`/api/spaces/${encodeURIComponent(spaceKey)}`)
  const reason = (res) => (res.status === 0 || res.status >= 500 ? undefined : res.message)

  async function loadStatuses() {
    const res = await api.get(`${base}/ticket-statuses`)
    statuses = res.ok ? res.data.statuses : []
  }

  async function loadFields() {
    const res = await fetchFields(spaceKey)
    fields = res.rows
    fieldsFailed = !res.ok
  }

  async function load() {
    status = 'loading'
    const [s, any] = await Promise.all([api.get(`${base}/tickets/settings`), api.get(`${base}/tickets?limit=1`)])
    if (!s.ok) {
      status = 'error'
      return
    }
    enabled = s.data.enabled
    savedPrefix = s.data.prefix
    prefix = s.data.prefix ?? ''
    hasTickets = any.ok && any.data.tickets.length > 0
    if (enabled) await Promise.all([loadStatuses(), loadFields()])
    status = 'ready'
  }

  async function toggle(next) {
    switchAlert = undefined
    const res = await api.put(`${base}/tickets/settings`, { enabled: next })
    if (!res.ok) {
      enabled = !next
      switchAlert = t.switchFailed
      return
    }
    enabled = res.data.enabled
    savedPrefix = res.data.prefix
    prefix = res.data.prefix ?? ''
    if (enabled) await Promise.all([loadStatuses(), loadFields()])
    pushToast({ message: enabled ? t.turnedOn : t.turnedOff })
  }

  async function savePrefix(e) {
    e.preventDefault()
    prefixError = undefined
    prefixBusy = true
    const form = e.target
    const res = await api.put(`${base}/tickets/settings`, { prefix })
    prefixBusy = false
    if (res.ok) {
      savedPrefix = res.data.prefix
      prefix = res.data.prefix
      pushToast({ message: t.prefixSaved })
    } else {
      prefixError = reason(res) ?? t.prefixFailed
    }
    refocus(() => form.querySelector('input'))
  }

  const answer = (res) => (res.ok ? { ok: true } : { ok: false, message: reason(res) })

  async function add(name, category) {
    const res = await api.post(`${base}/ticket-statuses`, { name, category })
    if (res.ok) statuses = [...statuses, res.data.status]
    return answer(res)
  }

  async function edit(s, body) {
    const res = await api.patch(`${base}/ticket-statuses/${s.id}`, body)
    if (res.ok) statuses = statuses.map((x) => (x.id === s.id ? res.data.status : x))
    return answer(res)
  }

  async function move(s, delta) {
    const ids = statuses.map((x) => x.id)
    const i = ids.indexOf(s.id)
    ;[ids[i], ids[i + delta]] = [ids[i + delta], ids[i]]
    const res = await api.post(`${base}/ticket-statuses/order`, { ids })
    if (res.ok) statuses = res.data.statuses
    return answer(res)
  }

  async function remove(s, moveTo) {
    const res = await api.delete(`${base}/ticket-statuses/${s.id}?move_to=${moveTo}`)
    if (res.ok) await loadStatuses()
    return answer(res)
  }

  const fieldPath = (f) => `${base}/ticket-fields/${f.id}`

  async function addField(name, kind, options) {
    const res = await api.post(`${base}/ticket-fields`, { name, kind, options })
    if (res.ok) fields = [...fields, res.data.field]
    return answer(res)
  }

  async function editField(f, body) {
    const res = await api.patch(fieldPath(f), body)
    if (res.ok) fields = fields.map((x) => (x.id === f.id ? res.data.field : x))
    return answer(res)
  }

  async function moveField(f, delta) {
    const ids = fields.map((x) => x.id)
    const i = ids.indexOf(f.id)
    ;[ids[i], ids[i + delta]] = [ids[i + delta], ids[i]]
    const res = await api.post(`${base}/ticket-fields/order`, { ids })
    if (res.ok) fields = res.data.fields
    return answer(res)
  }

  async function removeField(f) {
    const res = await api.delete(`${fieldPath(f)}?confirm=true`)
    if (res.ok) {
      fields = fields.filter((x) => x.id !== f.id)
      pushToast({ message: cf.deleted(res.data.values_removed ?? 0) })
    }
    return answer(res)
  }

  $effect(() => {
    spaceKey
    load()
  })
</script>

{#if status === 'loading'}
  <Loading variant="rows" label={t.loading} />
{:else if status === 'error'}
  <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: load }} />
{:else}
  <div class="panel">
    <p class="intro">{t.intro}</p>
    {#if switchAlert}<FormAlert title={t.failTitle} message={switchAlert} />{/if}
    <Switch label={t.switchLabel} bind:checked={enabled} onLabel={t.on} offLabel={t.off} onchange={toggle} />

    <form class="prefix" onsubmit={savePrefix}>
      {#if hasTickets}
        <ReadonlyField label={t.prefix} value={prefix} hint={t.prefixLocked} mono />
      {:else}
        <Input label={t.prefix} bind:value={prefix} hint={t.prefixHint} error={prefixError} autocomplete="off" />
        <Button type="submit" loading={prefixBusy} disabled={prefix === (savedPrefix ?? '')}>{t.prefixSave}</Button>
      {/if}
    </form>

    <section class="section" aria-labelledby="statuses-heading">
      <h2 id="statuses-heading" class="heading">{t.statuses}</h2>
      {#if enabled}
        <p class="intro">{t.statusesIntro}</p>
        <StatusManager {statuses} onadd={add} onedit={edit} onmove={move} ondelete={remove} />
      {:else}
        <p class="intro">{t.statusOff}</p>
      {/if}
    </section>

    <section class="section" aria-labelledby="fields-heading">
      <h2 id="fields-heading" class="heading">{cf.heading}</h2>
      {#if !enabled}
        <p class="intro">{cf.off}</p>
      {:else if fieldsFailed}
        <ErrorState title={cf.loadError} cause={t.error} action={{ label: cf.retry, onclick: loadFields }} />
      {:else}
        <p class="intro">{cf.intro}</p>
        <CustomFieldsManager {fields} onadd={addField} onedit={editField} onmove={moveField} ondelete={removeField} />
      {/if}
    </section>
  </div>
{/if}

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    max-width: var(--content-max);
  }

  .intro {
    margin: 0;
    font-size: var(--t-ui);
    color: var(--ink-muted);
  }

  .prefix {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--s-3);
    max-width: 32rem;
  }

  .prefix > :global(.field) {
    flex: 1;
    min-width: 12rem;
  }

  .section {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding-top: var(--s-5);
    border-top: 1px solid var(--line);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h4);
    line-height: var(--t-h4-lh);
    font-weight: 600;
  }
</style>
