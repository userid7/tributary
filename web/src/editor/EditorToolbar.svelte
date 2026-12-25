<script>
  import Toolbar from '../ui/Toolbar.svelte'
  import ToolbarButton from '../ui/ToolbarButton.svelte'
  import './icons.js'

  // items: [{ id, label, icon?, text?, pressed?, disabled?, gap?, onclick }]. `gap` starts a new
  // group. Presentational, so the Showcase can show every state without loading Tiptap.
  let { label, items = [] } = $props()
</script>

<div class="bar">
  <Toolbar {label}>
    {#each items as item (item.id)}
      {#if item.gap}<span class="sep" aria-hidden="true"></span>{/if}
      <ToolbarButton
        label={item.label}
        icon={item.icon}
        pressed={item.pressed ?? false}
        disabled={item.disabled ?? false}
        onclick={item.onclick}
      >
        {#if item.text}<span class="text">{item.text}</span>{/if}
      </ToolbarButton>
    {/each}
  </Toolbar>
</div>

<style>
  .bar {
    position: sticky;
    top: var(--header-h);
    z-index: 1;
    display: flex;
    background: var(--surface);
    padding-bottom: var(--s-2);
  }

  /* One row that scrolls sideways in its sticky box, never three (DESIGN 7.1 P10). */
  .bar :global(.toolbar) {
    flex-wrap: nowrap;
    max-width: 100%;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .bar :global(.toolbar::-webkit-scrollbar) {
    display: none;
  }

  .bar :global(.toolbar > *) {
    flex-shrink: 0;
  }

  /* A dialog scrolls its own body: there is no page header to clear. */
  :global([role='dialog']) .bar {
    top: 0;
  }

  .sep {
    align-self: stretch;
    width: 1px;
    margin: var(--s-1) var(--s-1);
    background: var(--line);
  }

  .text {
    font-size: var(--t-small);
    font-weight: 600;
  }
</style>
