<script>
  import Dialog from '../ui/Dialog.svelte'
  import Button from '../ui/Button.svelte'
  import ChoiceGroup from '../ui/ChoiceGroup.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { complete as t } from '../app/strings/sprints.js'

  // Complete sprint (DESIGN 5.25): the counts, where the unfinished tickets go (the backlog or a planned
  // sprint) and the confirm button. `totals` is { tickets, done_tickets }; `planned` the planned sprints;
  // `oncomplete(moveTo)` answers { ok, status?, message? } with moveTo "backlog" or a sprint id as text.
  let { open = $bindable(false), sprint, totals, planned = [], oncomplete } = $props()

  let moveTo = $state('backlog')
  let busy = $state(false)
  let alert = $state(undefined)
  let unfinished = $derived(totals.tickets - totals.done_tickets)
  let options = $derived([{ value: 'backlog', label: t.backlog }, ...planned.map((s) => ({ value: String(s.id), label: s.name }))])

  $effect(() => {
    if (!open) {
      moveTo = 'backlog'
      busy = false
      alert = undefined
    }
  })

  async function confirm() {
    if (busy) return
    alert = undefined
    busy = true
    // Read before the call: the sprint is no longer the running one once it answers.
    const done = t.done(sprint.name, unfinished, options.find((o) => o.value === moveTo).label)
    const res = await oncomplete(moveTo)
    busy = false
    if (res.ok) return pushToast({ message: done, duration: 5000 })
    alert = res.status === 422 ? { title: t.failTitle, message: res.message } : { title: t.failTitle, message: t.fail }
  }
</script>

<Dialog bind:open title={t.title(sprint.name)} closeLabel={t.close}>
  <div class="body">
    {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
    {#if unfinished > 0}
      <p class="counts">{t.counts(totals.done_tickets, unfinished)}</p>
      <ChoiceGroup label={t.moveTo(unfinished)} {options} bind:value={moveTo} />
    {:else}
      <p class="counts">{t.allDone(totals.tickets)}</p>
    {/if}
  </div>
  {#snippet footer()}
    <Button variant="secondary" onclick={() => (open = false)}>{t.cancel}</Button>
    <Button variant="primary" loading={busy} onclick={confirm}>{busy ? t.working : t.confirm(sprint.name)}</Button>
  {/snippet}
</Dialog>

<style>
  .body {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }

  .counts {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }
</style>
