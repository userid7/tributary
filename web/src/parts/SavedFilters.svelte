<script>
  import { tick } from 'svelte'
  import Button from '../ui/Button.svelte'
  import Input from '../ui/Input.svelte'
  import Popover from '../ui/Popover.svelte'
  import InlineConfirm from '../ui/InlineConfirm.svelte'
  import { api } from '../app/api.js'
  import { filtersFromSearch, searchFromFilters } from '../app/tickets.js'
  import { pushToast } from '../ui/toast.svelte.js'
  import { saved as t } from '../app/strings/savedFilters.js'

  // The Saved filters menu beside the ticket list's filters (SPEC 17.6f, DESIGN 7.1 D4): "Save current
  // filters…" first, then a person's own named queries for this space. Save stores the list's current address
  // query under a typed name; the list opens a filter by setting that query again through `onchange(filters)`,
  // and each row can be renamed or deleted. The list is read when the menu opens.
  let { spaceKey, filters, onchange } = $props()

  let saveOpen = $state(false) // the save form under "Save current filters…"
  let saveForm = $state(null)
  let listOpen = $state(false)
  let name = $state('')
  let saveError = $state('')
  let saving = $state(false)
  let rows = $state([])
  let status = $state('loading') // loading, ready, error
  let message = $state('')
  let renaming = $state(null) // the id being renamed
  let draft = $state('')
  let deleting = $state(null)
  let panel = $state(null)

  // The Saved filters button: the sibling before this menu's panel.
  const trigger = () => panel?.closest('[role="dialog"]')?.previousElementSibling

  // A row swaps between its buttons, the rename field and the delete strip; focus follows.
  async function focusRow(id, selector) {
    await tick()
    panel?.querySelector(`li[data-id="${id}"] ${selector}`)?.focus()
  }

  function startRename(f) {
    renaming = f.id
    draft = f.name
    message = ''
    focusRow(f.id, 'input')
  }

  // `n` is the row button that opened the strip or the field: 2 Rename, 3 Delete.
  function back(f, n) {
    renaming = deleting = null
    focusRow(f.id, `button:nth-of-type(${n})`)
  }

  let base = $derived(`/api/spaces/${encodeURIComponent(spaceKey)}/filters`)
  const fail = (res) => (res.status === 0 || res.status >= 500 ? t.failed : res.message)

  async function load() {
    status = 'loading'
    const res = await api.get(base)
    rows = res.ok ? res.data.filters : []
    status = res.ok ? 'ready' : 'error'
  }

  $effect(() => {
    if (listOpen) {
      renaming = deleting = null
      message = ''
      saveOpen = false
      load()
    }
  })

  async function toggleSave() {
    saveOpen = !saveOpen
    name = saveError = ''
    await tick()
    saveForm?.querySelector('input')?.focus()
  }

  async function save(e) {
    e.preventDefault()
    saving = true
    saveError = ''
    const res = await api.post(base, { name, query: searchFromFilters(filters).slice(1) })
    saving = false
    if (!res.ok) {
      saveError = res.status === 0 || res.status >= 500 ? t.saveFailed : res.message
      return
    }
    // Closing the menu puts focus back on its button.
    listOpen = false
    pushToast({ message: t.saved(res.data.filter.name), duration: 5000 })
  }

  function open(f) {
    listOpen = false
    onchange(filtersFromSearch(f.query))
  }

  async function rename(e, f) {
    e.preventDefault()
    const button = trigger()
    const res = await api.patch(`${base}/${f.id}`, { name: draft })
    if (res.ok) {
      rows = rows.map((r) => (r.id === f.id ? res.data.filter : r))
      renaming = null
      message = ''
      await tick()
      button?.focus()
    } else message = fail(res)
  }

  async function remove(f) {
    const button = trigger()
    deleting = null
    const res = await api.delete(`${base}/${f.id}`)
    if (res.ok) {
      rows = rows.filter((r) => r.id !== f.id)
      message = ''
    } else message = fail(res)
    await tick()
    button?.focus()
  }
</script>

<Popover bind:open={listOpen} label={t.list} panelLabel={t.listLabel} align="end">
  <div class="saved" bind:this={panel}>
    <Button variant="ghost" aria-expanded={saveOpen} onclick={toggleSave}>{t.save}</Button>
    {#if saveOpen}
      <form class="save" onsubmit={save} bind:this={saveForm}>
        <Input label={t.name} hint={t.nameHint} bind:value={name} error={saveError} autocomplete="off" />
        <Button type="submit" variant="primary" loading={saving} disabled={!name.trim()}>{saving ? t.saving : t.saveSubmit}</Button>
      </form>
    {/if}
    {#if status === 'loading'}
      <p class="msg" role="status">{t.loading}</p>
    {:else if status === 'error'}
      <p class="msg error" role="alert">{t.loadFailed}</p>
      <Button size="mini" variant="ghost" onclick={load}>{t.retry}</Button>
    {:else if rows.length === 0}
      <p class="msg">{t.empty}</p>
    {:else}
      <ul class="rows" aria-label={t.listLabel}>
        {#each rows as f (f.id)}
          <li data-id={f.id}>
            {#if renaming === f.id}
              <form class="rename" onsubmit={(e) => rename(e, f)}>
                <Input label={t.rename} bind:value={draft} autocomplete="off" />
                <Button type="submit" size="mini" variant="primary" disabled={!draft.trim()}>{t.renameSubmit}</Button>
                <Button size="mini" variant="ghost" onclick={() => back(f, 2)}>{t.cancel}</Button>
              </form>
            {:else if deleting === f.id}
              <InlineConfirm message={t.confirmRemove(f.name)} confirmLabel={t.remove} cancelLabel={t.cancel} onConfirm={() => remove(f)} onCancel={() => back(f, 3)} />
            {:else}
              <div class="row">
                <Button variant="ghost" onclick={() => open(f)}><span class="sr">{t.open} </span>{f.name}</Button>
                <Button size="mini" variant="ghost" onclick={() => startRename(f)}>{t.rename}<span class="sr"> {f.name}</span></Button>
                <Button size="mini" variant="ghost" onclick={() => ((deleting = f.id), (message = ''))}>{t.remove}<span class="sr"> {f.name}</span></Button>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    {#if message}<p class="msg error" role="alert">{message}</p>{/if}
  </div>
</Popover>

<style>
  .save,
  .saved {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--s-2);
    min-width: 16rem;
  }

  .rows {
    width: 100%;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .row,
  .rename {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-1);
  }

  .msg {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .msg.error {
    color: var(--del-ink);
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
