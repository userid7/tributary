<script>
  import StatusPicker from './StatusPicker.svelte'
  import StatusLozenge from './StatusLozenge.svelte'
  import { fields as t } from '../app/strings/ticketView.js'

  // The ticket's status (DESIGN 5.25): the picker for editors, a plain lozenge otherwise. The field panel
  // holds it on a wide screen, the action row under the title under 1024 px (7.1 P3).
  let { ticket, statuses = [], canEdit = false, onpatch } = $props()

  let pending = $state(null) // the status chosen and still saving
  let error = $state('')

  async function pick(id) {
    error = ''
    pending = statuses.find((s) => s.id === id)
    const res = await onpatch({ status_id: id })
    pending = null
    if (!res.ok) error = res.message
  }
</script>

<div class="status">
  {#if canEdit && statuses.length}
    <StatusPicker status={ticket.status} {statuses} pending={pending ?? undefined} onpick={pick} />
    {#if pending}<span class="saving" role="status">{t.saving}</span>{/if}
  {:else}
    <StatusLozenge name={ticket.status.name} category={ticket.status.category} />
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  .status {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }

  .saving {
    color: var(--ink-muted);
    font-size: var(--t-small);
  }

  .error {
    flex-basis: 100%;
    margin: 0;
    color: var(--del-ink);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
  }
</style>
