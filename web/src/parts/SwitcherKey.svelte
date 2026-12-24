<script>
  // Ctrl+K or Cmd+K opens the quick switcher once signed in. It comes with the header's late pieces (headerLazy.js),
  // so no first load carries the listener.
  import { session } from '../app/session.svelte.js'

  let open = $state(false)
  let QuickSwitcher = $state(null)

  function onkeydown(e) {
    if (session.status !== 'in' || !(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey || e.key.toLowerCase() !== 'k') return
    e.preventDefault()
    if (!open && document.querySelector('[role="dialog"][aria-modal="true"]')) return
    open = !open
    if (open && !QuickSwitcher) import('./QuickSwitcher.svelte').then((m) => (QuickSwitcher = m.default), () => {})
  }
</script>

<svelte:window {onkeydown} />
{#if QuickSwitcher}<QuickSwitcher bind:open />{/if}
