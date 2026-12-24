<script>
  import WatchButton from '../../parts/WatchButton.svelte'
  import Watchers from '../../parts/Watchers.svelte'
  import PageActions from '../../parts/PageActions.svelte'
  import { rail } from '../../app/strings/rail.js'

  let watching = $state(false)
</script>

<section class="panel">
  <h2>Watch button and Watchers line (DESIGN 5.24)</h2>
  <p class="note">Ghost toggle: Watch when off, Watching when on, with `aria-pressed`, the eye icon and an accent border (8.3:1 on light, 8.5:1 on dark; the tint alone is 1.18:1). Sample content.</p>

  <div class="row">
    <div class="group">
      <h3>Not watching</h3>
      <WatchButton label="Watch" onLabel="Watching" ontoggle={() => {}} />
    </div>
    <div class="group">
      <h3>Watching</h3>
      <WatchButton watching label="Watch" onLabel="Watching" ontoggle={() => {}} />
    </div>
    <div class="group">
      <h3>Busy</h3>
      <WatchButton busy label="Watch" onLabel="Watching" ontoggle={() => {}} />
    </div>
    <div class="group">
      <h3>PageActions, editor (Watch and Attach file)</h3>
      <PageActions page={{ id: 1, watching: false }} spaceKey="eng" canEdit watchLabel="Watch" watchingLabel="Watching" attachLabel="Attach file" onwatch={() => {}} onattach={() => {}} onfiles={() => {}} />
    </div>
    <div class="group">
      <h3>PageActions, viewer (Watch only)</h3>
      <PageActions page={{ id: 1, watching: true }} spaceKey="eng" canEdit={false} watchLabel="Watch" watchingLabel="Watching" attachLabel="Attach file" onwatch={() => {}} onattach={() => {}} onfiles={() => {}} />
    </div>
    <div class="group">
      <h3>Interactive</h3>
      <WatchButton {watching} label="Watch" onLabel="Watching" ontoggle={() => (watching = !watching)} />
    </div>
  </div>

  <div class="row">
    <div class="group"><h3>You and 2 others</h3><Watchers label={rail.watchers} text={rail.watchersText(3, true)} /></div>
    <div class="group"><h3>Only you</h3><Watchers label={rail.watchers} text={rail.watchersText(1, true)} /></div>
    <div class="group"><h3>Others only</h3><Watchers label={rail.watchers} text={rail.watchersText(2, false)} /></div>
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

  .note {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-5);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }
</style>
