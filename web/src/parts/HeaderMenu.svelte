<script module>
  import { headerMenu as t } from '../app/strings/headerMenu.js'
  import { extraIcons } from '../ui/Icon.svelte'
  // Registered here, not in Icon, so the first load does not pay for an icon only the narrow header uses.
  extraIcons.menu = ['M2.5 4.5 H13.5', 'M2.5 8 H13.5', 'M2.5 11.5 H13.5']

  // True under 800 px, where the header's right side no longer fits beside the search field and folds into the
  // Menu button (DESIGN 5.2). Without matchMedia (tests) it stays false; a test sets `narrow.on` directly.
  export const narrow = $state({ on: false })
  if (typeof matchMedia === 'function') {
    const query = matchMedia('(max-width: 799px)')
    narrow.on = query.matches
    query.addEventListener?.('change', (e) => (narrow.on = e.matches))
  }

  // Skip to content (DESIGN 5.2, review minor 9): the first Tab stop of every screen with the header, drawn only
  // while it has focus. Every screen has one <main>; this moves focus there. Header renders it from `session.skip`.
  function skipToContent(event) {
    event.preventDefault()
    const main = document.querySelector('main')
    if (!main) return
    main.setAttribute('tabindex', '-1')
    main.focus()
    main.scrollIntoView?.()
  }

  export { skip }
</script>

{#snippet skip()}
  <a class="skip" href="#main" onclick={skipToContent}>{t.skip}</a>
{/snippet}

<script>
  import { tick } from 'svelte'
  import Icon from '../ui/Icon.svelte'
  import Avatar from '../ui/Avatar.svelte'
  import { notices } from '../app/notifications.svelte.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { theme, toggleTheme } from '../app/theme.svelte.js'
  import { bell } from '../app/strings/inbox.js'

  // The header's one menu (DESIGN 5.2, 7.1 D1): a disclosure, not a role=menu widget, because its rows are links
  // and buttons. Under 800 px it is the Menu button, with the Inbox row and the unread count; from 800 px, signed
  // in, it is the account button (the bell covers the Inbox). Signed out and wide, it draws nothing: Header's plain
  // row serves the sign-in screens. The count comes from `notices`, which the bell keeps fresh.
  // The Showcase sets `demo` (replaces what the menu reads from the session and the theme), `forced` (draw at any
  // width; with `account`, the wide look), `unread` (a fixed count) and `open`.
  let { demo = undefined, open = $bindable(false), unread = undefined, forced = false, account = false } = $props()

  // The same person, theme and log out that every screen hands to Header; a profile link means signed in.
  let b = $derived(
    demo ?? {
      name: session.user?.display_name,
      profileHref: session.status === 'in' ? '/profile' : undefined,
      // Without sign-in there are no users or groups to manage, and nothing to log out of.
      adminHref: session.user?.is_site_admin ? (session.noLogin ? '/admin/spaces' : '/admin/users') : undefined,
      ontheme: toggleTheme,
      themeLabel: theme.current === 'dark' ? t.toLight : t.toDark,
      onlogout: session.noLogin ? undefined : logOut,
    },
  )
  let signedIn = $derived(Boolean(b.profileHref))

  const uid = $props.id()
  const panelId = `header-menu-${uid}`
  let root = $state(null)
  let panel = $state(null)
  let wide = $derived(forced ? account : !narrow.on)
  let count = $derived(signedIn && !wide ? (unread ?? notices.unread) : 0)

  // The rows, built from what is known about the person: a mode without accounts drops rows here.
  let items = $derived(
    [
      signedIn && !wide && { href: '/inbox', label: t.inbox, note: count > 0 ? t.unread(count) : undefined },
      signedIn && { href: b.profileHref, label: t.profile, note: b.name },
      b.adminHref && { href: b.adminHref, label: t.admin },
      b.ontheme && { label: b.themeLabel, run: b.ontheme },
      b.onlogout && { label: t.logout, run: b.onlogout },
    ].filter(Boolean),
  )

  let shown
  $effect(() => {
    if (shown !== undefined && shown !== wide) open = false // the window crossed 800 px
    shown = wide
  })

  const button = () => root?.querySelector('button')

  async function toggle() {
    open = !open
    if (open) {
      await tick()
      panel?.querySelector('a, button')?.focus()
    }
  }

  function close(refocus) {
    if (!open) return
    open = false
    if (refocus) button()?.focus()
  }

  function onkeydown(event) {
    if (event.key === 'Escape' && open) {
      event.preventDefault()
      close(true)
    }
  }

  // Leaving the menu with Tab closes it; a null target (a click that did not focus) is left to the click handlers.
  function onfocusout(event) {
    if (event.relatedTarget && !root.contains(event.relatedTarget)) close(false)
  }

  $effect(() => {
    if (!open) return
    const outside = (e) => !root?.contains(e.target) && close(false)
    window.addEventListener('click', outside)
    return () => window.removeEventListener('click', outside)
  })

  const run = (fn) => () => {
    close(true)
    fn()
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
{#if forced || narrow.on || signedIn}
<div class="menu" bind:this={root} {onkeydown} {onfocusout}>
  <button
    type="button"
    class="toggle"
    aria-expanded={open}
    aria-controls={panelId}
    aria-label={wide ? t.account(b.name) : count > 0 ? t.menuUnread(count) : undefined}
    onclick={toggle}
  >
    {#if wide}
      <Avatar name={b.name} decorative />
      <span class="person">{b.name}</span>
      <span class="chevron"><Icon name="chevron" /></span>
    {:else}
      <Icon name="menu" />
      <span>{t.menu}</span>
      {#if count > 0}<span class="badge" aria-hidden="true">{bell.badge(count)}</span>{/if}
    {/if}
  </button>
  {#if open}
    <div class="panel" id={panelId} bind:this={panel}>
      {#if b.name && !signedIn}<span class="who">{b.name}</span>{/if}
      {#each items as item (item.label)}
        {#if item.href}
          <a class="row" href={item.href} onclick={() => close(false)}>
            {item.label}
            {#if item.note}<span class="count">{item.note}</span>{/if}
          </a>
        {:else}
          <button type="button" class="row" onclick={run(item.run)}>{item.label}</button>
        {/if}
      {/each}
    </div>
  {/if}
</div>
{/if}

<style>
  .skip {
    position: fixed;
    top: var(--s-2);
    left: var(--s-2);
    z-index: 100;
    padding: var(--s-2) var(--s-3);
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-2);
    color: var(--action);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    transform: translateY(calc(-100% - var(--s-3)));
  }

  .skip:focus {
    transform: none;
  }

  :global(main:focus) {
    outline: none;
  }

  .menu {
    position: relative;
    flex-shrink: 0;
  }

  .toggle {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: var(--s-2);
    min-height: var(--touch-target);
    min-width: var(--touch-target);
    padding: 0 var(--s-3);
    background: transparent;
    border: 1px solid transparent;
    border-radius: var(--r-2);
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    cursor: pointer;
  }

  .person {
    max-width: var(--key-name-max);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chevron {
    display: inline-flex;
    color: var(--ink-muted);
    transform: rotate(90deg);
  }

  .toggle:hover,
  .toggle[aria-expanded='true'] {
    background: var(--hover);
  }

  .badge {
    min-width: var(--badge-h);
    height: var(--badge-h);
    padding: 0 var(--s-1);
    border-radius: var(--r-1);
    background: var(--accent);
    color: var(--on-accent);
    font-size: var(--t-small);
    line-height: var(--badge-h);
    font-weight: 600;
    text-align: center;
  }

  .panel {
    position: absolute;
    top: calc(100% + var(--s-1));
    right: 0;
    z-index: 50;
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    min-width: var(--menu-min-w);
    max-width: min(var(--popover-max-w), calc(100vw - 2 * var(--s-4)));
    padding: var(--s-2);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-3);
    box-shadow: var(--shadow-float);
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    width: 100%;
    min-height: var(--touch-target);
    padding: var(--s-1) var(--s-3);
    background: none;
    border: 0;
    border-radius: var(--r-2);
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    text-align: left;
    text-decoration: none;
    cursor: pointer;
  }

  .row:hover {
    background: var(--hover);
    color: var(--ink);
  }

  .count,
  .who {
    min-width: 0;
    overflow-wrap: anywhere;
    color: var(--ink-muted);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
  }

  .who {
    padding: var(--s-1) var(--s-3);
  }
</style>
