// Drafts on this device: text typed in an editor and not saved to the server yet (DESIGN 5.6).
// localStorage only, one entry per user, kind and id: "trib:draft:<username>:<kind>:<id>".
// Kinds: page (page id), newpage (space key and parent id or "root"), ticket (new ticket in a
// space), comment (page id and "new", a parent comment id, or "edit-<comment id>").
// Storage that throws (full, blocked) never breaks typing: reads give null, writes report false.
const PREFIX = 'trib:draft:'
const MAX_AGE = 30 * 24 * 60 * 60 * 1000

const keyOf = (user, kind, id) => `${PREFIX}${user}:${kind}:${id}`

/** { text, title?, baseVersion?, savedAt } or null. A draft older than 30 days is dropped here. */
export function readDraft(user, kind, id, now = Date.now()) {
  try {
    const key = keyOf(user, kind, id)
    const raw = localStorage.getItem(key)
    if (raw === null) return null
    const draft = JSON.parse(raw)
    if (typeof draft?.text !== 'string' || !(now - draft.savedAt < MAX_AGE)) {
      localStorage.removeItem(key)
      return null
    }
    return draft
  } catch {
    return null
  }
}

/** True when the draft is stored. */
export function writeDraft(user, kind, id, draft, now = Date.now()) {
  try {
    localStorage.setItem(keyOf(user, kind, id), JSON.stringify({ ...draft, savedAt: now }))
    return true
  } catch {
    return false
  }
}

export function clearDraft(user, kind, id) {
  try {
    localStorage.removeItem(keyOf(user, kind, id))
  } catch {
    // nothing stored, or storage blocked
  }
}

/**
 * The draft of one editor, written about `delay` ms after the last `queue(get)` and once more when
 * the tab hides or unloads. `get()` answers the draft to keep, or null when there is nothing to
 * keep (the draft is then removed); if it throws, nothing changes. `onwrite('saved' | 'cleared' |
 * 'failed')` tells the screen what happened. Without a user (not signed in) it does nothing.
 */
export function createDrafts(user, kind, id, { delay = 1000, onwrite = undefined } = {}) {
  let timer
  let pending = false
  let get

  function flush() {
    if (!pending) return
    clearTimeout(timer)
    pending = false
    let draft
    try {
      draft = get()
    } catch {
      return
    }
    let result = 'cleared'
    if (draft) result = writeDraft(user, kind, id, draft) ? 'saved' : 'failed'
    else clearDraft(user, kind, id)
    onwrite?.(result)
  }

  if (!user) return { read: () => null, queue() {}, clear() {}, stop() {} }
  addEventListener('pagehide', flush)
  addEventListener('beforeunload', flush)
  return {
    read: () => readDraft(user, kind, id),
    queue(next) {
      get = next
      pending = true
      clearTimeout(timer)
      timer = setTimeout(flush, delay)
    },
    clear() {
      clearTimeout(timer)
      pending = false
      clearDraft(user, kind, id)
    },
    stop() {
      flush()
      removeEventListener('pagehide', flush)
      removeEventListener('beforeunload', flush)
    },
  }
}
