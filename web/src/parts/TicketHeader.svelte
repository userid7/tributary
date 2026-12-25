<script>
  import Breadcrumbs from './Breadcrumbs.svelte'
  import TicketKey from './TicketKey.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import Button from '../ui/Button.svelte'
  import CopyButton from '../ui/CopyButton.svelte'
  import Icon from '../ui/Icon.svelte'
  import Menu from '../ui/Menu.svelte'
  import MenuItem from '../ui/MenuItem.svelte'
  import MenuLink from './MenuLink.svelte'
  import WatchButton from './WatchButton.svelte'
  import TicketStatus from './TicketStatus.svelte'
  import { stacked } from '../app/ticketNarrow.svelte.js'
  import { ticketPath } from '../app/tickets.js'
  import { key as kt } from '../app/strings/tickets.js'
  import { pickers as pt } from '../app/strings/ticketView.js'
  import { view as t } from '../app/strings/ticketScreen.js'
  import { actions as at } from '../app/strings/pageActions.js'

  // Breadcrumbs, the key row (type icon, key, copy) and the title row with Watch, More and Edit (DESIGN 7.1 S2, P3).
  // More holds History, Download Markdown, Print or save as PDF and Move to trash last; under 1024 px it also
  // holds Watch, and the status sits at the start of the row. A ticket is a page underneath, so Watch uses the page's watch route; `onwatch` gets the new
  // `{ watching, watchers }` and `ontrash` opens the confirmation.
  let { ticket, page, spaceKey, canEdit = false, statuses = [], onpatch = undefined, onwatch, ontrash } = $props()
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
{#snippet copyIcon(copied)}<Icon name={copied ? 'check' : 'copy'} />{/snippet}
<div class="key-row">
  <TicketTypeIcon type={ticket.type} />
  <TicketKey ticketKey={ticket.key} strong />
  <CopyButton text={ticket.key} label={`${kt.copy} ${ticket.key}`} copiedLabel={kt.copied} size="mini" icon={copyIcon} />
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
  <div class="action-row">
    {#if stacked.on}<TicketStatus {ticket} {statuses} {canEdit} {onpatch} />{/if}
    <div class="title-actions">
      {#if !stacked.on}<WatchButton watching={Boolean(page.watching)} {busy} label={t.watch} onLabel={t.watching} ontoggle={toggle} />{/if}
      <Menu label={at.more} variant="ghost" align="end">
        {#if stacked.on}<MenuItem disabled={busy} onclick={toggle}>{page.watching ? t.stopWatching : t.watch}</MenuItem>{/if}
        <MenuLink href={`${pagePath}/history`}>{t.history}</MenuLink>
        <MenuLink href={`/api/spaces/${encodeURIComponent(spaceKey)}/tickets/${ticket.number}/markdown`} download>{at.downloadMarkdown}</MenuLink>
        <MenuItem onclick={() => print()}>{at.print}</MenuItem>
        {#if canEdit}<MenuItem danger onclick={ontrash}>{t.moveToTrash}</MenuItem>{/if}
      </Menu>
      {#if canEdit}
        <Button variant="primary" href={`${ticketPath(spaceKey, ticket.number)}/edit`}>{t.edit}</Button>
      {/if}
    </div>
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

  .action-row,
  .title-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }

  .title-actions {
    margin-left: auto;
  }

  @media (max-width: 1023px) {
    .action-row {
      flex-basis: 100%;
    }
  }

  .title {
    margin: 0;
    font-size: var(--t-title);
    line-height: var(--t-title-lh);
    letter-spacing: var(--t-title-ls);
    font-weight: 700;
    overflow-wrap: anywhere;
  }

  @media (max-width: 639px) {
    .title {
      font-size: var(--t-h2);
      line-height: var(--t-h2-lh);
      letter-spacing: var(--t-h2-ls);
    }
  }
</style>
