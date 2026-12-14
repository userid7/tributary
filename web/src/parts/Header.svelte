<script>
  import Button from '../ui/Button.svelte'

  // App bar: wordmark on the left, the signed-in person and Log out on the right.
  // `profileHref` makes the name a link to Profile. `ontheme` shows the theme toggle.
  let {
    name = undefined,
    logoutLabel = 'Log out',
    onlogout = undefined,
    profileHref = undefined,
    adminHref = undefined,
    adminLabel = 'Administration',
    ontheme = undefined,
    themeLabel = 'Switch theme',
  } = $props()
</script>

<header class="bar">
  <span class="wordmark">Tributary</span>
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
    height: var(--header-h);
    padding: 0 var(--main-pad-x);
    background: var(--chrome);
    border-bottom: 1px solid var(--line);
  }

  .wordmark {
    font-weight: 700;
    font-size: var(--t-h4);
  }

  .who {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }

  .name {
    font-size: var(--t-ui);
    color: var(--ink-muted);
  }

  @media (max-width: 639px) {
    .bar {
      padding: 0 var(--main-pad-x-mobile);
    }
  }
</style>
