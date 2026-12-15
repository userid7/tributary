<script>
  import { onMount } from 'svelte'
  import { toolbar as t, edit as e, mermaidEditor as m } from '../../app/strings/editor.js'
  import Loading from '../../ui/Loading.svelte'

  let Editor = $state(null)
  let MermaidPreview = $state(null)

  onMount(() => {
    import('../../editor/Editor.svelte').then((mod) => (Editor = mod.default))
    import('../../editor/MermaidPreview.svelte').then((mod) => (MermaidPreview = mod.default))
  })

  const liveSample = [
    '# Diagram notes',
    '',
    '```mermaid',
    'flowchart LR',
    '  A[Draft] --> B[Preview]',
    '  B --> C[Save]',
    '```',
    '',
  ].join('\n')

  const validSource = 'sequenceDiagram\n  Editor->>Mermaid: render(source)\n  Mermaid-->>Editor: SVG diagram'
  const invalidSource = 'flowchart LR\n  A -->'
</script>

<section class="panel">
  <h2>Mermaid in the editor</h2>
  <p class="note">
    Fenced mermaid blocks show an editable code block on top and a live debounced preview below. Theme changes re-render every diagram.
  </p>

  <div class="group">
    <h3>Live editor with editable Mermaid block</h3>
    <div class="surface-wrap">
      {#if Editor}
        <Editor markdown={liveSample} labels={t} />
      {:else}
        <Loading variant="rows" label={e.loadingEditor} />
      {/if}
    </div>
  </div>

  <div class="group">
    <h3>Preview states: empty, valid, syntax error</h3>
    <div class="grid">
      <div class="card">
        <div class="card-bar">{m.diagram} (empty)</div>
        {#if MermaidPreview}
          <MermaidPreview source="" labels={m} />
        {:else}
          <Loading label={m.rendering} />
        {/if}
      </div>
      <div class="card">
        <div class="card-bar">{m.diagram} (valid)</div>
        {#if MermaidPreview}
          <MermaidPreview source={validSource} labels={m} />
        {:else}
          <Loading label={m.rendering} />
        {/if}
      </div>
      <div class="card">
        <div class="card-bar">{m.diagram} (syntax error)</div>
        {#if MermaidPreview}
          <MermaidPreview source={invalidSource} labels={m} />
        {:else}
          <Loading label={m.rendering} />
        {/if}
      </div>
    </div>
  </div>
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
    margin: 0;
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

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .surface-wrap {
    padding: var(--s-4);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: var(--s-3);
  }

  .card {
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    background: var(--surface);
    overflow: hidden;
  }

  .card-bar {
    padding: var(--s-1) var(--s-3);
    border-bottom: 1px solid var(--line);
    background: var(--chrome);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }
</style>
