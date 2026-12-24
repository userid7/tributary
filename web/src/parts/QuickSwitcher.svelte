<script>
  import { onDestroy } from 'svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Icon from '../ui/Icon.svelte'
  import Loading from '../ui/Loading.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import TicketKey from './TicketKey.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import { api } from '../app/api.js'
  import { go } from '../app/router.svelte.js'
  import { quickSwitcher as t } from '../app/strings/quickSwitcher.js'

  let {
    open = $bindable(false),
    initialQuery = '',
    initialStatus = undefined,
    initialPages = undefined,
    loadingDelay = 300,
    fetcher = undefined,
    inline = false,
  } = $props()

  const uid = $props.id()
  const inputId = `qs-input-${uid}`
  const listId = `qs-list-${uid}`

  let query = $state('')
  let status = $state('loading')
  let pages = $state([])
  let activeIndex = $state(0)
  let wasOpen = false
  let timer = null
  let seq = 0

  let activeOptionId = $derived(
    status === 'ready' && pages[activeIndex] ? `${uid}-opt-${activeIndex}` : undefined,
  )

  function pageHref(hit) {
    if (hit.ticket) return `/s/${encodeURIComponent(hit.space_key)}/t/${hit.ticket.number}`
    return `/s/${encodeURIComponent(hit.space_key)}/p/${hit.id}-${hit.slug}`
  }

  function pathLabel(hit) {
    return [hit.space_name, ...(hit.parent_path ?? [])].filter(Boolean).join(' / ')
  }

  async function runFetch(q) {
    const id = ++seq
    status = 'loading'
    const path = q ? `/api/switch?q=${encodeURIComponent(q)}` : '/api/switch'
    const res = fetcher ? await fetcher(q) : await api.get(path)
    if (id !== seq) return
    if (res.ok) {
      pages = Array.isArray(res.data?.pages) ? res.data.pages.slice(0, 8) : []
      activeIndex = 0
      status = 'ready'
    } else {
      status = 'error'
    }
  }

  function onInput() {
    clearTimeout(timer)
    activeIndex = 0
    const q = query.trim()
    if (q === '') {
      runFetch('')
      return
    }
    ++seq
    timer = setTimeout(() => {
      runFetch(q)
    }, 80)
  }

  function openHref(href) {
    clearTimeout(timer)
    ++seq
    open = false
    go(href)
  }

  function onRowClick(event, hit) {
    if (
      event.defaultPrevented ||
      event.button !== 0 ||
      event.metaKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.altKey
    ) {
      return
    }
    event.preventDefault()
    openHref(pageHref(hit))
  }

  function onInputKeydown(event) {
    if (event.key === 'ArrowDown') {
      if (status === 'ready' && pages.length > 0) {
        event.preventDefault()
        activeIndex = (activeIndex + 1) % pages.length
      }
    } else if (event.key === 'ArrowUp') {
      if (status === 'ready' && pages.length > 0) {
        event.preventDefault()
        activeIndex = (activeIndex <= 0 ? pages.length : activeIndex) - 1
      }
    } else if (event.key === 'Enter') {
      event.preventDefault()
      if (status === 'ready' && pages.length > 0) {
        const hit = pages[activeIndex] ?? pages[0]
        if (hit) openHref(pageHref(hit))
      } else if (status === 'ready' && pages.length === 0 && query.trim() !== '') {
        openHref(`/search?q=${encodeURIComponent(query.trim())}`)
      }
    }
  }

  $effect(() => {
    if (inline) {
      query = initialQuery
      activeIndex = 0
      if (initialStatus !== undefined) {
        status = initialStatus
        pages = initialPages ?? []
      }
      return
    }
    if (open && !wasOpen) {
      wasOpen = true
      query = initialQuery
      activeIndex = 0
      if (initialStatus !== undefined) {
        status = initialStatus
        pages = initialPages ?? []
      } else {
        runFetch(initialQuery.trim())
      }
    } else if (!open && wasOpen) {
      wasOpen = false
      clearTimeout(timer)
      ++seq
    }
  })

  onDestroy(() => {
    clearTimeout(timer)
    ++seq
  })
</script>

{#snippet body()}
  <div class="switcher">
    <div class="field">
      <label class="sr-only" for={inputId}>{t.inputLabel}</label>
      <span class="lead" aria-hidden="true">
        <Icon name="search" size={14} />
      </span>
      <input
        id={inputId}
        type="search"
        class="control"
        data-qs-input="true"
        role="combobox"
        aria-autocomplete="list"
        aria-expanded={status === 'ready' && pages.length > 0}
        aria-controls={listId}
        aria-activedescendant={activeOptionId}
        placeholder={t.placeholder}
        autocomplete="off"
        bind:value={query}
        oninput={onInput}
        onkeydown={onInputKeydown}
      />
    </div>

    <div class="results">
      {#if status === 'loading'}
        <div class="state">
          <Loading variant="rows" delay={loadingDelay} label={t.loading} />
        </div>
      {:else if status === 'error'}
        <div class="state">
          <ErrorState
            title={t.errorTitle}
            cause={t.error}
            action={{ label: t.retry, onclick: () => runFetch(query.trim()) }}
          />
        </div>
      {:else if pages.length === 0}
        {#if query.trim() === ''}
          <p class="empty">{t.emptyRecent}</p>
        {:else}
          <p class="empty">{t.noMatchBefore}<em>{query.trim()}</em>{t.noMatchAfter}</p>
        {/if}
      {:else}
        {#if query.trim() === ''}
          <p class="section-label">{t.recentHeading}</p>
        {/if}
        <ul id={listId} class="list" role="listbox" aria-label={t.resultsLabel}>
          {#each pages as hit, i (hit.id)}
            <li role="none">
              <a
                id={`${uid}-opt-${i}`}
                class="row"
                data-active={i === activeIndex ? 'true' : undefined}
                role="option"
                aria-selected={i === activeIndex}
                href={pageHref(hit)}
                onclick={(e) => onRowClick(e, hit)}
                onmouseenter={() => (activeIndex = i)}
              >
                <span class="row-title">
                  {#if hit.ticket}
                    <span class="ticket"><TicketTypeIcon type={hit.ticket.type} /><TicketKey ticketKey={hit.ticket.key} /></span>
                  {/if}
                  {hit.title}
                </span>
                <span class="row-path">{pathLabel(hit)}</span>
              </a>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  </div>
{/snippet}

{#if inline}
  <div class="inline-card">
    {@render body()}
  </div>
{:else}
  <Dialog bind:open title={t.title} closeLabel={t.close} initialFocus="[data-qs-input]">
    {@render body()}
  </Dialog>
{/if}

<style>
  .inline-card {
    width: 100%;
    max-width: calc(var(--content-max) - var(--s-8) * 2);
    background: var(--surface);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: var(--r-3);
    box-shadow: var(--shadow-float);
    padding: var(--s-5);
  }

  .switcher {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }

  .field {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    width: 100%;
    height: var(--btn-h);
    padding: 0 var(--s-3);
    background: var(--chrome);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-2);
    color: var(--ink);
    transition: border-color var(--motion-fast);
  }

  .field:hover {
    border-color: var(--ink-muted);
  }

  .field:has(.control:focus-visible) {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .lead {
    display: inline-flex;
    align-items: center;
    color: var(--ink-muted);
    flex-shrink: 0;
  }

  .control {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .control::placeholder {
    color: var(--ink-muted);
  }

  .control:focus-visible {
    outline: none;
  }

  .control::-webkit-search-cancel-button {
    -webkit-appearance: none;
  }

  .results {
    max-height: var(--search-popover-max-h);
    overflow-y: auto;
  }

  .section-label {
    margin: 0 0 var(--s-1);
    padding: 0 var(--s-2);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .row {
    display: flex;
    flex-direction: column;
    gap: calc(var(--s-1) / 2);
    padding: var(--s-2) var(--s-3);
    border-radius: var(--r-2);
    color: var(--ink);
    text-decoration: none;
    transition: background-color var(--motion-fast);
  }

  .row:hover {
    background: var(--hover);
  }

  .row[data-active='true'] {
    background: var(--sel-bg);
    box-shadow: inset 2px 0 0 var(--action);
  }

  .row-title {
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
    color: var(--ink);
    overflow-wrap: anywhere;
  }

  .ticket {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
    vertical-align: middle;
    margin-right: var(--s-1);
  }

  .row[data-active='true'] .row-title {
    font-weight: 600;
  }

  .row-path {
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
    overflow-wrap: anywhere;
  }

  .empty {
    margin: 0;
    padding: var(--s-3) var(--s-2);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink-muted);
  }

  .state {
    padding: var(--s-2) 0;
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }

  @media (pointer: coarse) {
    .field {
      min-height: var(--touch-target);
    }
  }
</style>
