<script>
  import { mount, unmount } from 'svelte'
  import { markMentions } from '../app/mentions.js'
  import { session } from '../app/session.svelte.js'

  let {
    html = '',
    copyLabel = 'Copy',
    copiedLabel = 'Copied',
    diagramLabel = 'Mermaid diagram',
    openDiagramLabel = 'Open full size',
    loadingDiagramLabel = 'Rendering diagram...',
    diagramErrorTitle = 'Diagram error',
    closeDialogLabel = 'Close',
  } = $props()

  let root = $state(null)

  function isMermaid(pre, code) {
    return Boolean(
      code?.classList.contains('language-mermaid') ||
        pre.classList.contains('language-mermaid') ||
        pre.classList.contains('mermaid'),
    )
  }

  function extractLanguage(pre, code) {
    const classes = [
      ...(code ? Array.from(code.classList) : []),
      ...Array.from(pre.classList),
    ]
    for (const cls of classes) {
      if (cls.startsWith('language-')) {
        return cls.slice('language-'.length)
      }
    }
    return ''
  }

  // A mention of the signed-in user gets the accent chip (DESIGN 5.9).
  $effect(() => {
    html
    markMentions(root, session.user?.username)
  })

  $effect(() => {
    const currentHtml = html
    const container = root
    if (!container || typeof currentHtml !== 'string') return

    const mounted = []
    let alive = true
    const pres = Array.from(container.querySelectorAll('pre'))

    for (const pre of pres) {
      if (pre.closest('.code-block')) continue
      const code = pre.querySelector('code')

      if (isMermaid(pre, code)) {
        const source = (code ?? pre).textContent ?? ''
        const host = document.createElement('div')
        host.className = 'mermaid-host'
        pre.replaceWith(host)
        // Lazy, like CopyButton below: most pages have no diagram or code block (FRONTEND rule 11).
        import('./MermaidBlock.svelte').then(({ default: MermaidBlock }) => {
          if (!alive) return
          mounted.push(
            mount(MermaidBlock, {
              target: host,
              props: {
                source,
                label: diagramLabel,
                openLabel: openDiagramLabel,
                loadingLabel: loadingDiagramLabel,
                errorTitle: diagramErrorTitle,
                closeLabel: closeDialogLabel,
              },
            }),
          )
        })
      } else {
        const lang = extractLanguage(pre, code)
        const text = (code ?? pre).textContent ?? ''

        const wrapper = document.createElement('div')
        wrapper.className = 'code-block'

        const bar = document.createElement('div')
        bar.className = 'code-block-bar'

        const langEl = document.createElement('span')
        langEl.className = 'code-block-lang'
        langEl.textContent = lang

        const actions = document.createElement('div')
        actions.className = 'code-block-actions'

        bar.append(langEl, actions)
        pre.replaceWith(wrapper)
        wrapper.append(bar, pre)

        import('../ui/CopyButton.svelte').then(({ default: CopyButton }) => {
          if (!alive) return
          mounted.push(
            mount(CopyButton, {
              target: actions,
              props: {
                text,
                label: copyLabel,
                copiedLabel,
                variant: 'ghost',
                size: 'mini',
              },
            }),
          )
        })
      }
    }

    return () => {
      alive = false
      for (const instance of mounted) {
        unmount(instance)
      }
    }
  })
</script>

{#key html}
  <div class="content" bind:this={root}>{@html html}</div>
{/key}
