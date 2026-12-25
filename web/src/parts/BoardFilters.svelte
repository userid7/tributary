<script>
  import Select from '../ui/Select.svelte'
  import Input from '../ui/Input.svelte'
  import Button from '../ui/Button.svelte'
  import EpicFilter from './EpicFilter.svelte'
  import FilterSheet from './FilterSheet.svelte'
  import { narrow } from '../app/viewport.svelte.js'
  import { typeOrder, typeName } from '../app/strings/tickets.js'
  import { filters as t, list as c } from '../app/strings/ticketList.js'
  import { boardFilters as b } from '../app/strings/board.js'

  // The board's filter row: assignee (anyone, me, unassigned, a person), type, one label and epic. `filters`
  // is the object the address holds; `onchange(next)` gets a new one with the changed key set or removed.
  let { spaceKey, epics = undefined, filters, onchange, onclear = undefined } = $props()

  let personMode = $state(false)
  let assignee = $derived(personMode ? 'person' : !filters.assignee ? 'any' : ['me', 'none'].includes(filters.assignee) ? filters.assignee : 'person')
  let person = $derived(['me', 'none'].includes(filters.assignee) ? '' : (filters.assignee ?? ''))

  const set = (key, value) => onchange({ ...filters, [key]: value || undefined })

  function pickAssignee(e) {
    const v = e.currentTarget.value
    personMode = v === 'person'
    set('assignee', v === 'any' || v === 'person' ? undefined : v)
  }

  const assigneeOptions = Object.entries(t.assignees).map(([value, label]) => ({ value, label }))
  const typeOptions = [{ value: '', label: t.anyType }, ...typeOrder.map((v) => ({ value: v, label: typeName(v) }))]
</script>

{#snippet controls()}
  <Select label={t.assignee} options={assigneeOptions} value={assignee} onchange={pickAssignee} />
  {#if assignee === 'person'}
    <Input label={t.person} placeholder={t.person} value={person} onchange={(e) => set('assignee', e.currentTarget.value.trim())} />
  {/if}
  <Select label={t.type} options={typeOptions} value={filters.type ?? ''} onchange={(e) => set('type', e.currentTarget.value)} />
  <Input label={t.tag} placeholder={t.tag} value={filters.label ?? ''} onchange={(e) => set('label', e.currentTarget.value.trim().toLowerCase())} />
  <EpicFilter {spaceKey} {epics} value={filters.epic ?? ''} onchange={(e) => set('epic', e.currentTarget.value)} />
{/snippet}

{#if narrow.on}
  <FilterSheet {filters} label={b.label} {onclear}>{@render controls()}</FilterSheet>
{:else}
  <form class="filters" role="search" aria-label={b.label} onsubmit={(e) => e.preventDefault()}>
    {@render controls()}
    {#if onclear}<Button variant="ghost" onclick={onclear}>{c.clearFilters}</Button>{/if}
  </form>
{/if}

<style>
  /* One line without visible labels (DESIGN 7.1 D4), as the ticket list's row. */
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

  .filters :global(.field) {
    flex: 0 1 10rem;
    min-width: 0;
  }
</style>
