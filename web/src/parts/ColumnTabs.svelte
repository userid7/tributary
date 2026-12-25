<script>
  import { column as t } from '../app/strings/boardParts.js'

  // The phone's column picker (DESIGN 5.25): one board column shows at a time. `items`: [{ id, name, count }].
  let { items, current, onselect } = $props()
</script>

<div class="tabs" role="group" aria-label={t.tabs}>
  {#each items as item (item.id)}
    <button type="button" class="tab" aria-pressed={item.id === current} onclick={() => onselect(item.id)}>{t.tab(item.name, item.count)}</button>
  {/each}
</div>

<style>
  .tabs {
    display: none;
    gap: var(--s-2);
    overflow-x: auto;
    /* No visible scrollbar (DESIGN 7.1 S11): the cut-off last tab is the cue. */
    scrollbar-width: none;
  }

  .tabs::-webkit-scrollbar {
    display: none;
  }

  .tab {
    flex: none;
    min-height: var(--touch-target);
    padding: 0 var(--s-3);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    color: var(--ink);
    font: inherit;
    font-size: var(--t-ui);
    cursor: pointer;
  }

  .tab[aria-pressed='true'] {
    background: var(--sel-bg);
    border-color: var(--sel-line);
    color: var(--action);
    font-weight: 600;
  }

  .tab:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  @media (max-width: 639px) {
    .tabs {
      display: flex;
      flex: 1;
      min-width: 0;
      /* Room for the focus ring inside the scroll box. */
      padding: var(--s-1);
    }
  }
</style>
