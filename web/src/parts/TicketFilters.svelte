<script>
  import Select from '../ui/Select.svelte'
  import Input from '../ui/Input.svelte'
  import Button from '../ui/Button.svelte'
  import { typeOrder, priorityOrder, typeName, priorityName } from '../app/strings/tickets.js'
  import { filters as t, list as c } from '../app/strings/ticketList.js'

  // The filter row of the ticket list (SPEC 17.5): status category (open by default), status,
  // assignee (me, none, a person), type, priority, label, and the sort. `filters` is the object the
  // address holds; `onchange(next)` gets a new one with the changed key set or removed.
  let { filters, statuses = [], onchange, onclear = undefined, sorts = Object.keys(t.sorts) } = $props()

  let personMode = $state(false)
  let assignee = $derived(personMode ? 'person' : !filters.assignee ? 'any' : ['me', 'none'].includes(filters.assignee) ? filters.assignee : 'person')
  let person = $derived(['me', 'none'].includes(filters.assignee) ? '' : (filters.assignee ?? ''))

  const set = (key, value) => onchange({ ...filters, [key]: value || undefined })
  const pick = (key) => (e) => set(key, e.currentTarget.value)

  function pickAssignee(e) {
    const v = e.currentTarget.value
    personMode = v === 'person'
    set('assignee', v === 'any' || v === 'person' ? undefined : v)
  }

  let categoryOptions = Object.entries(t.categories).map(([value, label]) => ({ value, label }))
  let statusOptions = $derived([{ value: '', label: t.anyStatus }, ...statuses.map((s) => ({ value: String(s.id), label: s.name }))])
  let assigneeOptions = Object.entries(t.assignees).map(([value, label]) => ({ value, label }))
  let typeOptions = [{ value: '', label: t.anyType }, ...typeOrder.map((v) => ({ value: v, label: typeName(v) }))]
  let priorityOptions = [{ value: '', label: t.anyPriority }, ...priorityOrder.map((v) => ({ value: v, label: priorityName(v) }))]
  let sortOptions = $derived(sorts.map((value) => ({ value, label: t.sorts[value] })))
</script>

<form class="filters" role="search" aria-label={t.label} onsubmit={(e) => e.preventDefault()}>
  <Select label={t.category} options={categoryOptions} value={filters.category ?? 'open'} onchange={pick('category')} />
  <Select label={t.status} options={statusOptions} value={filters.status ?? ''} onchange={pick('status')} />
  <Select label={t.assignee} options={assigneeOptions} value={assignee} onchange={pickAssignee} />
  {#if assignee === 'person'}
    <Input label={t.person} value={person} onchange={(e) => set('assignee', e.currentTarget.value.trim())} />
  {/if}
  <Select label={t.type} options={typeOptions} value={filters.type ?? ''} onchange={pick('type')} />
  <Select label={t.priority} options={priorityOptions} value={filters.priority ?? ''} onchange={pick('priority')} />
  <Input label={t.tag} value={filters.label ?? ''} onchange={(e) => set('label', e.currentTarget.value.trim().toLowerCase())} />
  <Select label={t.sort} options={sortOptions} value={filters.sort ?? sorts[0]} onchange={pick('sort')} />
  {#if onclear}<Button variant="ghost" onclick={onclear}>{c.clearFilters}</Button>{/if}
</form>

<style>
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--s-3);
  }

  .filters :global(.field) {
    min-width: 9rem;
  }
</style>
