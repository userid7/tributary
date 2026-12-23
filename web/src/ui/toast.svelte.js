let nextId = 1

export const toasts = $state([])

// `duration` (ms) takes the toast away by itself; without it the toast stays until dismissed.
export function pushToast({ message, action = undefined, duration = undefined }) {
  const id = nextId++
  toasts.push({ id, message, action })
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
