<script>
  import Button from '../ui/Button.svelte'
  import PeoplePicker from './PeoplePicker.svelte'
  import { refocus } from '../app/focus.js'
  import { groupAdd as t } from '../app/strings/people.js'

  // The add-a-member form of Group detail, its own part so the screen loads it after its first paint.
  // `onadd(username)` answers { ok, message? }; a message shows under the field.
  let { onadd } = $props()

  let username = $state('')
  let error = $state(undefined)
  let adding = $state(false)

  async function submit(event) {
    event.preventDefault()
    if (adding) return
    const u = username.trim()
    error = u ? undefined : t.missing
    if (error) return
    adding = true
    const form = event.target
    const res = await onadd(u)
    adding = false
    if (res.ok) username = ''
    else error = res.message
    refocus(() => form.querySelector('input'))
  }
</script>

<form class="form" onsubmit={submit} novalidate>
  <h3 class="title">{t.heading}</h3>
  <div class="fields">
    <PeoplePicker label={t.username} hint={t.hint} name="member-username" bind:value={username} {error} />
    <Button type="submit" variant="primary" loading={adding}>
      {adding ? t.adding : t.add}
    </Button>
  </div>
</form>

<style>
  .form {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--s-3);
  }

  .title {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
  }

  .fields {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--s-3);
  }
</style>
