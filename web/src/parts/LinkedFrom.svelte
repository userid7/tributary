<script>
  import Tag from '../ui/Tag.svelte'

  let { pages = [], currentSpaceKey = '', label = '', countLabel = undefined } = $props()
</script>

{#if pages.length > 0}
  <nav class="linked-from" aria-label={label}>
    <h2 class="heading">{label}</h2>
    {#if countLabel}
      <p class="count">{countLabel(pages.length)}</p>
    {/if}
    <ul class="list">
      {#each pages as p (`${p.space_key}:${p.id}`)}
        <li class="item">
          <a class="link" href={`/s/${encodeURIComponent(p.space_key)}/p/${p.id}-${p.slug}`}>
            <span class="title">{p.title}</span>
            {#if currentSpaceKey && p.space_key !== currentSpaceKey}
              <Tag text={p.space_key} mono />
            {/if}
          </a>
        </li>
      {/each}
    </ul>
  </nav>
{/if}

<style>
  .linked-from {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .heading {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .count {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .link {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
    padding: var(--s-1) var(--s-2);
    border-radius: var(--r-1);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--action);
    text-decoration: none;
    transition: background-color var(--motion-fast), color var(--motion-fast);
  }

  .title {
    overflow-wrap: anywhere;
  }

  .link:hover {
    background: var(--hover);
    color: var(--action-hover);
    text-decoration: underline;
  }

  .link:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  @media (max-width: 639px), (pointer: coarse) {
    .link {
      min-height: var(--touch-target);
    }
  }
</style>
