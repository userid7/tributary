// One list from three sources (SPEC 17.8): field events, page versions and comments, newest first.
import { activity as t } from './strings/ticketView.js'
import { activity as linkText } from './strings/ticketLinks.js'
import { priorities } from './strings/tickets.js'
import { showValue } from './ticketFieldValues.js'
import { namePeople } from './mentions.js'

const sentence = (e, names) => {
  if (e.field === 'link') return e.new ? linkText.linkAdded(e.new) : linkText.linkRemoved(e.old)
  const name = t.fieldNames[e.field] ?? e.field
  // Stored values read as they are shown everywhere else: a priority's name, a date, a person's name.
  const show = { priority: (v) => priorities[v] ?? v, due: (v) => showValue('date', v), assignee: (v) => (v && names[v]) || v }
  const shown = show[e.field] ?? ((v) => v)
  return t.changed(name, shown(e.old), shown(e.new))
}

/**
 * Username to display name for the assignee events: from the people already on screen, then the
 * people lookup for the rest (an unknown one keeps the username).
 */
export async function namesFor(spaceKey, events, known = [], have = {}) {
  const names = { ...have }
  for (const p of [...known, ...events.map((e) => e.actor)]) if (p) names[p.username] = p.display_name
  const missing = new Set(events.filter((e) => e.field === 'assignee').flatMap((e) => [e.old, e.new]))
  for (const p of await namePeople(spaceKey, [...missing].filter((u) => u && !names[u]))) names[p.username] = p.display_name
  return names
}

// The summary the server writes for a restore ("Restored from version 1").
const restoredFrom = (v) => /^Restored from version (\d+)$/.exec(v.summary ?? '')?.[1]

/**
 * events: `events` of the ticket JSON. versions: `versions` of GET .../versions. comments: the
 * threads of GET .../comments. Missing sources (still loading or failed) are just left out.
 * Every item: { id, kind, at, who, via, text, href? }.
 */
export function mergeActivity({ events = [], versions = [], comments = [], pagePath = '', names = {} }) {
  const items = []
  for (const e of events)
    items.push({ id: `e${e.id}`, kind: 'event', at: e.at, who: e.actor?.display_name ?? t.someone, via: e.via, text: sentence(e, names) })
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
