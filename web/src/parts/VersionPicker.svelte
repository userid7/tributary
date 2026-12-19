<script>
  import Select from '../ui/Select.svelte'
  import ActorLine from './ActorLine.svelte'
  import { session } from '../app/session.svelte.js'
  import { actor } from '../app/strings/pages.js'

  let { label, options = [], value = '', meta = null, initialLabel = undefined, onchange = undefined } = $props()
</script>

<div class="picker">
  <Select
    {label}
    {options}
    {value}
    onchange={(e) => onchange?.(e.currentTarget.value)}
  />
  {#if meta}
    <ActorLine
      prefix={meta.version === 1 ? actor.created : actor.edited}
      name={meta.author}
      via={meta.via ?? undefined}
      isMe={Boolean(session.user?.display_name && meta.author === session.user.display_name)}
      version={meta.version}
      at={meta.created_at}
    />
    {#if meta.summary}
      <p class="summary">{meta.summary}</p>
    {/if}
  {:else if initialLabel}
    <p class="initial">{initialLabel}</p>
  {/if}
</div>

<style>
  .picker {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    padding: var(--s-3);
    background: var(--chrome);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .summary {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink);
  }

  .initial {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }
</style>
