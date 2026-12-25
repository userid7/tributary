<script>
  import Select from '../ui/Select.svelte'
  import Input from '../ui/Input.svelte'
  import Button from '../ui/Button.svelte'
  import Popover from '../ui/Popover.svelte'
  import EpicFilter from './EpicFilter.svelte'
  import FilterSheet from './FilterSheet.svelte'
  import { narrow } from '../app/viewport.svelte.js'
  import { select } from '../app/selectMode.svelte.js'
  import { typeOrder, priorityOrder, typeName, priorityName } from '../app/strings/tickets.js'
  import { filters as t, list as c } from '../app/strings/ticketList.js'

  // The filter row of the ticket list (SPEC 17.5): status category (open by default), status,
  // assignee (me, none, a person), type, priority, label, epic, and the sort. `filters` is the object the
  // address holds; `onchange(next)` gets a new one with the changed key set or removed.
  let { spaceKey = undefined, epics = undefined, filters, statuses = [], fields = [], columns = [], oncolumns = undefined, onchange, onclear = undefined, sorts = Object.keys(t.sorts) } = $props()

  let columnsOpen = $state(false)
  let Saved = $state(null) // Save filter and Saved filters load after the row (SPEC 17.6f)
  $effect(() => {
    if (spaceKey && !Saved) import('./SavedFilters.svelte').then((m) => (Saved = m.default))
  })
  // `fields` are the custom fields of the space: each select gets a filter, and any can be a column.
  let selects = $derived(fields.filter((f) => f.kind === 'select'))
  const fieldOptions = (f) => [{ value: '', label: t.anyField(f.name) }, ...f.options.map((o) => ({ value: o, label: o }))]
  const toggle = (id) => oncolumns(columns.includes(id) ? columns.filter((c) => c !== id) : [...columns, id])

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
  // In the desktop row the sort names itself ("Sort: Rank"); in the sheet its label is visible.
  let sortOptions = $derived(sorts.map((value) => ({ value, label: narrow.on ? t.sorts[value] : t.sortOption(t.sorts[value]) })))
</script>

{#snippet controls()}
  <Select label={t.category} options={categoryOptions} value={filters.category ?? 'open'} onchange={pick('category')} />
  <Select label={t.status} options={statusOptions} value={filters.status ?? ''} onchange={pick('status')} />
  <Select label={t.assignee} options={assigneeOptions} value={assignee} onchange={pickAssignee} />
  {#if assignee === 'person'}
    <Input label={t.person} placeholder={t.person} value={person} onchange={(e) => set('assignee', e.currentTarget.value.trim())} />
  {/if}
  <Select label={t.type} options={typeOptions} value={filters.type ?? ''} onchange={pick('type')} />
  <Select label={t.priority} options={priorityOptions} value={filters.priority ?? ''} onchange={pick('priority')} />
  <Input label={t.tag} placeholder={t.tag} value={filters.label ?? ''} onchange={(e) => set('label', e.currentTarget.value.trim().toLowerCase())} />
  {#if spaceKey}<EpicFilter {spaceKey} {epics} value={filters.epic ?? ''} onchange={pick('epic')} />{/if}
  {#each selects as f (f.id)}
    <Select label={f.name} options={fieldOptions(f)} value={filters[`field:${f.id}`] ?? ''} onchange={pick(`field:${f.id}`)} />
  {/each}
  <Select label={t.sort} options={sortOptions} value={filters.sort ?? sorts[0]} onchange={pick('sort')} />
  {#if oncolumns && fields.length}
    <Popover bind:open={columnsOpen} label={t.columns} panelLabel={t.columnsLabel} align="end">
      <ul class="columns">
        {#each fields as f (f.id)}
          <li><label class="check"><input type="checkbox" checked={columns.includes(f.id)} onchange={() => toggle(f.id)} />{f.name}</label></li>
        {/each}
      </ul>
    </Popover>
  {/if}
  {#if Saved}<Saved {spaceKey} {filters} {onchange} />{/if}
{/snippet}

{#if narrow.on}
  <FilterSheet {filters} label={t.label} {onclear}>
    {@render controls()}
    {#snippet extra()}
      {#if select.can}
        <span class="select-mode"><Button variant="ghost" aria-pressed={select.on} onclick={() => (select.on = !select.on)}>{t.select}</Button></span>
      {/if}
    {/snippet}
  </FilterSheet>
{:else}
  <form class="filters" role="search" aria-label={t.label} onsubmit={(e) => e.preventDefault()}>
    {@render controls()}
    {#if onclear}<Button variant="ghost" onclick={onclear}>{c.clearFilters}</Button>{/if}
  </form>
{/if}

<style>
  /* One line (DESIGN 7.1 D4): the fields share the width and the row wraps only when they no longer fit.
     Their labels are for screen readers; the chosen value names the field. */
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }

  .filters :global(.label) {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  .columns {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .check {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    min-height: var(--btn-h);
    padding: 0 var(--s-2);
    font-size: var(--t-ui);
    cursor: pointer;
  }

  .check input {
    accent-color: var(--action);
  }

  @media (pointer: coarse) {
    .check {
      min-height: var(--touch-target);
    }
  }

  .filters :global(.field) {
    flex: 1 1 6.5rem;
    min-width: 0;
    max-width: 10rem;
  }
</style>
