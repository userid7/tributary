<script>
  import { onDestroy } from 'svelte'
  import SearchField from '../ui/SearchField.svelte'
  import Icon from '../ui/Icon.svelte'
  import { api } from '../app/api.js'
  import { go } from '../app/router.svelte.js'
  import { registerSearchShortcut } from '../app/shortcuts.js'
  import { hasSearchTerm } from '../app/searchRanges.js'
  import { search as t } from '../app/strings/search.js'

  let value = $state('')
  let open = $state(false)
  let status = $state('idle')
  let results = $state([])
  let PopoverPart = $state(null)
  let field = $state(null)
  let root = $state(null)

  let timer = null
  let seq = 0

  function ensurePopover() {
    if (!PopoverPart) {
      import('./HeaderSearchPopover.svelte').then((m) => {
        PopoverPart = m.default
      })
    }
  }

  async function runSearch(q) {
    const id = ++seq
    if (!hasSearchTerm(q)) {
      results = []
      status = 'idle'
      open = false
      return
    }
    ensurePopover()
    status = 'loading'
    open = true
    const res = await api.get(`/api/search?q=${encodeURIComponent(q.trim())}&limit=5`)
    if (id !== seq) return
    if (res.ok) {
      results = res.data.results
      status = 'ready'
    } else {
      status = 'error'
    }
  }

  function onInput() {
    clearTimeout(timer)
    if (!hasSearchTerm(value)) {
      ++seq
      results = []
      status = 'idle'
      open = false
      return
    }
    ensurePopover()
    timer = setTimeout(() => {
      runSearch(value)
    }, 150)
  }

  function onSubmit(raw) {
    clearTimeout(timer)
    ++seq
    open = false
    const q = (raw ?? value).trim()
    go(q ? `/search?q=${encodeURIComponent(q)}` : '/search')
  }

  function closePopover() {
    open = false
  }

  function onFocusIn() {
    if (hasSearchTerm(value) && status !== 'idle') {
      open = true
    }
  }

  function onKeyDown(event) {
    if (event.key === 'Escape' && open) {
      event.preventDefault()
      open = false
    }
  }

  const unbindShortcut = registerSearchShortcut(() => {
    if (field && root && getComputedStyle(root.querySelector('.desktop')).display !== 'none') {
      field.focus()
    } else {
      go('/search')
    }
  })

  $effect(() => {
    if (!open) return
    const onDocClick = (e) => {
      if (root && !root.contains(e.target)) {
        open = false
      }
    }
    window.addEventListener('click', onDocClick)
    return () => window.removeEventListener('click', onDocClick)
  })

  onDestroy(() => {
    clearTimeout(timer)
    unbindShortcut()
  })

  let searchHref = $derived(
    value.trim() ? `/search?q=${encodeURIComponent(value.trim())}` : '/search',
  )
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="search-wrap" bind:this={root} onfocusin={onFocusIn} onkeydown={onKeyDown}>
  <div class="desktop">
    <SearchField
      bind:this={field}
      label={t.label}
      placeholder={t.placeholder}
      shortcut={t.shortcut}
      bind:value
      oninput={onInput}
      onsubmit={onSubmit}
    />
    {#if open && PopoverPart}
      <PopoverPart
        {status}
        query={value}
        {results}
        {searchHref}
        onretry={() => runSearch(value)}
        onselect={closePopover}
      />
    {/if}
  </div>
  <a class="mobile-link" href="/search" aria-label={t.label} title={t.label}>
    <Icon name="search" size={16} />
  </a>
</div>

<style>
  .search-wrap {
    position: relative;
    flex: 1;
    max-width: var(--search-max-w);
    min-width: 0;
    margin: 0 auto;
  }

  .desktop {
    position: relative;
    width: 100%;
  }

  .mobile-link {
    display: none;
    align-items: center;
    justify-content: center;
    width: var(--touch-target);
    height: var(--touch-target);
    border-radius: var(--r-2);
    color: var(--ink-muted);
    text-decoration: none;
    transition: background-color var(--motion-fast), color var(--motion-fast);
  }

  .mobile-link:hover {
    background: var(--hover);
    color: var(--ink);
  }

  @media (max-width: 639px) {
    .search-wrap {
      flex: 0 0 auto;
      margin: 0 0 0 auto;
    }

    .desktop {
      display: none;
    }

    .mobile-link {
      display: inline-flex;
    }
  }
</style>
