<script>
  import NotificationItem from './NotificationItem.svelte'

  // Day-grouped bordered list of inbox rows (DESIGN 5.24). `groups` are `{ key, label, items }`.
  let { groups = [], onopen = undefined } = $props()
</script>

<div class="groups">
  {#each groups as group (group.key)}
    <section class="day" aria-label={group.label}>
      <h2 class="day-label">{group.label}</h2>
      <ul class="list">
        {#each group.items as n (n.id)}
          <li><NotificationItem {n} {onopen} /></li>
        {/each}
      </ul>
    </section>
  {/each}
</div>

<style>
  .groups {
    display: flex;
    flex-direction: column;
    gap: var(--block-gap);
  }

  .day {
    display: flex;
    flex-direction: column;
    gap: var(--group-gap);
  }

  .day-label {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    border: 1px solid var(--line);
    border-bottom: 0;
    border-radius: var(--r-2);
    overflow: hidden;
  }
</style>
