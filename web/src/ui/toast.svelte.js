let nextId = 1

export const toasts = $state([])

// A new toast replaces the one on screen, so they never stack. `duration` (ms) takes the toast away by
// itself (the timer is the toast's own: it never removes a later one); without it the toast stays until dismissed.
// `focus` moves focus to the toast's first button when it appears; `onescape` runs after Escape inside the toast
// dismissed it (the caller puts focus back where it belongs). The timer waits while the pointer is over the toast
// or focus is in it (WCAG 2.2.1) and starts again with its full time when both are gone (`holdToast`).
export function pushToast({ message, action, duration, focus, onescape }) {
  const id = nextId++
  toasts.splice(0, toasts.length, { id, message, action, duration, focus, onescape })
  holdToast(id, false)
  return id
}

const timers = new Map()

export function holdToast(id, held) {
  clearTimeout(timers.get(id))
  const duration = toasts.find((item) => item.id === id)?.duration
  if (duration && !held) timers.set(id, setTimeout(() => dismissToast(id), duration))
}

export function dismissToast(id) {
  const index = toasts.findIndex((item) => item.id === id)
  clearTimeout(timers.get(id))
  if (index !== -1) {
    toasts.splice(index, 1)
  }
}

export function clearToasts() {
  toasts.splice(0, toasts.length)
}
