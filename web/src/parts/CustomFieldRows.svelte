<script>
  import FieldRow from './FieldRow.svelte'
  import CustomFieldInput from './CustomFieldInput.svelte'
  import Button from '../ui/Button.svelte'
  import { fetchFields } from '../app/ticketLookups.js'
  import { parseValue, showValue, draftOf } from '../app/ticketFieldValues.js'
  import { value as t } from '../app/strings/ticketFields.js'

  // The custom fields of a ticket in the field panel (DESIGN 5.25), in the space's order. Each edits
  // in place by kind: text, number and date save on Enter or leaving the field, a select and a user
  // save on the pick, Escape cancels. `onpatch({ fields: { [id]: value | null } })` answers { ok, message }.
  let { fields, canEdit = false, spaceKey, me = undefined, onpatch } = $props()

  let editing = $state(null)
  let draft = $state('')
  let saving = $state(null)
  let errors = $state({})
  let defs = $state({ status: 'idle', byId: {} }) // the options of the selects: the ticket carries only their values

  const instant = (f) => f.kind === 'select' || f.kind === 'user'

  async function loadDefs() {
    defs.status = 'loading'
    const res = await fetchFields(spaceKey)
    defs = { status: res.ok ? 'ready' : 'error', byId: Object.fromEntries(res.rows.map((d) => [d.id, d])) }
  }

  // Read once the panel shows a select, so its menu is ready when someone opens it.
  $effect(() => {
    if (canEdit && defs.status === 'idle' && fields.some((f) => f.kind === 'select')) loadDefs()
  })

  function begin(f) {
    editing = f.id
    draft = draftOf(f.value)
    errors[f.id] = ''
    if (f.kind === 'select' && defs.status !== 'ready') loadDefs()
  }

  const cancel = () => (editing = null)

  async function save(f, value) {
    editing = null
    saving = f.id
    errors[f.id] = ''
    const res = await onpatch({ fields: { [f.id]: value } })
    saving = null
    if (!res.ok) errors[f.id] = res.message || t.saveFailed
  }

  function commit(f) {
    if (editing !== f.id) return
    const parsed = parseValue(f.kind, draft)
    if (!parsed.ok) return void (errors[f.id] = parsed.message)
    if (parsed.value === f.value) return cancel()
    save(f, parsed.value)
  }

  const pick = (f) => (text) => {
    const parsed = parseValue(f.kind, text)
    if (parsed.value === f.value) return cancel()
    save(f, parsed.value)
  }
</script>

<dl class="grid" aria-label={t.heading}>
  {#each fields as f (f.id)}
    <FieldRow
      label={f.name}
      {canEdit}
      editing={editing === f.id}
      saving={saving === f.id}
      error={errors[f.id]}
      commitOn={instant(f) ? 'none' : 'blur'}
      onedit={() => begin(f)}
      oncancel={cancel}
      oncommit={() => commit(f)}
    >
      {#snippet view()}{#if showValue(f.kind, f.value)}<span class:mono={f.kind === 'number'}>{showValue(f.kind, f.value)}</span>{:else}<span class="muted">{t.empty}</span>{/if}{/snippet}
      {#snippet editor()}
        {#if f.kind === 'select' && defs.status !== 'ready'}
          {#if defs.status === 'error'}
            <p class="msg error" role="alert">{t.optionsError}</p>
            <div><Button size="mini" variant="ghost" onclick={loadDefs}>{t.retry}</Button></div>
          {:else}
            <p class="msg" role="status">{t.optionsLoading}</p>
          {/if}
        {:else}
          <CustomFieldInput field={{ ...f, options: defs.byId[f.id]?.options ?? [] }} bind:value={draft} {spaceKey} {me} onpick={instant(f) ? pick(f) : undefined} />
        {/if}
      {/snippet}
    </FieldRow>
  {/each}
</dl>

<style>
  .grid {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    margin: 0;
  }

  .muted,
  .msg {
    color: var(--ink-muted);
  }

  .msg {
    margin: 0;
    font-size: var(--t-small);
  }

  .msg.error {
    color: var(--del-ink);
  }

  .mono {
    font-family: var(--font-mono);
    font-size: var(--t-small);
  }
</style>
