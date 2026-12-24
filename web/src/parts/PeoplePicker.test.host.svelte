<script>
  import PeoplePicker from './PeoplePicker.svelte'

  let { search, onsubmit } = $props()
  let value = $state('')
</script>

<form {onsubmit}>
  <PeoplePicker label="Username" bind:value {search} />
</form>
