<script>
  import Button from '../../ui/Button.svelte'
  import { pushToast } from '../../ui/toast.svelte.js'
  import { bulk as b } from '../../app/strings/ticketBulk.js'

  // The toast states of a bulk change (DESIGN 5.3, fix round 4): the Undo toast takes focus and waits while the pointer or
  // focus is on it; Undo swaps it for "Changed back." (no button), and a failed Undo says so and stays.
  const undo = () =>
    pushToast({
      message: b.moved(2, 'In review'),
      duration: 10000,
      focus: true,
      action: { label: b.undo, onclick: () => pushToast({ message: b.undone, duration: 5000 }) },
    })
</script>

<section class="panel">
  <h2>Toast: Undo, Changed back, Not changed back</h2>
  <p class="note">
    The Undo toast moves focus to Undo and keeps its 10 s while the pointer is over it or focus is in it. Escape dismisses it.
  </p>
  <div class="row">
    <Button onclick={undo}>Push Undo toast (Undo shows Changed back)</Button>
    <Button onclick={() => pushToast({ message: b.undone, duration: 5000 })}>Push Changed back</Button>
    <Button onclick={() => pushToast({ message: b.undoFailed })}>Push Not changed back</Button>
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
  }

  h2 {
    margin: 0;
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }
</style>
