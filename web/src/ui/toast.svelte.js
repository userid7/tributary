let nextId = 1

export const toasts = $state([])

// A new toast replaces the one on screen, so they never stack. `duration` (ms) takes the toast away by
// itself (the timer is the toast's own: it never removes a later one); without it the toast stays until dismissed.
export function pushToast({ message, action, duration }) {
  const id = nextId++
  toasts.splice(0, toasts.length, { id, message, action })
  if (duration) setTimeout(() => dismissToast(id), duration)
  return id
}

export function dismissToast(id) {
  const index = toasts.findIndex((item) => item.id === id)
  if (index !== -1) {
    toasts.splice(index, 1)
  }
}

export function clearToasts() {
  toasts.splice(0, toasts.length)
}
