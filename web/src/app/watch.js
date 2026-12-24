import { api } from './api.js'
import { watch as w } from './strings/watch.js'
import { pushToast } from '../ui/toast.svelte.js'

// PUT or DELETE the page's watch, toast the result, and return the page's new `{ watching, watchers }`
// (or null when it failed). Imported on the first press, so the page's first load stays small. `what` names the
// watched thing in the toast: "page" or "ticket".
export async function setWatch(url, want, watchers, what = 'page') {
  const res = await (want ? api.put(url) : api.delete(url))
  if (!res.ok) {
    pushToast({ message: w.fail })
    return null
  }
  pushToast({ message: want ? w.on : w.off(what) })
  const was = watchers ?? { count: 0, you: false }
  const delta = want === was.you ? 0 : want ? 1 : -1
  return { watching: want, watchers: { count: Math.max(0, was.count + delta), you: want } }
}
