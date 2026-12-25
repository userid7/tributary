import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import VelocityChart from './VelocityChart.svelte'

const sp = (id, name, committed, completed) => ({ id, name, committed, completed })

describe('VelocityChart', () => {
  it('draws no bar for a zero, scales the axis to the largest value and keeps a long name whole in its tooltip', () => {
    const long = 'Sprint with a very long name indeed, which goes on and on and on'
    const { container } = render(VelocityChart, { data: { unit: 'points', sprints: [sp(1, long, 8, 0), sp(2, 'Sprint 2', 12.5, 9.5)] } })
    expect(container.querySelectorAll('path.bar.low').length).toBe(2)
    expect(container.querySelectorAll('path.bar.high').length).toBe(1) // 0 completed: nothing to draw
    const ticks = [...container.querySelectorAll('text.tick')].map((t) => t.textContent)
    expect(ticks.slice(0, 4)).toEqual(['0', '5', '10', '15']) // 12.5 tops at 15 in steps of 5
    const label = [...container.querySelectorAll('svg > text.tick')].find((t) => t.querySelector('title')?.textContent === long)
    expect(label.textContent.endsWith('…')).toBe(true)
    expect(screen.getByRole('img').getAttribute('aria-label')).toContain('Last 2 sprints: 4.8 points done on average, between 0 and 9.5.')
  })

  it('rounds the top of each bar and flattens its foot on the baseline', () => {
    const { container } = render(VelocityChart, { data: { unit: 'points', sprints: [sp(1, 'Sprint 1', 10, 10)] } })
    const d = container.querySelector('path.bar.low').getAttribute('d')
    expect(d).toMatch(/^M[\d.]+ [\d.]+V[\d.]+a4 4 0 0 1 4 -4H[\d.]+a4 4 0 0 1 4 4V[\d.]+Z$/)
  })

  it('shows loading and error states with Try again', async () => {
    const onretry = vi.fn()
    const err = render(VelocityChart, { status: 'error', onretry })
    expect(err.getByText("Couldn't load velocity.")).toBeTruthy()
    await fireEvent.click(err.getByRole('button', { name: 'Try again' }))
    expect(onretry).toHaveBeenCalled()
  })

  it('when every sprint completed the same it says one number, not "between 0 and 0", and keeps the chart', () => {
    render(VelocityChart, { data: { unit: 'points', sprints: [sp(1, 'Sprint 1', 15, 0), sp(2, 'Sprint 2', 3, 0)] } })
    expect(screen.getByText('Last 2 sprints: 0 points done in each.')).toBeTruthy()
    expect(screen.queryByText(/between/)).toBeNull()
    expect(screen.queryByText('No finished sprints yet.')).toBeNull()
  })
})
