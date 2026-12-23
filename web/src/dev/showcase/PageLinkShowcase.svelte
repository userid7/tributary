<script>
  import { onMount } from 'svelte'
  import Suggestions from '../../ui/Suggestions.svelte'
  import Loading from '../../ui/Loading.svelte'
  import { toolbar as t } from '../../app/strings/editor.js'

  const rows = [
    { id: '1', label: 'Release notes' },
    { id: '2', label: 'Review checklist' },
    { id: '3', label: 'Runbooks' },
  ]
  let Editor = $state(null)
  onMount(() => import('../../editor/Editor.svelte').then((m) => (Editor = m.default)))
</script>

<section class="panel">
  <h2>Page link picker (type [[ in the editor)</h2>
  <p class="note">
    Typing [[ opens the titles of the space's pages; what follows filters them. Arrow keys move, Enter or Tab insert [[Title]], Escape closes. The list is the same primitive as the @ picker, without avatars.
  </p>

  <h3>Ready with the second row active, loading, no match, error</h3>
  <div class="row">
    <div class="anchor"><Suggestions id="pl1" label={t.pageLinkList} avatars={false} active={1} options={rows} /></div>
    <div class="anchor"><Suggestions id="pl2" label={t.pageLinkList} avatars={false} status="loading" loadingText={t.pageLinkFinding} /></div>
    <div class="anchor"><Suggestions id="pl3" label={t.pageLinkList} avatars={false} emptyText={t.pageLinkNone('zzz')} /></div>
    <div class="anchor"><Suggestions id="pl4" label={t.pageLinkList} avatars={false} status="error" errorText={t.pageLinkError} /></div>
  </div>

  <h3>Missing [[link]] on a page: a link to New page for editors, plain text for viewers</h3>
  <div class="content">
    <p>
      Editors see
      <a class="wikilink wikilink-missing" href="/s/eng/new?title=Runbook%20draft" title={`Create the page "Runbook draft"`}>Runbook draft</a>
      and viewers see
      <span class="wikilink wikilink-missing" data-title="Runbook draft" title="No page has this title.">Runbook draft</span>.
    </p>
  </div>

  <h3>The editor with the picker (the dev server has no pages, so the picker shows its error text)</h3>
  {#if Editor}
    <Editor markdown="See " labels={t} spaceKey="showcase" />
  {:else}
    <Loading label="Loading the editor…" />
  {/if}
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding: var(--s-4);
    background: var(--chrome);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  h2 {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 600;
  }

  h3 {
    margin: var(--s-3) 0 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: var(--s-4);
  }

  .anchor {
    position: relative;
    min-height: calc(var(--btn-h) * 4);
  }

  .anchor :global(.pop) {
    position: static;
    margin-top: 0;
  }
</style>
