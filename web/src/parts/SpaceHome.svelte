<script>
  import Button from '../ui/Button.svelte'
  import { api } from '../app/api.js'
  import { go } from '../app/router.svelte.js'
  import { markTicketsOn } from '../app/spaceTree.svelte.js'
  import { pushToast } from '../ui/toast.svelte.js'
  import { roles, space as t } from '../app/strings/spaces.js'

  // The generated overview (DESIGN 5.22). Recent changes load after the first paint, in their own chunk.
  let { space, pages = [] } = $props()
  let canEdit = $derived(space.role === 'admin' || space.role === 'editor')
  let isAdmin = $derived(space.role === 'admin')
  let enc = $derived(encodeURIComponent(space.key))
  const recent = import('./SpaceRecent.svelte')

  let turnedOn = $state(false)
  let turning = $state(false)
  let failed = $state(false)

  // The same call as the switch in Space settings, Tickets; the toast says what the first key will be.
  async function turnOn() {
    turning = true
    failed = false
    const res = await api.put(`/api/spaces/${enc}/tickets/settings`, { enabled: true })
    turning = false
    if (!res.ok) {
      failed = true
      return
    }
    turnedOn = true
    markTicketsOn(space.key)
    pushToast({
      message: t.ticketsOnDone(res.data.prefix ?? space.key.toUpperCase()),
      action: { label: t.openTickets, onclick: () => go(`/s/${enc}/tickets`) },
    })
  }
</script>

<div class="home">
  <header class="head">
    <div class="top">
      <h1 class="title">{space.name}</h1>
      {#if isAdmin}
        <Button variant="secondary" href={`/s/${enc}/settings`}>{t.openSettings}</Button>
      {/if}
    </div>
    <p class="meta"><span class="key">{space.key}</span> <span>{roles[space.role]}</span></p>
    <p class="description" data-empty={space.description ? undefined : 'true'}>
      {space.description || t.noDescription}
    </p>
    {#if isAdmin && space.tickets_enabled === false && !turnedOn}
      <div class="tickets-off">
        <p class="tickets-off-text">{t.ticketsOff}</p>
        <Button variant="secondary" loading={turning} onclick={turnOn}>{t.ticketsOn}</Button>
        {#if failed}<p class="tickets-off-text" role="alert">{t.ticketsOnFail}</p>{/if}
      </div>
    {/if}
  </header>

  <section class="block" aria-labelledby="pages-heading">
    <h2 id="pages-heading" class="heading">{t.pagesHeading}</h2>
    {#if pages.length === 0}
      <div class="empty">
        <h3 class="empty-title">{t.emptyTitle}</h3>
        <p class="empty-cause">{canEdit ? t.emptyEditor : t.emptyViewer}</p>
        {#if canEdit}
          <Button variant="primary" href={`/s/${enc}/new`}>{t.createPage}</Button>
        {/if}
      </div>
    {:else}
      <ul class="page-list">
        {#each pages as p (p.id)}
          <li class="page-item">
            <a class="page-link" href={`/s/${enc}/p/${p.id}-${p.slug}`}>{p.title}</a>
            {#if p.childCount > 0}
              <span class="page-count">{t.subpages(p.childCount)}</span>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <section class="block" aria-labelledby="recent-heading">
    <h2 id="recent-heading" class="heading">{t.recentHeading(space.name)}</h2>
    {#await recent then { default: SpaceRecent }}
      <SpaceRecent spaceKey={space.key} />
    {/await}
  </section>
</div>

<style>
  .home {
    display: flex;
    flex-direction: column;
    gap: var(--s-6);
    max-width: var(--content-max);
  }

  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--s-3);
    margin-bottom: var(--s-1);
  }

  .tickets-off {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-3);
    margin-top: var(--s-3);
  }

  .tickets-off-text {
    margin: 0;
    font-size: var(--t-ui);
    color: var(--ink-muted);
  }

  .title {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 700;
    overflow-wrap: anywhere;
  }

  .meta {
    display: flex;
    gap: var(--s-3);
    margin: 0 0 var(--s-3);
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .key {
    font-family: var(--font-mono);
  }

  .description {
    margin: 0;
    max-width: 56ch;
  }

  .description[data-empty] {
    color: var(--ink-muted);
  }

  .heading {
    margin: 0 0 var(--s-3);
    font-size: var(--t-h4);
    line-height: var(--t-h4-lh);
    font-weight: 600;
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--s-3);
    padding: var(--s-5);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .empty-title {
    margin: 0;
    font-size: var(--t-h4);
    font-weight: 600;
  }

  .empty-cause {
    margin: 0;
    font-size: var(--t-ui);
    color: var(--ink-muted);
  }

  .page-list {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    background: var(--surface);
  }

  .page-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    padding: var(--s-2) var(--s-3);
    border-bottom: 1px solid var(--line);
  }

  .page-item:last-child {
    border-bottom: 0;
  }

  .page-link {
    font-size: var(--t-ui);
    font-weight: 600;
    color: var(--action);
    text-decoration: none;
  }

  .page-link:hover {
    text-decoration: underline;
  }

  .page-count {
    font-size: var(--t-small);
    color: var(--ink-muted);
  }
</style>
