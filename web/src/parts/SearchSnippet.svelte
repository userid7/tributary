<script>
  import { splitHighlightRanges } from '../app/searchRanges.js'

  let { text = '', ranges = [] } = $props()

  let parts = $derived(splitHighlightRanges(text, ranges))
</script>

{#each parts as part, i (i)}{#if part.mark}<mark class="match">{part.text}</mark>{:else}{part.text}{/if}{/each}

<style>
  .match {
    background: var(--sel-bg);
    color: var(--ink);
    font-weight: 600;
    border-radius: var(--r-1);
    padding: 0;
  }
</style>
