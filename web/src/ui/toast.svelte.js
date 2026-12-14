let nextId = 1

export const toasts = $state([])

export function pushToast({ message, action = undefined }) {
  const id = nextId++
  toasts.push({ id, message, action })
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
