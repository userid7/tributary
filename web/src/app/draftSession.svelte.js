// One editor's draft and leave guard, for the screens that hold typed text (DESIGN 5.6).
//   user      the signed-in username (drafts are per user); none means no drafts
//   kind, id  which draft (drafts.js)
//   isDirty() true while the text is not on the server: this is what the leave guard asks
//   snapshot() the draft to keep ({ text, title?, baseVersion? }); called when a write is due
//   same(d)   true when a stored draft only repeats what the server has (it is dropped, not offered)
// The screen calls mark() on every change, shows `offered` with Restore and Discard, `state`
// ('clean', 'unsaved', 'drafted') as the save state, and done() after the text reached the server.
import { createDrafts } from './drafts.js'
import { guardLeave } from './leave.js'

export function draftSession({ user, kind, id, isDirty, snapshot, same = () => false }) {
  let state = $state('clean')
  let offered = $state(null)
  const store = createDrafts(user, kind, id, {
    onwrite: (result) => (state = result === 'saved' ? 'drafted' : result === 'cleared' ? 'clean' : 'unsaved'),
  })
  let release = guardLeave(isDirty)
  const stored = store.read()
  if (stored && same(stored)) store.clear()
  else offered = stored

  const clear = () => {
    offered = null
    state = 'clean'
    store.clear()
  }
  const letGo = () => {
    release?.()
    release = undefined
  }
  return {
    get state() {
      return state
    },
    get offered() {
      return offered
    },
    /** The text changed. Typing on past an offered draft replaces it. */
    mark() {
      offered = null
      state = 'unsaved'
      store.queue(() => (isDirty() ? snapshot() : null))
    },
    /** Restore: hands the draft to the screen, which puts it in. The draft stays stored. */
    restore() {
      const draft = offered
      offered = null
      state = 'drafted'
      return draft
    },
    discard() {
      offered = null
      store.clear()
    },
    /** The text is on the server: the draft goes, the box stays in use (a comment box). */
    clear,
    /** The text is on the server and the editor is finished: the draft and the guard go. */
    done() {
      clear()
      letGo()
    },
    /** The editor closed with its text unsaved: the draft is written once more, the guard goes. */
    stop() {
      store.stop()
      letGo()
    },
  }
}
