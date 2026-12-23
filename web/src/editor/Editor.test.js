import { describe, it, expect } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import Editor from './Editor.svelte'
import Icon from '../ui/Icon.svelte'
import { toolbar } from '../app/strings/editor.js'

async function open(markdown = '') {
  const r = render(Editor, { markdown, labels: toolbar })
  const surface = await waitFor(() => {
    const el = document.querySelector('.ProseMirror')
    if (!el) throw new Error('editor not mounted')
    return el
  }, { timeout: 15000 })
  return { ...r, view: surface.editor.view, editor: surface.editor, surface }
}

// Types like a person: each character goes through ProseMirror's text input hooks first (that is
// where Markdown shortcuts live), then lands as plain text.
function type(view, text) {
  for (const ch of text) {
    const { from, to } = view.state.selection
    if (!view.someProp('handleTextInput', (f) => f(view, from, to, ch))) view.dispatch(view.state.tr.insertText(ch, from, to))
  }
}

const click = (name) => fireEvent.click(screen.getByRole('button', { name }))

describe('Editor', () => {
  it('loads Markdown and gives it back', async () => {
    const { component } = await open('# Title\n\n- [ ] todo\n')
    expect(component.getMarkdown().trim()).toBe('# Title\n\n- [ ] todo')
  })

  it('saves untouched blocks as they were written and rewrites only the edited one', async () => {
    const md = '* star item\n\n| a   | b   |\n| --- | --- |\n| 1   | 2   |\n\nA plain line to edit.\n'
    const { component, editor } = await open(md)
    expect(component.getMarkdown()).toBe(md)
    editor.commands.focus('end')
    type(editor.view, ' More.')
    expect(component.getMarkdown()).toBe(md.replace('edit.', 'edit. More.'))
  })

  it('is a labelled textbox that shares the page view classes', async () => {
    const { surface } = await open('hi')
    expect(surface.getAttribute('role')).toBe('textbox')
    expect(surface.getAttribute('aria-label')).toBe(toolbar.editor)
    expect(surface.classList.contains('content')).toBe(true)
  })

  it('has a labelled toolbar with every formatting button', async () => {
    await open('hi')
    expect(screen.getByRole('toolbar', { name: toolbar.label })).toBeTruthy()
    for (const k of ['heading1', 'heading2', 'heading3', 'bold', 'italic', 'strike', 'code', 'link', 'bulletList', 'orderedList', 'taskList', 'table', 'codeBlock'])
      expect(screen.getByRole('button', { name: toolbar[k] })).toBeTruthy()
  })

  it.each([
    ['heading1', '# word'],
    ['heading2', '## word'],
    ['heading3', '### word'],
    ['bold', '**word**'],
    ['italic', '*word*'],
    ['strike', '~~word~~'],
    ['code', '`word`'],
    ['bulletList', '- word'],
    ['orderedList', '1. word'],
    ['taskList', '- [ ] word'],
    ['codeBlock', '```\nword\n```'],
  ])('toolbar %s formats the selection', async (key, expected) => {
    const { component, editor } = await open('word')
    editor.commands.selectAll()
    await click(toolbar[key])
    expect(component.getMarkdown().trim()).toBe(expected)
  })

  it('the table button inserts a header row and body rows', async () => {
    const { component } = await open('')
    await click(toolbar.table)
    expect(component.getMarkdown()).toMatch(/\|\s*\|\s*\|\s*\|\n\|\s*---\s*\|\s*---\s*\|\s*---\s*\|\n(\|\s*\|\s*\|\s*\|\n){2}/)
  })

  it('the callout button wraps the current block in a callout and keeps its text', async () => {
    const { component, editor } = await open('keep this')
    editor.commands.setTextSelection(3)
    await click(toolbar.callout)
    expect(editor.getJSON().content[0].type).toBe('callout')
    expect(component.getMarkdown().trim()).toBe('> [!note]\n> keep this')
  })

  it('the callout button on an empty page adds a callout whose title can be typed', async () => {
    const { editor } = await open('')
    await click(toolbar.callout)
    const input = document.querySelector('.callout-title input')
    expect(input).toBeTruthy()
    input.value = 'Heads up'
    input.dispatchEvent(new Event('input', { bubbles: true }))
    expect(editor.getMarkdown()).toContain('> [!note] Heads up')
  })

  it('the diagram button adds a Mermaid block with a starter diagram', async () => {
    const { component, surface } = await open('')
    await click(toolbar.diagram)
    expect(surface.querySelector('.mermaid-node')).toBeTruthy()
    expect(component.getMarkdown().trim()).toMatch(/^```mermaid\nflowchart LR\n/)
  })

  it('has labelled Callout and Diagram buttons', async () => {
    await open('hi')
    expect(screen.getByRole('button', { name: toolbar.callout })).toBeTruthy()
    expect(screen.getByRole('button', { name: toolbar.diagram })).toBeTruthy()
  })

  it('the link button asks for an address and links the selection', async () => {
    const { component, editor } = await open('see docs')
    editor.commands.setTextSelection({ from: 5, to: 9 })
    window.prompt = () => 'https://example.com'
    await click(toolbar.link)
    expect(component.getMarkdown().trim()).toBe('see [docs](https://example.com)')
  })

  it('a pressed button follows the cursor', async () => {
    const { editor } = await open('**bold** plain')
    editor.commands.setTextSelection(2)
    await waitFor(() => expect(screen.getByRole('button', { name: toolbar.bold }).getAttribute('aria-pressed')).toBe('true'))
    editor.commands.setTextSelection(10)
    await waitFor(() => expect(screen.getByRole('button', { name: toolbar.bold }).getAttribute('aria-pressed')).toBe('false'))
  })

  it.each([
    ['# ', 'h1', '# x'],
    ['## ', 'h2', '## x'],
    ['### ', 'h3', '### x'],
    ['- ', 'ul', '- x'],
    ['1. ', 'ol', '1. x'],
    ['[ ] ', 'ul[data-type="taskList"]', '- [ ] x'],
    ['> ', 'blockquote', '> x'],
    ['``` ', 'pre', '```\nx\n```'],
  ])('typing "%s" starts a %s', async (shortcut, selector, expected) => {
    const { component, view, surface } = await open('')
    type(view, `${shortcut}x`)
    expect(surface.querySelector(selector)).toBeTruthy()
    expect(component.getMarkdown().trim()).toBe(expected)
  })

  it.each([
    ['**bold** ', 'strong'],
    ['*it* ', 'em'],
    ['~~gone~~ ', 's'],
    ['`code` ', 'code'],
  ])('typing %s makes inline formatting', async (text, selector) => {
    const { view, surface } = await open('')
    type(view, text)
    expect(surface.querySelector(selector)).toBeTruthy()
  })

  it('Tab can leave the editor: it is not trapped outside lists and tables', async () => {
    const { surface } = await open('plain')
    const down = new KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true })
    surface.dispatchEvent(down)
    expect(down.defaultPrevented).toBe(false)
  })

  it.each(['bold', 'italic', 'strike', 'code', 'code-block', 'link', 'list-bullet', 'list-ordered', 'list-task', 'table', 'callout', 'diagram'])(
    'the toolbar icon "%s" is registered with Icon',
    (name) => {
      const { container } = render(Icon, { name })
      expect(container.querySelectorAll('svg path').length).toBeGreaterThan(0)
    },
  )
})
