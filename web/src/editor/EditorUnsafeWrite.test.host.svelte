<script>
  import Editor from './Editor.svelte'
  import { toolbar } from '../app/strings/editor.js'

  // `fire` runs while a block runs, the way a focused editor's blur does when a Svelte block removes it.
  let { fire, mentions } = $props()
  let go = $state(false)
  export const start = () => (go = true)
</script>

<Editor markdown="hello" labels={toolbar} {mentions} />
{#if go && fire()}<p>fired</p>{/if}
