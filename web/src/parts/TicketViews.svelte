<script>
  import BoardView from './BoardView.svelte'
  import BacklogView from './BacklogView.svelte'
  import SprintReportView from './SprintReportView.svelte'
  import { route } from '../app/router.svelte.js'

  // Picks the view from the path (the same props go to each): one chunk holds all three.
  let { spaceKey, space, statuses, sprints = $bindable([]), canEdit, sprintId } = $props()

  let which = $derived(route.path.split('/')[4])
</script>

{#if which === 'backlog'}
  <BacklogView {spaceKey} {statuses} bind:sprints {canEdit} />
{:else if which === 'sprints'}
  <SprintReportView {spaceKey} bind:sprints {canEdit} {sprintId} />
{:else}
  <BoardView {spaceKey} {space} {statuses} bind:sprints {canEdit} />
{/if}
