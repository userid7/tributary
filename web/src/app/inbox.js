import { api } from './api.js'
import { dayBucket } from './time.js'
import { refreshUnread } from './notifications.svelte.js'
import { inbox as t } from './strings/inbox.js'

export const pagePath = (n) => `/s/${encodeURIComponent(n.page.space_key)}/p/${n.page.id}-${n.page.slug}`

// Versions a row compares: a collapsed edit covers from_version to version, a single save or a page mention
// compares the version with the one before it. `null` when there is nothing to compare (version 1).
export function compareRange(n) {
  if (n.version == null || n.comment_id != null) return null
  const from = n.edit_count > 1 && n.from_version != null ? n.from_version : n.version - 1
  return from >= 1 ? { from, to: n.version } : null
}

// Comments open at their anchor; edits and page mentions open the version diff (DESIGN 5.24).
export function rowHref(n) {
  if (n.comment_id != null) return `${pagePath(n)}#comment-${n.comment_id}`
  const range = compareRange(n)
  if (range) return `${pagePath(n)}/diff?from=${range.from}&to=${range.to}`
  return n.version != null ? `${pagePath(n)}/diff?to=${n.version}` : pagePath(n)
}

export function groupByDay(items, nowSec) {
  const out = []
  for (const n of items) {
    const b = dayBucket(n.created_at, nowSec)
    const label = b.kind === 'today' ? t.today : b.kind === 'yesterday' ? t.yesterday : b.label
    const last = out[out.length - 1]
    if (last && last.key === b.key) last.items.push(n)
    else out.push({ key: b.key, label, items: [n] })
  }
  return out
}

// Marks rows read on the server and refreshes the bell. `ids` is a list, or 'all'.
export async function markRead(ids) {
  const res = await api.post('/api/me/notifications/read', ids === 'all' ? { all: true } : { ids })
  if (res.ok) refreshUnread()
  return res
}
