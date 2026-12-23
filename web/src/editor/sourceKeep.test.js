// Review finding M4: saving from the editor must not rewrite Markdown the user did not touch.
// Load, save without edits: byte-identical, over the repo's own docs. Edit one paragraph: only
// that paragraph changes.
import fs from 'node:fs'
import path from 'node:path'
import { describe, it, expect, afterEach } from 'vitest'
import { Editor } from '@tiptap/core'
import { extensions } from './extensions.js'
import { keepSource } from './sourceKeep.js'

// Tests run from web/, so the repo root is one level up. Windows checkouts may have CRLF; the
// server turns CRLF into LF on save (normalise.rs), so the editor works on LF.
const root = (rel) => fs.readFileSync(path.resolve(process.cwd(), '..', rel), 'utf8').replace(/\r\n/g, '\n')
const fixtures = import.meta.glob('./fixtures/*.md', { query: '?raw', import: 'default', eager: true })

const open = []
function load(md) {
  const editor = new Editor({ extensions: extensions(), content: md, contentType: 'markdown' })
  open.push(editor)
  return { editor, keep: keepSource(editor, md) }
}
afterEach(() => open.splice(0).forEach((e) => e.destroy()))

// Appends a word to the end of the first top-level paragraph whose whole text is `text`.
function append(editor, text, word = ' EDITED') {
  let done = false
  editor.state.doc.forEach((node, offset) => {
    if (done || node.type.name !== 'paragraph' || node.textContent !== text) return
    editor.view.dispatch(editor.state.tr.insertText(word, offset + 1 + node.content.size))
    done = true
  })
  expect(done, `paragraph "${text}" not found`).toBe(true)
}

// A plain one-line paragraph (no Markdown syntax in it) that appears once, to edit in the tests.
function plainParagraph(md) {
  const line = md
    .split('\n\n')
    .map((b) => b.trim())
    .find((b) => b.length > 30 && !b.includes('\n') && !/[[\]*_`|<>&\\~^=%$#>!{}()+-]/.test(b) && md.split(b).length === 2)
  expect(line, 'no plain paragraph to edit').toBeTruthy()
  return line
}

const docs = {
  'README.md': root('README.md'),
  'DESIGN.md': root('DESIGN.md'),
  'docs/SPEC.md': root('docs/SPEC.md'),
  'docs/ARCHITECTURE.md': root('docs/ARCHITECTURE.md'),
  'docs/FRONTEND.md': root('docs/FRONTEND.md'),
  'docs/MCP.md': root('docs/MCP.md'),
  'tests/fixtures/vault/Guide.md': root('tests/fixtures/vault/Guide.md'),
  ...Object.fromEntries(Object.entries(fixtures).map(([p, v]) => [`editor${p.slice(1)}`, v])),
}

describe('untouched Markdown is saved byte for byte', () => {
  it.each(Object.entries(docs))('%s: load then save gives the same text', (_name, md) => {
    const { keep } = load(md)
    expect(keep.ok).toBe(true)
    expect(keep.getMarkdown()).toBe(md)
  }, 120000)

  it('survives the empty paragraph Tiptap adds after a final callout or table', () => {
    const md = 'Intro\n\n> [!note] T\n> body\n'
    const { editor, keep } = load(md)
    editor.commands.focus('end') // a transaction: the trailing paragraph is added
    expect(keep.getMarkdown()).toBe(md)
  })

  it('keeps hand-formatted Markdown the editor would restyle', () => {
    const md = [
      'Setext heading',
      '==============',
      '',
      '* star bullet',
      '* second',
      '',
      '1) paren numbered',
      '2) second',
      '',
      '| a    | b   |',
      '| :--- | ---: |',
      '| 1    | 2   |',
      '',
      '***',
      '',
      '_emphasis_ and __strong__ and [[Wiki Link]]',
      '',
      '    indented code',
      '',
      'no trailing newline',
    ].join('\n')
    const { keep } = load(md)
    expect(keep.ok).toBe(true)
    expect(keep.getMarkdown()).toBe(md)
  })

  it('keeps extra blank lines and the missing final newline', () => {
    for (const md of ['one\n\n\n\ntwo\n', 'one\n\ntwo', '\n\nstart\n', 'only\n\n\n']) {
      expect(load(md).keep.getMarkdown(), JSON.stringify(md)).toBe(md)
    }
  })

  it('does nothing for an empty page', () => {
    expect(load('').keep.getMarkdown()).toBe('')
  })
})

describe('an edit changes only the edited block', () => {
  it.each(['docs/SPEC.md', 'DESIGN.md', 'docs/ARCHITECTURE.md', 'README.md', 'docs/FRONTEND.md'])('%s: one paragraph', (name) => {
    const md = docs[name]
    const text = plainParagraph(md)
    const { editor, keep } = load(md)
    append(editor, text)
    expect(keep.getMarkdown()).toBe(md.replace(text, `${text} EDITED`))
  }, 120000)

  it('a changed table is written compact, the rest is untouched', () => {
    const md = 'Before.\n\n| Term | Meaning |\n|---|---|\n| **Space** | An area |\n\nAfter, with * odd * markup.\n'
    const { editor, keep } = load(md)
    let cellEnd = 0
    editor.state.doc.descendants((node, pos) => {
      if (node.type.name === 'paragraph' && node.textContent === 'An area') cellEnd = pos + 1 + node.content.size
    })
    editor.view.dispatch(editor.state.tr.insertText(' of a team', cellEnd))
    expect(keep.getMarkdown()).toBe('Before.\n\n| Term | Meaning |\n|---|---|\n| **Space** | An area of a team |\n\nAfter, with * odd * markup.\n')
  })

  it('a new block, a deleted block and a moved-in text keep their neighbours', () => {
    const md = 'First one.\n\n* second item\n* more\n\n| a   | b   |\n| --- | --- |\n| 1   | 2   |\n\nLast one.\n'
    const { editor, keep } = load(md)
    editor.commands.insertContentAt(editor.state.doc.content.size, { type: 'paragraph', content: [{ type: 'text', text: 'Added.' }] })
    expect(keep.getMarkdown()).toBe(`${md}\nAdded.\n`)
    // delete the table
    let from = 0
    let to = 0
    editor.state.doc.forEach((n, o) => {
      if (n.type.name === 'table') [from, to] = [o, o + n.nodeSize]
    })
    editor.view.dispatch(editor.state.tr.delete(from, to))
    expect(keep.getMarkdown()).toBe('First one.\n\n* second item\n* more\n\nLast one.\n\nAdded.\n')
  })

  it('edits to a list change that list only', () => {
    const md = '* one\n* two\n\n- [ ] task\n\nTail.\n'
    const { editor, keep } = load(md)
    let end = 0
    editor.state.doc.descendants((node, pos) => {
      if (node.type.name === 'paragraph' && node.textContent === 'two') end = pos + 1 + node.content.size
    })
    editor.view.dispatch(editor.state.tr.insertText('!', end))
    const out = keep.getMarkdown()
    expect(out).toContain('two!')
    expect(out.endsWith('- [ ] task\n\nTail.\n')).toBe(true)
  })

  it('never loses content when blocks are reordered', () => {
    const md = 'Alpha one.\n\nBeta two.\n\nGamma three.\n'
    const { editor, keep } = load(md)
    const second = editor.state.doc.child(1)
    let from = 0
    editor.state.doc.forEach((n, o) => {
      if (n === second) from = o
    })
    const tr = editor.state.tr.delete(from, from + second.nodeSize)
    tr.insert(0, second)
    editor.view.dispatch(tr)
    const out = keep.getMarkdown()
    for (const word of ['Alpha one.', 'Beta two.', 'Gamma three.']) expect(out).toContain(word)
    expect(out.indexOf('Beta')).toBeLessThan(out.indexOf('Alpha'))
  })
})

describe('compact tables', () => {
  it('writes |---| separators without padding', () => {
    const { editor } = load('')
    editor.commands.insertContent({
      type: 'table',
      content: [
        { type: 'tableRow', content: [{ type: 'tableHeader', content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Constraint' }] }] }, { type: 'tableHeader', content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Value' }] }] }] },
        { type: 'tableRow', content: [{ type: 'tableCell', content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Language' }] }] }, { type: 'tableCell', content: [{ type: 'paragraph', content: [{ type: 'text', text: 'a | b' }] }] }] },
      ],
    })
    expect(editor.getMarkdown().trim()).toBe('| Constraint | Value |\n|---|---|\n| Language | a \\| b |')
  })

  it('keeps column alignment markers', () => {
    const { editor } = load('| a | b | c |\n|:--|:-:|--:|\n| 1 | 2 | 3 |\n')
    expect(editor.getMarkdown().trim()).toBe('| a | b | c |\n|:--|:-:|--:|\n| 1 | 2 | 3 |')
  })
})
