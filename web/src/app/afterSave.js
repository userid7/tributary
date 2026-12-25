import { go } from './router.svelte.js'
import { pushToast } from '../ui/toast.svelte.js'
import { actions as t } from './strings/pageActions.js'

// What happens after Create page and Save page (DESIGN 5.6). Loaded at that moment, so it is in no first load.
export const created = (title) => pushToast({ message: t.created(title) })

// Says which version was saved, then goes to `href`. When someone mentioned cannot see the space, it stays and
// answers what the editor needs to say so.
export async function afterSave(key, href, { page, mentions_without_access: usernames = [] }) {
  pushToast({ message: t.saved(page.version) })
  if (!usernames.length) return go(href)
  const [{ default: WarningPart }, { namePeople, spaceNameOf }, { comments: text }] = await Promise.all([
    import('../parts/MentionWarning.svelte'),
    import('./mentions.js'),
    import('./strings/comments.js'),
  ])
  const [people, spaceName] = await Promise.all([namePeople(key, usernames), spaceNameOf(key)])
  return { href, people, spaceName, WarningPart, text }
}
