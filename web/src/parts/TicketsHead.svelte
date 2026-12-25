<script>
  import Breadcrumbs from './Breadcrumbs.svelte'
  import TicketsNav from './TicketsNav.svelte'
  import { nav as t } from '../app/strings/ticketNav.js'

  // The top of the List, Backlog and Epics screens (DESIGN 5.25): breadcrumbs, then the heading with its
  // actions (`children`), then the view tabs. The Board has the same order through SprintHeader.
  let { spaceKey, current, heading, children } = $props()

  let base = $derived(`/s/${encodeURIComponent(spaceKey)}`)
  let crumbs = $derived([
    { label: spaceKey, space: true, href: base },
    ...(current === 'list' ? [{ label: t.tickets }] : [{ label: t.tickets, href: `${base}/tickets` }, { label: t[current] }]),
  ])
</script>

<header class="head">
  <Breadcrumbs items={crumbs} label={t.breadcrumbs} />
  <div class="row">
    <h1 class="title">{heading}</h1>
    {@render children?.()}
  </div>
</header>
<TicketsNav {spaceKey} {current} />

<style>
  .head {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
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
