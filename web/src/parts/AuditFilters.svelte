<script>
  import Button from '../ui/Button.svelte'
  import Input from '../ui/Input.svelte'
  import Select from '../ui/Select.svelte'
  import { filters as t } from '../app/strings/audit.js'

  let {
    action = $bindable(''),
    actor = $bindable(''),
    space = $bindable(''),
    from = $bindable(''),
    to = $bindable(''),
    spaces = [],
    showSpace = true,
    hasFilters = false,
    onchange = undefined,
    oninput = undefined,
    onclear = undefined,
  } = $props()

  let spaceOptions = $derived([
    { value: '', label: t.allSpaces },
    ...spaces.map((s) => ({ value: s.key, label: `${s.name} (${s.key})` })),
  ])

  function handleActionChange(e) {
    action = e.currentTarget.value
    onchange?.()
  }

  function handleSpaceChange(e) {
    space = e.currentTarget.value
    onchange?.()
  }

  function handleFromChange(e) {
    from = e.currentTarget.value
    onchange?.()
  }

  function handleToChange(e) {
    to = e.currentTarget.value
    onchange?.()
  }
</script>

<div class="filters">
  <div class="field-event">
    <Select
      label={t.event}
      name="audit-action"
      options={t.actionOptions}
      value={action}
      onchange={handleActionChange}
    />
  </div>

  <div class="field-actor">
    <Input
      label={t.actor}
      name="audit-actor"
      type="search"
      placeholder={t.actorPlaceholder}
      bind:value={actor}
      {oninput}
    />
  </div>

  {#if showSpace}
    <div class="field-space">
      <Select
        label={t.space}
        name="audit-space"
        options={spaceOptions}
        value={space}
        onchange={handleSpaceChange}
      />
    </div>
  {/if}

  <div class="field-date">
    <Input
      label={t.from}
      name="audit-from"
      type="date"
      bind:value={from}
      onchange={handleFromChange}
    />
  </div>

  <div class="field-date">
    <Input
      label={t.to}
      name="audit-to"
      type="date"
      bind:value={to}
      onchange={handleToChange}
    />
  </div>

  {#if hasFilters}
    <div class="clear">
      <Button variant="ghost" onclick={onclear}>{t.clear}</Button>
    </div>
  {/if}
</div>

<style>
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-3);
    align-items: flex-end;
  }

  .field-event {
    flex: 1 1 210px;
  }

  .field-actor {
    flex: 1 1 170px;
  }

  .field-space {
    flex: 1 1 180px;
  }

  .field-date {
    flex: 0 1 155px;
  }

  .clear {
    display: flex;
    align-items: flex-end;
  }

  /* In the phone's Filters sheet the fields stack. */
  @media (max-width: 799px) {
    .filters {
      flex-direction: column;
      align-items: stretch;
    }

    .field-event,
    .field-actor,
    .field-space,
    .field-date {
      flex: none;
    }
  }
</style>
