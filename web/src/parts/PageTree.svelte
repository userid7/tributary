<script>
  import { tick } from 'svelte'
  import Tree from '../ui/Tree.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Loading from '../ui/Loading.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import SidebarLink from './SidebarLink.svelte'
  import SidebarSpace from './SidebarSpace.svelte'
  import { go, route } from '../app/router.svelte.js'
  import { ancestorsOf, nestPages, spaceInfo, loadSpaceInfo } from '../app/spaceTree.svelte.js'
  import { tree as t } from '../app/strings/tree.js'

  let {
    spaceKey,
    pages = [],
    status = 'ready',
    currentId = undefined,
    canEdit = false,
    expanded = $bindable([]),
    drawerOpen = $bindable(false),
    drawerOnly = false,
    onretry = undefined,
    onselect = undefined,
    onnavigate = undefined,
  } = $props()

  const uid = $props.id()
  const panelId = `page-tree-drawer-${uid}`

  let drawerEl = $state(null)
  let previouslyFocused = null
  let wasOpen = false
  let lastAutoKey = ''

  let base = $derived(`/s/${encodeURIComponent(spaceKey)}`)
  let createHref = $derived(`${base}/new`)
  let info = $derived(spaceInfo(spaceKey))
  let isAdmin = $derived(info?.role === 'admin')
  // The Tickets section shows only for a space with tickets on: `tickets_enabled` from
  // GET /api/spaces/{key} (DESIGN 4.7).
  let ticketsOn = $derived(info?.tickets_enabled === true)

  $effect(() => {
    loadSpaceInfo(spaceKey)
  })
  // A template page carries the label "Template" (DESIGN 5.24a).
  const tagged = (list, templates) =>
    list.map((i) => ({ ...i, tag: templates.has(i.id) ? t.template : undefined, children: tagged(i.children ?? [], templates) }))
  let items = $derived(tagged(nestPages(spaceKey, pages), new Set(pages.filter((p) => p.template).map((p) => p.id))))
  let ancestors = $derived(ancestorsOf(pages, currentId))

  $effect(() => {
    const key = `${currentId ?? ''}:${ancestors.join(',')}`
    if (key !== lastAutoKey) {
      lastAutoKey = key
      const missing = ancestors.filter((id) => !expanded.some((x) => String(x) === String(id)))
      if (missing.length > 0) {
        expanded = [...expanded, ...missing]
      }
    }
  })

  const FOCUSABLE =
    'a[href]:not([tabindex="-1"]), button:not([disabled]):not([tabindex="-1"]), input:not([disabled]):not([tabindex="-1"]), textarea:not([disabled]):not([tabindex="-1"]), select:not([disabled]):not([tabindex="-1"]), [tabindex]:not([tabindex="-1"])'

  function getFocusables() {
    if (!drawerEl) return []
    return Array.from(drawerEl.querySelectorAll(FOCUSABLE)).filter(
      (el) => el.getAttribute('aria-hidden') !== 'true' && !el.closest('[hidden]'),
    )
  }

  function closeDrawer() {
    drawerOpen = false
  }

  function handleSelect(item) {
    if (onselect) {
      onselect(item)
    } else if (item.href) {
      go(item.href)
    }
    if (drawerOpen) {
      drawerOpen = false
    }
    onnavigate?.(item)
  }

  function handleDrawerKeydown(event) {
    if (!drawerOpen) return
    if (event.key === 'Escape') {
      event.preventDefault()
      closeDrawer()
      return
    }
    if (event.key === 'Tab') {
      const focusables = getFocusables()
      if (focusables.length === 0) {
        event.preventDefault()
        drawerEl?.focus()
        return
      }
      const first = focusables[0]
      const last = focusables[focusables.length - 1]
      const active = document.activeElement

      if (event.shiftKey) {
        if (active === first || active === drawerEl || !drawerEl?.contains(active)) {
          event.preventDefault()
          last.focus()
        }
      } else if (active === last || !drawerEl?.contains(active)) {
        event.preventDefault()
        first.focus()
      }
    }
  }

  $effect(() => {
    if (drawerOpen && !wasOpen) {
      wasOpen = true
      previouslyFocused =
        document.activeElement instanceof HTMLElement ? document.activeElement : null
      tick().then(() => {
        if (!drawerOpen || !drawerEl) return
        const focusables = getFocusables()
        if (focusables.length > 0) {
          focusables[0].focus()
        } else {
          drawerEl.focus()
        }
      })
    } else if (!drawerOpen && wasOpen) {
      wasOpen = false
      const target = previouslyFocused
      previouslyFocused = null
      if (target && target.isConnected) {
        target.focus()
      }
    }
  })

  $effect(() => {
    if (!drawerOpen) return
    window.addEventListener('keydown', handleDrawerKeydown)
    return () => window.removeEventListener('keydown', handleDrawerKeydown)
  })
</script>

{#snippet body()}
  <SidebarSpace
    href={base}
    name={info?.name ?? spaceKey}
    line={t.spaceLine(status === 'ready' ? pages.length : undefined)}
    onclick={closeDrawer}
  />

  {#if ticketsOn}
    <div class="head">
      <span class="heading">{t.tickets}</span>
    </div>
    <SidebarLink
      href={`${base}/tickets`}
      icon="list"
      label={t.tickets}
      current={route.path.startsWith(`${base}/tickets`)}
      onclick={closeDrawer}
    />
  {/if}

  <div class="head">
    <span class="heading">{t.pages}</span>
    <div class="head-actions">
      {#if canEdit}
        <a
          class="add-link"
          href={createHref}
          aria-label={t.newPage}
          title={t.newPage}
          onclick={closeDrawer}
        >
          <Icon name="plus" size={16} />
        </a>
      {/if}
      {#if drawerOpen}
        <IconButton icon="close" label={t.close} onclick={closeDrawer} />
      {/if}
    </div>
  </div>

  <div class="content">
    {#if status === 'loading'}
      <Loading variant="rows" rows={5} label={t.loading} />
    {:else if status === 'error'}
      <ErrorState
        cause={t.error}
        action={onretry ? { label: t.retry, onclick: onretry } : undefined}
      />
    {:else if items.length === 0}
      <div class="empty">
        <p class="empty-copy">{t.empty}</p>
        {#if canEdit}
          <Button variant="primary" size="mini" href={createHref} onclick={closeDrawer}>
            {t.createFirst}
          </Button>
        {/if}
      </div>
    {:else}
      <Tree
        label={t.label}
        {items}
        selected={currentId}
        bind:expanded
        onselect={handleSelect}
      />
    {/if}
  </div>

  <nav class="foot" aria-label={t.footLabel}>
    <SidebarLink href={`${base}#recent-heading`} icon="clock" label={t.recent} onclick={closeDrawer} />
    {#if isAdmin}
      <SidebarLink
        href={`${base}/settings/trash`}
        icon="trash"
        label={t.trash}
        current={route.path === `${base}/settings/trash`}
        onclick={closeDrawer}
      />
      <SidebarLink
        href={`${base}/settings`}
        icon="sliders"
        label={t.settings}
        current={route.path === `${base}/settings`}
        onclick={closeDrawer}
      />
    {/if}
  </nav>
{/snippet}

<div class="mobile-bar" data-drawer-only={drawerOnly ? 'true' : undefined}>
  <Button
    variant="secondary"
    aria-expanded={drawerOpen}
    aria-controls={panelId}
    onclick={() => (drawerOpen = true)}
  >
    {t.pages}
  </Button>
</div>

{#if drawerOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="backdrop" onclick={closeDrawer}></div>
  <div
    bind:this={drawerEl}
    id={panelId}
    class="drawer"
    role="dialog"
    aria-modal="true"
    aria-label={t.pages}
    tabindex="-1"
  >
    {@render body()}
  </div>
{:else if !drawerOnly}
  <aside class="sidebar" aria-label={t.pages}>
    {@render body()}
  </aside>
{/if}

<style>
  .mobile-bar {
    display: none;
  }

  .mobile-bar[data-drawer-only='true'] {
    display: flex;
    align-items: center;
  }

  .sidebar {
    width: var(--sidebar-w);
    flex-shrink: 0;
    padding: var(--s-3) var(--s-2);
    background: var(--chrome);
    border-right: 1px solid var(--line);
    display: flex;
    flex-direction: column;
  }

  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 90;
    background: var(--backdrop);
  }

  .drawer {
    position: fixed;
    top: 0;
    bottom: 0;
    left: 0;
    z-index: 91;
    width: var(--sidebar-w);
    max-width: 100vw;
    padding: var(--s-3) var(--s-2);
    background: var(--chrome);
    border-right: 1px solid var(--line);
    box-shadow: var(--shadow-float);
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }

  .drawer:focus {
    outline: none;
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
    min-height: var(--row-h);
    padding: 0 var(--s-1) 0 var(--s-2);
    margin-top: var(--s-4);
    margin-bottom: var(--s-1);
    border-bottom: 1px solid var(--line);
  }

  .heading {
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .head-actions {
    display: flex;
    align-items: center;
    gap: var(--s-1);
  }

  .add-link {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--btn-h);
    height: var(--btn-h);
    border-radius: var(--r-2);
    color: var(--ink-muted);
    text-decoration: none;
    transition: background-color var(--motion-fast), color var(--motion-fast);
  }

  .add-link:hover {
    background: var(--hover);
    color: var(--ink);
  }

  .add-link:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .content {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    margin-bottom: var(--s-4);
  }

  .foot {
    display: flex;
    flex-direction: column;
    margin-top: auto;
    padding-top: var(--s-2);
    border-top: 1px solid var(--line);
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--s-3);
    padding: var(--s-3) var(--s-2);
  }

  .empty-copy {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink-muted);
  }

  @media (max-width: 1023px) {
    .mobile-bar {
      display: flex;
      align-items: center;
      padding: var(--s-2) var(--main-pad-x);
      border-bottom: 1px solid var(--line);
      background: var(--chrome);
    }

    .sidebar {
      display: none;
    }
  }

  @media (max-width: 639px) {
    .mobile-bar {
      padding: var(--s-2) var(--main-pad-x-mobile);
    }

    .add-link {
      width: var(--touch-target);
      height: var(--touch-target);
    }
  }

  @media (pointer: coarse) {
    .add-link {
      width: var(--touch-target);
      height: var(--touch-target);
    }
  }
</style>
