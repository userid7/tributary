import { api } from './api.js'

// status: 'loading' until /api/me answers, then 'in' or 'out'.
export const session = $state({ status: 'loading', user: null })

export async function loadSession() {
  const res = await api.get('/api/me')
  if (res.ok) {
    session.user = res.data.user
    session.status = 'in'
  } else if (res.status === 401) {
    session.user = null
    session.status = 'out'
  }
  // Network failure or server error: stay 'loading' so a reload retries, not a bounce to Login.
  return res
}

export async function logIn(username, password) {
  const res = await api.post('/api/login', { username, password })
  if (res.ok) {
    session.user = res.data.user
    session.status = 'in'
  }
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
