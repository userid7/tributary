<script>
  import { onDestroy } from 'svelte'
  import { renderMermaid } from '../app/mermaid.js'
  import { theme } from '../app/theme.svelte.js'
  import { mermaidEditor } from '../app/strings/editor.js'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'

  let {
    source = '',
    labels = mermaidEditor,
  } = $props()

  let lastGoodSvg = $state('')
  let errorMessage = $state('')
  let rendering = $state(false)

  let initialized = false
  let lastRenderedSource = ''
  let timer = null
  let seq = 0

  $effect(() => {
    const currentSource = source
    const currentTheme = theme.current
    void currentTheme

    clearTimeout(timer)
    if (!currentSource.trim()) {
      seq++
      lastRenderedSource = currentSource
      lastGoodSvg = ''
      errorMessage = ''
      rendering = false
      initialized = true
      return
    }

    const sourceChanged = currentSource !== lastRenderedSource
    const shouldDebounce = initialized && sourceChanged
    initialized = true

    const run = () => {
      const mySeq = ++seq
      lastRenderedSource = currentSource
      rendering = true
      renderMermaid(currentSource).then((result) => {
        if (mySeq !== seq) return
        rendering = false
        if (result.ok) {
          lastGoodSvg = result.svg
          errorMessage = ''
        } else {
          errorMessage = result.error
        }
      })
    }

    if (shouldDebounce) {
      timer = setTimeout(run, 300)
    } else {
      run()
    }

    return () => {
      clearTimeout(timer)
    }
  })

  onDestroy(() => {
    seq++
    clearTimeout(timer)
  })
</script>

<div class="mermaid-preview" aria-label={labels.preview}>
  {#if !source.trim()}
    <p class="empty">{labels.empty}</p>
  {:else}
    {#if rendering && !lastGoodSvg && !errorMessage}
      <Loading label={labels.rendering} />
    {/if}
    {#if lastGoodSvg}
      <div class="mermaid-preview-diagram">
        {@html lastGoodSvg}
      </div>
    {/if}
    {#if errorMessage}
      <ErrorState title={labels.errorTitle} cause={errorMessage} />
    {/if}
  {/if}
</div>

<style>
  .mermaid-preview {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding: var(--s-4);
    background: var(--surface);
  }

  .empty {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .mermaid-preview-diagram {
    overflow-x: auto;
  }

  .mermaid-preview-diagram :global(svg) {
    display: block;
    max-width: 100%;
    height: auto;
    margin: 0 auto;
  }
</style>
