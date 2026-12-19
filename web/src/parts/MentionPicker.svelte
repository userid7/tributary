<script>
  import Suggestions from '../ui/Suggestions.svelte'
  import { comments as t } from '../app/strings/comments.js'

  // The people list under a comment box or the editor (DESIGN 5.24). `people` holds
  // { username, display_name, can_see }; the server already puts people who can see the space
  // first, and the rest go under "Can't see <space>". `active` indexes the rows in that order.
  let {
    id,
    query = '',
    people = [],
    status = 'ready',
    active = 0,
    spaceName = '',
    onpick = undefined,
  } = $props()

  let options = $derived(
    people.map((p) => ({
      id: p.username,
      label: p.display_name,
      detail: `@${p.username}`,
      note: p.can_see ? undefined : t.picker.cantSeeNote,
      group: p.can_see ? '' : t.picker.cantSee(spaceName),
      person: p,
    })),
  )
</script>

<Suggestions
  {id}
  label={t.picker.label}
  {options}
  {active}
  {status}
  loadingText={t.picker.finding}
  emptyText={t.picker.none(query)}
  errorText={t.picker.error}
  onpick={(option) => onpick?.(option.person)}
/>
