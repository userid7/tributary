// Turn on tickets from the space home (SPEC 17): the call the Space settings switch makes, then a toast with
// the first key and a way in. Loaded when the button is pressed, so the space home's first load stays small.
import { api } from './api.js'
import { go } from './router.svelte.js'
import { spaceInfo } from './spaceTree.svelte.js'
import { pushToast } from '../ui/toast.svelte.js'
import { turnOn as t } from './strings/spaceTickets.js'

/** Answers { ok } or { ok: false, message }. The sidebar's cached space info gets the Tickets section at once. */
export async function turnOnTickets(key) {
  const enc = encodeURIComponent(key)
  const res = await api.put(`/api/spaces/${enc}/tickets/settings`, { enabled: true })
  if (!res.ok) return { ok: false, message: t.fail }
  const info = spaceInfo(key)
  if (info) info.tickets_enabled = true
  pushToast({ message: t.done(res.data.prefix ?? key.toUpperCase()), action: { label: t.open, onclick: () => go(`/s/${enc}/tickets`) } })
  return { ok: true }
}
