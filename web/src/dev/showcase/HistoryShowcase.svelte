<script>
  import VersionTimeline from '../../parts/VersionTimeline.svelte'
  import VersionPicker from '../../parts/VersionPicker.svelte'
  import DiffView from '../../parts/DiffView.svelte'
  import ChoiceGroup from '../../ui/ChoiceGroup.svelte'
  import Button from '../../ui/Button.svelte'
  import EmptyState from '../../ui/EmptyState.svelte'
  import ErrorState from '../../ui/ErrorState.svelte'
  import Loading from '../../ui/Loading.svelte'
  import { history as ht, diffScreen as dt } from '../../app/strings/history.js'
  import { diff as d } from '../../app/strings/diff.js'

  // Sample content, not real people.
  const now = Math.floor(Date.now() / 1000)
  const versions = [
    { version: 4, title: 'Deploys', author: 'Blake (sample)', via: 'Claude Code', summary: 'Add rollback step', created_at: now - 1800 },
    { version: 3, title: 'Deploys', author: 'Alex (sample)', via: null, summary: 'Clarify staging URL', created_at: now - 7200 },
    { version: 2, title: 'Deploys', author: 'Blake (sample)', via: 'Codex', summary: 'Add health check command', created_at: now - 14400 },
    { version: 1, title: 'Deploys', author: 'Alex (sample)', via: null, summary: 'Initial draft', created_at: now - 86400 },
  ]

  let selected = $state([2, 4])
  let pair = $derived(
    selected.length === 2
      ? { from: Math.min(selected[0], selected[1]), to: Math.max(selected[0], selected[1]) }
      : null,
  )

  let fromVer = $state('2')
  let toVer = $state('4')
  let mode = $state('inline')
  const options = versions.map((v) => ({ value: String(v.version), label: `v${v.version}` }))
  const views = [
    { value: 'inline', label: d.viewInline },
    { value: 'raw', label: d.viewRaw },
  ]
  const sampleDiff = {
    inline: [
      { op: 'equal', text: 'Run the ' },
      { op: 'delete', text: 'old' },
      { op: 'insert', text: 'new' },
      { op: 'equal', text: ' deploy script and check the health endpoint.' },
    ],
    lines: [
      { op: 'delete', text: 'Run the old deploy script and check the health endpoint.', old_no: 1, new_no: null },
      { op: 'insert', text: 'Run the new deploy script and check the health endpoint.', old_no: null, new_no: 1 },
    ],
  }
</script>

<section class="panel">
  <h2>History and diff</h2>
  <p class="note">
    Stream-line timeline with agent side branches (DESIGN 3, 5.22), two-version selection with third-tick drop, and side-by-side version pickers (DESIGN 5.8).
  </p>

  <div class="group">
    <div class="bar">
      <h3>Version timeline (interactive selection)</h3>
      {#if pair}
        <Button variant="primary" href="/_showcase">{ht.compare(pair.from, pair.to)}</Button>
      {:else}
        <Button variant="secondary" disabled>{ht.compareDisabled}</Button>
      {/if}
    </div>
    <VersionTimeline
      {versions}
      diffBase="/_showcase"
      bind:selected
      statusText={selected.length === 0
        ? ht.selectionHint
        : selected.length === 1
          ? ht.oneSelected(selected[0])
          : ht.compare(pair.from, pair.to)}
      endText={ht.endOfHistory}
    />
  </div>

  <div class="group">
    <h3>Diff header with From and To pickers</h3>
    <div class="pickers">
      <VersionPicker
        label={dt.from}
        {options}
        value={fromVer}
        meta={versions.find((v) => String(v.version) === fromVer) ?? null}
        onchange={(v) => (fromVer = v)}
      />
      <VersionPicker
        label={dt.to}
        {options}
        value={toVer}
        meta={versions.find((v) => String(v.version) === toVer) ?? null}
        onchange={(v) => (toVer = v)}
      />
    </div>
    <ChoiceGroup label={d.view} options={views} bind:value={mode} />
    <DiffView diff={sampleDiff} {mode} />
  </div>

  <div class="group">
    <h3>History states: empty, loading, error</h3>
    <EmptyState title={ht.emptyTitle} cause={ht.empty} action={{ label: ht.backToPage, href: '/_showcase' }} />
    <Loading variant="rows" delay={0} label={ht.loading} />
    <ErrorState title={ht.errorTitle} cause={ht.error} action={{ label: ht.retry, onclick: () => {} }} />
  </div>
</section>

<style>
  .panel {
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .note {
    margin: 0;
    color: var(--ink-muted);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
  }

  .pickers {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s-4);
  }

  h2,
  h3 {
    margin: 0;
  }

  h3 {
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  @media (max-width: 719px) {
    .pickers {
      grid-template-columns: 1fr;
    }
  }
</style>
