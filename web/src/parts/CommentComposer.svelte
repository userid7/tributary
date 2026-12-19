<script>
  import { onMount } from 'svelte'
  import Avatar from '../ui/Avatar.svelte'
  import Button from '../ui/Button.svelte'
  import Textarea from '../ui/Textarea.svelte'
  import { comments as t } from '../app/strings/comments.js'

  // The comment box: top level and reply boxes (DESIGN 5.24). `onpost(markdown)` answers
  // { ok, message? }; on ok the box empties, otherwise the text stays and `message` (or the
  // default) shows under the button.
  let {
    label,
    value = $bindable(''),
    me = undefined,
    postLabel = t.post,
    cancelLabel = undefined,
    hint = t.hintViewer,
    autofocus = false,
    onpost = undefined,
    oncancel = undefined,
  } = $props()

  let busy = $state(false)
  let emptyError = $state('')
  let failed = $state('')
  let element = $state(undefined)

  onMount(() => {
    if (autofocus) {
      element?.focus()
      element?.setSelectionRange(element.value.length, element.value.length)
    }
  })

  async function post() {
    if (busy) return
    failed = ''
    if (!value.trim()) {
      emptyError = t.emptyError
      return
    }
    emptyError = ''
    busy = true
    const res = await onpost?.(value)
    busy = false
    if (res?.ok) value = ''
    else failed = res?.message || t.postFailed
  }

  function onkeydown(event) {
    if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
      event.preventDefault()
      post()
    }
  }
</script>

<div class="composer">
  <Avatar name={me?.display_name ?? ''} size={30} decorative />
  <div class="col">
    <Textarea
      {label}
      bind:value
      bind:element
      {hint}
      error={emptyError || undefined}
      readonly={busy}
      oninput={() => (emptyError = '')}
      {onkeydown}
    />
    <div class="actions">
      <Button variant="secondary" loading={busy} onclick={post}>{busy ? t.posting : postLabel}</Button>
      {#if cancelLabel}
        <Button variant="ghost" disabled={busy} onclick={() => oncancel?.()}>{cancelLabel}</Button>
      {/if}
    </div>
    {#if failed}<p class="failed" role="alert">{failed}</p>{/if}
  </div>
</div>

<style>
  .composer {
    display: flex;
    gap: var(--s-3);
  }

  .col {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }

  .failed {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--del-ink);
  }
</style>
