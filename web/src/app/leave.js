// The leave guard (DESIGN 5.6). An editor registers a function that says whether it holds text the
// server does not have; while any does, in-app navigation (router.svelte.js, links and Back or
// Forward alike) and Cancel buttons ask "Leave without saving?", and reload, tab close or a typed
// URL get the browser's own prompt. Loaded by the editors, never by the first load: the router only
// calls `hooks.ask` when this file has set it.
import { mount, unmount } from 'svelte'
import { hooks, route } from './router.svelte.js'

const guards = new Set()
let asking = false

const dirty = () => [...guards].some((isDirty) => isDirty())

function warn(event) {
  if (!dirty()) return
  event.preventDefault()
  event.returnValue = ''
}

/** Opens the dialog; `proceed` runs on Leave, `stay` on Keep editing, Escape or Close. */
export function askToLeave(proceed, stay) {
  if (asking) return
  asking = true
  import('../parts/LeaveDialog.svelte').then(
    ({ default: LeaveDialog }) => {
      let dialog
      const answer = (next) => () => {
        asking = false
        queueMicrotask(() => unmount(dialog))
        next?.()
      }
      dialog = mount(LeaveDialog, { target: document.body, props: { onleave: answer(proceed), onstay: answer(stay) } })
    },
    () => {
      // The question could not load: go on. The draft on this device keeps the text.
      asking = false
      proceed?.()
    },
  )
}

/**
 * The router's question before a move to `path`: true means "Leave without saving?" is open and the
 * router must wait. `back` is set for Back and Forward, where the browser already moved: staying
 * puts that address back.
 */
function ask(proceed, path, back) {
  if (path === route.path || !dirty()) return false
  // Leave must not ask again when the router repeats the move.
  const go = () => {
    const was = hooks.ask
    hooks.ask = undefined
    proceed()
    hooks.ask = was
  }
  askToLeave(go, () => back && history.pushState(null, '', back))
  return true
}

/** Registers `isDirty() -> boolean`; the answer is the function that takes the guard away again. */
export function guardLeave(isDirty) {
  if (guards.size === 0) {
    addEventListener('beforeunload', warn)
    hooks.ask = ask
  }
  guards.add(isDirty)
  return () => {
    guards.delete(isDirty)
    if (guards.size === 0) {
      removeEventListener('beforeunload', warn)
      hooks.ask = undefined
    }
  }
}
