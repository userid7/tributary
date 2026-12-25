<script>
  import { tick } from 'svelte'
  import Button from '../ui/Button.svelte'
  import Menu from '../ui/Menu.svelte'
  import MenuItem from '../ui/MenuItem.svelte'
  import InlineConfirm from '../ui/InlineConfirm.svelte'
  import { api } from '../app/api.js'
  import { select } from '../app/selectMode.svelte.js'
  import { session } from '../app/session.svelte.js'
  import { bulkSet, bulkTrash, bulkUndo } from '../app/ticketBulk.js'
  import { fetchSprints } from '../app/ticketLookups.js'
  import { findPeople } from '../app/mentions.js'
  import { pushToast } from '../ui/toast.svelte.js'
  import { priorities, priorityOrder } from '../app/strings/tickets.js'
  import { bulk as t } from '../app/strings/ticketBulk.js'

  // The bar after the ticket list, sticky at the bottom of the screen, while tickets are selected (SPEC 17.6e): how many, a menu each for Status,
  // Assignee, Sprint and Priority, Move to trash and Clear. `rows` are the selected rows (they carry the earlier
  // values Undo sends back); `ondone` is called after the server changed tickets so the list reloads, and the
  // selection is cleared by `onclear`. Its choices (statuses, sprints) load with the bar.
  let { spaceKey, rows, onclear, ondone } = $props()

  let statuses = $state([])
  let sprints = $state([])
  let people = $state([])
  let loadFailed = $state(false)
  let message = $state('')
  let busy = $state(false)
  let confirming = $state(false)
  let open = $state({ status: false, assignee: false, sprint: false, priority: false })

  // The select-all box of the table (on the phone, where the boxes show only in select mode, the Select
  // button): where focus goes once the bar is gone. It is looked up when needed because the list reloads after
  // a change and the table is drawn again.
  const focusList = () => document.querySelector('.pick input, .select-mode button')?.focus()

  // In select mode the last button is Done: it leaves the mode as well.
  function done() {
    select.on = false
    onclear()
    tick().then(focusList)
  }

  $effect(() => {
    const base = `/api/spaces/${encodeURIComponent(spaceKey)}`
    Promise.all([api.get(`${base}/ticket-statuses`), fetchSprints(spaceKey), findPeople(spaceKey, '', session.user?.username)]).then(([s, p, who]) => {
      loadFailed = !s.ok || !p.ok || !who.ok
      statuses = s.ok ? s.data.statuses : []
      sprints = p.rows
      people = who.people.filter((x) => x.can_see !== false)
    })
  })

  // One edit: the server changes every ticket or none. A refusal names the ticket and shows here.
  async function apply(field, value, done) {
    open[field] = false
    busy = true
    message = ''
    const picked = rows
    const res = await bulkSet(spaceKey, picked, field, value)
    busy = false
    if (!res.ok) {
      message = res.status === 0 || res.status >= 500 ? t.failed : res.message
      return
    }
    pushToast({
      message: done(picked.length),
      duration: 10000,
      focus: true,
      onescape: focusList,
      action: {
        label: t.undo,
        onclick: async () => {
          const ok = await bulkUndo(spaceKey, picked, field)
          pushToast({ message: ok ? t.undone : t.undoFailed, duration: ok ? 5000 : undefined })
          await ondone()
          await tick()
          focusList()
        },
      },
    })
    onclear()
    ondone()
  }

  async function trash() {
    confirming = false
    busy = true
    message = ''
    const picked = rows
    const res = await bulkTrash(spaceKey, picked)
    busy = false
    if (!res.ok) {
      message = res.status === 0 || res.status >= 500 ? t.failed : res.message
      return
    }
    pushToast({ message: t.trashed(picked.length), duration: 10000 })
    onclear()
    await ondone()
    await tick()
    focusList()
  }
</script>

<div class="bar" role="group" aria-label={t.bar}>
  <p class="count">{t.selected(rows.length)}</p>
  <Menu up bind:open={open.status} label={t.status}>
    {#each statuses as s (s.id)}
      <MenuItem disabled={busy} onclick={() => apply('status', s.id, (n) => t.moved(n, s.name))}>{s.name}</MenuItem>
    {/each}
  </Menu>
  <Menu up bind:open={open.assignee} label={t.assignee}>
    <MenuItem disabled={busy} onclick={() => apply('assignee', session.user?.username, (n) => t.assigned(n, t.you))}>{t.assignToMe}</MenuItem>
    <MenuItem disabled={busy} onclick={() => apply('assignee', null, (n) => t.assigned(n, null))}>{t.unassign}</MenuItem>
    {#each people as p (p.username)}
      <MenuItem disabled={busy} onclick={() => apply('assignee', p.username, (n) => t.assigned(n, p.display_name))}>{p.display_name}</MenuItem>
    {/each}
  </Menu>
  <Menu up bind:open={open.sprint} label={t.sprint}>
    <MenuItem disabled={busy} onclick={() => apply('sprint', null, (n) => t.sprinted(n, null))}>{t.noSprint}</MenuItem>
    {#each sprints as s (s.id)}
      <MenuItem disabled={busy} onclick={() => apply('sprint', s.id, (n) => t.sprinted(n, s.name))}>{s.name}</MenuItem>
    {/each}
  </Menu>
  <Menu up bind:open={open.priority} label={t.priority}>
    {#each priorityOrder as p (p)}
      <MenuItem disabled={busy} onclick={() => apply('priority', p, (n) => t.prioritised(n, priorities[p]))}>{priorities[p]}</MenuItem>
    {/each}
  </Menu>
  <Button variant="destructive" disabled={busy} onclick={() => (confirming = true)}>{t.trash}</Button>
  <Button variant="ghost" onclick={done}>{select.on ? t.done : t.clear}</Button>
  {#if loadFailed}<p class="msg" role="alert">{t.loadFailed}</p>{/if}
  {#if message}<p class="msg" role="alert">{message}</p>{/if}
  {#if confirming}
    <InlineConfirm message={t.confirmTrash(rows.length)} confirmLabel={t.confirmTrashYes} cancelLabel={t.cancel} onConfirm={trash} onCancel={() => (confirming = false)} />
  {/if}
</div>

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    padding: var(--s-2) var(--s-3);
    border-top: 1px solid var(--line);
    background: var(--surface);
  }

  .count {
    margin: 0 var(--s-2) 0 0;
    font-weight: 600;
  }

  .msg {
    flex-basis: 100%;
    margin: 0;
    font-size: var(--t-small);
    color: var(--del-ink);
  }
</style>
