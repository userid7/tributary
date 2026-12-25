<script>
  import ProgressBar from '../ui/ProgressBar.svelte'
  import { epics as t } from '../app/strings/ticketEpics.js'

  // The progress of an epic (DESIGN 5.25): a bar for done over all tickets and the same in words,
  // "4 of 9 done, 12 of 30 points" (no points part when no ticket has any). `stats` is { total, done, points, donePoints } from `progress()`.
  let { stats, label } = $props()
</script>

{#if stats.total === 0}
  <p class="msg">{t.noTickets}</p>
{:else}
  <ProgressBar {label} value={(stats.done / stats.total) * 100} text={t.words(stats)} />
{/if}

<style>
  .msg {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }
</style>
