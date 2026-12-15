import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import { tick } from 'svelte'
import Editor from './Editor.svelte'
// mermaidNodeView.js imports MermaidPreview lazily; preloading keeps the dynamic import to a microtask.
import './MermaidPreview.svelte'
import MermaidEditorShowcase from '../dev/showcase/MermaidEditorShowcase.svelte'
import { setTheme } from '../app/theme.svelte.js'
import { toolbar, mermaidEditor } from '../app/strings/editor.js'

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

async function settle() {
  for (let i = 0; i < 8; i++) {
    await vi.advanceTimersByTimeAsync(0)
    await tick()
  }
}

async function open(markdown = '') {
  const r = render(Editor, { markdown, labels: toolbar })
  await settle()
  const surface = document.querySelector('.ProseMirror')
  if (!surface) throw new Error('editor not mounted')
  return { ...r, view: surface.editor.view, editor: surface.editor, surface }
}

function type(view, text) {
  for (const ch of text) {
    const { from, to } = view.state.selection
    if (!view.someProp('handleTextInput', (f) => f(view, from, to, ch))) {
      view.dispatch(view.state.tr.insertText(ch, from, to))
    }
  }
}

function replaceCodeBlock(editor, nextText) {
  let range = null
  editor.state.doc.descendants((node, pos) => {
    if (!range && node.type.name === 'codeBlock' && node.attrs.language === 'mermaid') {
      range = { from: pos + 1, to: pos + node.nodeSize - 1 }
    }
  })
  if (!range) throw new Error('mermaid codeBlock not found')
  const tr = editor.state.tr.insertText(nextText, range.from, range.to)
  editor.view.dispatch(tr)
}

describe('Mermaid live preview in Editor', () => {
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

  it('does not import mermaid when the editor has no mermaid block', async () => {
    await open('# Heading\n\n```js\nconst x = 1\n```\n')
    expect(factorySpy).not.toHaveBeenCalled()
    expect(mockInitialize).not.toHaveBeenCalled()
    expect(mockRender).not.toHaveBeenCalled()
  })

  it('renders a live preview below the editable source and serialises back unchanged', async () => {
    mockRender.mockResolvedValue({
      svg: '<svg data-testid="mermaid-preview-svg"><text>Flow</text></svg>',
    })
    const md = '# Diagrams\n\n```mermaid\nflowchart LR\n  A --> B\n```'
    const { component, surface } = await open(md)

    const nodeEl = surface.querySelector('.mermaid-node')
    expect(nodeEl).toBeTruthy()
    expect(nodeEl.querySelector('pre code')?.textContent).toContain('A --> B')
    expect(nodeEl.querySelector('[data-testid="mermaid-preview-svg"]')).toBeTruthy()
    expect(factorySpy).toHaveBeenCalledTimes(1)
    expect(mockInitialize).toHaveBeenCalledWith(expect.objectContaining({ securityLevel: 'strict' }))
    expect(component.getMarkdown().trim()).toBe(md)
  })

  it('debounces preview updates by 300 ms while typing', async () => {
    mockRender
      .mockResolvedValueOnce({ svg: '<svg data-step="1"></svg>' })
      .mockResolvedValueOnce({ svg: '<svg data-step="2"></svg>' })

    const { editor, component, surface } = await open('```mermaid\nflowchart LR\nA-->B\n```')
    expect(mockRender).toHaveBeenCalledTimes(1)
    expect(surface.querySelector('[data-step="1"]')).toBeTruthy()

    replaceCodeBlock(editor, 'flowchart LR\nA-->B\nB-->')
    await vi.advanceTimersByTimeAsync(200)
    await tick()
    expect(mockRender).toHaveBeenCalledTimes(1)

    replaceCodeBlock(editor, 'flowchart LR\nA-->B\nB-->C')
    await vi.advanceTimersByTimeAsync(200)
    await tick()
    expect(mockRender).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(100)
    await settle()
    expect(mockRender).toHaveBeenCalledTimes(2)
    expect(mockRender.mock.calls[1][1]).toBe('flowchart LR\nA-->B\nB-->C')
    expect(surface.querySelector('[data-step="2"]')).toBeTruthy()
    expect(component.getMarkdown().trim()).toBe('```mermaid\nflowchart LR\nA-->B\nB-->C\n```')
  })

  it('shows the error message on bad syntax and keeps the last good diagram', async () => {
    mockRender
      .mockResolvedValueOnce({ svg: '<svg data-good="first"></svg>' })
      .mockRejectedValueOnce(new Error('Parse error on line 2'))
      .mockResolvedValueOnce({ svg: '<svg data-good="recovered"></svg>' })

    const { editor, surface } = await open('```mermaid\nflowchart LR\nA-->B\n```')
    expect(surface.querySelector('[data-good="first"]')).toBeTruthy()

    replaceCodeBlock(editor, 'flowchart LR\nA -->')
    await vi.advanceTimersByTimeAsync(300)
    await settle()

    const alert = screen.getByRole('alert')
    expect(alert.textContent).toContain('Parse error on line 2')
    expect(surface.querySelector('[data-good="first"]')).toBeTruthy()
    expect(surface.querySelector('.mermaid-node pre code')?.textContent).toBe('flowchart LR\nA -->')

    replaceCodeBlock(editor, 'flowchart LR\nA --> C')
    await vi.advanceTimersByTimeAsync(300)
    await settle()

    expect(screen.queryByRole('alert')).toBeNull()
    expect(surface.querySelector('[data-good="recovered"]')).toBeTruthy()
  })

  it('shows the error message with no diagram when initial syntax is invalid', async () => {
    mockRender.mockRejectedValueOnce(new Error('Syntax error in text'))
    const { surface } = await open('```mermaid\nnot valid\n```')

    const alert = screen.getByRole('alert')
    expect(alert.textContent).toContain('Syntax error in text')
    expect(surface.querySelector('.mermaid-node svg')).toBeTruthy() // ErrorState icon svg only, no diagram
    expect(surface.querySelector('.mermaid-preview-diagram svg')).toBeNull()
  })

  it('re-renders when the light or dark theme changes', async () => {
    mockRender
      .mockResolvedValueOnce({ svg: '<svg data-theme="light"></svg>' })
      .mockResolvedValueOnce({ svg: '<svg data-theme="dark"></svg>' })

    const { surface } = await open('```mermaid\nflowchart LR\nA-->B\n```')
    expect(surface.querySelector('[data-theme="light"]')).toBeTruthy()

    setTheme('dark')
    await settle()

    expect(mockInitialize).toHaveBeenLastCalledWith(
      expect.objectContaining({
        securityLevel: 'strict',
        theme: 'base',
        themeVariables: expect.objectContaining({ darkMode: true }),
      }),
    )
    expect(mockRender).toHaveBeenCalledTimes(2)
    expect(surface.querySelector('[data-theme="dark"]')).toBeTruthy()
  })

  it('creates a mermaid block when typing ```mermaid and renders after the debounce', async () => {
    mockRender.mockResolvedValue({ svg: '<svg data-typed="yes"></svg>' })
    const { view, component, surface } = await open('')

    type(view, '```mermaid flowchart LR\nA-->B')
    await tick()
    expect(surface.querySelector('.mermaid-node')).toBeTruthy()

    await vi.advanceTimersByTimeAsync(300)
    await settle()

    expect(surface.querySelector('[data-typed="yes"]')).toBeTruthy()
    expect(component.getMarkdown().trim()).toBe('```mermaid\nflowchart LR\nA-->B\n```')
  })
})

describe('MermaidEditorShowcase', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    mockInitialize.mockReset()
    mockRender.mockReset()
    setTheme('light')
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('renders empty, valid, and error preview states plus the live editor', async () => {
    mockRender.mockImplementation(async (_id, src) => {
      if (src.includes('A -->\n') || src.trim().endsWith('-->')) {
        throw new Error('Syntax error in diagram')
      }
      return { svg: '<svg data-showcase-svg="1"></svg>' }
    })

    render(MermaidEditorShowcase)
    await settle()

    expect(screen.getByRole('heading', { name: 'Mermaid in the editor' })).toBeTruthy()
    expect(screen.getByText(mermaidEditor.empty)).toBeTruthy()
    expect(document.querySelectorAll('[data-showcase-svg="1"]').length).toBeGreaterThanOrEqual(2)
    expect(screen.getByRole('alert').textContent).toContain('Syntax error in diagram')
  })
})
