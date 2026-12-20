<script>
  import Input from '../ui/Input.svelte'
  import Button from '../ui/Button.svelte'
  import MentionPicker from './MentionPicker.svelte'
  import { findPeople, spaceNameOf } from '../app/mentions.js'
  import { fields as t } from '../app/strings/ticketView.js'

  // Finds a person to assign (the mention picker's people lookup). Arrow keys and Enter pick from the
  // list; Assign to me and Unassign are buttons. `onpick(username | null)` does the save.
  let { spaceKey, label = t.assignee, me = undefined, onpick, current = false, meLabel = t.assignToMe, clearLabel = t.unassign } = $props()

  const uid = $props.id()
  let query = $state('')
  let people = $state([])
  let status = $state('ready')
  let active = $state(0)
  let spaceName = $state('')
  let ticking = 0

  async function search(q) {
    const mine = ++ticking
    status = 'loading'
    if (!spaceName) spaceName = await spaceNameOf(spaceKey)
    const res = await findPeople(spaceKey, q, '')
    if (mine !== ticking) return
    people = res.people
    status = res.ok ? (res.people.length ? 'ready' : 'empty') : 'error'
    active = 0
  }

  function input(e) {
    query = e.currentTarget.value
    if (query.trim()) search(query.trim())
    else {
      ticking++
      people = []
      status = 'ready'
    }
  }

  function keydown(e) {
    if (!people.length) return
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault()
      active = (active + (e.key === 'ArrowDown' ? 1 : people.length - 1)) % people.length
    } else if (e.key === 'Enter') {
      e.preventDefault()
      e.stopPropagation()
      onpick(people[active].username)
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="picker" onkeydown={keydown}>
  <Input {label} value={query} oninput={input} autocomplete="off" />
  {#if query.trim()}
    <MentionPicker id={`assignee-${uid}`} {query} {people} {status} {active} {spaceName} onpick={(p) => onpick(p.username)} />
  {/if}
  <div class="actions">
    {#if me}<Button size="mini" variant="ghost" onclick={() => onpick(me)}>{meLabel}</Button>{/if}
    {#if current}<Button size="mini" variant="ghost" onclick={() => onpick(null)}>{clearLabel}</Button>{/if}
  </div>
</div>

<style>
  .picker {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .actions {
    display: flex;
    gap: var(--s-2);
  }
</style>
