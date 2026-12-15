<script>
  import Button from '../ui/Button.svelte'
  import { session } from '../app/session.svelte.js'

  // App bar: wordmark on the left, optional centred search, signed-in person and Log out on the right.
  // `profileHref` makes the name a link to Profile. `ontheme` shows the theme toggle.
  // `HeaderSearch` is loaded lazily by App when signed in so every screen's first load stays under budget.
  let {
    name = undefined,
    logoutLabel = 'Log out',
    onlogout = undefined,
    profileHref = undefined,
    adminHref = undefined,
    adminLabel = 'Administration',
    ontheme = undefined,
    themeLabel = 'Switch theme',
    search = undefined,
  } = $props()
</script>

<header class="bar">
  <a class="wordmark" href={profileHref ? '/' : undefined}>Tributary</a>
  {#if (search ?? profileHref) && session.search}
    {@const HeaderSearch = session.search}
    <div class="center"><HeaderSearch /></div>
  {/if}
  <div class="who">
    {#if adminHref}<Button variant="ghost" href={adminHref}>{adminLabel}</Button>{/if}
    {#if ontheme}<Button variant="ghost" onclick={ontheme}>{themeLabel}</Button>{/if}
    {#if name && profileHref}
      <Button variant="ghost" href={profileHref}>{name}</Button>
    {:else if name}
      <span class="name">{name}</span>
    {/if}
    {#if onlogout}<Button variant="ghost" onclick={onlogout}>{logoutLabel}</Button>{/if}
  </div>
</header>

<style>
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-4);
    height: var(--header-h);
    padding: 0 var(--main-pad-x);
    background: var(--chrome);
    border-bottom: 1px solid var(--line);
  }

  .wordmark {
    font-weight: 700;
    font-size: var(--t-h4);
    color: var(--ink);
    text-decoration: none;
    border-radius: var(--r-1);
    flex-shrink: 0;
  }

  .center {
    flex: 1;
    min-width: 0;
    display: flex;
    justify-content: center;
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

  @media (max-width: 639px) {
    .bar {
      gap: var(--s-2);
      padding: 0 var(--main-pad-x-mobile);
    }

    .center {
      justify-content: flex-end;
    }
  }
</style>
