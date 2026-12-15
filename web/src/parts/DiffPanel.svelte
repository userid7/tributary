<script>
  import VersionPicker from './VersionPicker.svelte'
  import DiffView from './DiffView.svelte'
  import RestoreAction from './RestoreAction.svelte'
  import ChoiceGroup from '../ui/ChoiceGroup.svelte'
  import { diff as d } from '../app/strings/diff.js'
  import { diffScreen as t } from '../app/strings/history.js'

  let {
    diffData,
    fromOptions,
    toOptions,
    fromValue,
    toValue,
    view = $bindable('inline'),
    onselect,
    onrestore = undefined,
  } = $props()

  const views = [
    { value: 'inline', label: d.viewInline },
    { value: 'raw', label: d.viewRaw },
  ]
</script>

<div class="diff-panel">
  <div class="diff-header">
    <div class="pickers">
      <VersionPicker
        label={t.from}
        options={fromOptions}
        value={fromValue}
        meta={diffData.from}
        initialLabel={diffData.from === null ? t.initialState : undefined}
        onchange={(v) => onselect(v, toValue)}
      />
      <VersionPicker
        label={t.to}
        options={toOptions}
        value={toValue}
        meta={diffData.to}
        onchange={(v) => onselect(fromValue, v)}
      />
    </div>
    {#if onrestore && diffData.from}
      <div class="restore"><RestoreAction version={diffData.from.version} {onrestore} /></div>
    {/if}
  </div>

  {#if diffData.from && diffData.from.title !== diffData.to.title}
    <p class="title-change">{t.titleChanged(diffData.from.title, diffData.to.title)}</p>
  {/if}

  <ChoiceGroup label={d.view} options={views} bind:value={view} />
  <DiffView diff={diffData.diff} mode={view} />
</div>

<style>
  .diff-panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .diff-header {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }

  .pickers {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s-4);
  }

  .restore {
    display: flex;
  }

  .title-change {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink-muted);
  }

  @media (max-width: 719px) {
    .pickers {
      grid-template-columns: 1fr;
    }
  }
</style>
