<script>
  import Button from '../ui/Button.svelte'
  import { relativeTime } from '../app/time.js'
  import { drafts as t } from '../app/strings/drafts.js'

  // "You have unsaved changes from 2 hours ago." above an editor that has a draft on this device
  // (DESIGN 5.6). `at` is when the draft was written, in ms. It decides nothing: Restore and
  // Discard are the screen's.
  let { at, onrestore, ondiscard } = $props()

  let when = $derived(Date.now() - at < 60000 ? t.justNow : relativeTime(at / 1000))
</script>

<section class="notice" aria-label={t.region}>
  <p class="text">{t.notice(when)}</p>
  <div class="actions">
    <Button variant="secondary" size="mini" onclick={onrestore}>{t.restore}</Button>
    <Button variant="ghost" size="mini" onclick={ondiscard}>{t.discard}</Button>
  </div>
</section>

<style>
  .notice {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2) var(--s-3);
    padding: var(--s-2) var(--s-3);
    border: 1px solid var(--sel-line);
    border-radius: var(--r-2);
    background: var(--sel-bg);
    color: var(--ink);
  }

  .text {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .actions {
    display: flex;
    gap: var(--s-1);
  }
</style>
