<script>
  import Suggestions from '../ui/Suggestions.svelte'
  import { findPages } from '../app/pageLinks.js'
  import { toolbar as t } from '../app/strings/editor.js'

  // The [[ picker (review finding M9). Editor.svelte imports this on the first `[[`, so a page that
  // never links costs nothing. `token` is the `[[word` before the cursor: { from, to, query }.
  // The editor passes arrow, Enter, Tab and Escape keys to handleKey while this is mounted.
  let { id, editor, spaceKey, token } = $props()

  let found = $state([])
  let status = $state('loading')
  let active = $state(0)
  let dismissed = $state(-1) // Escape closes the picker for the `[[` it was on
  let seq = 0
  let query = $derived(token.query)
  let open = $derived(token.from !== dismissed)

  $effect(() => {
    const mine = ++seq
    findPages(spaceKey, query).then((res) => {
      if (mine !== seq) return
      found = res.pages
      status = res.ok ? 'ready' : 'error'
      active = 0
    })
  })

  $effect(() => {
    const dom = editor.view.dom
    if (open && found.length) dom.setAttribute('aria-activedescendant', `${id}-${active}`)
    else dom.removeAttribute('aria-activedescendant')
    return () => dom.removeAttribute('aria-activedescendant')
  })

  function choose(page) {
    editor
      .chain()
      .focus()
      .insertContentAt({ from: token.from, to: token.to }, { type: 'wikiLink', attrs: { raw: `[[${page.title}]]` } })
      .run()
  }

  /** True when the key was used. */
  export function handleKey(event) {
    if (!open) return false
    const rows = found.length
    if ((event.key === 'ArrowDown' || event.key === 'ArrowUp') && rows) {
      active = (active + (event.key === 'ArrowDown' ? 1 : -1) + rows) % rows
      return true
    }
    if ((event.key === 'Enter' || event.key === 'Tab') && rows) {
      choose(found[active])
      return true
    }
    if (event.key === 'Escape') {
      dismissed = token.from
      return true
    }
    return false
  }

  let options = $derived(found.map((p) => ({ id: String(p.id), label: p.title, page: p })))
</script>

{#if open}
  <Suggestions
    {id}
    label={t.pageLinkList}
    {options}
    {active}
    {status}
    avatars={false}
    loadingText={t.pageLinkFinding}
    emptyText={t.pageLinkNone(query)}
    errorText={t.pageLinkError}
    onpick={(option) => choose(option.page)}
  />
{/if}
