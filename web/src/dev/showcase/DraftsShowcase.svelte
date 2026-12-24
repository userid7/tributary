<script>
  import DraftNotice from '../../parts/DraftNotice.svelte'
  import Button from '../../ui/Button.svelte'
  import { askToLeave } from '../../app/leave.js'
  import { saveState as ss } from '../../app/strings/drafts.js'

  // Sample content, not real drafts.
  const now = Date.now()
  let answer = $state('')
  let restored = $state('')

  function ask() {
    answer = 'Asking'
    askToLeave(
      () => (answer = 'You chose Leave'),
      () => (answer = 'You chose Keep editing'),
    )
  }
</script>

<section class="panel">
  <h2>Drafts on this device (DESIGN 5.6)</h2>
  <p class="note">
    The notice above an editor that has an unsaved draft, the editor's save state, and the "Leave without saving?" question.
    The notice decides nothing: Restore and Discard are the screen's.
  </p>

  <div class="group">
    <h3>Draft notice: a moment ago, hours ago, days ago</h3>
    <DraftNotice at={now - 5000} onrestore={() => (restored = 'Restore pressed')} ondiscard={() => (restored = 'Discard pressed')} />
    <DraftNotice at={now - 3 * 60 * 60 * 1000} onrestore={() => (restored = 'Restore pressed')} ondiscard={() => (restored = 'Discard pressed')} />
    <DraftNotice at={now - 9 * 24 * 60 * 60 * 1000} onrestore={() => (restored = 'Restore pressed')} ondiscard={() => (restored = 'Discard pressed')} />
    <p class="note" role="status">{restored}</p>
  </div>

  <div class="group">
    <h3>Save state (beside Save page): unsaved, then written to this device; nothing once saved</h3>
    <p class="state">{ss.unsaved}</p>
    <p class="state">{ss.drafted}</p>
  </div>

  <div class="group">
    <h3>Leave without saving? (Keep editing has the focus; Escape and Close keep editing too)</h3>
    <div><Button onclick={ask}>Ask to leave</Button></div>
    <p class="note" role="status">{answer}</p>
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding: var(--s-4);
    background: var(--chrome);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    max-width: var(--content-max);
  }

  h2,
  h3 {
    margin: 0;
  }

  h2 {
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    font-weight: 600;
  }

  h3 {
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .note,
  .state {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }
</style>
