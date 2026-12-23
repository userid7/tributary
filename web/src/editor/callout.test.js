// Review finding M3: Enter after a callout must never remove it, and a callout's title must be
// editable in the editor. Keys are simulated through Tiptap's keyboard shortcut command, which
// runs the same keymaps as a real key press.
import { describe, it, expect, afterEach } from 'vitest'
import { Editor } from '@tiptap/core'
import { extensions } from './extensions.js'

const open = []
function mount(md) {
  const element = document.createElement('div')
  document.body.appendChild(element)
  const editor = new Editor({ element, extensions: extensions(), content: md, contentType: 'markdown' })
  open.push(editor)
  return editor
}
afterEach(() => open.splice(0).forEach((e) => e.destroy()))

// A real key press: the keymaps run on the view. (Tiptap's keyboardShortcut command keeps only the
// steps of the result, so it drops selection changes.)
function press(editor, key) {
  const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })
  editor.view.someProp('handleKeyDown', (f) => f(editor.view, event))
}

const kinds = (editor) => editor.getJSON().content.map((n) => n.type)
const callouts = (editor) => editor.getJSON().content.filter((n) => n.type === 'callout')

// Puts the caret at the end of the last block inside the last callout (the "empty last line").
function caretInLastCallout(editor) {
  let at = -1
  editor.state.doc.forEach((node, offset) => {
    if (node.type.name === 'callout') at = offset + node.nodeSize - 2
  })
  editor.commands.setTextSelection(at)
}

describe('callout and Enter', () => {
  it('keeps a title-only callout when Enter is pressed on its empty last line (the reported bug)', () => {
    const editor = mount('Hello\n\n> [!note] A callout\n')
    editor.commands.focus('end')
    press(editor, 'Enter')
    press(editor, 'Enter')
    editor.commands.insertContent('typed')
    expect(callouts(editor)).toHaveLength(1)
    expect(editor.getMarkdown()).toContain('> [!note] A callout')
    expect(editor.getMarkdown()).toContain('typed')
  })

  it('moves the caret out below the callout and leaves the callout and its title alone', () => {
    const editor = mount('> [!tip]- Fold me\n')
    caretInLastCallout(editor)
    press(editor, 'Enter')
    expect(kinds(editor)[0]).toBe('callout')
    expect(callouts(editor)[0].attrs).toMatchObject({ type: 'tip', fold: '-', title: 'Fold me' })
    editor.commands.insertContent('after')
    expect(editor.getMarkdown().trimEnd()).toMatch(/^> \[!tip\]- Fold me\n\n[\s\S]*after$/)
    expect(editor.state.selection.$from.depth).toBe(1) // typed at the top level, not inside the callout
  })

  it('a callout with a body still exits on a second Enter and keeps its text', () => {
    const editor = mount('> [!warning] Careful\n> body\n')
    caretInLastCallout(editor)
    press(editor, 'Enter')
    press(editor, 'Enter')
    editor.commands.insertContent('out')
    expect(callouts(editor)).toHaveLength(1)
    expect(editor.getMarkdown()).toContain('> [!warning] Careful\n> body')
    expect(editor.getMarkdown()).toContain('out')
  })

  it('Backspace on the empty body of a titled callout does not delete the callout', () => {
    const editor = mount('> [!note] Keep this title\n')
    caretInLastCallout(editor)
    press(editor, 'Backspace')
    expect(callouts(editor)).toHaveLength(1)
    expect(editor.getMarkdown()).toContain('> [!note] Keep this title')
  })

  it.each([
    ['a callout with a body', '> [!note] T\n> body\n', 'callout'],
    ['a table', '| a | b |\n|---|---|\n| 1 | 2 |\n', 'table'],
    ['a code block', '```js\nlet a = 1\n```\n', 'codeBlock'],
    ['a mermaid block', '```mermaid\nflowchart LR\n  A --> B\n```\n', 'codeBlock'],
    ['a task list', '- [ ] one\n- [x] two\n', 'taskList'],
    ['a list', '- one\n- two\n', 'bulletList'],
    ['a heading', '# Title\n', 'heading'],
  ])('Enter at the end of a document that ends with %s never removes a block', (_name, md, type) => {
    const editor = mount(`Intro\n\n${md}`)
    const before = kinds(editor).filter((k) => k === type).length
    editor.commands.focus('end')
    for (let i = 0; i < 3; i++) press(editor, 'Enter')
    expect(kinds(editor).filter((k) => k === type)).toHaveLength(before)
    expect(kinds(editor)).toContain('paragraph')
  })
})

describe('callout title', () => {
  const titleInput = (editor) => editor.view.dom.querySelector('.callout-title input')

  it('is a labelled text field showing the title, with the type as placeholder', () => {
    const editor = mount('> [!warning] Heads up\n> body\n\n> [!tip]\n> no title\n')
    const [first, second] = editor.view.dom.querySelectorAll('.callout-title input')
    expect(first.value).toBe('Heads up')
    expect(first.getAttribute('aria-label')).toBeTruthy()
    expect(second.value).toBe('')
    expect(second.placeholder).toBe('Tip')
  })

  it('typing in the field changes the title and the Markdown, and nothing else', () => {
    const editor = mount('> [!note] Old\n> body\n')
    const input = titleInput(editor)
    input.value = 'New title'
    input.dispatchEvent(new Event('input', { bubbles: true }))
    expect(callouts(editor)[0].attrs.title).toBe('New title')
    expect(editor.getMarkdown().trimEnd()).toBe('> [!note] New title\n> body')
  })

  it('Enter in the field moves the cursor into the callout body', () => {
    const editor = mount('> [!note] T\n> body\n')
    const input = titleInput(editor)
    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))
    expect(editor.state.selection.$from.parent.textContent).toBe('body')
  })

  it('an empty title is written without a trailing space', () => {
    const editor = mount('> [!note] Old\n> body\n')
    const input = titleInput(editor)
    input.value = ''
    input.dispatchEvent(new Event('input', { bubbles: true }))
    expect(editor.getMarkdown().trimEnd()).toBe('> [!note]\n> body')
  })
})
