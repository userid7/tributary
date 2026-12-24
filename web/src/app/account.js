// Profile and password calls. They sit apart from session.svelte.js so the first load, which
// imports that file, does not carry them (FRONTEND rule 11).
import { api } from './api.js'
import { session, loadSession } from './session.svelte.js'

// `current` is omitted while the forced change is pending.
export async function changePassword(current, next) {
  const res = await api.post('/api/me/password', { current_password: current, new_password: next })
  if (res.ok && session.status === 'must_change') await loadSession()
  return res
}

export async function saveProfile(displayName, email) {
  const res = await api.patch('/api/me', { display_name: displayName, email })
  if (res.ok) session.user = res.data.user
  return res
}
