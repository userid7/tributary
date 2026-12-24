<script>
  import FilterSheet from '../../parts/FilterSheet.svelte'
  import Select from '../../ui/Select.svelte'

  // The phone and tablet folds (DESIGN 7): the Filters button and sheet, the page's More menu, task boxes,
  // the agent marker's visible name. Sample content; the real screens switch under 800 px.
  const categories = [{ value: 'open', label: 'Open tickets' }, { value: 'done', label: 'Done' }]
</script>

<section class="panel">
  <h2>Phones and tablets (DESIGN 7)</h2>

  <div class="group">
    <h3>Filters button, nothing on</h3>
    <FilterSheet filters={{ category: 'open' }} label="Ticket filters">
      <Select label="Show" options={categories} value="open" />
    </FilterSheet>
  </div>
  <div class="group">
    <h3>Filters button, two on (the sheet opens on tap)</h3>
    <FilterSheet filters={{ category: 'done', type: 'bug' }} label="Ticket filters" onclear={() => {}}>
      <Select label="Show" options={categories} value="done" />
    </FilterSheet>
  </div>
</section>

<style>
  .panel {
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    margin-top: var(--s-5);
  }
</style>
