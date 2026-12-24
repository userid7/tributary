<script>
  import { onDestroy } from 'svelte'
  import Button from '../ui/Button.svelte'
  import { inline } from '../app/inlineSelection.svelte.js'
  import { anchorOf, markAll, clearMarks } from '../app/anchors.js'
  import { inline as t } from '../app/strings/comments.js'

  // Comments on selected text, on the page side (DESIGN 5.24a): follows the selection (a small Comment
  // button, Ctrl+Alt+M), and marks the text of the open comments. PageComments loads this after the first
  // selection or when the page has comments on text. `items` are the open ones, [{ id, anchor }]; `html` makes
  // the marks follow a re-rendered page; `onfound(Set)` tells which quotes were found; `onopen(id)` is a mark
  // clicked or opened with Enter.
  let { items = [], html = '', onfound = undefined, onopen = undefined } = $props()

  let button = $state(null)
  let shown = $state(false)

  const content = () => document.querySelector('article.page > .content')

  function place() {
    const sel = getSelection()
    if (!button || !sel || sel.rangeCount === 0) return
    const rects = sel.getRangeAt(0).getClientRects?.() ?? []
    const end = rects[rects.length - 1]
    if (!end) return
    button.style.setProperty('--x', `${Math.max(0, Math.min(end.right, innerWidth - 140))}px`)
    button.style.setProperty('--y', `${Math.max(0, end.top - 44)}px`)
  }

  function track() {
    const root = content()
    const anchor = root && anchorOf(root)
    if (anchor) {
      inline.anchor = anchor
      shown = true
      place()
    } else if (!document.activeElement?.closest?.('[role="menu"], [role="menuitem"], .inline-button')) {
      // Focus moving into the More menu leaves the selection standing; anything else ends it.
      inline.anchor = null
      shown = false
    }
  }

  function compose() {
    if (inline.anchor) inline.compose++
  }

  function onkey(event) {
    if (event.ctrlKey && event.altKey && event.code === 'KeyM') {
      event.preventDefault()
      compose()
    }
  }

  function activate(event) {
    if (event.type === 'keydown' && event.key !== 'Enter') return
    const mark = event.target.closest?.('mark.inline-mark')
    if (!mark || (event.type === 'click' && !getSelection()?.isCollapsed)) return
    event.preventDefault()
    onopen?.(Number(mark.dataset.comment))
  }

  $effect(() => {
    document.addEventListener('selectionchange', track)
    document.addEventListener('keydown', onkey)
    document.addEventListener('scroll', place, true)
    track() // this part loads because of a selection: it is already there
    return () => {
      document.removeEventListener('selectionchange', track)
      document.removeEventListener('keydown', onkey)
      document.removeEventListener('scroll', place, true)
    }
  })

  // The marks: drawn again when the comments or the page text change.
  function apply() {
    const root = content()
    if (root) onfound?.(markAll(root, items, t.markName))
  }
  $effect(() => {
    html
    items
    apply()
  })
  // The text can be replaced under us (the page's rendering part loads after the text): mark again.
  $effect(() => {
    const article = content()?.parentElement
    if (!article) return
    const watch = new MutationObserver(apply)
    watch.observe(article, { childList: true })
    article.addEventListener('click', activate)
    article.addEventListener('keydown', activate)
    return () => {
      watch.disconnect()
      article.removeEventListener('click', activate)
      article.removeEventListener('keydown', activate)
    }
  })

  onDestroy(() => {
    const root = content()
    if (root) clearMarks(root)
    inline.anchor = null
  })
</script>

{#if shown && inline.anchor}
  <!-- Mouse down must not take the selection away. -->
  <span class="inline-button" bind:this={button} role="presentation" onmousedown={(e) => e.preventDefault()}>
    <Button size="mini" onclick={compose}>
      {t.button}<span class="sr">{t.buttonName.slice(t.button.length)}</span>
    </Button>
  </span>
{/if}

<style>
  .inline-button {
    position: fixed;
    left: var(--x, 0);
    top: var(--y, 0);
    z-index: 50;
    border-radius: var(--r-2);
    box-shadow: var(--shadow-float);
    background: var(--surface);
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
