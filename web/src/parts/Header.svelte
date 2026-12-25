<script>
  import Button from '../ui/Button.svelte'
  import { session } from '../app/session.svelte.js'
  import { bar } from '../app/strings/bar.js'

  // App bar: wordmark on the left, optional centred search, then the bell and the lazy `session.menu` (HeaderMenu:
  // account menu from 800 px, Menu under it; it reads the session and theme itself). `profileHref` means signed in.
  // Without it (the sign-in screens) the bar holds theme, name and Log out, which the Menu replaces under 800 px.
  // `HeaderSearch` is loaded lazily by App when signed in so every screen's first load stays under budget.
  let {
    name = undefined,
    logoutLabel = 'Log out',
    onlogout = undefined,
    profileHref = undefined,
    ontheme = undefined,
    themeLabel = 'Switch theme',
  } = $props()
</script>

{#if session.skip}{@render session.skip()}{/if}
<header class="bar">
  <a class="wordmark" href={profileHref ? '/' : undefined} aria-label={profileHref ? bar.home : undefined}>Tributary</a>
  {#if profileHref && session.search}
    <session.search />
  {/if}
  <div class="who" data-menu={session.menu ? '' : undefined}>
    {#if profileHref}
      {#if session.bell}<session.bell />{/if}
    {:else}
      {#if ontheme}<Button variant="ghost" onclick={ontheme}>{themeLabel}</Button>{/if}
      {#if name}<span class="name">{name}</span>{/if}
      {#if onlogout}<Button variant="ghost" onclick={onlogout}>{logoutLabel}</Button>{/if}
    {/if}
  </div>
  {#if session.menu}<session.menu />{/if}
</header>

<style>
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-4);
    height: var(--header-h);
    padding: 0 var(--header-x);
    background: var(--surface);
    border-bottom: 1px solid var(--line);
  }

  /* The logo (DESIGN 5.2): serif 600, wordmark only. */
  .wordmark {
    font-family: var(--font-wordmark);
    font-weight: 600;
    font-size: var(--t-wordmark);
    line-height: var(--t-wordmark-lh);
    letter-spacing: var(--t-wordmark-ls);
    color: var(--ink);
    text-decoration: none;
    border-radius: var(--r-1);
    flex-shrink: 0;
  }

  /* A 44 px tap area around the word, with no layout change. */
  @media (pointer: coarse) {
    .wordmark {
      position: relative;
    }

    .wordmark::after {
      content: '';
      position: absolute;
      top: 50%;
      left: 0;
      width: 100%;
      height: var(--touch-target);
      transform: translateY(-50%);
    }
  }

  .who {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    flex-shrink: 0;
  }

  .name {
    font-size: var(--t-ui);
    color: var(--ink-muted);
  }

  /* Under 800 px the Menu button replaces this; the hidden bell still keeps the count fresh. */
  @media (max-width: 799px) {
    .who[data-menu] {
      display: none;
    }
  }

  @media (max-width: 639px) {
    .bar {
      gap: var(--s-2);
    }

    .wordmark {
      font-size: calc(var(--t-wordmark) * 0.81);
    }
  }
</style>
