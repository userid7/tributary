<script>
  import { tick } from 'svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Input from '../ui/Input.svelte'
  import Textarea from '../ui/Textarea.svelte'
  import Button from '../ui/Button.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import { sprintDialog as t } from '../app/strings/sprints.js'
  import { localDay } from '../app/board.js'

  // Create, edit or start a sprint (DESIGN 5.25). `mode` is "create", "edit" or "start"; starting needs
  // both dates. `onsubmit({ name, goal, starts_on, ends_on })` answers { ok, status?, message? }: a 422's
  // message is the server's reason (a name in use, another sprint running) and is shown in the dialog.
  // A new or started sprint with no dates opens as two weeks from today, in the user's local time; both stay editable.
  let { open = $bindable(false), mode = 'create', sprint = null, onsubmit } = $props()

  let name = $state('')
  let goal = $state('')
  let starts = $state('')
  let ends = $state('')
  let nameError = $state(undefined)
  let datesError = $state(undefined)
  let alert = $state(undefined)
  let busy = $state(false)
  let formEl = $state(null)

  $effect(() => {
    if (open) {
      name = sprint?.name ?? ''
      goal = sprint?.goal ?? ''
      starts = sprint?.starts_on ?? (mode === 'edit' ? '' : localDay())
      ends = sprint?.ends_on ?? (mode === 'edit' ? '' : localDay(14))
    } else {
      nameError = datesError = alert = undefined
      busy = false
    }
  })

  let title = $derived(mode === 'create' ? t.createTitle : mode === 'edit' ? t.editTitle(sprint?.name ?? '') : t.startTitle(sprint?.name ?? ''))
  let label = $derived(mode === 'create' ? t.create : mode === 'edit' ? t.save : t.start(sprint?.name ?? ''))

  async function submit(event) {
    event.preventDefault()
    if (busy) return
    alert = undefined
    const n = name.trim()
    nameError = !n ? t.nameMissing : n.length > 80 ? t.nameLong : undefined
    datesError = mode === 'start' && (!starts || !ends) ? t.datesMissing : starts && ends && ends < starts ? t.endBeforeStart : undefined
    if (nameError || datesError) {
      await tick()
      formEl?.querySelector('[aria-invalid="true"]')?.focus()
      return
    }
    busy = true
    const res = await onsubmit({ name: n, goal: goal.trim(), starts_on: starts || null, ends_on: ends || null })
    busy = false
    if (res.ok) {
      open = false
    } else if (res.status === 422) {
      alert = { title: mode === 'start' ? t.startFailTitle : t.failTitle, message: res.message }
    } else {
      alert = { title: mode === 'start' ? t.startFailTitle : t.failTitle, message: t.fail }
    }
  }
</script>

<Dialog bind:open {title} closeLabel={t.close}>
  <form class="form" bind:this={formEl} onsubmit={submit} novalidate>
    {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
    {#if mode === 'start'}<p class="hint">{t.startHint}</p>{/if}
    <Input label={t.name} name="name" autocomplete="off" bind:value={name} error={nameError} />
    <Textarea label={t.goal} name="goal" rows={2} bind:value={goal} />
    <div class="dates">
      <Input label={t.starts} name="starts_on" type="date" bind:value={starts} error={datesError} />
      <Input label={t.ends} name="ends_on" type="date" bind:value={ends} />
    </div>
    <div class="actions">
      <Button variant="secondary" onclick={() => (open = false)}>{t.cancel}</Button>
      <Button variant="primary" type="submit" loading={busy}>{busy ? t.saving : label}</Button>
    </div>
  </form>
</Dialog>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }

  .hint {
    margin: 0;
    color: var(--ink-muted);
    font-size: var(--t-ui);
  }

  .dates {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-3);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--s-2);
  }
</style>
