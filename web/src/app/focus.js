import { tick } from 'svelte'

// Once the DOM settles: if an action left focus on <body> (the control was removed or disabled),
// put it on get().
export async function refocus(get) {
  await tick()
  const at = document.activeElement
  if (!at || at === document.body) get()?.focus()
}

// After Move up (delta -1) or Move down on a row: the same button, or the other one at the ends.
export async function focusMoved(row, delta) {
  await tick()
  const [up, down] = row.querySelectorAll('.actions button')
  const [same, other] = delta < 0 ? [up, down] : [down, up]
  ;(same.disabled ? other : same).focus()
}
