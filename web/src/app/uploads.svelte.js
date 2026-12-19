import { session } from './session.svelte.js'

let nextId = 1
const items = $state([])
const handles = new Map()
const uploadSubscribers = new Map()
const pageListeners = new Map()

function pageKey(spaceKey, pageId) {
  return `${spaceKey}:${pageId}`
}

function snapshot(item) {
  return {
    id: item.id,
    spaceKey: item.spaceKey,
    pageId: item.pageId,
    name: item.name,
    loaded: item.loaded,
    total: item.total,
    state: item.state,
    error: item.error,
    attachment: item.attachment,
    maxBytes: item.maxBytes,
  }
}

function notifyItem(item) {
  const subs = uploadSubscribers.get(item.id)
  if (!subs) return
  const snap = snapshot(item)
  for (const fn of [...subs]) fn(snap)
}

function notifyPage(item) {
  const subs = pageListeners.get(pageKey(item.spaceKey, item.pageId))
  if (!subs) return
  for (const fn of [...subs]) fn(item.attachment, snapshot(item))
}

function removeItem(id) {
  const idx = items.findIndex((u) => u.id === id)
  if (idx !== -1) items.splice(idx, 1)
  handles.delete(id)
}

function startUpload(item, opts) {
  const limit = opts.maxBytes ?? item.maxBytes ?? session.maxUploadBytes
  item.maxBytes = limit
  item.loaded = 0
  item.total = item.file?.size ?? item.total ?? 0
  item.error = null
  item.attachment = null

  if (item.total > limit) {
    item.state = 'too_large'
    notifyItem(item)
    opts.onError?.(snapshot(item))
    return
  }

  item.state = 'uploading'
  notifyItem(item)

  const Xhr = opts.xhrFactory ?? (() => new XMLHttpRequest())
  const xhr = Xhr()
  handles.set(item.id, { xhr, opts })

  const url = `/api/spaces/${encodeURIComponent(item.spaceKey)}/pages/${encodeURIComponent(item.pageId)}/attachments?filename=${encodeURIComponent(item.name)}`
  xhr.open('POST', url)
  xhr.setRequestHeader('Accept', 'application/json')
  xhr.setRequestHeader('X-Requested-With', 'tributary')

  if (xhr.upload) {
    xhr.upload.onprogress = (event) => {
      if (item.state !== 'uploading') return
      if (event.lengthComputable) {
        item.loaded = event.loaded
        item.total = event.total
      } else if (typeof event.loaded === 'number') {
        item.loaded = event.loaded
      }
      notifyItem(item)
    }
  }

  xhr.onload = () => {
    const entry = handles.get(item.id)
    if (entry) entry.xhr = null
    if (item.state === 'cancelled') return

    let parsed = null
    try {
      if (xhr.responseText) parsed = JSON.parse(xhr.responseText)
    } catch {
      parsed = null
    }

    if (xhr.status >= 200 && xhr.status < 300 && parsed) {
      item.loaded = item.total
      item.attachment = parsed
      item.state = 'done'
      notifyItem(item)
      notifyPage(item)
      opts.onDone?.(parsed, snapshot(item))
      return
    }

    if (xhr.status === 413) {
      item.state = 'too_large'
      item.error = parsed?.message || null
    } else {
      item.state = 'failed'
      item.error = parsed?.message || null
    }
    notifyItem(item)
    opts.onError?.(snapshot(item))
  }

  xhr.onerror = () => {
    const entry = handles.get(item.id)
    if (entry) entry.xhr = null
    if (item.state === 'cancelled') return
    item.state = 'failed'
    item.error = null
    notifyItem(item)
    opts.onError?.(snapshot(item))
  }

  xhr.onabort = () => {
    const entry = handles.get(item.id)
    if (entry) entry.xhr = null
  }

  xhr.send(item.file)
}

export function enqueueFiles(spaceKey, pageId, files, options = {}) {
  const list = Array.from(files ?? [])
  const created = []
  for (const file of list) {
    const id = `up-${nextId++}`
    const limit = options.maxBytes ?? session.maxUploadBytes
    items.push({
      id,
      spaceKey,
      pageId,
      file,
      name: file.name || 'file',
      loaded: 0,
      total: file.size ?? 0,
      state: 'uploading',
      error: null,
      attachment: null,
      maxBytes: limit,
    })
    const reactiveItem = items[items.length - 1]
    handles.set(id, { xhr: null, opts: options })
    startUpload(reactiveItem, options)
    created.push(snapshot(reactiveItem))
  }
  return created
}

export function uploadsFor(spaceKey, pageId) {
  return items.filter(
    (u) =>
      u.spaceKey === spaceKey &&
      u.pageId === pageId &&
      (u.state === 'uploading' || u.state === 'too_large' || u.state === 'failed'),
  )
}

export function getUpload(id) {
  const item = items.find((u) => u.id === id)
  return item ? snapshot(item) : null
}

export function subscribeUpload(id, callback) {
  let set = uploadSubscribers.get(id)
  if (!set) {
    set = new Set()
    uploadSubscribers.set(id, set)
  }
  set.add(callback)
  const item = items.find((u) => u.id === id)
  if (item) callback(snapshot(item))
  return () => {
    set.delete(callback)
    if (set.size === 0) uploadSubscribers.delete(id)
  }
}

export function onUploaded(spaceKey, pageId, callback) {
  const key = pageKey(spaceKey, pageId)
  let set = pageListeners.get(key)
  if (!set) {
    set = new Set()
    pageListeners.set(key, set)
  }
  set.add(callback)
  return () => {
    set.delete(callback)
    if (set.size === 0) pageListeners.delete(key)
  }
}

export function cancelUpload(id) {
  const item = items.find((u) => u.id === id)
  const entry = handles.get(id)
  if (item) {
    item.state = 'cancelled'
    notifyItem(item)
  }
  if (entry?.xhr) {
    entry.xhr.abort()
  }
  removeItem(id)
  uploadSubscribers.delete(id)
}

export function retryUpload(id) {
  const item = items.find((u) => u.id === id)
  if (!item) return null
  const entry = handles.get(id)
  startUpload(item, entry?.opts ?? {})
  return snapshot(item)
}

export function dismissUpload(id) {
  removeItem(id)
  uploadSubscribers.delete(id)
}

export function clearUploads() {
  for (const entry of handles.values()) {
    entry.xhr?.abort?.()
  }
  handles.clear()
  uploadSubscribers.clear()
  pageListeners.clear()
  items.splice(0, items.length)
}
