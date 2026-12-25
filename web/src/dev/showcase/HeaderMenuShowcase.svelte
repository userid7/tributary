<script>
  import HeaderMenu from '../../parts/HeaderMenu.svelte'
  import { bar } from '../../app/strings/bar.js'

  const noop = () => {}
  const signedIn = {
    name: 'Sample User',
    profileHref: '/profile',
    adminHref: '/admin/users',
    themeLabel: bar.toDark,
  }
  const signedInBar = { ...signedIn, ontheme: noop, onlogout: noop }
  const signInBar = { themeLabel: bar.toDark, ontheme: noop, onlogout: noop }
  let open = $state(true)
  let openNone = $state(false)
</script>

<section class="panel">
  <h2>Header Menu and account menu</h2>
  <p class="note">
    Under 800 px the right side of the bar is one Menu button (DESIGN 5.2): theme, Inbox with its unread count, Profile,
    Administration and Log out sit inside it. Each frame is 360 px wide, the narrowest width the app supports, and draws the menu whatever the window width.
    Left to right: closed, closed with 3 unread, open with 3 unread, and the sign-in form (theme and Log out only). Escape closes the
    menu and returns focus to the button.
  </p>
  <div class="frames">
    <div class="frame">
      <div class="bar">
        <span class="wordmark">Tributary</span>
        <HeaderMenu forced demo={signedInBar} />
      </div>
    </div>
    <div class="frame">
      <div class="bar">
        <span class="wordmark">Tributary</span>
        <HeaderMenu forced unread={3} bind:open={openNone} demo={signedInBar} />
      </div>
    </div>
    <div class="frame tall">
      <div class="bar">
        <span class="wordmark">Tributary</span>
        <HeaderMenu forced unread={3} bind:open demo={signedInBar} />
      </div>
    </div>
    <div class="frame tall">
      <div class="bar">
        <span class="wordmark">Tributary</span>
        <HeaderMenu forced open={true} demo={signInBar} />
      </div>
    </div>
  </div>
  <p class="note">
    From 800 px, signed in, the same component is the account button (DESIGN 7.1 D1): initials, name and chevron, without
    the Inbox row the bell covers. Closed, open for a site admin, and open for a long name without Administration.
  </p>
  <div class="frames">
    <div class="frame">
      <div class="bar">
        <span class="wordmark">Tributary</span>
        <HeaderMenu forced account demo={signedInBar} />
      </div>
    </div>
    <div class="frame tall">
      <div class="bar">
        <span class="wordmark">Tributary</span>
        <HeaderMenu forced account open={true} demo={signedInBar} />
      </div>
    </div>
    <div class="frame tall">
      <div class="bar">
        <span class="wordmark">Tributary</span>
        <HeaderMenu forced account open={true} demo={{ ...signedInBar, adminHref: undefined, name: 'Maximiliana Wolfeschlegelsteinhausen' }} />
      </div>
    </div>
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding: var(--s-4);
    margin-top: var(--s-4);
    background: var(--chrome);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  h2 {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 600;
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .frames {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-4);
    align-items: flex-start;
  }

  .frame {
    width: var(--phone-frame-w);
    max-width: 100%;
    background: var(--surface);
    border: 1px solid var(--line);
  }

  .tall {
    min-height: var(--phone-frame-h);
  }

  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
    height: var(--header-h);
    padding: 0 var(--s-4);
    border-bottom: 1px solid var(--line);
  }

  .wordmark {
    font-family: var(--font-wordmark);
    font-weight: 600;
    font-size: calc(var(--t-wordmark) * 0.81);
    letter-spacing: var(--t-wordmark-ls);
    color: var(--ink);
  }
</style>
