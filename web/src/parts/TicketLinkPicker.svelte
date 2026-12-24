<script>
  import Input from '../ui/Input.svelte'
  import Select from '../ui/Select.svelte'
  import Button from '../ui/Button.svelte'
  import TicketKey from './TicketKey.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import { findTickets } from '../app/pageLinks.js'
  import { links as l, picker as t } from '../app/strings/ticketLinks.js'

  // Adds a link (DESIGN 5.25): how this ticket relates, then a ticket found by key or title (the search the [[ picker
  // uses). Picking a result links at once through `onpick({ id, key })`, which answers { ok, message? }; Enter
  // picks the first result and Escape closes. `kind` is a group id of `links.groups` ("blocks:in" is "is blocked by").
  let { spaceKey, ticketKey, onpick, onclose } = $props()

  let kind = $state('blocks:out')
  let query = $state('')
  let found = $state([])
  let status = $state('idle') // idle, loading, ready
  let busy = $state(false)
  let message = $state('')
  let seq = 0
  let root

  // Opening replaces the Link ticket button, so focus moves to the search or it would drop to the page.
  $effect(() => root.querySelector('input').focus())

  // A pause after the last key, so a fast typist sends one request.
  $effect(() => {
    const q = query.trim()
    const mine = ++seq
    found = []
    if (!q) {
      status = 'idle'
      return
    }
    status = 'loading'
    const timer = setTimeout(async () => {
      const rows = await findTickets(spaceKey, q)
      if (mine !== seq) return
      found = rows.filter((r) => r.key !== ticketKey)
      status = 'ready'
    }, 150)
    return () => clearTimeout(timer)
  })

  async function pick(row) {
    if (busy) return
    busy = true
    message = ''
    const res = await onpick(row, kind)
    busy = false
    if (!res.ok) message = res.message ?? t.addFailed
  }

  function keydown(e) {
    if (e.key === 'Escape') {
      e.stopPropagation()
      onclose()
    } else if (e.key === 'Enter' && e.target.tagName === 'INPUT') {
      e.preventDefault()
      if (found[0]) pick(found[0])
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_no_noninteractive_element_interactions -->
<div class="picker" bind:this={root} role="group" aria-label={t.heading} onkeydown={keydown}>
  <Select label={t.how} value={kind} options={l.groups.map((g) => ({ value: g.id, label: g.phrase }))} onchange={(e) => (kind = e.currentTarget.value)} />
  <Input label={t.find} hint={t.hint} bind:value={query} autocomplete="off" />
  {#if status === 'loading'}
    <p class="msg" role="status">{t.searching}</p>
  {:else if status === 'ready' && found.length === 0}
    <p class="msg" role="status">{t.none(query.trim())}</p>
  {:else if found.length > 0}
    <ul class="list" aria-label={t.resultsLabel}>
      {#each found as r (r.id)}
        <li>
          <button type="button" class="option" disabled={busy} onmousedown={(ev) => ev.preventDefault()} onclick={() => pick(r)}>
            <TicketTypeIcon type={r.type} />
            <TicketKey ticketKey={r.key} />
            <span class="title">{r.title}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  {#if busy}<p class="msg" role="status">{t.adding}</p>{/if}
  {#if message}<p class="msg error" role="alert">{message}</p>{/if}
  <div><Button size="mini" variant="ghost" onclick={onclose}>{t.cancel}</Button></div>
</div>

<style>
  .picker {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    padding: var(--s-3);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    background: var(--surface);
  }

  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  li + li {
    border-top: 1px solid var(--line);
  }

  .option {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    width: 100%;
    min-height: var(--btn-h);
    padding: var(--s-1) var(--s-2);
    border: 0;
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-size: var(--t-ui);
    text-align: left;
    cursor: pointer;
  }

  .option:hover:not(:disabled) {
    background: var(--hover);
  }

  .option:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: -2px;
  }

  .title {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .msg {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .msg.error {
    color: var(--del-ink);
  }

  @media (pointer: coarse) {
    .option {
      min-height: var(--touch-target);
    }
  }
</style>
