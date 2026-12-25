import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent, within } from '@testing-library/svelte'
import Burndown from './Burndown.svelte'

const sprint = { id: 7, name: 'Sprint 14', starts_on: '2026-12-14', ends_on: '2026-12-18', state: 'active' }
const totals = { tickets: 5, done_tickets: 2, points: 30, done_points: 9 }
const days = [
  { date: '2026-12-14', remaining: 30 },
  { date: '2026-12-15', remaining: 30 },
  { date: '2026-12-16', remaining: 21 },
]
const ideal = ['2026-12-14', '2026-12-15', '2026-12-16', '2026-12-17', '2026-12-18'].map((date, i) => ({ date, remaining: 30 - i * 7.5 }))
const data = (over = {}) => ({ unit: 'points', total: 30, days, ideal, ...over })

describe('Burndown', () => {
  it('draws the stepped actual line and the dashed ideal line, named at their right ends, with a summary for a name', () => {
    const { container } = render(Burndown, { sprint, data: data(), totals, today: '2026-12-16' })
    expect(screen.getByRole('heading', { name: 'Points left in Sprint 14, Dec 14 to Dec 18, 2026' })).toBeTruthy()
    const svg = screen.getByRole('img')
    expect(svg.getAttribute('aria-label')).toMatch(/^9 of 30 points done, 21 left/)
    const actual = container.querySelector('path.actual').getAttribute('d')
    expect(actual.startsWith('M')).toBe(true)
    expect(actual.match(/H/g).length).toBe(2) // three days, two steps
    expect(container.querySelector('path.ideal').getAttribute('d').match(/L/g).length).toBe(4)
    expect(container.querySelector('line.today')).toBeTruthy()
    const texts = [...svg.querySelectorAll('text')].map((x) => x.textContent)
    expect(texts).toContain('Left')
    expect(texts).toContain('Ideal')
    expect(texts).toContain('Today')
    expect(texts).toContain('Dec 14')
    expect(screen.queryByText('These tickets have no points, so this counts tickets.')).toBeNull()
  })

  it('has a hidden table with every day, and Show as table swaps the chart for it', async () => {
    const { container } = render(Burndown, { sprint, data: data(), totals, today: '2026-12-16' })
    const hidden = screen.getByRole('table', { name: 'Burndown data' })
    expect(hidden.classList.contains('sr')).toBe(true)
    const rows = within(hidden).getAllByRole('row').slice(1).map((r) => [...r.children].map((c) => c.textContent))
    expect(rows[0]).toEqual(['Dec 14', '30', '30'])
    expect(rows[2]).toEqual(['Dec 16', '21', '15'])
    expect(rows[4]).toEqual(['Dec 18', '', '0']) // no actual yet for a day that has not come
    await fireEvent.click(screen.getByRole('button', { name: 'Show as table' }))
    expect(screen.queryByRole('img')).toBeNull()
    expect(screen.getByRole('table', { name: 'Burndown data' }).classList.contains('data')).toBe(true)
    expect(container.querySelectorAll('table').length).toBe(1)
    await fireEvent.click(screen.getByRole('button', { name: 'Show as chart' }))
    expect(screen.getByRole('img')).toBeTruthy()
  })

  it('a sprint without points counts tickets and says so', () => {
    render(Burndown, { sprint, data: data({ unit: 'count', total: 5, days: [{ date: '2026-12-14', remaining: 5 }], ideal: ideal.map((p, i) => ({ ...p, remaining: 5 - i * 1.25 })) }), totals: { ...totals, points: 0 }, today: '2026-12-15' })
    expect(screen.getByRole('heading', { name: /^Tickets left in Sprint 14/ })).toBeTruthy()
    expect(screen.getByText('These tickets have no points, so this counts tickets.')).toBeTruthy()
    expect(screen.getByRole('img').getAttribute('aria-label')).toMatch(/^0 of 5 tickets done, 5 left/)
    expect(screen.getByRole('columnheader', { name: 'Tickets left' })).toBeTruthy()
  })

  it('has a state for loading, not started, no dates and an error with Try again', async () => {
    const onretry = vi.fn()
    const { unmount } = render(Burndown, { sprint, status: 'notstarted' })
    expect(screen.getByText("Sprint 14 hasn't started. The burndown begins on its first day.")).toBeTruthy()
    unmount()
    const b = render(Burndown, { sprint, status: 'nodates' })
    expect(screen.getByText(/has no dates yet/)).toBeTruthy()
    b.unmount()
    const c = render(Burndown, { sprint, status: 'loading' })
    expect(await screen.findByText('Loading the burndown…')).toBeTruthy()
    c.unmount()
    render(Burndown, { sprint, status: 'error', onretry })
    expect(screen.getByText("Couldn't load the burndown.")).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(onretry).toHaveBeenCalled()
  })

  it('labels a small total with whole numbers only', () => {
    const { container } = render(Burndown, { sprint, data: data({ total: 5, days: [{ date: '2026-12-14', remaining: 5 }] }), totals, today: '2026-12-15' })
    const ticks = [...container.querySelectorAll('svg text.tick[text-anchor="end"]')].map((x) => x.textContent).filter((x) => /^[\d.]+$/.test(x))
    expect(ticks).toEqual(['0', '2', '4', '6'])
  })
})
