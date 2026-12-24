<script>
  import Suggestions from '../ui/Suggestions.svelte'
  import TicketKey from '../parts/TicketKey.svelte'
  import TicketTypeIcon from '../parts/TicketTypeIcon.svelte'
  import { findPages, findTickets } from '../app/pageLinks.js'
  import { toolbar as t } from '../app/strings/editor.js'

  // The [[ picker (review finding M9; tickets after the pages, review2 n6). Editor.svelte imports this on the first `[[`, so a page that
  // never links costs nothing. `token` is the `[[word` before the cursor: { from, to, query }.
  // The editor passes arrow, Enter, Tab and Escape keys to handleKey while this is mounted.
  let { id, editor, spaceKey, token } = $props()

  let found = $state([])
  let tickets = $state([])
  let status = $state('loading')
  let active = $state(0)
  let dismissed = $state(-1) // Escape closes the picker for the `[[` it was on
  let seq = 0
  let ticketSeq = 0
  let query = $derived(token.query)
  let open = $derived(token.from !== dismissed)

  $effect(() => {
    const mine = ++seq
    findPages(spaceKey, query).then((res) => {
      if (mine !== seq) return
      found = res.pages
      status = res.ok ? 'ready' : 'error'
      active = 0
    })
  })

  // Tickets come from the server after a short pause, so a fast typist sends one request, not one per key.
  $effect(() => {
    const mine = ++ticketSeq
    tickets = [] // never offer a ticket for text that has changed since
    const timer = setTimeout(() => {
      findTickets(spaceKey, query).then((rows) => {
        if (mine === ticketSeq) tickets = rows
      })
    }, 150)
    return () => clearTimeout(timer)
  })

  $effect(() => {
    const dom = editor.view.dom
    if (open && options.length) dom.setAttribute('aria-activedescendant', `${id}-${active}`)
    else dom.removeAttribute('aria-activedescendant')
    return () => dom.removeAttribute('aria-activedescendant')
  })

  function choose(row) {
    const target = row.ticket ? row.ticket.key : row.page.title
    editor
      .chain()
      .focus()
      .insertContentAt({ from: token.from, to: token.to }, { type: 'wikiLink', attrs: { raw: `[[${target}]]` } })
      .run()
  }

  /** True when the key was used. */
  export function handleKey(event) {
    if (!open) return false
    const rows = options.length
    if ((event.key === 'ArrowDown' || event.key === 'ArrowUp') && rows) {
      active = (active + (event.key === 'ArrowDown' ? 1 : -1) + rows) % rows
      return true
    }
    if ((event.key === 'Enter' || event.key === 'Tab') && rows) {
      choose(options[active])
      return true
    }
    if (event.key === 'Escape') {
      dismissed = token.from
      return true
    }
    return false
  }

  // Group headings only when both kinds are listed; page rows keep the plain look otherwise.
  let options = $derived.by(() => {
    const both = found.length > 0 && tickets.length > 0
    return [
      ...found.map((p) => ({ id: `p${p.id}`, label: p.title, page: p, group: both ? t.pageLinkPages : undefined })),
      ...tickets.map((k) => ({ id: `t${k.id}`, label: k.title, ticket: k, group: both ? t.pageLinkTickets : undefined })),
    ]
  })
</script>

{#if open}
  <Suggestions
    {id}
    label={t.pageLinkList}
    {options}
    {active}
    {status}
    avatars={false}
    loadingText={t.pageLinkFinding}
    emptyText={t.pageLinkNone(query)}
    errorText={t.pageLinkError}
    onpick={choose}
  >
    {#snippet lead(option)}
      {#if option.ticket}
        <span class="ticket"><TicketTypeIcon type={option.ticket.type} /><TicketKey ticketKey={option.ticket.key} /></span>
      {/if}
    {/snippet}
  </Suggestions>
{/if}

<style>
  .ticket {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
  }
</style>
