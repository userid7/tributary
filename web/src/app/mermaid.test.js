import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'

const mockInitialize = vi.fn()
const mockRender = vi.fn()
const factorySpy = vi.fn()

vi.mock('mermaid', () => {
  factorySpy()
  return {
    default: {
      initialize: mockInitialize,
      render: mockRender,
    },
  }
})

describe('mermaid lazy loader', () => {
  beforeEach(() => {
    vi.resetModules()
    mockInitialize.mockReset()
    mockRender.mockReset()
    factorySpy.mockReset()
    localStorage.clear()
    document.documentElement.removeAttribute('data-theme')
    document.documentElement.style.setProperty('--surface', 'rgb(255, 255, 255)')
    document.documentElement.style.setProperty('--sel-bg', 'rgb(227, 241, 246)')
    document.documentElement.style.setProperty('--ink', 'rgb(22, 27, 31)')
  })

  afterEach(() => {
    document.documentElement.style.removeProperty('--surface')
    document.documentElement.style.removeProperty('--sel-bg')
    document.documentElement.style.removeProperty('--ink')
  })

  it('does not import mermaid until first use, and imports only once across renders', async () => {
    const { renderMermaid } = await import('./mermaid.js')
    expect(factorySpy).not.toHaveBeenCalled()
    expect(mockInitialize).not.toHaveBeenCalled()

    mockRender.mockResolvedValue({ svg: '<svg data-diagram="1"></svg>' })
    const el1 = document.createElement('div')
    const el2 = document.createElement('div')

    const res1 = await renderMermaid('graph TD\nA-->B', el1)
    const res2 = await renderMermaid('graph TD\nC-->D', el2)

    expect(factorySpy).toHaveBeenCalledTimes(1)
    expect(mockInitialize).toHaveBeenCalledTimes(1)
    expect(res1).toEqual({ ok: true, svg: '<svg data-diagram="1"></svg>' })
    expect(res2).toEqual({ ok: true, svg: '<svg data-diagram="1"></svg>' })
    expect(el1.innerHTML).toBe('<svg data-diagram="1"></svg>')
    expect(el2.innerHTML).toBe('<svg data-diagram="1"></svg>')
  })

  it('initializes mermaid with startOnLoad false, securityLevel strict, theme base, and computed themeVariables', async () => {
    const { renderMermaid } = await import('./mermaid.js')
    mockRender.mockResolvedValue({ svg: '<svg></svg>' })

    await renderMermaid('flowchart LR\nA-->B')

    expect(mockInitialize).toHaveBeenCalledWith(
      expect.objectContaining({
        startOnLoad: false,
        securityLevel: 'strict',
        theme: 'base',
        themeVariables: expect.objectContaining({
          darkMode: false,
          background: 'rgb(255, 255, 255)',
          primaryColor: 'rgb(227, 241, 246)',
          primaryTextColor: 'rgb(22, 27, 31)',
        }),
      }),
    )
  })

  it('re-renders element and updates themeVariables when the theme changes', async () => {
    const { renderMermaid } = await import('./mermaid.js')
    const { setTheme } = await import('./theme.svelte.js')

    setTheme('light')
    mockRender
      .mockResolvedValueOnce({ svg: '<svg data-theme="light"></svg>' })
      .mockResolvedValueOnce({ svg: '<svg data-theme="dark"></svg>' })

    const el = document.createElement('div')
    document.body.appendChild(el)

    await renderMermaid('flowchart LR\nA-->B', el)
    expect(el.innerHTML).toBe('<svg data-theme="light"></svg>')

    document.documentElement.style.setProperty('--surface', 'rgb(21, 26, 30)')
    document.documentElement.style.setProperty('--ink', 'rgb(229, 233, 236)')
    setTheme('dark')

    // MutationObserver callback + async render flush
    await new Promise((resolve) => setTimeout(resolve, 0))
    await new Promise((resolve) => setTimeout(resolve, 0))

    expect(mockInitialize).toHaveBeenCalledTimes(2)
    expect(mockInitialize).toHaveBeenLastCalledWith(
      expect.objectContaining({
        securityLevel: 'strict',
        theme: 'base',
        themeVariables: expect.objectContaining({
          darkMode: true,
          background: 'rgb(21, 26, 30)',
          primaryTextColor: 'rgb(229, 233, 236)',
        }),
      }),
    )
    expect(el.innerHTML).toBe('<svg data-theme="dark"></svg>')
    el.remove()
  })

  it('returns a readable error message and never throws when rendering fails', async () => {
    const { renderMermaid } = await import('./mermaid.js')
    mockRender.mockRejectedValue(new Error('Syntax error in text'))

    const el = document.createElement('div')
    const result = await renderMermaid('bad diagram', el)

    expect(result.ok).toBe(false)
    expect(result.error).toContain('Syntax error in text')
    expect(el.textContent).toContain('Syntax error in text')
    expect(el.classList.contains('mermaid-error')).toBe(true)
  })
})
