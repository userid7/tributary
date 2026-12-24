import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent, within } from '@testing-library/svelte'
import FlowChart from './FlowChart.svelte'

const days = (n, over = () => ({})) =>
  Array.from({ length: n }, (_, i) => ({ date: `2026-12-${String(25 - (n - 1 - i)).padStart(2, '0')}`, todo: 10 - i, in_progress: 2, done: i, ...over(i) }))

describe('FlowChart', () => {
  it('stacks done at the bottom, then in progress, then to do, as closed areas that touch the axis', () => {
    const { container } = render(FlowChart, { data: { days: days(5) }, range: 14 })
    const paths = [...container.querySelectorAll('path.area')]
    expect(paths.map((p) => p.classList[1])).toEqual(['high', 'mid', 'low'])
    // Five days: five points along the top and five back along the bottom, closed.
    for (const p of paths) expect(p.getAttribute('d').match(/L/g).length).toBe(9)
    // The bottom band's lower edge is the baseline: its y is the same on every day.
    const bottom = paths[0].getAttribute('d').split('L').slice(5).map((pt) => pt.replace('Z', '').split(' ')[1])
    expect(new Set(bottom).size).toBe(1)
    // The top band's upper edge is the highest: every day totals 12 here, so it is flat.
    const top = paths[2].getAttribute('d').replace('M', '').split('L').slice(0, 5).map((pt) => pt.split(' ')[1])
    expect(new Set(top).size).toBe(1)
  })

  it('names the chart with the summary, with Done growing or falling or staying put', () => {
    const grew = render(FlowChart, { data: { days: days(5) }, range: 14 })
    expect(grew.getByRole('img').getAttribute('aria-label')).toContain('Now: 6 to do, 2 in progress, 4 done. Done grew by 4 in the last 5 days.')
    grew.unmount()
    const fell = render(FlowChart, { data: { days: days(3, (i) => ({ done: 9 - i })) }, range: 14 })
    expect(fell.getByText(/Done fell by 2 in the last 3 days/)).toBeTruthy()
    fell.unmount()
    const flat = render(FlowChart, { data: { days: days(3, () => ({ done: 4 })) }, range: 14 })
    expect(flat.getByText(/Done did not change in the last 3 days/)).toBeTruthy()
  })

  it('has a Show the numbers table, the three bands in the legend and a time range choice that reports the pick', async () => {
    const onrange = vi.fn()
    const { container } = render(FlowChart, { data: { days: days(4) }, range: 30, onrange })
    expect(container.querySelector('details.more summary').textContent).toBe('Show the numbers')
    const table = screen.getByRole('table')
    expect(within(table).getAllByRole('row').length).toBe(5)
    await fireEvent.click(screen.getByRole('radio', { name: '90 days' }))
    expect(onrange).toHaveBeenCalledWith(90)
  })

  it('shows empty, error with Try again, and the loading rows in the card', async () => {
    const empty = render(FlowChart, { data: { days: days(3, () => ({ todo: 0, in_progress: 0, done: 0 })) }, range: 30 })
    expect(empty.getByText('No tickets yet.')).toBeTruthy()
    expect(empty.queryByRole('img')).toBeNull()
    empty.unmount()
    const onretry = vi.fn()
    const err = render(FlowChart, { status: 'error', onretry })
    expect(err.getByText("Couldn't load the flow.")).toBeTruthy()
    await fireEvent.click(err.getByRole('button', { name: 'Try again' }))
    expect(onretry).toHaveBeenCalled()
    err.unmount()
    const busy = render(FlowChart, { data: { days: days(3) }, range: 30, busy: true })
    expect(busy.getByRole('status').textContent).toBe('Updating…')
  })
})
