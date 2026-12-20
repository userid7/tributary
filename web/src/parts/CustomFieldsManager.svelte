<script>
  import Button from '../ui/Button.svelte'
  import Input from '../ui/Input.svelte'
  import Select from '../ui/Select.svelte'
  import Textarea from '../ui/Textarea.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import Tag from '../ui/Tag.svelte'
  import { cf as t } from '../app/strings/ticketFields.js'

  // The custom fields of a space (SPEC 17.1): reorder with Move up and Move down, edit the name (and a
  // select's options), delete after a confirm that says the values go too, and add one at the end.
  // Every callback answers { ok, message? }; a refusal shows the server's reason above the list.
  let { fields, onadd, onedit, onmove, ondelete } = $props()

  let alert = $state(undefined)
  let editing = $state(null) // field id
  let editName = $state('')
  let editOptions = $state('')
  let deleting = $state(null)
  let busy = $state(false)
  let newName = $state('')
  let newKind = $state('text')
  let newOptions = $state('')
  let nameError = $state(undefined)
  let optionsError = $state(undefined)

  const kindOptions = Object.entries(t.kinds).map(([value, label]) => ({ value, label }))
  const lines = (text) => text.split('\n').map((l) => l.trim()).filter(Boolean)

  async function run(action) {
    if (busy) return false
    busy = true
    alert = undefined
    const res = await action()
    busy = false
    if (!res.ok) alert = { title: t.failTitle, message: res.message || t.fail }
    return res.ok
  }

  function startEdit(f) {
    editing = f.id
    editName = f.name
    editOptions = f.options.join('\n')
    deleting = null
  }

  async function saveEdit(f) {
    if (!editName.trim()) return void (alert = { title: t.failTitle, message: t.nameMissing })
    const body = { name: editName.trim() }
    if (f.kind === 'select') {
      body.options = lines(editOptions)
      if (!body.options.length) return void (alert = { title: t.failTitle, message: t.optionsMissing })
    }
    if (await run(() => onedit(f, body))) editing = null
  }

  async function add(e) {
    e.preventDefault()
    nameError = newName.trim() ? undefined : t.nameMissing
    optionsError = newKind === 'select' && !lines(newOptions).length ? t.optionsMissing : undefined
    if (nameError || optionsError) return
    const options = newKind === 'select' ? lines(newOptions) : []
    if (await run(() => onadd(newName.trim(), newKind, options))) newName = newOptions = ''
  }
</script>

<div class="manager">
  {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
  {#if fields.length === 0}
    <p class="empty">{t.empty}</p>
  {:else}
    <ol class="list" aria-label={t.listLabel}>
      {#each fields as f, i (f.id)}
        <li class="row">
          <div class="line">
            <span class="name">{f.name}</span>
            <span class="kind">{t.kinds[f.kind]}</span>
            {#if f.kind === 'select'}<span class="tags">{#each f.options as o (o)}<Tag text={o} />{/each}</span>{/if}
            <span class="actions">
              <Button size="mini" variant="ghost" disabled={i === 0 || busy} onclick={() => run(() => onmove(f, -1))}>{t.up}<span class="sr"> {f.name}</span></Button>
              <Button size="mini" variant="ghost" disabled={i === fields.length - 1 || busy} onclick={() => run(() => onmove(f, 1))}>{t.down}<span class="sr"> {f.name}</span></Button>
              <Button size="mini" variant="ghost" onclick={() => startEdit(f)}>{t.rename}<span class="sr"> {f.name}</span></Button>
              <Button size="mini" variant="ghost" onclick={() => ((deleting = f.id), (editing = null))}>{t.delete}<span class="sr"> {f.name}</span></Button>
            </span>
          </div>
          {#if editing === f.id}
            <form class="strip" onsubmit={(e) => (e.preventDefault(), saveEdit(f))}>
              <Input label={t.name} bind:value={editName} />
              {#if f.kind === 'select'}<Textarea label={t.options} hint={t.optionsHint} bind:value={editOptions} rows={4} />{:else}<p class="note">{t.kindFixed}</p>{/if}
              <Button type="submit" variant="primary" loading={busy}>{busy ? t.saving : t.save}</Button>
              <Button variant="ghost" onclick={() => (editing = null)}>{t.cancel}</Button>
            </form>
          {/if}
          {#if deleting === f.id}
            <div class="strip danger" role="group" aria-label={t.deleteMessage(f.name)}>
              <p class="msg">{t.deleteMessage(f.name)}</p>
              <Button variant="destructive" loading={busy} onclick={async () => (await run(() => ondelete(f))) && (deleting = null)}>{t.deleteConfirm}</Button>
              <Button variant="ghost" onclick={() => (deleting = null)}>{t.cancel}</Button>
            </div>
          {/if}
        </li>
      {/each}
    </ol>
  {/if}
  <form class="add" onsubmit={add} novalidate>
    <Input label={t.name} bind:value={newName} error={nameError} />
    <Select label={t.kind} options={kindOptions} value={newKind} onchange={(e) => (newKind = e.currentTarget.value)} />
    {#if newKind === 'select'}<Textarea label={t.options} hint={t.optionsHint} bind:value={newOptions} error={optionsError} rows={3} />{/if}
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

  .empty,
  .note {
    margin: 0;
    font-size: var(--t-ui);
    color: var(--ink-muted);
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

  .name {
    font-size: var(--t-ui);
    font-weight: 600;
  }

  .kind {
    flex: 1;
    min-width: 5rem;
    font-size: var(--t-ui);
    color: var(--ink-muted);
  }

  .tags {
    display: inline-flex;
    flex-wrap: wrap;
    gap: var(--s-1);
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
