<script>
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import WatchButton from './WatchButton.svelte'

  // The page view's Watch and Attach file buttons. Page imports this alongside its data fetch, so it is
  // there when the title row renders and the Page first load stays in budget (FRONTEND rule 11).
  let { page, spaceKey, canEdit, watchLabel, watchingLabel, attachLabel, onwatch, onattach, onfiles } = $props()
  let busy = $state(false)
  let input = $state(null)

  async function toggle() {
    if (busy) return
    busy = true
    const { setWatch } = await import('../app/watch.js')
    const url = `/api/spaces/${encodeURIComponent(spaceKey)}/pages/${page.id}/watch`
    const next = await setWatch(url, !page.watching, page.watchers)
    if (next) onwatch(next)
    busy = false
  }

  function pick(event) {
    const files = Array.from(event.currentTarget.files ?? [])
    event.currentTarget.value = ''
    if (files.length > 0) onfiles(files)
  }
</script>

<WatchButton watching={Boolean(page.watching)} {busy} label={watchLabel} onLabel={watchingLabel} ontoggle={toggle} />
{#if canEdit}
  <Button
    variant="ghost"
    onclick={() => {
      onattach()
      input?.click()
    }}
  >
    <Icon name="paperclip" />
    {attachLabel}
  </Button>
  <input bind:this={input} type="file" multiple class="sr-file" onchange={pick} aria-hidden="true" tabindex="-1" />
{/if}

<style>
  .sr-file {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
