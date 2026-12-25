<script>
  import SavedFilters from '../../parts/SavedFilters.svelte'

  // Sample content for the Showcase only: Save filter and Saved filters beside the list filters (SPEC 17.6f, DESIGN 5.25).
  // There is no server here, so the Saved filters menu shows its error state; the real list opens in the app.
  let filters = $state({ category: 'open', type: 'bug' })
</script>

<section class="panel">
  <h2>Saved filters (DESIGN 5.25)</h2>
  <p class="note">
    One Saved filters menu. "Save current filters…" asks for a name under it and stores the list's filters for you only; below it they are listed: a name opens it, Rename edits it in place, Delete asks first. Loading, empty, error and a taken name are states of the menu. Sample content: the filters now are {JSON.stringify(filters)}.
  </p>

  <div class="group">
    <SavedFilters spaceKey="eng" {filters} onchange={(f) => (filters = f)} />
  </div>
</section>

<style>
  .group {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--s-2);
  }

  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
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
</style>
