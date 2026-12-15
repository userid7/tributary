<script>
  import { connect as t } from '../app/strings/connect.js'
</script>

<section class="scope" aria-label={t.scopeLabel}>
  <div class="cols">
    <div>
      <h2 class="h">{t.scopeCan}</h2>
      <ul>{#each t.can as item (item)}<li>{item}</li>{/each}</ul>
    </div>
    <div>
      <h2 class="h">{t.scopeCant}</h2>
      <ul>{#each t.cant as item (item)}<li>{item}</li>{/each}</ul>
    </div>
  </div>
  <p class="end">{t.scopeEnd}</p>
</section>

<style>
  .scope {
    padding: var(--s-4);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }

  .cols {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-5);
  }

  .h {
    margin: 0 0 var(--s-1);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
  }

  ul {
    margin: 0;
    padding-left: var(--s-4);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .end {
    margin: 0;
    font-size: var(--t-ui);
    font-weight: 600;
  }
</style>
