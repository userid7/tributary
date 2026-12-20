// Test helpers for pointer drags: events that carry a position, and a fake layout (happy-dom has none).
// Columns sit side by side 300 px apart; the cards of a column stack 80 px apart from y = 100, each 60 px tall.
import { vi } from 'vitest'
import { fireEvent } from '@testing-library/svelte'

export const COL = 300
export const at = (column, slot) => ({ x: column * COL + 10, y: 100 + slot * 80 + 10 })

export function layout() {
  const rect = (left, top, width, height) => ({ left, top, width, height, right: left + width, bottom: top + height, x: left, y: top, toJSON() {} })
  const cols = () => [...document.querySelectorAll('[data-drop]')]
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function () {
    const box = this.closest?.('[data-drop]')
    if (this.dataset?.item && box) return rect(cols().indexOf(box) * COL, 100 + [...box.querySelectorAll('[data-item]')].indexOf(this) * 80, 240, 60)
    return rect(0, 0, 0, 0)
  })
  document.elementFromPoint = (x, y) => (y < 0 ? null : (cols()[Math.floor(x / COL)] ?? null))
}

export function unlayout() {
  vi.restoreAllMocks()
  delete document.elementFromPoint
}

const make = (type, p, extra = {}) => {
  const init = { bubbles: true, cancelable: true, clientX: p.x, clientY: p.y, button: 0, pointerId: 1, pointerType: 'mouse', isPrimary: true, ...extra }
  return new (globalThis.PointerEvent ?? MouseEvent)(type, init)
}

export const down = (el, p, extra) => fireEvent(el, make('pointerdown', p, extra))
export const move = (p, extra) => fireEvent(window, make('pointermove', p, extra))
export const up = (p, extra) => fireEvent(window, make('pointerup', p, extra))
