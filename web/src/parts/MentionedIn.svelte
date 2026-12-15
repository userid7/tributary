<script>
  import Button from '../ui/Button.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import Tag from '../ui/Tag.svelte'

  let {
    pages = [],
    currentSpaceKey = '',
    label = '',
    countLabel = undefined,
    canLink = false,
    linkLabel = 'Link it',
    linkingLabel = 'Linking…',
    busyId = null,
    errorTitle = '',
    error = '',
    onlink = undefined,
  } = $props()
</script>

{#if pages.length > 0 || error}
  <nav class="mentioned-in" aria-label={label}>
    <h2 class="heading">{label}</h2>
    {#if countLabel && pages.length > 0}
      <p class="count">{countLabel(pages.length)}</p>
    {/if}
    {#if error}
      <FormAlert title={errorTitle} message={error} />
    {/if}
    {#if pages.length > 0}
      <ul class="list">
        {#each pages as p (`${p.space_key}:${p.id}`)}
          {@const rowId = `mention-${p.space_key}-${p.id}`}
          <li class="item">
            <a class="link" id={rowId} href={`/s/${encodeURIComponent(p.space_key)}/p/${p.id}-${p.slug}`}>
              <span class="title">{p.title}</span>
              {#if currentSpaceKey && p.space_key !== currentSpaceKey}
                <Tag text={p.space_key} mono />
              {/if}
            </a>
            {#if canLink}
              <Button
                variant="ghost"
                size="mini"
                loading={busyId === p.id}
                disabled={busyId !== null}
                aria-describedby={rowId}
                onclick={() => onlink?.(p)}
              >
                {busyId === p.id ? linkingLabel : linkLabel}
              </Button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </nav>
{/if}

<style>
  .mentioned-in {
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

  .item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
  }

  .link {
    flex: 1;
    min-width: 0;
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
