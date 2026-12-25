<script>
  import { flushSync, tick } from 'svelte'
  import Button from '../ui/Button.svelte'
  import Avatar from '../ui/Avatar.svelte'
  import Input from '../ui/Input.svelte'
  import Select from '../ui/Select.svelte'
  import Tag from '../ui/Tag.svelte'
  import FieldRow from './FieldRow.svelte'
  import TicketStatus from './TicketStatus.svelte'
  import { stacked } from '../app/ticketNarrow.svelte.js'
  import AssigneePicker from './AssigneePicker.svelte'
  import EpicPicker from './EpicPicker.svelte'
  import SprintPicker from './SprintPicker.svelte'
  import CustomFieldRows from './CustomFieldRows.svelte'
  import PriorityIcon from './PriorityIcon.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import TicketKey from './TicketKey.svelte'
  import { ticketPath } from '../app/tickets.js'
  import { fetchEpics, fetchSprints } from '../app/ticketLookups.js'
  import { typeOrder, priorityOrder, typeName, priorityName } from '../app/strings/tickets.js'
  import { fields as t, pickers as pt } from '../app/strings/ticketView.js'

  // The field side panel (DESIGN 5.25). Every field of a ticket edits in place through
  // `onpatch(body)`, which answers { ok, message }. Viewers get the same panel read-only.
  let { ticket, spaceKey, statuses = [], canEdit = false, me = undefined, onpatch } = $props()

  let editing = $state(null)
  let draft = $state('')
  let saving = $state(null)
  let errors = $state({})
  let more = $state(false) // Reporter, Type and the empty fields are open (DESIGN 7.1 S9)
  let printing = $state(false) // paper shows every field
  let open = $derived(more || printing)
  const isSet = (f) => f.value != null && f.value !== ''
  let custom = $derived((ticket.fields ?? []).filter((f) => open || isSet(f)))
  let folded = $derived(2 + [ticket.points == null, !ticket.labels.length, !ticket.due].filter(Boolean).length + (ticket.fields ?? []).filter((f) => !isSet(f)).length)
  const uid = $props.id()
  let epics = $state({ status: 'loading', rows: [] })
  let sprints = $state({ status: 'loading', rows: [] })

  let today = new Date().toLocaleDateString('en-CA')
  let overdue = $derived(Boolean(ticket.due) && !ticket.resolved_at && ticket.due < today)

  let panel = $state(null)

  // A cleared field folds its row away with the focus on it: More fields takes it then.
  async function keepFocus(run) {
    await tick()
    const held = document.activeElement
    const res = await run()
    await tick()
    if (held && !held.isConnected && document.activeElement === document.body) panel?.querySelector('.fold button')?.focus({ preventScroll: true })
    return res
  }

  function begin(field, value = '') {
    editing = field
    draft = value
    errors[field] = ''
  }

  const cancel = () => (editing = null)

  // The epic and sprint lists load when their editor opens, not with the ticket.
  async function lookup(field) {
    begin(field, '')
    const target = field === 'epic' ? epics : sprints
    target.status = 'loading'
    const res = await (field === 'epic' ? fetchEpics : fetchSprints)(spaceKey)
    target.rows = res.rows
    target.status = res.ok ? 'ready' : 'error'
  }

  // The editor closes at once; the value shows "Saving…" until the server answers, and an error
  // stays under the row with the old value back.
  async function save(field, body) {
    editing = null
    saving = field
    errors[field] = ''
    const res = await keepFocus(() => onpatch(body))
    saving = null
    if (!res.ok) errors[field] = res.message
    return res.ok
  }

  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)

  function commit(field) {
    if (editing !== field) return
    const v = draft.trim()
    if (field === 'points') {
      if (v && !/^\d+(\.\d)?$/.test(v)) return void (errors.points = t.pointsInvalid)
      if (v === (ticket.points == null ? '' : String(ticket.points))) return cancel()
      save('points', { points: v ? Number(v) : null })
    } else if (field === 'labels') {
      const labels = v.split(/[\s,]+/).filter(Boolean)
      if (labels.some((l) => l.length > 40)) return void (errors.labels = t.labelsInvalid)
      if (same(labels.map((l) => l.toLowerCase()).sort(), [...ticket.labels].sort())) return cancel()
      save('labels', { labels })
    } else if (field === 'due') {
      if (v === (ticket.due ?? '')) return cancel()
      save('due', { due: v || null })
    } else {
      const current = ticket[field]?.key ?? ''
      if (v.toUpperCase() === current) return cancel()
      save(field, { [field]: v || null })
    }
  }

  const select = (field) => (e) => save(field, { [field]: e.currentTarget.value })
  const dateText = (d) => new Date(`${d}T00:00:00`).toLocaleDateString('en', { month: 'short', day: 'numeric', year: 'numeric' })
  const typeOptions = typeOrder.map((value) => ({ value, label: typeName(value) }))
  const priorityOptions = priorityOrder.map((value) => ({ value, label: priorityName(value) }))
</script>

{#snippet keyView(ref)}
  {#if ref}
    <span class="ref"><TicketKey ticketKey={ref.key} href={ticketPath(spaceKey, ref.key.split('-').pop())} resolved={ref.status.category === 'done'} /> <span>{ref.title}</span></span>
  {/if}
{/snippet}

<svelte:window onbeforeprint={() => flushSync(() => (printing = true))} onafterprint={() => (printing = false)} />

<section class="panel" bind:this={panel} id={`fields-${uid}`} aria-label={t.heading}>
  {#if !stacked.on}
    <div class="status"><TicketStatus {ticket} {statuses} {canEdit} {onpatch} /></div>
  {/if}

  <dl class="grid">
    <FieldRow label={t.assignee} {canEdit} editing={editing === 'assignee'} saving={saving === 'assignee'} error={errors.assignee} commitOn="none" onedit={() => begin('assignee')} oncancel={cancel}>
      {#snippet view()}
        {#if ticket.assignee}<Avatar name={ticket.assignee.display_name} decorative /> <span>{ticket.assignee.display_name}</span>{:else}<span class="muted">{t.unassigned}</span>{/if}
      {/snippet}
      {#snippet editor()}
        <AssigneePicker {spaceKey} {me} current={Boolean(ticket.assignee)} onpick={(u) => save('assignee', { assignee: u })} />
      {/snippet}
    </FieldRow>

    {#if open}
      <FieldRow label={t.reporter}>
        {#snippet view()}
          {#if ticket.reporter}<Avatar name={ticket.reporter.display_name} decorative /> <span>{ticket.reporter.display_name}</span>{:else}<span class="muted">{t.unassigned}</span>{/if}
        {/snippet}
      </FieldRow>
    {/if}

    <FieldRow label={t.priority} {canEdit} editing={editing === 'priority'} saving={saving === 'priority'} error={errors.priority} commitOn="none" onedit={() => begin('priority')} oncancel={cancel}>
      {#snippet view()}<PriorityIcon priority={ticket.priority} decorative /> <span>{priorityName(ticket.priority)}</span>{/snippet}
      {#snippet editor()}<Select label={t.priority} options={priorityOptions} value={ticket.priority} onchange={select('priority')} />{/snippet}
    </FieldRow>

    {#if open}
      <FieldRow label={t.type} {canEdit} editing={editing === 'type'} saving={saving === 'type'} error={errors.type} commitOn="none" onedit={() => begin('type')} oncancel={cancel}>
        {#snippet view()}<TicketTypeIcon type={ticket.type} decorative /> <span>{typeName(ticket.type)}</span>{/snippet}
        {#snippet editor()}<Select label={t.type} options={typeOptions} value={ticket.type} onchange={select('type')} />{/snippet}
      </FieldRow>
    {/if}

    <FieldRow label={pt.sprint} {canEdit} editing={editing === 'sprint'} saving={saving === 'sprint'} error={errors.sprint} commitOn="none" onedit={() => lookup('sprint')} oncancel={cancel}>
      {#snippet view()}{#if ticket.sprint}<a href={`/s/${encodeURIComponent(spaceKey)}/tickets/sprints/${ticket.sprint}`}>{ticket.sprint_name}</a>{:else}<span class="muted">{pt.noSprint}</span>{/if}{/snippet}
      {#snippet editor()}
        <SprintPicker sprints={sprints.rows} status={sprints.status} current={ticket.sprint ? { id: ticket.sprint, name: ticket.sprint_name } : null} onpick={(id) => save('sprint', { sprint_id: id })} onretry={() => lookup('sprint')} />
      {/snippet}
    </FieldRow>

    {#if ticket.type !== 'epic'}
      <FieldRow label={t.epic} {canEdit} editing={editing === 'epic'} saving={saving === 'epic'} error={errors.epic} commitOn="none" onedit={() => lookup('epic')} oncancel={cancel}>
        {#snippet view()}{#if ticket.epic}{@render keyView(ticket.epic)}{:else}<span class="muted">{t.noEpic}</span>{/if}{/snippet}
        {#snippet editor()}
          <EpicPicker epics={epics.rows} status={epics.status} current={ticket.epic?.key ?? ''} onpick={(key) => save('epic', { epic: key })} onretry={() => lookup('epic')} />
        {/snippet}
      </FieldRow>
    {/if}

    {#if ticket.type === 'subtask'}
      <FieldRow label={t.parent} {canEdit} editing={editing === 'parent'} saving={saving === 'parent'} error={errors.parent} onedit={() => begin('parent', ticket.parent?.key ?? '')} oncancel={cancel} oncommit={() => commit('parent')}>
        {#snippet view()}{@render keyView(ticket.parent)}{/snippet}
        {#snippet editor()}<Input label={t.keyLabel(t.parent)} hint={t.keyHint} bind:value={draft} />{/snippet}
      </FieldRow>
    {/if}

    {#if open || ticket.points != null}
      <FieldRow label={t.points} {canEdit} editing={editing === 'points'} saving={saving === 'points'} error={errors.points} onedit={() => begin('points', ticket.points == null ? '' : String(ticket.points))} oncancel={cancel} oncommit={() => commit('points')}>
        {#snippet view()}{#if ticket.points != null}<span class="points">{ticket.points}</span>{:else}<span class="muted">{t.noPoints}</span>{/if}{/snippet}
        {#snippet editor()}<Input label={t.points} bind:value={draft} />{/snippet}
      </FieldRow>
    {/if}

    {#if open || ticket.labels.length}
      <FieldRow label={t.labels} {canEdit} editing={editing === 'labels'} saving={saving === 'labels'} error={errors.labels} onedit={() => begin('labels', ticket.labels.join(' '))} oncancel={cancel} oncommit={() => commit('labels')}>
        {#snippet view()}{#if ticket.labels.length}<span class="tags">{#each ticket.labels as l (l)}<Tag text={l} />{/each}</span>{:else}<span class="muted">{t.noLabels}</span>{/if}{/snippet}
        {#snippet editor()}<Input label={t.labels} hint={t.labelsHint} bind:value={draft} />{/snippet}
      </FieldRow>
    {/if}

    {#if open || ticket.due}
      <FieldRow label={t.due} {canEdit} editing={editing === 'due'} saving={saving === 'due'} error={errors.due} onedit={() => begin('due', ticket.due ?? '')} oncancel={cancel} oncommit={() => commit('due')}>
        {#snippet view()}{#if ticket.due}<span class="due" data-overdue={overdue ? 'true' : undefined}>{overdue ? t.overdue(dateText(ticket.due)) : dateText(ticket.due)}</span>{:else}<span class="muted">{t.noDue}</span>{/if}{/snippet}
        {#snippet editor()}<Input label={t.due} type="date" bind:value={draft} />{/snippet}
      </FieldRow>
    {/if}
  </dl>

  {#if ticket.fields?.length}
    <!-- Kept mounted while every field is folded, so a row's error is not lost. -->
    <div class="custom" hidden={!custom.length}><CustomFieldRows fields={custom} {canEdit} {spaceKey} {me} onpatch={(body) => keepFocus(() => onpatch(body))} /></div>
  {/if}
  <div class="fold">
    <Button variant="ghost" size="mini" aria-expanded={more ? 'true' : 'false'} aria-controls={`fields-${uid}`} onclick={() => (more = !more)}>{t.more(folded)}</Button>
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding: var(--panel-pad);
    border: 1px solid var(--line);
    border-radius: var(--r-3);
    background: var(--surface);
  }

  .status {
    padding-bottom: var(--s-3);
    border-bottom: 1px solid var(--line);
  }

  .grid {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    margin: 0;
  }

  .custom {
    padding-top: var(--s-3);
    border-top: 1px solid var(--line);
  }

  .panel > :global(.fold > button) {
    margin-left: calc(-1 * var(--s-2));
  }

  .muted {
    color: var(--ink-muted);
  }

  .points {
    padding: 0 var(--s-2);
    border-radius: var(--r-1);
    background: var(--sunken);
    font-family: var(--font-mono);
    font-size: var(--t-small);
  }

  .tags,
  .ref {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-1);
  }

  .due[data-overdue='true'] {
    color: var(--del-ink);
  }

  /* Phone: no box, a hairline above and below (DESIGN 7.1 P4). */
  @media (max-width: 1023px) {
    .panel {
      padding: var(--s-2) 0;
      border-width: 1px 0;
      border-radius: 0;
    }
  }
</style>
