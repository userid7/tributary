<script>
  import Input from '../ui/Input.svelte'
  import Button from '../ui/Button.svelte'
  import TicketKey from './TicketKey.svelte'
  import { fields as f, pickers as t } from '../app/strings/ticketView.js'

  // Finds an epic of the space by key or title (DESIGN 5.25). `epics` are list rows, `status` is
  // loading, ready or error. Enter picks the first match; a click picks any; Remove from epic clears.
  // `onpick(key | null)` does the save.
  let { epics = [], status = 'ready', current = '', onpick, onretry = undefined } = $props()

  let query = $state('')
  let matches = $derived.by(() => {
    const q = query.trim().toLowerCase()
    return epics.filter((e) => !q || e.key.toLowerCase().includes(q) || e.title.toLowerCase().includes(q)).slice(0, 8)
  })

  function keydown(e) {
    if (e.key !== 'Enter') return
    e.preventDefault()
    e.stopPropagation()
    if (matches[0]) onpick(matches[0].key)
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="picker" onkeydown={keydown}>
  <Input label={t.findEpic} hint={t.epicHint} bind:value={query} autocomplete="off" />
  {#if status === 'loading'}
    <p class="msg" role="status">{t.epicsLoading}</p>
  {:else if status === 'error'}
    <p class="msg error" role="alert">{t.epicsError}</p>
    {#if onretry}<Button size="mini" variant="ghost" onclick={onretry}>{t.retry}</Button>{/if}
  {:else if epics.length === 0}
    <p class="msg" role="status">{t.epicsNone}</p>
  {:else if matches.length === 0}
    <p class="msg" role="status">{t.epicsNoMatch(query.trim())}</p>
  {:else}
    <ul class="list" aria-label={f.epic}>
      {#each matches as e (e.id)}
        <li>
          <button type="button" class="option" aria-current={e.key === current ? 'true' : undefined} onmousedown={(ev) => ev.preventDefault()} onclick={() => onpick(e.key)}>
            <TicketKey ticketKey={e.key} />
            <span class="title">{e.title}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  {#if current}<div><Button size="mini" variant="ghost" onclick={() => onpick(null)}>{t.removeEpic}</Button></div>{/if}
</div>

<style>
  .picker {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    background: var(--surface);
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

  .option:hover {
    background: var(--hover);
  }

  .option[aria-current='true'] {
    background: var(--sel-bg);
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
