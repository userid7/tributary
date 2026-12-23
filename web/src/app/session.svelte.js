import { api } from './api.js'

const DEFAULT_MAX_UPLOAD_BYTES = 25 * 1024 * 1024

// status: 'loading' until /api/me answers, then 'in', 'out', or 'must_change'
// (logged in with a temporary password: only Choose a new password works).
export const session = $state({
  status: 'loading',
  user: null,
  search: null,
  bell: null,
  menu: null,
  skip: null,
  maxUploadBytes: DEFAULT_MAX_UPLOAD_BYTES,
})

function setUser(user, maxUploadBytes) {
  session.user = user
  if (typeof maxUploadBytes === 'number' && maxUploadBytes > 0) {
    session.maxUploadBytes = maxUploadBytes
  }
  session.status = user.must_change_password ? 'must_change' : 'in'
}

export async function loadSession() {
  const res = await api.get('/api/me')
  if (res.ok) {
    setUser(res.data.user, res.data.max_upload_bytes)
  } else if (res.status === 403 && res.code === 'password_change_required') {
    session.user = null
    session.status = 'must_change'
  } else if (res.status === 401) {
    session.user = null
    session.status = 'out'
  }
  // Network failure or server error: stay 'loading' so a reload retries, not a bounce to Login.
  return res
}

export async function logIn(username, password) {
  const res = await api.post('/api/login', { username, password })
  if (res.ok) setUser(res.data.user, res.data.max_upload_bytes)
  return res
}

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

export async function logOut() {
  await api.post('/api/logout', {})
  session.user = null
  session.status = 'out'
}

// Only same-site paths, so a crafted ?next= can't send someone elsewhere.
export function safeNext(raw) {
  if (!raw || !raw.startsWith('/') || raw.startsWith('//') || raw.startsWith('/\\')) return '/'
  if (raw === '/login' || raw.startsWith('/login?')) return '/'
  return raw
}
