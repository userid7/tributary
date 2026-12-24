<script>
  import Input from '../ui/Input.svelte'
  import Suggestions from '../ui/Suggestions.svelte'
  import { searchPeople } from '../app/people.js'
  import { people as t } from '../app/strings/people.js'

  // A username field that finds people as you type. `value` is always the username, so the form around
  // it sends exactly what it sent before: typing an exact username and pressing Enter submits the form;
  // Enter on any other highlighted row picks it first. Arrows move, Escape closes the list.
  // `search(query)` answers { ok, people }; the Showcase swaps it.
  let {
    label,
    hint = undefined,
    error = undefined,
    name = undefined,
    value = $bindable(''),
    onpick = undefined,
    search = searchPeople,
  } = $props()

  const uid = $props.id()
  const listId = `people-${uid}`
  let people = $state([])
  let status = $state('ready')
  let active = $state(0)
  let open = $state(false)
  let ticking = 0
  let box = $state(null)

  let options = $derived(people.map((p) => ({ id: p.username, label: p.display_name, detail: `@${p.username}` })))
  let showing = $derived(open && status === 'ready' && people.length > 0)

  // ui/Input stays a plain field for every screen, so the combobox attributes are set on it from here.
  $effect(() => {
    const field = box?.querySelector('input')
    if (!field) return
    field.setAttribute('role', 'combobox')
    field.setAttribute('aria-autocomplete', 'list')
    field.setAttribute('aria-expanded', String(showing))
    if (showing) {
      field.setAttribute('aria-controls', listId)
      field.setAttribute('aria-activedescendant', `${listId}-${active}`)
    } else {
      field.removeAttribute('aria-controls')
      field.removeAttribute('aria-activedescendant')
    }
  })

  async function find(query) {
    const mine = ++ticking
    open = true
    status = 'loading'
    const res = await search(query)
    if (mine !== ticking) return
    people = res.people
    status = res.ok ? (res.people.length ? 'ready' : 'empty') : 'error'
    // An exact username starts highlighted, so Enter keeps meaning "this one".
    active = Math.max(0, res.people.findIndex((p) => p.username === query.toLowerCase()))
  }

  function close() {
    ticking++
    open = false
  }

  function input(e) {
    const query = e.currentTarget.value.trim()
    if (query) find(query)
    else close()
  }

  function pick(person) {
    value = person.username
    close()
    onpick?.(person)
  }

  function keydown(e) {
    if (e.key === 'ArrowDown' && !open && value.trim()) return find(value.trim())
    if (!open) return
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      close()
    } else if (showing && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
      e.preventDefault()
      active = (active + (e.key === 'ArrowDown' ? 1 : people.length - 1)) % people.length
    } else if (showing && e.key === 'Enter' && people[active].username !== value.trim().toLowerCase()) {
      e.preventDefault()
      e.stopPropagation()
      pick(people[active])
    }
  }
</script>

<!-- The field inside owns the keyboard; this only catches its keys and the focus leaving. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="picker" bind:this={box} onkeydown={keydown} onfocusout={close}>
  <Input {label} {hint} {error} {name} bind:value autocomplete="off" oninput={input} />
  {#if open}
    <Suggestions
      id={listId}
      label={t.label}
      {options}
      {active}
      {status}
      loadingText={t.finding}
      emptyText={t.none(value.trim())}
      errorText={t.error}
      onpick={(option) => pick(people.find((p) => p.username === option.id))}
    />
  {/if}
  <p class="sr" role="status">{showing ? t.count(people.length) : ''}</p>
</div>

<style>
  .picker {
    position: relative;
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
