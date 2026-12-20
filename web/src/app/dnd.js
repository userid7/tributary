// Drag with pointer events (mouse, touch, pen), no package. For the thing you pick up, from an effect
// (not a Svelte action: the action runtime would sit in the shared first load):
//   $effect(() => (el ? drag(el, () => ({ enabled, onstart(key), ontarget(target | null), ondrop(target), onend() })) : undefined))
// The options come from a function, read at each event, so they can change in the middle of a drag.
// The dragged node carries `data-item="<key>"`. Anything it can be dropped on is an element with
// `data-drop="<container id>"` that holds `[data-item]` children. A target is
// { container, index, before, after }: `index` counts the container's items without the dragged one,
// `before` is the key of the item that will sit right below it and `after` the one right above (or null).
// Mouse: a move of 5 px starts a drag. Touch and pen: a 250 ms hold starts it, so a swipe still scrolls.
// Escape cancels. A drag swallows the click that would follow it, so a card is not opened by a drop.
const SLOP = 5
const HOLD = 250
const SKIP = 'button, input, select, textarea, [role="menu"], [role="menuitem"]'

/** The drop target under a point, or null when the point is not over a drop container. */
export function findTarget(x, y, dragged) {
  const box = document.elementFromPoint?.(x, y)?.closest?.('[data-drop]')
  if (!box) return null
  const items = [...box.querySelectorAll('[data-item]')].filter((i) => i !== dragged)
  let index = items.findIndex((i) => {
    const r = i.getBoundingClientRect()
    return y < r.top + r.height / 2
  })
  if (index < 0) index = items.length
  return { container: box.dataset.drop, index, before: items[index]?.dataset.item ?? null, after: items[index - 1]?.dataset.item ?? null }
}

export function drag(node, options) {
  const opts = () => options() ?? {}
  let s = null // the press in progress: { id, x, y, touch, active, ghost, dx, dy, target, timer }

  const blockScroll = (e) => s?.active && e.cancelable && e.preventDefault()
  const blockNative = (e) => e.preventDefault()
  const swallow = (e) => {
    e.preventDefault()
    e.stopPropagation()
  }

  function listen(on) {
    const f = on ? 'addEventListener' : 'removeEventListener'
    window[f]('pointermove', onMove)
    window[f]('pointerup', onUp)
    window[f]('pointercancel', onCancel)
    window[f]('keydown', onKey)
    window[f]('touchmove', blockScroll, { passive: false })
    document[f]('selectstart', blockNative)
  }

  function start() {
    const r = node.getBoundingClientRect()
    const ghost = node.cloneNode(true)
    ghost.removeAttribute('data-item')
    ghost.setAttribute('aria-hidden', 'true')
    for (const el of ghost.querySelectorAll('[id]')) el.removeAttribute('id')
    Object.assign(ghost.style, {
      position: 'fixed',
      left: '0',
      top: '0',
      width: `${r.width}px`,
      margin: '0',
      pointerEvents: 'none',
      zIndex: '60',
      boxShadow: 'var(--shadow-float)',
    })
    document.body.append(ghost)
    s.ghost = ghost
    s.dx = s.x - r.left
    s.dy = s.y - r.top
    s.active = true
    opts().onstart?.(node.dataset.item)
    place(s.x, s.y)
  }

  function place(x, y) {
    s.ghost.style.transform = `translate(${x - s.dx}px, ${y - s.dy}px)`
    s.target = findTarget(x, y, node)
    opts().ontarget?.(s.target)
  }

  function finish(dropped) {
    const was = s
    listen(false)
    clearTimeout(was.timer)
    s = null
    if (!was.active) return
    was.ghost.remove()
    opts().ontarget?.(null)
    if (dropped && was.target) opts().ondrop?.(was.target)
    opts().onend?.()
    // The browser fires a click after the pointer goes up; that click must not open the card.
    window.addEventListener('click', swallow, { capture: true, once: true })
    setTimeout(() => window.removeEventListener('click', swallow, { capture: true }), 0)
  }

  const mine = (e) => s && (e.pointerId === undefined || e.pointerId === s.id)

  function onMove(e) {
    if (!mine(e)) return
    if (!s.active) {
      const moved = Math.hypot(e.clientX - s.x, e.clientY - s.y)
      if (s.touch) {
        if (moved > 2 * SLOP) finish(false) // moved before the hold ended: the person is scrolling
        return
      }
      if (moved < SLOP) return
      s.x = e.clientX
      s.y = e.clientY
      start()
    }
    place(e.clientX, e.clientY)
  }

  const onUp = (e) => mine(e) && finish(true)
  const onCancel = (e) => mine(e) && finish(false)
  const onKey = (e) => e.key === 'Escape' && s && finish(false)

  function onDown(e) {
    if (!opts().enabled || s || e.button > 0 || e.isPrimary === false || e.target.closest?.(SKIP)) return
    const touch = e.pointerType === 'touch' || e.pointerType === 'pen'
    s = { id: e.pointerId, x: e.clientX, y: e.clientY, touch, active: false }
    if (touch) s.timer = setTimeout(() => s && !s.active && start(), HOLD)
    listen(true)
  }

  node.addEventListener('pointerdown', onDown)
  node.addEventListener('dragstart', blockNative) // a link would start the browser's own drag
  node.addEventListener('contextmenu', (e) => s?.touch && e.preventDefault()) // a long press must not open the menu

  return () => {
    if (s) finish(false)
    node.removeEventListener('pointerdown', onDown)
    node.removeEventListener('dragstart', blockNative)
  }
}
