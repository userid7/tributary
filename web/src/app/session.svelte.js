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
    session.noLogin = res.data.no_login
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

// Log out asks first when the person has drafts on this device (DESIGN 5.6). That code is `session.leave`, loaded
// with the header's late pieces (parts/headerLazy.js); until it is there, Log out just logs out and the drafts stay.
export const logOut = () => (session.leave ?? finishLogOut)()

export async function finishLogOut() {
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
