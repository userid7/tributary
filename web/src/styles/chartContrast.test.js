import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const css = readFileSync(resolve(import.meta.dirname, 'tokens.css'), 'utf8')

// The text of the block that opens with `opener`, up to its closing brace.
const block = (opener) => {
  const start = css.indexOf(opener)
  expect(start, opener).toBeGreaterThan(-1)
  return css.slice(start, css.indexOf('}', start))
}
const token = (b, name) => new RegExp(`--${name}:\\s*(#[0-9a-fA-F]{6})`).exec(b)?.[1]

const channel = (c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)
const luminance = (hex) => {
  const [r, g, b] = [1, 3, 5].map((i) => channel(parseInt(hex.slice(i, i + 2), 16) / 255))
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
const contrast = (a, b) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (hi + 0.05) / (lo + 0.05)
}

const themes = {
  light: block('[data-theme="light"]'),
  dark: block('[data-theme="dark"]'),
  'dark by system setting': block(':root:not([data-theme])'),
}

describe('chart colours (WCAG 1.4.11, 3:1 for graphics)', () => {
  for (const [name, b] of Object.entries(themes)) {
    const [bg, todo, progress, done] = ['surface', 'chart-todo', 'chart-progress', 'chart-done'].map((t) => token(b, t))

    it(`${name}: every mark is 3:1 against the chart background`, () => {
      for (const c of [todo, progress, done]) expect(contrast(c, bg)).toBeGreaterThanOrEqual(3)
    })

    it(`${name}: stacked neighbours are 3:1 apart`, () => {
      expect(contrast(todo, progress)).toBeGreaterThanOrEqual(3)
      expect(contrast(progress, done)).toBeGreaterThanOrEqual(3)
    })
  }

  it('a series keeps its place in both themes: To do lightest, then Done, then In progress', () => {
    for (const b of [themes.light, themes.dark]) {
      const [todo, progress, done] = ['chart-todo', 'chart-progress', 'chart-done'].map((t) => luminance(token(b, t)))
      expect(todo).toBeGreaterThan(done)
      expect(done).toBeGreaterThan(progress)
    }
  })

  it('the system-dark block repeats the dark theme', () => {
    for (const t of ['surface', 'chart-todo', 'chart-progress', 'chart-done'])
      expect(token(themes['dark by system setting'], t)).toBe(token(themes.dark, t))
  })
})
