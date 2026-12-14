<script>
  import Toolbar from './Toolbar.svelte'
  import ToolbarButton from './ToolbarButton.svelte'

  let { onaction = undefined } = $props()
  let bold = $state(false)
  let italic = $state(true)
</script>

<Toolbar label="Formatting">
  <ToolbarButton
    label="Bold"
    icon="pencil"
    pressed={bold}
    onclick={() => {
      bold = !bold
      onaction?.('bold')
    }}
  />
  <ToolbarButton label="Disabled action" icon="trash" disabled />
  <ToolbarButton
    label="Italic"
    pressed={italic}
    onclick={() => {
      italic = !italic
      onaction?.('italic')
    }}
  >
    I
  </ToolbarButton>
  <ToolbarButton
    label="Insert link"
    icon="paperclip"
    onclick={() => onaction?.('link')}
  />
</Toolbar>
