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
