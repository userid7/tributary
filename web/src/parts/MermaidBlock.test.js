import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import { tick } from 'svelte'
import { setTheme } from '../app/theme.svelte.js'
import MermaidBlock from './MermaidBlock.svelte'

const mockInitialize = vi.fn()
const mockRender = vi.fn()

vi.mock('mermaid', () => ({
  default: {
    initialize: mockInitialize,
    render: mockRender,
  },
}))

describe('MermaidBlock', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    mockInitialize.mockReset()
    mockRender.mockReset()
    localStorage.clear()
    setTheme('light')
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('hides Loading before 300 ms and shows it at 300 ms while rendering is pending', async () => {
    let resolveRender
    mockRender.mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveRender = resolve
        }),
    )

    render(MermaidBlock, { source: 'flowchart LR\nA-->B' })

    expect(screen.queryByRole('status')).toBeNull()

    await vi.advanceTimersByTimeAsync(299)
    expect(screen.queryByRole('status')).toBeNull()

    await vi.advanceTimersByTimeAsync(1)
    expect(screen.getByRole('status')).toBeTruthy()

    resolveRender({ svg: '<svg data-testid="diagram-svg"><text>OK</text></svg>' })
    await vi.advanceTimersByTimeAsync(0)
    await tick()

    expect(screen.queryByRole('status')).toBeNull()
    expect(document.querySelector('[data-testid="diagram-svg"]')).toBeTruthy()
  })

  it('shows the bar and opens the Dialog when Open full size is clicked', async () => {
    mockRender.mockResolvedValue({
      svg: '<svg data-testid="flow-svg"><title>Flow</title></svg>',
    })

    render(MermaidBlock, { source: 'flowchart LR\nA-->B' })

    await vi.advanceTimersByTimeAsync(0)
    await tick()

    expect(screen.getByText('Mermaid diagram')).toBeTruthy()
    const openBtn = screen.getByRole('button', { name: 'Open full size' })
    expect(screen.queryByRole('dialog')).toBeNull()

    await fireEvent.click(openBtn)
    await tick()

    const dialog = screen.getByRole('dialog', { name: 'Mermaid diagram' })
    expect(dialog).toBeTruthy()
    expect(dialog.querySelector('[data-testid="flow-svg"]')).toBeTruthy()

    await fireEvent.keyDown(window, { key: 'Escape' })
    await tick()
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('shows the error message and keeps the source visible when rendering fails', async () => {
    mockRender.mockRejectedValue(new Error('Parse error on line 2'))

    const src = 'flowchart LR\n  A -->'
    render(MermaidBlock, { source: src })

    await vi.advanceTimersByTimeAsync(0)
    await tick()

    const alert = screen.getByRole('alert')
    expect(alert.textContent).toContain('Parse error on line 2')
    expect(document.querySelector('pre code')?.textContent).toBe(src)
    expect(screen.queryByRole('button', { name: 'Open full size' })).toBeNull()
  })

  it('re-renders when theme changes', async () => {
    mockRender
      .mockResolvedValueOnce({ svg: '<svg data-mode="light"></svg>' })
      .mockResolvedValueOnce({ svg: '<svg data-mode="dark"></svg>' })

    render(MermaidBlock, { source: 'flowchart LR\nA-->B' })

    await vi.advanceTimersByTimeAsync(0)
    await tick()
    expect(document.querySelector('[data-mode="light"]')).toBeTruthy()

    setTheme('dark')
    await tick()
    await vi.advanceTimersByTimeAsync(0)
    await tick()

    expect(mockRender).toHaveBeenCalledTimes(2)
    expect(document.querySelector('[data-mode="dark"]')).toBeTruthy()
  })
})
