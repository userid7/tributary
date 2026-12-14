<script>
  import { renderMermaid } from '../app/mermaid.js'
  import { theme } from '../app/theme.svelte.js'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'

  let {
    source = '',
    label = 'Mermaid diagram',
    openLabel = 'Open full size',
    loadingLabel = 'Rendering diagram...',
    errorTitle = 'Diagram error',
    closeLabel = 'Close',
  } = $props()

  let status = $state('loading')
  let svg = $state('')
  let errorMessage = $state('')
  let fullOpen = $state(false)

  $effect(() => {
    const currentSource = source
    const currentTheme = theme.current
    void currentTheme

    let cancelled = false
    status = 'loading'
    errorMessage = ''

    renderMermaid(currentSource).then((result) => {
      if (cancelled) return
      if (result.ok) {
        svg = result.svg
        status = 'ready'
      } else {
        svg = ''
        errorMessage = result.error
        status = 'error'
      }
    })

    return () => {
      cancelled = true
    }
  })
</script>

{#if status === 'loading'}
  <Loading label={loadingLabel} />
{:else if status === 'error'}
  <div class="error-block">
    <pre class="source"><code>{source}</code></pre>
    <ErrorState title={errorTitle} cause={errorMessage} />
  </div>
{:else}
  <figure class="mermaid-block">
    <div class="diagram">
      {@html svg}
    </div>
    <figcaption class="bar">
      <span class="label">{label}</span>
      <Button variant="ghost" size="mini" onclick={() => (fullOpen = true)}>
        {openLabel}
      </Button>
    </figcaption>
  </figure>

  <Dialog bind:open={fullOpen} title={label} {closeLabel}>
    <div class="diagram-full">
      {@html svg}
    </div>
  </Dialog>
{/if}

<style>
  .mermaid-block {
    margin: var(--s-4) 0;
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    background: var(--surface);
    overflow: hidden;
  }

  .diagram {
    padding: var(--s-4);
    overflow-x: auto;
  }

  .diagram :global(svg) {
    display: block;
    max-width: 100%;
    height: auto;
    margin: 0 auto;
  }

  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
    padding: var(--s-1) var(--s-2) var(--s-1) var(--s-3);
    border-top: 1px solid var(--line);
    background: var(--chrome);
  }

  .label {
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .error-block {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    margin: var(--s-4) 0;
  }

  .source {
    margin: 0;
    padding: var(--s-3) var(--s-4);
    background: var(--sunken);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    overflow-x: auto;
  }

  .source code {
    font-family: var(--font-mono);
    font-size: var(--t-code);
    line-height: var(--t-code-lh);
    background: transparent;
    padding: 0;
  }

  .diagram-full {
    max-height: 70vh;
    overflow: auto;
  }

  .diagram-full :global(svg) {
    display: block;
    max-width: 100%;
    height: auto;
    margin: 0 auto;
  }
</style>
