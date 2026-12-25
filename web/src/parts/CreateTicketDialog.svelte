<script>
  import { onDestroy, untrack } from 'svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Input from '../ui/Input.svelte'
  import Textarea from '../ui/Textarea.svelte'
  import Select from '../ui/Select.svelte'
  import Button from '../ui/Button.svelte'
  import ChoiceGroup from '../ui/ChoiceGroup.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import InlineConfirm from '../ui/InlineConfirm.svelte'
  import Loading from '../ui/Loading.svelte'
  import AssigneePicker from './AssigneePicker.svelte'
  import CustomFieldInput from './CustomFieldInput.svelte'
  import DraftNotice from './DraftNotice.svelte'
  import { draftSession } from '../app/draftSession.svelte.js'
  import { fetchEpics, fetchSprints, fetchFields } from '../app/ticketLookups.js'
  import { parseValue } from '../app/ticketFieldValues.js'
  import { typeName, priorityName, priorityOrder } from '../app/strings/tickets.js'
  import { create as t } from '../app/strings/ticketCreate.js'

  // The create ticket dialog (DESIGN 5.25). `parent` ({ key, title }) makes it a sub-task of that
  // ticket. `oncreate(body)` answers { ok, message? }. Focus starts on Title; the description is the rich
  // editor (its own chunk, loaded when the dialog first opens; Markdown in, Markdown out). Closing with a
  // title or a description typed asks "Discard this ticket?" first; the form is cleared after a ticket is created.
  // The title and description are also kept as a draft on this device (one per space), offered back with
  // Restore and Discard, and an open dialog with text in it asks before the page is left (DESIGN 5.6).
  let { open = $bindable(false), spaceKey, statuses = [], me = undefined, parent = undefined, initialType = undefined, oncreate } = $props()

  let type = $state('task')
  let title = $state('')
  let markdown = $state('') // the description when the editor could not load (a plain Markdown box)
  let statusId = $state('')
  let assignee = $state(null)
  let priority = $state('medium')
  let labels = $state('')
  let points = $state('')
  let due = $state('')
  let titleError = $state(undefined)
  let pointsError = $state(undefined)
  let alert = $state(undefined)
  let busy = $state(false)
  let epic = $state('')
  let sprint = $state('')
  let epics = $state({ status: 'loading', rows: [] })
  let sprints = $state({ status: 'loading', rows: [] })
  let custom = $state({ status: 'loading', rows: [] })
  let values = $state({}) // custom field id to the text typed
  let fieldErrors = $state({})
  let confirming = $state(false)
  let EditorPart = $state(null)
  let editor = $state(null)
  let toolbar = $state(null)
  let mentions = $state(undefined)
  let editorFailed = $state(false)
  let initial = $state('') // what the editor starts with: empty, or a restored draft
  let restoreKey = $state(0) // bumped to remount the editor with `initial`
  const uid = $props.id()

  const ds = draftSession({
    user: untrack(() => me),
    kind: 'ticket',
    id: `new:${untrack(() => spaceKey)}`,
    isDirty: () => open && !busy && Boolean(title.trim() || markdown.trim()), // not while creating: the create moves on to the new ticket
    snapshot: () => ({ text: markdown, title }),
    same: (d) => d.title === title && d.text === markdown,
  })
  onDestroy(() => ds.stop())

  function restoreDraft() {
    const draft = ds.restore()
    title = draft.title ?? ''
    markdown = initial = draft.text
    restoreKey++
  }

  // The rich editor keeps its own text: copy it out so the draft and the dirty check see it.
  function editorChanged() {
    markdown = editor?.getMarkdown() ?? markdown
    ds.mark()
  }

  let heading = $derived(parent ? t.subtaskTitle(parent.key) : t.title)
  let typeOptions = $derived(
    (parent ? ['subtask'] : ['task', 'story', 'bug', 'epic']).map((value) => ({ value, label: typeName(value) })),
  )
  let statusOptions = $derived(statuses.map((s) => ({ value: String(s.id), label: s.name })))
  // Left as it is, no status is sent and the server picks this same one.
  let firstToDo = $derived(String(statuses.find((s) => s.category === 'todo')?.id ?? ''))
  let priorityOptions = priorityOrder.map((value) => ({ value, label: priorityName(value) }))
  let effectiveType = $derived(parent ? 'subtask' : type)

  // The epic and sprint lists load the first time the dialog opens; a type asked for (Create epic) applies then.
  let loaded = false
  $effect(() => {
    if (!open) return
    if (initialType) type = initialType
    if (loaded) return
    loaded = true
    loadEditor()
    fetchEpics(spaceKey).then((r) => (epics = { status: r.ok ? 'ready' : 'error', rows: r.rows }))
    fetchSprints(spaceKey).then((r) => (sprints = { status: r.ok ? 'ready' : 'error', rows: r.rows }))
    fetchFields(spaceKey).then((r) => {
      custom = { status: r.ok ? 'ready' : 'error', rows: r.rows }
      values = blank(r.rows)
    })
  })

  // The same rich editor as New page, in its own chunk.
  function loadEditor() {
    editorFailed = false
    Promise.all([import('../editor/Editor.svelte'), import('../app/strings/editor.js')]).then(
      ([m, strings]) => {
        toolbar = { ...strings.toolbar, editor: t.text }
        EditorPart = m.default
      },
      () => (editorFailed = true),
    )
    import('../app/mentions.js').then(({ findPeople }) => {
      mentions = { search: (query) => findPeople(spaceKey, query, me), spaceName: spaceKey }
    })
  }

  const description = () => (editor ? editor.getMarkdown() : markdown).trim()
  const dirty = () => Boolean(title.trim() || description())

  function requestClose() {
    if (dirty()) confirming = true
    else open = false
  }

  // Escape, a click outside and the header Close already closed it: put it back and ask.
  function onclose() {
    if (!dirty()) return
    open = true
    confirming = true
  }

  function discard() {
    reset()
    ds.clear()
    confirming = false
    open = false
  }

  function reset() {
    title = markdown = initial = labels = points = due = statusId = ''
    restoreKey++
    assignee = null
    epic = sprint = ''
    values = blank(custom.rows)
    priority = 'medium'
    titleError = pointsError = alert = undefined
    fieldErrors = {}
  }

  const blank = (rows) => Object.fromEntries(rows.map((f) => [f.id, '']))
  const lookupHint = (l, loading, error) => (l.status === 'loading' ? loading : l.status === 'error' ? error : undefined)

  async function submit(event) {
    event.preventDefault()
    if (busy) return
    alert = undefined
    titleError = title.trim() ? undefined : t.titleMissing
    pointsError = !points.trim() || /^\d+(\.\d)?$/.test(points.trim()) ? undefined : t.pointsInvalid
    fieldErrors = {}
    const fields = {}
    for (const f of custom.rows) {
      const parsed = parseValue(f.kind, values[f.id])
      if (!parsed.ok) fieldErrors[f.id] = parsed.message
      else if (parsed.value !== null) fields[f.id] = parsed.value
    }
    if (titleError || pointsError || Object.keys(fieldErrors).length) return
    const body = { title: title.trim(), type: effectiveType, priority }
    if (description()) body.markdown = description()
    if (statusId) body.status_id = Number(statusId)
    if (assignee) body.assignee = assignee
    const list = labels.split(/[\s,]+/).filter(Boolean)
    if (list.length) body.labels = list
    if (points.trim()) body.points = Number(points)
    if (due) body.due = due
    if (epic && effectiveType !== 'epic') body.epic = epic
    if (sprint) body.sprint_id = Number(sprint)
    if (Object.keys(fields).length) body.fields = fields
    if (parent) body.parent = parent.key
    busy = true
    const res = await oncreate(body)
    busy = false
    if (res.ok) {
      reset()
      ds.clear()
      open = false
    } else {
      alert = { title: t.failTitle, message: res.message || t.failOffline }
    }
  }
</script>

<Dialog bind:open sheet title={heading} initialFocus={`#${uid}-title`} {onclose} {footer}>
  <form id={`${uid}-form`} class="form" onsubmit={submit} novalidate>
    {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
    {#if ds.offered}<DraftNotice at={ds.offered.savedAt} onrestore={restoreDraft} ondiscard={() => ds.discard()} />{/if}
    {#if parent}
      <p class="parent">{t.parent(parent.key, parent.title)}</p>
    {:else}
      <ChoiceGroup label={t.type} options={typeOptions} bind:value={type} />
    {/if}
    <Input id={`${uid}-title`} label={t.name} autocomplete="off" bind:value={title} error={titleError} required oninput={() => ds.mark()} />
    {#if EditorPart}
      {#key restoreKey}
        <EditorPart bind:this={editor} markdown={initial} labels={toolbar} ticket {spaceKey} {mentions} onchange={editorChanged} />
      {/key}
    {:else if editorFailed}
      <Textarea label={t.text} hint={t.textHint} bind:value={markdown} rows={5} oninput={() => ds.mark()} />
    {:else}
      <Loading variant="rows" label={t.loadingEditor} />
    {/if}
    <div class="grid">
      {#if statusOptions.length}
        <Select label={t.status} options={statusOptions} value={statusId || firstToDo} onchange={(e) => (statusId = e.currentTarget.value)} />
      {/if}
      <Select label={t.priority} options={priorityOptions} value={priority} onchange={(e) => (priority = e.currentTarget.value)} />
      <Input label={t.points} bind:value={points} error={pointsError} />
      <Input label={t.due} type="date" bind:value={due} />
    </div>
    <div class="grid">
      <Select
        label={t.sprint}
        options={[{ value: '', label: t.noSprint }, ...sprints.rows.map((x) => ({ value: String(x.id), label: x.name }))]}
        value={sprint}
        disabled={sprints.status !== 'ready'}
        hint={lookupHint(sprints, t.sprintsLoading, t.sprintsError)}
        onchange={(e) => (sprint = e.currentTarget.value)}
      />
      {#if effectiveType !== 'epic'}
        <Select
          label={t.epic}
          options={[{ value: '', label: t.noEpic }, ...epics.rows.map((x) => ({ value: x.key, label: `${x.key} ${x.title}` }))]}
          value={epic}
          disabled={epics.status !== 'ready'}
          hint={lookupHint(epics, t.epicsLoading, t.epicsError)}
          onchange={(e) => (epic = e.currentTarget.value)}
        />
      {/if}
    </div>
    <Input label={t.labels} hint={t.labelsHint} bind:value={labels} />
    {#if assignee}
      <p class="assigned">
        {t.assignedTo(assignee)}
        <Button size="mini" variant="ghost" onclick={() => (assignee = null)}>{t.removeAssignee}</Button>
      </p>
    {:else}
      <AssigneePicker {spaceKey} {me} onpick={(u) => (assignee = u)} />
    {/if}
    {#if custom.status === 'error'}
      <p class="note">{t.fieldsError}</p>
    {:else if custom.rows.length}
      <details class="more">
        <summary>{t.moreFields}</summary>
        <div class="more-body">
          {#each custom.rows as f (f.id)}
            <CustomFieldInput field={f} bind:value={values[f.id]} error={fieldErrors[f.id]} {spaceKey} {me} />
          {/each}
        </div>
      </details>
    {/if}
  </form>
</Dialog>

<!-- In the dialog's footer, outside the scrolling body: nothing shows through or under it. The submit button belongs to the form by id. -->
{#snippet footer()}
  <div class="actions">
    {#if confirming}
      <InlineConfirm message={t.discardMessage} confirmLabel={t.discard} cancelLabel={t.keepEditing} onConfirm={discard} onCancel={() => (confirming = false)} />
    {:else}
      <Button variant="ghost" onclick={requestClose}>{t.cancel}</Button>
      <Button type="submit" form={`${uid}-form`} variant="primary" loading={busy}>{busy ? t.busy : t.submit}</Button>
    {/if}
  </div>
{/snippet}

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s-3);
  }

  .parent,
  .assigned {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    margin: 0;
    font-size: var(--t-ui);
    color: var(--ink-muted);
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .more summary {
    min-height: var(--btn-h);
    display: flex;
    align-items: center;
    cursor: pointer;
    font-size: var(--t-ui);
    font-weight: 600;
  }

  .more summary:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .more-body {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding-top: var(--s-2);
  }

  .actions {
    flex: 1;
    display: flex;
    justify-content: flex-end;
    gap: var(--s-2);
  }

  .actions > :global(.strip) {
    flex: 1;
  }

  @media (max-width: 639px) {
    .grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
