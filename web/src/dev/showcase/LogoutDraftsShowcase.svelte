<script>
  import LogoutDraftsDialog from '../../parts/LogoutDraftsDialog.svelte'
  import Button from '../../ui/Button.svelte'

  let shown = $state(0) // how many drafts the open dialog names; 0 is closed
  let chosen = $state('')
</script>

<section class="panel">
  <h2>Log out with drafts on this device</h2>
  <p class="note">
    Log out asks first when this browser holds the person's unsaved drafts (DESIGN 5.6). With no drafts there is no
    dialog. Cancel is focused first; Escape and Cancel keep the person signed in. Open it with one draft (singular) or
    three. Choosing a log out button here only reports the choice.
  </p>
  <div class="row">
    <Button onclick={() => (shown = 1)}>Open with 1 draft</Button>
    <Button onclick={() => (shown = 3)}>Open with 3 drafts</Button>
  </div>
  {#if chosen}<p class="note" role="status">{chosen}</p>{/if}
  {#if shown}
    <LogoutDraftsDialog
      count={shown}
      onlogout={(remove) => (chosen = remove ? 'Drafts deleted, logged out (Showcase: nothing happened).' : 'Drafts kept, logged out (Showcase: nothing happened).')}
      onclose={() => (shown = 0)}
    />
  {/if}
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

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }
</style>
