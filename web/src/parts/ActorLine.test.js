import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import ActorLine from './ActorLine.svelte'

const at = Math.floor(Date.now() / 1000) - 19 * 60
const props = { prefix: 'Edited by', name: 'Hanan', via: 'Claude Code', version: 4, at, compact: true }

describe('compact ActorLine', () => {
  it('keeps the whole sentence for screen readers and uses the short time', async () => {
    const { container } = render(ActorLine, props)
    await screen.findByRole('button', { name: "Made by Claude Code with Hanan's API key." })
    const line = container.querySelector('.line')
    expect(line.dataset.compact).toBe('true')
    expect(line.querySelector('.name').textContent).toBe('Edited by Hanan')
    expect(line.textContent).toContain(', version 4')
    expect(line.textContent).not.toContain('v4')
    expect(line.querySelector('time').textContent).toBe('19 min')
  })

  it('keeps the version link when versionHref is passed, without saying the version twice', () => {
    const { container } = render(ActorLine, { ...props, versionHref: '/diff?to=4' })
    expect(screen.getByRole('link', { name: 'v4' }).getAttribute('href')).toBe('/diff?to=4')
    expect(container.textContent).not.toContain(', version 4')
  })
})
