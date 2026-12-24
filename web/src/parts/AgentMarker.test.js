import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import AgentMarker from './AgentMarker.svelte'
import ActorLine from './ActorLine.svelte'

describe('AgentMarker', () => {
  it('sets the full sentence aria-label and aria-hidden tooltip for another user and yourself', () => {
    const first = render(AgentMarker, {
      props: { keyName: 'Claude Code', owner: 'Bayu Santoso', isMe: false },
    })
    const btn = screen.getByRole('button', {
      name: "Made by Claude Code with Bayu Santoso's API key.",
    })
    expect(btn.getAttribute('aria-pressed')).toBe('false')
    const tip = btn.nextElementSibling
    expect(tip.getAttribute('aria-hidden')).toBe('true')
    expect(tip.textContent).toContain('Made by')
    expect(tip.textContent).toContain('Claude Code')
    expect(tip.textContent).toContain("with Bayu Santoso's API key.")
    first.unmount()

    render(AgentMarker, {
      props: { keyName: 'Codex', owner: 'Hanan', isMe: true },
    })
    expect(
      screen.getByRole('button', { name: 'Made by Codex with your API key.' }),
    ).toBeTruthy()
  })

  it('includes the audit log client line when client is set', () => {
    render(AgentMarker, {
      props: {
        keyName: 'Claude Code',
        owner: 'Alex',
        isMe: false,
        client: 'claude-code 2.1.4',
      },
    })
    const btn = screen.getByRole('button', {
      name: "Made by Claude Code with Alex's API key. Agent: claude-code 2.1.4, as it named itself.",
    })
    const tip = btn.nextElementSibling
    expect(tip.textContent).toContain('Agent: claude-code 2.1.4, as it named itself.')
  })

  it('pins on tap, closes on second tap, Escape or blur, and removes document listener on close', async () => {
    const addSpy = vi.spyOn(document, 'addEventListener')
    const removeSpy = vi.spyOn(document, 'removeEventListener')
    try {
      render(AgentMarker, {
        props: { keyName: 'Claude Code', owner: 'Bayu', isMe: false },
      })
      const btn = screen.getByRole('button', {
        name: "Made by Claude Code with Bayu's API key.",
      })

      expect(btn.getAttribute('data-open')).toBeNull()

      // First click pins it open and attaches document keydown listener.
      await fireEvent.click(btn)
      expect(btn.getAttribute('aria-pressed')).toBe('true')
      expect(btn.getAttribute('data-open')).toBe('true')
      expect(addSpy.mock.calls.some(([type]) => type === 'keydown')).toBe(true)

      // Second click closes it and removes document keydown listener.
      await fireEvent.click(btn)
      expect(btn.getAttribute('aria-pressed')).toBe('false')
      expect(btn.getAttribute('data-open')).toBeNull()
      expect(removeSpy.mock.calls.some(([type]) => type === 'keydown')).toBe(true)

      // Focus opens; Escape closes while keeping focus on the button.
      await fireEvent.focus(btn)
      btn.focus()
      expect(btn.getAttribute('data-open')).toBe('true')
      await fireEvent.keyDown(document, { key: 'Escape' })
      expect(btn.getAttribute('data-open')).toBeNull()
      expect(document.activeElement).toBe(btn)

      // Pin while focused, then blur closes it.
      await fireEvent.click(btn)
      expect(btn.getAttribute('aria-pressed')).toBe('true')
      expect(btn.getAttribute('data-open')).toBe('true')
      await fireEvent.blur(btn)
      expect(btn.getAttribute('aria-pressed')).toBe('false')
      expect(btn.getAttribute('data-open')).toBeNull()

      // Hover opens, Escape closes, mouseLeave resets.
      await fireEvent.mouseEnter(btn)
      expect(btn.getAttribute('data-open')).toBe('true')
      await fireEvent.keyDown(document, { key: 'Escape' })
      expect(btn.getAttribute('data-open')).toBeNull()
      await fireEvent.mouseLeave(btn)
      expect(btn.getAttribute('data-dismissed')).toBeNull()
    } finally {
      addSpy.mockRestore()
      removeSpy.mockRestore()
    }
  })
})

describe('ActorLine', () => {
  const at = 1700000000

  it('renders without AgentMarker when via is omitted', () => {
    render(ActorLine, {
      props: { prefix: 'Created by', name: 'Alice', version: 1, at },
    })
    expect(screen.getByText('Created by Alice')).toBeTruthy()
    expect(screen.getByText('v1')).toBeTruthy()
    expect(screen.queryByRole('button')).toBeNull()
  })

  it('renders AgentMarker after the name when via is set', async () => {
    const first = render(ActorLine, {
      props: {
        prefix: 'Edited by',
        name: 'Alice',
        via: 'Claude Code',
        isMe: false,
        version: 4,
        at,
      },
    })
    expect(screen.getByText('Edited by Alice')).toBeTruthy()
    expect(
      await screen.findByRole('button', { name: "Made by Claude Code with Alice's API key." }),
    ).toBeTruthy()
    first.unmount()

    render(ActorLine, {
      props: {
        prefix: 'Edited by',
        name: 'Bob',
        via: 'Codex',
        isMe: true,
        version: 5,
        at,
      },
    })
    expect(
      await screen.findByRole('button', { name: 'Made by Codex with your API key.' }),
    ).toBeTruthy()
  })
})

describe('AgentMarker name and target size', () => {
  it('shows "via <key name>" beside the icon while the button keeps the full accessible name', () => {
    render(AgentMarker, { props: { keyName: 'Claude Code', owner: 'Bayu', isMe: false } })
    const btn = screen.getByRole('button', { name: "Made by Claude Code with Bayu's API key." })
    expect(btn.textContent.trim()).toBe('via Claude Code')
    expect(btn.querySelector('.via').getAttribute('aria-hidden')).toBe('true')
    expect(btn.classList.contains('target-min')).toBe(true)
  })

  it('compact keeps the icon alone, still named in full and still a minimum-size target', () => {
    render(AgentMarker, { props: { keyName: 'Claude Code', owner: 'Bayu', isMe: false, compact: true } })
    const btn = screen.getByRole('button', { name: "Made by Claude Code with Bayu's API key." })
    expect(btn.textContent.trim()).toBe('')
    expect(btn.classList.contains('target-min')).toBe(true)
  })

  it('the version link in the byline is a minimum-size target too', () => {
    render(ActorLine, { props: { prefix: 'Edited by', name: 'Alice', version: 3, versionHref: '/s/eng/p/1-x/diff?to=3', at: 1700000000 } })
    expect(screen.getByRole('link', { name: 'v3' }).classList.contains('target-min')).toBe(true)
  })
})
