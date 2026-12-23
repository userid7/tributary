import { api } from './api.js'
import { go } from './router.svelte.js'
import { ticketPath } from './tickets.js'

// Moves a ticket (its page) to the trash and goes back to the ticket list. A space admin also gets `undo`,
// which restores it and reopens the ticket. Loaded when the Move to trash dialog is first opened.
export async function trashTicket(spaceKey, page, ticket) {
  const enc = encodeURIComponent(spaceKey)
  const res = await api.delete(`/api/spaces/${enc}/pages/${page.id}`)
  if (!res.ok) return res
  go(`/s/${enc}/tickets`)
  const undo = async () => {
    const r = await api.post(`/api/spaces/${enc}/trash/${page.id}/restore`)
    if (r.ok) go(ticketPath(spaceKey, ticket.number))
    return r
  }
  return { ...res, undo: page.role === 'admin' ? undo : undefined }
}
