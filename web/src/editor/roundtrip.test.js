// The editor round-trip seam: standard Markdown goes through Tiptap (load, serialise), and the
// result must equal the input apart from table padding; a second pass must change nothing.
// The server normaliser's half of the seam is the Rust test `fixtures_survive_the_normaliser`
// over these same files (src/domain/markdown/tests.rs): Tiptap output equals the fixture and the
// normaliser leaves the fixture alone, so editor -> server stores exactly what was typed.
import { describe, it, expect, afterEach } from 'vitest'
import { Editor } from '@tiptap/core'
import { extensions } from './extensions.js'

const files = import.meta.glob('./fixtures/*.md', { query: '?raw', import: 'default', eager: true })
const fixtures = Object.keys(files).map((p) => p.split('/').pop())

const open = []
function roundTrip(md) {
  const editor = new Editor({ extensions: extensions(), content: md, contentType: 'markdown' })
  open.push(editor)
  return editor.getMarkdown()
}
afterEach(() => open.splice(0).forEach((e) => e.destroy()))

// Table cells may be padded to column width: compare with the padding squeezed out.
const unpad = (md) =>
  md
    .split('\n')
    .map((l) => (l.trimStart().startsWith('|') ? l.replace(/[ \t]+/g, ' ').replace(/-{2,}/g, '---') : l))
    .join('\n')
const tidy = (md) => md.replace(/\n{3,}/g, '\n\n').trim() + '\n'

describe('editor Markdown round trip', () => {
  it('has fixtures for every required construct', () => {
    expect(fixtures.sort()).toEqual(['code.md', 'headings.md', 'inline.md', 'lists.md', 'obsidian.md', 'table.md', 'tasks.md'])
  })

  it.each(fixtures)('%s: output equals input, and a second pass changes nothing', (name) => {
    const input = files[`./fixtures/${name}`]
    const once = tidy(roundTrip(input))
    expect(unpad(once)).toBe(unpad(input))
    expect(tidy(roundTrip(once))).toBe(once)
  })

  it('keeps every Obsidian construct as its own node, not as escaped text', () => {
    const editor = new Editor({ extensions: extensions(), content: files['./fixtures/obsidian.md'], contentType: 'markdown' })
    open.push(editor)
    const kinds = new Set()
    editor.state.doc.descendants((n) => {
      kinds.add(n.type.name)
      n.marks.forEach((m) => kinds.add(m.type.name))
    })
    for (const k of ['frontMatter', 'callout', 'wikiLink', 'inlineComment', 'commentBlock', 'inlineMath', 'mathBlock',
      'blockId', 'inlineFootnote', 'footnoteRef', 'footnoteDef', 'highlight']) {
      expect(kinds, k).toContain(k)
    }
  })

  it('does not hijack ordinary text that looks a little like Obsidian syntax', () => {
    const md = 'It costs $5 and $6, 2^10 is big, a == b, 50% off.\n'
    expect(tidy(roundTrip(md))).toBe(md)
  })

  it('edits inside a callout and a footnote keep their markers', () => {
    const editor = new Editor({
      extensions: extensions(),
      content: '> [!warning]- Careful\n> body\n\n[^1]: note\n',
      contentType: 'markdown',
    })
    open.push(editor)
    editor.commands.insertContentAt(editor.state.doc.child(0).firstChild.nodeSize, 'X')
    expect(editor.getMarkdown()).toContain('> [!warning]- Careful\n> ')
    expect(editor.getMarkdown()).toContain('[^1]: note')
  })
})
