<script>
  import ConfirmDialog from '../ui/ConfirmDialog.svelte'
  import { leave as t } from '../app/strings/drafts.js'

  // "Leave without saving?" (DESIGN 5.6). Mounted by app/leave.js when a navigation or a Cancel
  // meets unsaved text. Escape, Close and Keep editing all answer `onstay`; Leave answers `onleave`.
  let { onleave, onstay } = $props()

  let open = $state(true)
  let left = false

  $effect(() => {
    if (!open && !left) onstay()
  })
</script>

<ConfirmDialog
  bind:open
  title={t.title}
  message={t.body}
  confirmLabel={t.leave}
  cancelLabel={t.keep}
  onConfirm={() => {
    left = true
    onleave()
  }}
/>
