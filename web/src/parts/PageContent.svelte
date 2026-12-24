<script>
  import { mount, tick, unmount } from 'svelte'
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
    // The space key when the reader may create pages: a missing [[link]] then opens New page.
    createIn = undefined,
    createTitle = (title) => `Create the page "${title}"`,
    missingTitle = 'No page has this title.',
    // Editors tick task boxes here: `ontoggle(line, checked)` saves and answers true or false (DESIGN 5.5).
    ontoggle = undefined,
  } = $props()

  let root = $state(null)
  let refocus = null // the line of the box just saved: its new copy gets the focus back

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

  // A [[link]] to a page that does not exist: a link to New page with that title for people who can
  // create pages, plain text for the rest. A link into another space stays text (the page may be
  // there, out of sight). The look is the missing-link style of content.css either way.
  $effect(() => {
    html
    if (!root) return
    for (const el of root.querySelectorAll('span.wikilink-missing')) {
      const title = el.dataset.title
      if (!createIn || el.dataset.space || !title) {
        el.title = missingTitle
        continue
      }
      const a = document.createElement('a')
      a.className = el.className
      a.href = `/s/${encodeURIComponent(createIn)}/new?title=${encodeURIComponent(title)}`
      a.title = createTitle(title)
      a.textContent = el.textContent
      el.replaceWith(a)
    }
  })

  // Task boxes: the server draws them disabled. Everyone gets a name (the item's own text); people who can
  // edit get working boxes. A tick turns every box off until it is saved, so two saves never overlap, and a
  // refused save puts the box back.
  const boxesOf = (el) => [...el.querySelectorAll('input.task-list-item-checkbox')]
  const nameOf = (li) =>
    [...li.childNodes]
      .filter((n) => !['UL', 'OL'].includes(n.nodeName))
      .map((n) => n.textContent)
      .join('')
      .trim()

  function focusLine() {
    if (refocus !== null) root?.querySelector(`input.task-list-item-checkbox[data-line="${refocus}"]`)?.focus()
    refocus = null
  }

  $effect(() => {
    html
    if (!root) return
    for (const box of boxesOf(root)) {
      const li = box.closest('li')
      if (li) box.setAttribute('aria-label', nameOf(li))
      if (ontoggle) box.disabled = false
    }
    focusLine()
  })

  async function onchange(event) {
    const box = event.target
    if (!ontoggle || !box.matches?.('input.task-list-item-checkbox')) return
    const line = box.dataset.line
    for (const b of boxesOf(root)) b.disabled = true
    const saved = await ontoggle(Number(line), box.checked)
    if (!saved) box.checked = !box.checked
    refocus = line // a saved tick re-renders the page, so the new box takes the focus (the effect above)
    await tick()
    if (!root) return
    for (const b of boxesOf(root)) b.disabled = false
    focusLine()
  }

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
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="content" bind:this={root} onchange={onchange}>{@html html}</div>
{/key}
