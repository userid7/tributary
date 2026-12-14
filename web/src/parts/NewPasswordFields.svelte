<script>
  import Input from '../ui/Input.svelte'
  import { fields as t } from '../app/strings/account.js'

  // The new password, entered twice. Errors come from the screen's own check.
  let {
    password = $bindable(''),
    confirm = $bindable(''),
    passwordError = undefined,
    confirmError = undefined,
    large = false,
  } = $props()
</script>

<Input
  {large}
  label={t.newPassword}
  name="new-password"
  type="password"
  autocomplete="new-password"
  hint={t.hint}
  bind:value={password}
  error={passwordError}
/>
<Input
  {large}
  label={t.confirm}
  name="confirm-password"
  type="password"
  autocomplete="new-password"
  bind:value={confirm}
  error={confirmError}
/>
