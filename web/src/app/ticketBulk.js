import { api } from './api.js'

// What a bulk edit changes and how to take it back (SPEC 17.6e). `field` is the row field read for Undo.
export const FIELDS = {
  status: { key: 'status_id', before: (r) => r.status.id },
  assignee: { key: 'assignee', before: (r) => r.assignee?.username ?? null },
  sprint: { key: 'sprint_id', before: (r) => r.sprint ?? null },
  priority: { key: 'priority', before: (r) => r.priority },
}

const url = (spaceKey) => `/api/spaces/${encodeURIComponent(spaceKey)}/tickets/bulk`

export const bulkSet = (spaceKey, rows, field, value, extra) => api.post(url(spaceKey), { numbers: rows.map((r) => r.number), set: { [FIELDS[field].key]: value }, ...extra })
export const bulkTrash = (spaceKey, rows) => api.post(url(spaceKey), { numbers: rows.map((r) => r.number), trash: true })

// Undo sends the earlier value back, one call per distinct earlier value (the server applies one value a call).
export async function bulkUndo(spaceKey, rows, field) {
  const groups = new Map()
  for (const r of rows) {
    const v = FIELDS[field].before(r)
    groups.set(v, [...(groups.get(v) ?? []), r])
  }
  for (const [value, group] of groups) {
    // A status change sends each card back to the place it had, not to the bottom of the column.
    const extra = field === 'status' ? { ranks: Object.fromEntries(group.map((r) => [r.number, r.rank])) } : undefined
    const res = await bulkSet(spaceKey, group, field, value, extra)
    if (!res.ok) return false
  }
  return true
}
