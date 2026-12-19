import { api } from './api.js'

// The header bell's unread count. It is read when the bell mounts, when the tab comes back, on every route
// change and after the Inbox marks rows read (owner decision, 2026-12-19). No timer and no polling.
export const notices = $state({ unread: 0 })

let seq = 0
export async function refreshUnread() {
  const call = ++seq
  const res = await api.get('/api/me/notifications/count')
  if (res.ok && call === seq) notices.unread = res.data?.unread ?? 0
}

// Starts the focus and visibility listeners; returns the function that removes them.
export function watchUnread() {
  const onVisible = () => document.visibilityState === 'visible' && refreshUnread()
  window.addEventListener('focus', refreshUnread)
  document.addEventListener('visibilitychange', onVisible)
  return () => {
    window.removeEventListener('focus', refreshUnread)
    document.removeEventListener('visibilitychange', onVisible)
  }
}
