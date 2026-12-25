<script>
  import { tick } from 'svelte'
  import Button from '../ui/Button.svelte'
  import Input from '../ui/Input.svelte'
  import Select from '../ui/Select.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import StatusLozenge from './StatusLozenge.svelte'
  import { refocus, focusMoved } from '../app/focus.js'
  import { ts as t } from '../app/strings/ticketSettings.js'

  // The statuses of a space (SPEC 17.1): reorder with Move up and Move down, edit the name and
  // category, delete with a "move tickets to" choice, and add one at the end. Every callback answers
  // { ok, message? }; a refusal shows the server's reason above the list and nothing moves.
  let { statuses, onadd, onedit, onmove, ondelete } = $props()

  let alert = $state(undefined)
  let editing = $state(null) // status id
  let editName = $state('')
  let editCategory = $state('todo')
  let deleting = $state(null)
  let moveTo = $state('')
  let busy = $state(false)
  let newName = $state('')
  let newCategory = $state('todo')
  let newError = $state(undefined)

  let list = $state(null)
  const rowButton = (row, n) => row.querySelectorAll('.actions button')[n]
  const categoryOptions = Object.entries(t.categories).map(([value, label]) => ({ value, label }))

  async function run(action) {
    if (busy) return false
    busy = true
    alert = undefined
    const res = await action()
    busy = false
    if (!res.ok) alert = { title: t.failTitle, message: res.message || t.fail }
    return res.ok
  }

  async function shift(e, s, delta) {
    const row = e.currentTarget.closest('li')
    await run(() => onmove(s, delta))
    focusMoved(row, delta)
  }

  async function startEdit(e, s) {
    const row = e.currentTarget.closest('li')
    editing = s.id
    editName = s.name
    editCategory = s.category
    deleting = null
    await tick()
    row.querySelector('.strip input')?.focus()
  }

  // Closing a strip puts focus back on the button that opened it (2 Edit, 3 Delete).
  function closeStrip(e, n) {
    const row = e.target.closest('li')
    editing = deleting = null
    refocus(() => rowButton(row, n))
  }

  async function saveEdit(e, s) {
    e.preventDefault()
    const form = e.target
    if (!editName.trim()) return void (alert = { title: t.failTitle, message: t.nameMissing })
    if (await run(() => onedit(s, { name: editName.trim(), category: editCategory }))) {
      const row = form.closest('li')
      editing = null
      refocus(() => rowButton(row, 2))
    } else refocus(() => form.querySelector('input'))
  }

  function startDelete(s) {
    deleting = s.id
    editing = null
    // the nearest other status of the same category first, else the first other one
    const others = statuses.filter((o) => o.id !== s.id)
    moveTo = String((others.find((o) => o.category === s.category) ?? others[0])?.id ?? '')
  }

  async function confirmDelete(s) {
    if (await run(() => ondelete(s, Number(moveTo)))) deleting = null
    refocus(() => list)
  }

  async function add(e) {
    e.preventDefault()
    newError = newName.trim() ? undefined : t.nameMissing
    if (newError) return
    const form = e.target
    if (await run(() => onadd(newName.trim(), newCategory))) newName = ''
    refocus(() => form.querySelector('input'))
  }
</script>

<div class="manager">
  {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
  <ol class="list" aria-label={t.statuses} tabindex="-1" bind:this={list}>
    {#each statuses as s, i (s.id)}
      <li class="row">
        <div class="line">
          <StatusLozenge name={s.name} category={s.category} />
          <span class="cat">{t.categories[s.category]}</span>
          <span class="actions">
            <Button size="mini" variant="ghost" disabled={i === 0 || busy} onclick={(e) => shift(e, s, -1)}>{t.up}<span class="sr"> {s.name}</span></Button>
            <Button size="mini" variant="ghost" disabled={i === statuses.length - 1 || busy} onclick={(e) => shift(e, s, 1)}>{t.down}<span class="sr"> {s.name}</span></Button>
            <Button size="mini" variant="ghost" onclick={(e) => startEdit(e, s)}>{t.rename}<span class="sr"> {s.name}</span></Button>
            <Button size="mini" variant="ghost" disabled={statuses.length < 2} onclick={() => startDelete(s)}>{t.delete}<span class="sr"> {s.name}</span></Button>
          </span>
        </div>
        {#if editing === s.id}
          <form class="strip" onsubmit={(e) => saveEdit(e, s)}>
            <Input label={t.name} bind:value={editName} />
            <Select label={t.category} options={categoryOptions} value={editCategory} onchange={(e) => (editCategory = e.currentTarget.value)} />
            <Button type="submit" variant="primary" loading={busy}>{busy ? t.saving : t.save}</Button>
            <Button variant="ghost" onclick={(e) => closeStrip(e, 2)}>{t.cancel}</Button>
          </form>
        {/if}
        {#if deleting === s.id}
          <div class="strip danger">
            <p class="msg">{t.deleteMessage(s.name)}</p>
            <Select label={t.moveTo} options={statuses.filter((o) => o.id !== s.id).map((o) => ({ value: String(o.id), label: o.name }))} value={moveTo} onchange={(e) => (moveTo = e.currentTarget.value)} />
            <Button variant="destructive" loading={busy} onclick={() => confirmDelete(s)}>{t.deleteConfirm}</Button>
            <Button variant="ghost" onclick={(e) => closeStrip(e, 3)}>{t.cancel}</Button>
          </div>
        {/if}
      </li>
    {/each}
  </ol>
  <form class="add" onsubmit={add} novalidate>
    <Input label={t.name} bind:value={newName} error={newError} />
    <Select label={t.category} options={categoryOptions} value={newCategory} onchange={(e) => (newCategory = e.currentTarget.value)} />
    <Button type="submit" loading={busy}>{busy ? t.adding : t.add}</Button>
  </form>
</div>

<style>
  .manager {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    max-width: var(--content-max);
  }

  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .row + .row {
    border-top: 1px solid var(--line);
  }

  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-3);
    padding: var(--s-2) var(--s-3);
  }

  .cat {
    flex: 1;
    min-width: 6rem;
    font-size: var(--t-ui);
    color: var(--ink-muted);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-1);
  }

  .strip,
  .add {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--s-3);
  }

  .strip {
    padding: var(--s-3);
    background: var(--chrome);
    border-top: 1px solid var(--line);
  }

  .strip.danger {
    background: var(--del-bg);
    color: var(--del-ink);
  }

  .msg {
    flex-basis: 100%;
    margin: 0;
    font-size: var(--t-ui);
  }

  @media (pointer: coarse) {
    .actions :global(.btn) {
      min-width: var(--touch-target);
    }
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
