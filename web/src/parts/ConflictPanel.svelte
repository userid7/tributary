<script>
  // Replaces the editor body when a save was refused because someone saved first (DESIGN 5.8).
  // It decides nothing: Keep both changes (only with a merged text), Keep my text, Take their version and Copy my text are the parent's or the user's call.
  import Tabs from '../ui/Tabs.svelte'
  import ChoiceGroup from '../ui/ChoiceGroup.svelte'
  import Button from '../ui/Button.svelte'
  import CopyButton from '../ui/CopyButton.svelte'
  import InlineConfirm from '../ui/InlineConfirm.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import DiffView from './DiffView.svelte'
  import { conflict as t, diff as d } from '../app/strings/diff.js'

  // `merged` is the server's text with both sets of changes, or null when they overlap.
  let { name, via = undefined, theirs, yours, mine, merged = null, busy = false, failed = false, onkeep, onboth = undefined, ontake } = $props()

  let both = $state(false) // which save button was pressed, for its "Saving…"
  let tab = $state('theirs')
  let view = $state('inline')
  let asking = $state(false)
  function choose(merge) {
    both = merge
    if (merge) onboth()
    else onkeep()
  }
  const tabs = [
    { id: 'theirs', label: t.theirs },
    { id: 'yours', label: t.yours },
  ]
  const views = [
    { value: 'inline', label: d.viewInline },
    { value: 'raw', label: d.viewRaw },
  ]
</script>

<section class="panel" aria-label={via ? t.titleVia(name, via) : t.title(name)}>
  <FormAlert title={via ? t.titleVia(name, via) : t.title(name)} message={t.message} />
  {#if failed}<FormAlert title={t.keepFailTitle} message={t.keepFail} />{/if}
  <ChoiceGroup label={d.view} options={views} bind:value={view} />
  <Tabs items={tabs} bind:current={tab} mode="panels" label={t.switchLabel}>
    {#snippet panel(id)}
      <p class="hint">{id === 'theirs' ? t.theirsHint : t.yoursHint}</p>
      <DiffView diff={id === 'theirs' ? theirs : yours} mode={view} />
    {/snippet}
  </Tabs>
  {#if asking}
    <InlineConfirm message={t.dropQuestion} confirmLabel={t.dropConfirm} cancelLabel={t.dropCancel} onConfirm={ontake} onCancel={() => (asking = false)} />
  {:else}
    {#if merged !== null}<p id="merge-hint" class="hint">{t.bothHint}</p>{/if}
    <div class="bar">
      {#if merged !== null}
        <Button variant="primary" loading={busy && both} aria-describedby="merge-hint" onclick={() => choose(true)}>{busy && both ? t.keeping : t.both}</Button>
      {/if}
      <CopyButton text={mine} label={t.copy} copiedLabel={t.copied} variant="secondary" />
      <Button onclick={() => (asking = true)}>{t.take}</Button>
      <Button variant={merged === null ? 'primary' : 'secondary'} loading={busy && !both} onclick={() => choose(false)}>{busy && !both ? t.keeping : t.keep}</Button>
    </div>
  {/if}
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .hint {
    margin: 0 0 var(--s-3);
    color: var(--ink-muted);
    font-size: var(--t-ui);
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-3);
  }
</style>
