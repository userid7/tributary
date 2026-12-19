import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import ProgressBar from './ProgressBar.svelte'

describe('ProgressBar', () => {
  it('renders an accessible progressbar clamped to 0..100 with visible text', () => {
    const { rerender } = render(ProgressBar, {
      label: 'Uploading rollout-plan.pdf',
      value: 46,
      text: 'Uploading, 1.1 of 2.4 MB',
    })

    const bar = screen.getByRole('progressbar', { name: 'Uploading rollout-plan.pdf' })
    expect(bar.getAttribute('aria-valuemin')).toBe('0')
    expect(bar.getAttribute('aria-valuemax')).toBe('100')
    expect(bar.getAttribute('aria-valuenow')).toBe('46')
    expect(screen.getByText('Uploading, 1.1 of 2.4 MB')).toBeTruthy()

    rerender({ label: 'Uploading rollout-plan.pdf', value: 150 })
    expect(bar.getAttribute('aria-valuenow')).toBe('100')
  })
})
