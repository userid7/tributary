<script>
  import { tick } from 'svelte'
  import Icon from '../ui/Icon.svelte'
  import { quick as t } from '../app/strings/quickCreate.js'
  import { typeName } from '../app/strings/tickets.js'

  // The Create ticket row (DESIGN 5.25): a row that turns into a title field with a type select.
  // Enter creates the ticket and keeps the field for the next one; Escape, or leaving the field empty, closes it.
  // `where` names the box or column ("Sprint 14"); `onsubmit({ title, type })` answers { ok, message? }.
  let { where, onsubmit, types = ['task', 'story', 'bug'], open = $bindable(false), title = $bindable('') } = $props()

  const uid = $props.id()
  let type = $state('task')
  let error = $state('')
  let busy = false
  let form = $state(null)
  let input = $state(null)
  let opener = $state(null)

  async function show() {
    open = true
    await tick()
    input?.focus()
  }

  async function hide() {
    open = false
    title = error = ''
    await tick()
    opener?.focus()
  }

  async function submit(event) {
    event.preventDefault()
    const text = title.trim()
    if (!text || busy) return
    busy = true
    error = ''
    const res = await onsubmit({ title: text, type })
    busy = false
    if (res.ok) {
      title = ''
      input?.focus()
    } else {
      error = res.message || t.fail
    }
  }

  const onkeydown = (event) => {
    if (event.key !== 'Escape') return
    event.preventDefault()
    event.stopPropagation()
    hide()
  }

  // Focus moving out of the row with nothing typed closes it; typed text keeps it open.
  function onfocusout(event) {
    if (!title.trim() && !form?.contains(event.relatedTarget)) {
      open = false
      error = ''
    }
  }
</script>

{#if open}
  <form class="row" bind:this={form} onsubmit={submit} {onkeydown} {onfocusout} novalidate>
    <div class="line">
      <label class="sr" for={`${uid}-title`}>{t.inputLabel(where)}</label>
      <input
        id={`${uid}-title`}
        class="title"
        bind:this={input}
        bind:value={title}
        placeholder={t.placeholder}
        autocomplete="off"
        aria-invalid={error ? 'true' : undefined}
        aria-describedby={error ? `${uid}-error` : undefined}
      />
      <label class="sr" for={`${uid}-type`}>{t.typeLabel}</label>
      <select id={`${uid}-type`} class="type" value={type} onchange={(e) => (type = e.currentTarget.value)}>
        {#each types as value (value)}<option {value}>{typeName(value)}</option>{/each}
      </select>
    </div>
    {#if error}<p class="error" id={`${uid}-error`} role="alert">{error}</p>{/if}
  </form>
{:else}
  <button type="button" class="open" bind:this={opener} onclick={show}>
    <Icon name="plus" size={14} />{t.open}
  </button>
{/if}

<style>
  .open {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    width: 100%;
    min-height: var(--btn-h);
    padding: 0 var(--s-3);
    border: 0;
    border-radius: var(--r-2);
    background: transparent;
    color: var(--ink-muted);
    font: inherit;
    font-size: var(--t-ui);
    text-align: left;
    cursor: pointer;
  }

  .open:hover {
    background: var(--hover);
    color: var(--ink);
  }

  .open:focus-visible,
  .title:focus-visible,
  .type:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .row {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    padding: var(--s-1) var(--s-2);
  }

  .line {
    display: flex;
    gap: var(--s-2);
  }

  .title,
  .type {
    height: var(--btn-h);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-2);
    background: var(--surface);
    color: var(--ink);
    font: inherit;
    font-size: var(--t-ui);
  }

  .title {
    flex: 1;
    min-width: 0;
    padding: 0 var(--s-3);
  }

  .title::placeholder {
    color: var(--ink-muted);
  }

  .type {
    flex-shrink: 0;
    padding: 0 var(--s-2);
  }

  .error {
    margin: 0;
    color: var(--del-ink);
    font-size: var(--t-small);
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  @media (pointer: coarse) {
    .open,
    .title,
    .type {
      min-height: var(--touch-target);
    }
  }
</style>
