<script>
  import Select from '../ui/Select.svelte'
  import Button from '../ui/Button.svelte'
  import { pickers as t } from '../app/strings/ticketView.js'

  // Puts a ticket in a planned or active sprint, or takes it out (DESIGN 5.25). `sprints` are the
  // sprint rows; `current` is the ticket's own { id, name } so a closed sprint it already sits in
  // still reads. The server decides whether the pick is allowed and its reason shows under the row.
  let { sprints = [], status = 'ready', current = null, label = t.sprint, onpick, onretry = undefined } = $props()

  let options = $derived([
    { value: '', label: t.noSprint },
    ...sprints.map((s) => ({ value: String(s.id), label: t.sprintOption(s.name, s.state) })),
    ...(current && !sprints.some((s) => s.id === current.id) ? [{ value: String(current.id), label: current.name }] : []),
  ])
</script>

{#if status === 'loading'}
  <p class="msg" role="status">{t.sprintsLoading}</p>
{:else if status === 'error'}
  <p class="msg error" role="alert">{t.sprintsError}</p>
  {#if onretry}<Button size="mini" variant="ghost" onclick={onretry}>{t.retry}</Button>{/if}
{:else}
  <Select {label} {options} value={current ? String(current.id) : ''} onchange={(e) => onpick(e.currentTarget.value ? Number(e.currentTarget.value) : null)} />
{/if}

<style>
  .msg {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .msg.error {
    color: var(--del-ink);
  }
</style>
