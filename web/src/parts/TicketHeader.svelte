<script>
  import Breadcrumbs from './Breadcrumbs.svelte'
  import TicketKey from './TicketKey.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import Button from '../ui/Button.svelte'
  import CopyButton from '../ui/CopyButton.svelte'
  import Menu from '../ui/Menu.svelte'
  import MenuItem from '../ui/MenuItem.svelte'
  import MenuLink from './MenuLink.svelte'
  import WatchButton from './WatchButton.svelte'
  import { ticketPath } from '../app/tickets.js'
  import { key as kt } from '../app/strings/tickets.js'
  import { pickers as pt } from '../app/strings/ticketView.js'
  import { view as t } from '../app/strings/ticketScreen.js'
  import { actions as at } from '../app/strings/pageActions.js'

  // Breadcrumbs, the key row (type icon, key, Copy key) and the title row with Watch, History, Move to trash,
  // More (Download Markdown, Print or save as PDF) and Edit. A ticket is a page underneath, so Watch uses the page's watch route; `onwatch` gets the new
  // `{ watching, watchers }` and `ontrash` opens the confirmation.
  let { ticket, page, spaceKey, canEdit = false, onwatch, ontrash } = $props()
  let busy = $state(false)

  async function toggle() {
    if (busy) return
    busy = true
    const { setWatch } = await import('../app/watch.js')
    const next = await setWatch(`/api/spaces/${encodeURIComponent(spaceKey)}/pages/${page.id}/watch`, !page.watching, page.watchers, 'ticket')
    if (next) onwatch(next)
    busy = false
  }

  // Print (Ctrl+P too, DESIGN 5.25): only while printing, the light theme is on, so both themes print as light.
  $effect(() => {
    const root = document.documentElement
    let theme
    const before = () => {
      theme = root.dataset.theme
      root.dataset.theme = 'light'
    }
    const after = () => {
      if (theme !== undefined) root.dataset.theme = theme
      theme = undefined
    }
    addEventListener('beforeprint', before)
    addEventListener('afterprint', after)
    return () => {
      removeEventListener('beforeprint', before)
      removeEventListener('afterprint', after)
      after()
    }
  })

  let base = $derived(`/s/${encodeURIComponent(spaceKey)}`)
  let pagePath = $derived(`${base}/p/${page.id}-${page.slug}`)
  let crumbs = $derived([
    { label: page.space_key, space: true, href: base },
    { label: t.tickets, href: `${base}/tickets` },
    ...(ticket.parent ? [{ label: ticket.parent.key, href: ticketPath(spaceKey, ticket.parent.key.split('-').pop()) }] : []),
    { label: ticket.key },
  ])
</script>

<Breadcrumbs items={crumbs} label={t.breadcrumbs} />
<div class="key-row">
  <TicketTypeIcon type={ticket.type} />
  <TicketKey ticketKey={ticket.key} strong />
  <CopyButton text={ticket.key} label={kt.copy} copiedLabel={kt.copied} size="mini" />
</div>
{#if ticket.type === 'subtask' && ticket.parent}
  <p class="parent">
    {pt.parentOf}
    <TicketKey ticketKey={ticket.parent.key} href={ticketPath(spaceKey, ticket.parent.key.split('-').pop())} resolved={ticket.parent.status.category === 'done'} />
    <a class="parent-title" href={ticketPath(spaceKey, ticket.parent.key.split('-').pop())}>{ticket.parent.title}</a>
  </p>
{/if}
<div class="title-row">
  <h1 class="title">{page.title}</h1>
  <div class="title-actions">
    <WatchButton watching={Boolean(page.watching)} {busy} label={t.watch} onLabel={t.watching} ontoggle={toggle} />
    <Button variant="ghost" href={`${pagePath}/history`}>{t.history}</Button>
    {#if canEdit}<Button variant="destructive" onclick={ontrash}>{t.moveToTrash}</Button>{/if}
    <Menu label={at.more} variant="ghost" align="end">
      <MenuLink href={`/api/spaces/${encodeURIComponent(spaceKey)}/tickets/${ticket.number}/markdown`} download>{at.downloadMarkdown}</MenuLink>
      <MenuItem onclick={() => print()}>{at.print}</MenuItem>
    </Menu>
    {#if canEdit}
      <Button variant="primary" href={`${ticketPath(spaceKey, ticket.number)}/edit`}>{t.edit}</Button>
    {/if}
  </div>
</div>

<style>
  .key-row {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }

  .parent {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    margin: 0;
    font-size: var(--t-ui);
    color: var(--ink-muted);
  }

  .parent-title {
    color: var(--ink);
    text-decoration: none;
    overflow-wrap: anywhere;
  }

  .parent-title:hover {
    color: var(--action);
    text-decoration: underline;
  }

  .parent-title:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .title-row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--s-3);
  }

  .title-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }

  .title {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 700;
    overflow-wrap: anywhere;
  }
</style>
