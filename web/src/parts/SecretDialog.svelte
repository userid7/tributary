<script>
  import Dialog from '../ui/Dialog.svelte'
  import Button from '../ui/Button.svelte'
  import SecretReveal from './SecretReveal.svelte'
  import { secret as t } from '../app/strings/signin.js'

  // What User detail shows once, after Reset password (`kind` "password": a temporary password) or
  // Make a sign-in link (`kind` "link"). `person` is the user it is for, `value` the secret.
  let { open = $bindable(false), kind, person, value } = $props()

  let s = $derived(t[kind])
</script>

<Dialog bind:open title={s.title} closeLabel={t.close}>
  {#if value && person}
    <p class="summary">{s.summary(person.display_name, person.username)}</p>
    <SecretReveal label={s.label} {value} copyLabel={s.copy} copiedLabel={t.copied} notice={s.notice} />
  {/if}
  {#snippet footer()}
    <Button variant="primary" onclick={() => (open = false)}>{t.done}</Button>
  {/snippet}
</Dialog>

<style>
  .summary {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink);
  }
</style>
