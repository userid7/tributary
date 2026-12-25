<script>
  import { tick } from 'svelte'
  import TicketKey from './TicketKey.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import StatusLozenge from './StatusLozenge.svelte'
  import TicketLinkPicker from './TicketLinkPicker.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { api } from '../app/api.js'
  import { ticketPath } from '../app/tickets.js'
  import { links as t } from '../app/strings/ticketLinks.js'

  // The Links section of the ticket screen (SPEC 17.6d, DESIGN 5.25): the links grouped by what they say ("blocks",
  // "is blocked by", ...), each row the other ticket's type, key, title and status. Editors get Remove on a row and
  // Link ticket. `links` is the `links` of the ticket JSON; `onchange` is told after the server changed them.
  let { links = [], spaceKey, ticket, canEdit = false, onchange = undefined } = $props()

  let adding = $state(false)
  let message = $state('')
  let head = $state(null)

  let base = $derived(`/api/spaces/${encodeURIComponent(spaceKey)}/tickets/${ticket.number}/links`)
  // A `relates` link reads the same from both sides, so its two directions are one group.
  const groupOf = (l) => (l.kind === 'relates' ? 'relates:out' : `${l.kind}:${l.direction}`)
  let groups = $derived(t.groups.map((g) => ({ ...g, rows: links.filter((l) => groupOf(l) === g.id) })).filter((g) => g.rows.length))
  const numberOf = (key) => key.split('-').pop()

  async function add(row, kindId) {
    const [kind, direction] = kindId.split(':')
    const res = await api.post(base, { kind, [direction === 'in' ? 'from' : 'to']: row.key })
    if (!res.ok) return { ok: false, message: res.status === 0 || res.status >= 500 ? undefined : res.message }
    onchange?.(res.data.links)
    close()
    return { ok: true }
  }

  // Closing the picker puts focus back on Link ticket.
  async function close() {
    adding = false
    await tick()
    head?.querySelector('button')?.focus()
  }

  // The pressed Remove goes with its row: the next one gets the focus, then the previous, then the heading.
  let section = $state(null)
  async function focusAfterRemove(i) {
    await tick()
    if (document.activeElement !== document.body) return
    const left = section.querySelectorAll('li.row button')
    ;(left[i] ?? left[i - 1] ?? section.querySelector('h2')).focus()
  }

  async function remove(l, button) {
    const at = [...section.querySelectorAll('li.row button')].indexOf(button)
    message = ''
    const other = l.direction === 'in' ? 'from' : 'to'
    const res = await api.delete(`${base}?kind=${l.kind}&${other}=${encodeURIComponent(l.ticket.key)}`)
    if (res.ok) {
      onchange?.(res.data.links)
      await focusAfterRemove(at)
    } else message = res.status === 0 || res.status >= 500 ? t.removeFailed : res.message
  }
</script>

<section class="links" aria-labelledby="links-heading" bind:this={section}>
  <div class="head" bind:this={head}>
    <h2 id="links-heading" class="heading" tabindex="-1">{t.heading}</h2>
    {#if groups.length === 0}<span class="empty">{t.none}</span>{/if}
    {#if canEdit && !adding}<span class="add"><Button size="mini" variant="ghost" onclick={() => (adding = true)}><Icon name="plus" size={12} />{t.add}</Button></span>{/if}
  </div>
  {#if adding}
    <TicketLinkPicker {spaceKey} ticketKey={ticket.key} onpick={add} onclose={close} />
  {/if}
  {#if message}<p class="error" role="alert">{message}</p>{/if}
  {#each groups as g (g.id)}
      <div class="group">
        <h3 class="phrase">{g.phrase}</h3>
        <ul class="list" aria-label={t.list(g.phrase)}>
          {#each g.rows as l (l.ticket.id + l.kind + l.direction)}
            <li class="row">
              <TicketTypeIcon type={l.ticket.type} />
              <TicketKey ticketKey={l.ticket.key} href={ticketPath(spaceKey, numberOf(l.ticket.key))} resolved={l.ticket.status.category === 'done'} />
              <a class="title" href={ticketPath(spaceKey, numberOf(l.ticket.key))}>{l.ticket.title}</a>
              <StatusLozenge name={l.ticket.status.name} category={l.ticket.status.category} />
              {#if canEdit}
                <Button size="mini" variant="ghost" onclick={(e) => remove(l, e.currentTarget)}>{t.remove}<span class="sr"> {t.removeFor(l.ticket.key)}</span></Button>
              {/if}
            </li>
          {/each}
        </ul>
      </div>
  {/each}
</section>

<style>
  .links {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    min-height: var(--s-6);
  }

  .add {
    margin-left: auto;
  }

  .heading {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .phrase {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .empty {
    font-size: var(--t-ui);
    color: var(--ink-muted);
  }

  .error {
    margin: 0;
    font-size: var(--t-small);
    color: var(--del-ink);
  }

  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--s-2);
    padding: var(--s-2) var(--s-3);
    font-size: var(--t-ui);
  }

  .row + .row {
    border-top: 1px solid var(--line);
  }

  .title {
    flex: 1;
    min-width: 8rem;
    color: var(--ink);
    text-decoration: none;
    overflow-wrap: anywhere;
  }

  .title:hover {
    color: var(--action);
    text-decoration: underline;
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
