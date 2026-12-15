import { describe, it, expect } from 'vitest'
import { render } from '@testing-library/svelte'
import DiffView from './DiffView.svelte'

const diff = {
  inline: [
    { op: 'equal', text: 'keep ' },
    { op: 'delete', text: 'old' },
    { op: 'insert', text: '<img src=x onerror=alert(1)>' },
  ],
  lines: [
    { op: 'equal', text: 'keep old', old_no: 1, new_no: 1 },
    { op: 'delete', text: '- gone', old_no: 2, new_no: null },
    { op: 'insert', text: '<script>alert(1)</script>', old_no: null, new_no: 2 },
  ],
}

describe('DiffView', () => {
  it('inline: additions in ins, removals in del, markup stays text', () => {
    const { container } = render(DiffView, { diff })
    const ins = container.querySelector('ins')
    const del = container.querySelector('del')
    expect(ins.textContent).toBe('<img src=x onerror=alert(1)>')
    expect(ins.getAttribute('aria-label')).toBe('Added: <img src=x onerror=alert(1)>')
    expect(del.textContent).toBe('old')
    expect(del.getAttribute('aria-label')).toBe('Removed: old')
    expect(container.querySelector('img')).toBeNull()
    expect(container.querySelector('p').textContent).toBe('keep old<img src=x onerror=alert(1)>')
  })

  it('raw: one row per line with +/- gutters and the text, markup stays text', () => {
    const { container } = render(DiffView, { diff, mode: 'raw' })
    const rows = [...container.querySelectorAll('.line')]
    expect(rows.map((r) => r.querySelector('.sign').textContent)).toEqual([' ', '-', '+'])
    expect(rows[2].querySelector('.text').textContent).toBe('<script>alert(1)</script>')
    expect(container.querySelector('script')).toBeNull()
    expect(rows[1].querySelector('.sr-only').textContent).toBe('Removed:')
  })

  it('says so when nothing differs', () => {
    const { getByText } = render(DiffView, { diff: { inline: [{ op: 'equal', text: 'same' }], lines: [] } })
    expect(getByText('No differences.')).toBeTruthy()
  })
})
