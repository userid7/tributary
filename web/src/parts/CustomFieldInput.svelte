<script>
  import Input from '../ui/Input.svelte'
  import Select from '../ui/Select.svelte'
  import Button from '../ui/Button.svelte'
  import AssigneePicker from './AssigneePicker.svelte'
  import { value as t } from '../app/strings/ticketFields.js'

  // The editor of one custom field by kind: text, number and date are inputs, a select is a menu, a
  // user is the people lookup. `value` is the draft text. A select and a user have nothing to confirm,
  // so `onpick(text)` (when given) saves at once; without it they only change `value` (the create dialog).
  let { field, value = $bindable(''), error = undefined, spaceKey, me = undefined, onpick = undefined } = $props()

  let options = $derived([{ value: '', label: t.selectNone }, ...field.options.map((o) => ({ value: o, label: o }))])

  function choose(next) {
    value = next
    onpick?.(next)
  }
</script>

{#if field.kind === 'select'}
  <Select label={field.name} {options} {value} {error} onchange={(e) => choose(e.currentTarget.value)} />
{:else if field.kind === 'user'}
  {#if value && !onpick}
    <p class="chosen">
      <span>{field.name}: @{value}</span>
      <Button size="mini" variant="ghost" onclick={() => choose('')}>{t.clear}</Button>
    </p>
  {:else}
    <AssigneePicker {spaceKey} {me} label={field.name} current={Boolean(value)} meLabel={t.assignMe} clearLabel={t.clear} onpick={(u) => choose(u ?? '')} />
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
{:else}
  <Input label={field.name} type={field.kind === 'date' ? 'date' : 'text'} bind:value {error} />
{/if}

<style>
  .chosen {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    margin: 0;
    font-size: var(--t-ui);
    color: var(--ink-muted);
  }

  .error {
    margin: 0;
    font-size: var(--t-small);
    color: var(--del-ink);
  }
</style>
