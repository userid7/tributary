// One list from three sources (SPEC 17.8): field events, page versions and comments, newest first.
import { activity as t } from './strings/ticketView.js'
import { activity as linkText } from './strings/ticketLinks.js'
import { priorities } from './strings/tickets.js'

const sentence = (e) => {
  if (e.field === 'link') return e.new ? linkText.linkAdded(e.new) : linkText.linkRemoved(e.old)
  const name = t.fieldNames[e.field] ?? e.field
  // A priority is stored in lower case and read as it is shown everywhere else.
  const shown = e.field === 'priority' ? (v) => priorities[v] ?? v : (v) => v
  return t.changed(name, shown(e.old), shown(e.new))
}

// The summary the server writes for a restore ("Restored from version 1").
const restoredFrom = (v) => /^Restored from version (\d+)$/.exec(v.summary ?? '')?.[1]

/**
 * events: `events` of the ticket JSON. versions: `versions` of GET .../versions. comments: the
 * threads of GET .../comments. Missing sources (still loading or failed) are just left out.
 * Every item: { id, kind, at, who, via, text, href? }.
 */
export function mergeActivity({ events = [], versions = [], comments = [], pagePath = '' }) {
  const items = []
  for (const e of events)
    items.push({ id: `e${e.id}`, kind: 'event', at: e.at, who: e.actor?.display_name ?? t.someone, via: e.via, text: sentence(e) })
  for (const v of versions)
    items.push({
      id: `v${v.version}`,
      kind: 'version',
      at: v.created_at,
      who: v.author ?? t.someone,
      via: v.via,
      text: v.version === 1 ? t.created : restoredFrom(v) ? t.restored(restoredFrom(v)) : t.edited(v.version),
      href: v.version === 1 ? undefined : `${pagePath}/diff?to=${v.version}`,
    })
  for (const th of comments)
    for (const c of [th, ...(th.replies ?? [])])
      items.push({
        id: `c${c.id}`,
        kind: 'comment',
        at: c.created_at,
        who: c.author?.display_name ?? t.someone,
        via: c.via,
        text: c.deleted ? t.commentedDeleted : t.commented,
        href: c.deleted ? undefined : `#comment-${c.id}`,
      })
  return items.sort((a, b) => b.at - a.at || b.id.localeCompare(a.id))
}
