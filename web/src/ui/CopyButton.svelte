<script>
  import { onDestroy } from 'svelte'
  import Button from './Button.svelte'

  let {
    text,
    label = 'Copy',
    copiedLabel = 'Copied',
    variant = 'ghost',
    size = 'default',
    disabled = false,
    oncopy = undefined,
    ...rest
  } = $props()

  let copied = $state(false)
  let timer = null

  async function handleClick() {
    if (disabled) return
    if (typeof navigator === 'undefined' || !navigator.clipboard?.writeText) return

    try {
      await navigator.clipboard.writeText(text)
      copied = true
      oncopy?.(text)
      clearTimeout(timer)
      timer = setTimeout(() => {
        copied = false
        timer = null
      }, 1500)
    } catch {
      copied = false
    }
  }

  onDestroy(() => {
    clearTimeout(timer)
  })
</script>

<span class="copy-wrap">
  <Button {...rest} {variant} {size} {disabled} onclick={handleClick}>
    {copied ? copiedLabel : label}
  </Button>
  <span class="sr-only" aria-live="polite">{copied ? copiedLabel : ''}</span>
</span>

<style>
  .copy-wrap {
    display: inline-flex;
    align-items: center;
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }
</style>
