import { untrack } from 'svelte'
import { route } from './router.svelte.js'

// The page, ticket or version a screen shows, for the browser tab title. Tied to the path it was set on,
// so the title of the previous page is never shown for the next one.
export const detail = $state({ path: '', text: '' })

export function setDetail(text) {
  detail.path = untrack(() => route.path)
  detail.text = text ?? ''
}
