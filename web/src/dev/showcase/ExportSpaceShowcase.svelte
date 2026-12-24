<script>
  import ExportSpace from '../../parts/ExportSpace.svelte'
</script>

<section class="panel">
  <h2>Export space</h2>
  <p class="note">
    A section of Space settings, Details tab, shown to space admins only (DESIGN 5.16). It is a plain download link: there is no
    loading or error state of its own, the browser shows the download.
  </p>

  <div class="group">
    <h3>ExportSpace, space admin</h3>
    <ExportSpace spaceKey="eng" />
  </div>
</section>

<style>
  .panel {
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
  }

  .note {
    color: var(--ink-muted);
    font-size: var(--t-ui);
  }

  .group {
    margin-top: var(--s-5);
  }
</style>
