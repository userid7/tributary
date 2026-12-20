import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import { drag } from './dnd.js'
import { layout, unlayout, at, down, move, up } from './dnd.test.helper.js'

// Two columns of cards: A1 A2 A3 in column 0 and B1 in column 1.
function build(opts) {
  document.body.innerHTML = ''
  const cols = [['A1', 'A2', 'A3'], ['B1']].map((keys, c) => {
    const col = document.createElement('section')
    col.dataset.drop = String(c)
    for (const k of keys) {
      const card = document.createElement('div')
      card.dataset.item = k
      card.textContent = k
      col.append(card)
    }
    document.body.append(col)
    return col
  })
  const cards = Object.fromEntries([...document.querySelectorAll('[data-item]')].map((c) => [c.dataset.item, c]))
  const handle = Object.fromEntries(Object.entries(cards).map(([k, c]) => [k, drag(c, () => opts)]))
  return { cols, cards, handle }
}

describe('drag', () => {
  let o
  beforeEach(() => {
    layout()
    o = { enabled: true, onstart: vi.fn(), ontarget: vi.fn(), ondrop: vi.fn(), onend: vi.fn() }
  })
  afterEach(unlayout)

  it('a mouse drag past 5 px floats a copy, reports targets and drops with the neighbour keys', async () => {
    const { cards } = build(o)
    await down(cards.A1, at(0, 0))
    await move({ x: at(0, 0).x + 2, y: at(0, 0).y })
    expect(o.onstart).not.toHaveBeenCalled()
    await move(at(1, 0)) // top half of B1
    expect(o.onstart).toHaveBeenCalledWith('A1')
    expect(document.body.querySelectorAll('[aria-hidden="true"]').length).toBe(1)
    expect(o.ontarget).toHaveBeenLastCalledWith({ container: '1', index: 0, before: 'B1', after: null })
    await move({ x: at(1, 1).x, y: 300 }) // below B1
    expect(o.ontarget).toHaveBeenLastCalledWith({ container: '1', index: 1, before: null, after: 'B1' })
    await up({ x: at(1, 1).x, y: 300 })
    expect(o.ondrop).toHaveBeenCalledWith({ container: '1', index: 1, before: null, after: 'B1' })
    expect(o.ontarget).toHaveBeenLastCalledWith(null)
    expect(o.onend).toHaveBeenCalled()
    expect(document.body.querySelectorAll('[aria-hidden="true"]').length).toBe(0)
  })

  it('inside a column the dragged card does not count: A1 between A2 and A3', async () => {
    const { cards } = build(o)
    await down(cards.A1, at(0, 0))
    await move({ x: 10, y: 250 })
    await up({ x: 10, y: 250 })
    expect(o.ondrop).toHaveBeenCalledWith({ container: '0', index: 1, before: 'A3', after: 'A2' })
  })

  it('a click-sized move starts nothing and Escape cancels a drag', async () => {
    const { cards } = build(o)
    await down(cards.A1, at(0, 0))
    await move({ x: 12, y: 112 })
    await up({ x: 12, y: 112 })
    expect(o.onstart).not.toHaveBeenCalled()
    expect(o.ondrop).not.toHaveBeenCalled()

    await down(cards.A2, at(0, 1))
    await move(at(1, 0))
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
    await up(at(1, 0))
    expect(o.ondrop).not.toHaveBeenCalled()
    expect(o.onend).toHaveBeenCalledTimes(1)
  })

  it('does not drop outside a drop container, and swallows the click after a drag', async () => {
    const { cards } = build(o)
    const clicked = vi.fn()
    document.addEventListener('click', clicked)
    await down(cards.A1, at(0, 0))
    await move({ x: 10, y: -50 })
    await up({ x: 10, y: -50 })
    expect(o.ondrop).not.toHaveBeenCalled()
    cards.A1.click()
    expect(clicked).not.toHaveBeenCalled()
    document.removeEventListener('click', clicked)
  })

  it('does nothing when disabled and ignores a press on a button', async () => {
    const { cards } = build({ ...o, enabled: false })
    await down(cards.A1, at(0, 0))
    await move(at(1, 0))
    expect(o.onstart).not.toHaveBeenCalled()
    const { cards: c2 } = build(o)
    const button = document.createElement('button')
    c2.A1.append(button)
    await down(button, at(0, 0))
    await move(at(1, 0))
    expect(o.onstart).not.toHaveBeenCalled()
  })

  it('touch: a swipe before the hold scrolls, a hold then a move drags', async () => {
    vi.useFakeTimers()
    try {
      const { cards } = build(o)
      await down(cards.A1, at(0, 0), { pointerType: 'touch' })
      await move({ x: 10, y: 150 }, { pointerType: 'touch' })
      vi.advanceTimersByTime(400)
      expect(o.onstart).not.toHaveBeenCalled()

      await down(cards.A2, at(0, 1), { pointerType: 'touch' })
      vi.advanceTimersByTime(300)
      expect(o.onstart).toHaveBeenCalledWith('A2')
      await move(at(1, 0), { pointerType: 'touch' })
      await up(at(1, 0), { pointerType: 'touch' })
      expect(o.ondrop).toHaveBeenCalledWith({ container: '1', index: 0, before: 'B1', after: null })
    } finally {
      vi.useRealTimers()
    }
  })
})
