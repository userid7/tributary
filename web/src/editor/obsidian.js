// Obsidian Markdown for the editor: wiki links, callouts, footnotes, highlights, comments, math,
// block ids and front matter. Anything not worth a real editing UI is a raw atom that keeps its
// source text and writes it back byte for byte. See SPEC section 7 and FRONTEND section 9.
import { Node, Mark } from '@tiptap/core'
import { toolbar } from '../app/strings/editor.js'

// An inline atom that stores the exact source text in `raw`.
function rawInline(name, find, label) {
  const start = (src) => src.search(find)
  return Node.create({
    name,
    group: 'inline',
    inline: true,
    atom: true,
    selectable: true,
    addAttributes: () => ({ raw: { default: '' } }),
    parseHTML: () => [{ tag: `span[data-raw="${name}"]`, getAttrs: (el) => ({ raw: el.textContent }) }],
    renderHTML: ({ node }) => ['span', { 'data-raw': name, class: `raw raw-${label}` }, node.attrs.raw],
    markdownTokenizer: {
      name,
      level: 'inline',
      start,
      tokenize(src) {
        const m = new RegExp(`^(?:${find.source})`).exec(src)
        if (m) return { type: name, raw: m[0], text: m[0] }
      },
    },
    parseMarkdown: (token) => ({ type: name, attrs: { raw: token.text } }),
    renderMarkdown: (node) => node.attrs.raw,
  })
}

// A block atom holding the exact source text. `find` must match from the start of the block;
// `only` limits where it may start (front matter: first block only).
function rawBlock(name, find, label, first = false) {
  return Node.create({
    name,
    group: 'block',
    atom: true,
    selectable: true,
    addAttributes: () => ({ raw: { default: '' } }),
    parseHTML: () => [{ tag: `pre[data-raw="${name}"]`, getAttrs: (el) => ({ raw: el.textContent }) }],
    renderHTML: ({ node }) => ['pre', { 'data-raw': name, class: `raw raw-${label}` }, node.attrs.raw],
    markdownTokenizer: {
      name,
      level: 'block',
      start: (src) => (first ? -1 : src.search(new RegExp(find.source, 'm'))),
      tokenize(src, tokens) {
        if (first && tokens.length) return
        const m = find.exec(src)
        if (m) return { type: name, raw: m[0], text: m[1] }
      },
    },
    parseMarkdown: (token) => ({ type: name, attrs: { raw: token.text } }),
    renderMarkdown: (node) => node.attrs.raw,
  })
}

export const FrontMatter = rawBlock('frontMatter', /^(---\n[\s\S]*?\n---)[ \t]*(?:\n|$)/, 'front-matter', true)
export const MathBlock = rawBlock('mathBlock', /^(\$\$\n[\s\S]*?\n\$\$)[ \t]*(?:\n|$)/, 'math')
export const CommentBlock = rawBlock('commentBlock', /^(%%\n[\s\S]*?\n%%)[ \t]*(?:\n|$)/, 'comment')

// [[a]], [[a|b]], [[a#h]], [[a#^id]], [[space:a]] and ![[embed]]
export const WikiLink = rawInline('wikiLink', /!?\[\[[^[\]\n]+\]\]/, 'wikilink')
export const InlineComment = rawInline('inlineComment', /%%[^\n]+?%%/, 'comment')
export const InlineMath = rawInline('inlineMath', /\$\$[^\n]+?\$\$|\$(?![\s$])[^$\n]*[^\s$]\$/, 'math')
export const BlockId = rawInline('blockId', /(?: |^)\^[A-Za-z0-9-]+(?=\n|$)/, 'block-id')
export const InlineFootnote = rawInline('inlineFootnote', /\^\[[^\]\n]+\]/, 'footnote')
export const FootnoteRef = rawInline('footnoteRef', /\[\^[^\]\s]+\](?!:)/, 'footnote')

// ==highlight== wraps editable text.
export const Highlight = Mark.create({
  name: 'highlight',
  parseHTML: () => [{ tag: 'mark' }],
  renderHTML: () => ['mark', 0],
  markdownTokenizer: {
    name: 'highlight',
    level: 'inline',
    start: (src) => src.indexOf('=='),
    tokenize(src, _tokens, lexer) {
      const m = /^==(?!\s)([^=\n]+?)==/.exec(src)
      if (m) return { type: 'highlight', raw: m[0], text: m[1], tokens: lexer.inlineTokens(m[1]) }
    },
  },
  parseMarkdown: (token, h) => h.applyMark('highlight', h.parseInline(token.tokens || [])),
  renderMarkdown: (node, h) => `==${h.renderChildren(node)}==`,
})

// [^id]: text. One line of inline content per definition.
export const FootnoteDef = Node.create({
  name: 'footnoteDef',
  group: 'block',
  content: 'inline*',
  addAttributes: () => ({ id: { default: '' } }),
  parseHTML: () => [{ tag: 'p[data-footnote-def]', getAttrs: (el) => ({ id: el.getAttribute('data-footnote-def') }) }],
  renderHTML: ({ node }) => ['p', { 'data-footnote-def': node.attrs.id, class: 'footnote-def' }, 0],
  markdownTokenizer: {
    name: 'footnoteDef',
    level: 'block',
    start: (src) => src.search(/^\[\^[^\]\s]+\]:/m),
    tokenize(src, _tokens, lexer) {
      const m = /^\[\^([^\]\s]+)\]:[ \t]*([^\n]*)(?:\n|$)/.exec(src)
      if (m) return { type: 'footnoteDef', raw: m[0], id: m[1], tokens: lexer.inlineTokens(m[2]) }
    },
  },
  parseMarkdown: (token, h) => ({ type: 'footnoteDef', attrs: { id: token.id }, content: h.parseInline(token.tokens || []) }),
  renderMarkdown: (node, h) => `[^${node.attrs.id}]: ${h.renderChildren(node.content ?? [])}`,
})

// The five looks of DESIGN 5.7; mirrors `look()` in src/domain/markdown/render.rs. Unknown is a note.
const LOOKS = {
  tip: 'tip', hint: 'tip', success: 'tip', check: 'tip', done: 'tip', example: 'tip',
  question: 'important', help: 'important', faq: 'important', important: 'important',
  warning: 'warning', attention: 'warning',
  danger: 'caution', error: 'caution', failure: 'caution', fail: 'caution', missing: 'caution', bug: 'caution', caution: 'caution',
}
export const calloutLook = (type) => LOOKS[type.toLowerCase()] ?? 'note'

// > [!type]- Title, with the body as real blocks. `fold` is '', '+' or '-'.
export const Callout = Node.create({
  name: 'callout',
  group: 'block',
  content: 'block+',
  defining: true,
  addAttributes: () => ({ type: { default: 'note' }, fold: { default: '' }, title: { default: '' } }),
  parseHTML: () => [{ tag: 'div[data-callout]', contentElement: '.callout-content', getAttrs: (el) => ({
    type: el.getAttribute('data-callout'),
    fold: el.getAttribute('data-fold') ?? '',
    title: el.getAttribute('data-title') ?? '',
  }) }],
  renderHTML: ({ node }) => {
    const { type, fold, title } = node.attrs
    return [
      'div',
      { 'data-callout': type, 'data-fold': fold, 'data-title': title, class: `callout callout-${calloutLook(type)}` },
      ['div', { class: 'callout-title', contenteditable: 'false' }, title || type.charAt(0).toUpperCase() + type.slice(1)],
      ['div', { class: 'callout-content' }, 0],
    ]
  },
  markdownTokenizer: {
    name: 'callout',
    level: 'block',
    start: (src) => src.search(/^> ?\[![\w-]+\]/m),
    tokenize(src, _tokens, lexer) {
      const m = /^> ?\[!([\w-]+)\]([+-]?)[ \t]*([^\n]*)(?:\n|$)((?:>.*(?:\n|$))*)/.exec(src)
      if (!m) return
      const body = m[4].split('\n').map((l) => l.replace(/^> ?/, '')).join('\n')
      return { type: 'callout', raw: m[0], calloutType: m[1], fold: m[2], title: m[3].trimEnd(), tokens: lexer.blockTokens(body) }
    },
  },
  parseMarkdown: (token, h) => {
    const content = h.parseChildren(token.tokens || [])
    return {
      type: 'callout',
      attrs: { type: token.calloutType, fold: token.fold, title: token.title },
      content: content.length ? content : [{ type: 'paragraph' }],
    }
  },
  // The title is a text field above the body: a title-only callout (empty body) is common, and
  // before this the title could not be edited at all.
  addNodeView() {
    return ({ node: first, editor, getPos }) => {
      const dom = document.createElement('div')
      const bar = document.createElement('div')
      bar.className = 'callout-title'
      bar.contentEditable = 'false'
      const input = document.createElement('input')
      input.type = 'text'
      input.className = 'callout-title-input'
      input.setAttribute('aria-label', toolbar.calloutTitle)
      input.autocomplete = 'off'
      bar.append(input)
      const content = document.createElement('div')
      content.className = 'callout-content'
      dom.append(bar, content)

      const paint = (n) => {
        const { type, fold, title } = n.attrs
        dom.className = `callout callout-${calloutLook(type)}`
        dom.dataset.callout = type
        dom.dataset.fold = fold
        input.placeholder = type.charAt(0).toUpperCase() + type.slice(1)
        if (input.value !== title) input.value = title
      }
      paint(first)

      input.addEventListener('input', () => {
        const pos = getPos()
        if (typeof pos === 'number') editor.view.dispatch(editor.state.tr.setNodeAttribute(pos, 'title', input.value.replace(/\s+/g, ' ')))
      })
      input.addEventListener('keydown', (event) => {
        if (event.key !== 'Enter' && event.key !== 'ArrowDown') return
        event.preventDefault()
        const pos = getPos()
        if (typeof pos === 'number') editor.chain().focus().setTextSelection(pos + 2).run()
      })

      return {
        dom,
        contentDOM: content,
        update(updated) {
          if (updated.type !== first.type) return false
          paint(updated)
          return true
        },
        stopEvent: (event) => bar.contains(event.target),
        ignoreMutation: (mutation) => !content.contains(mutation.target),
      }
    }
  },
  // Enter or Backspace on the body's only, empty line must not lift it out: that would remove the
  // callout with its type and title (review finding M3). Enter steps below the callout instead.
  addKeyboardShortcuts() {
    const alone = (state) => {
      const { $from, empty } = state.selection
      if (!empty || $from.depth < 2 || $from.parent.content.size) return null
      const callout = $from.node(-1)
      return callout.type.name === 'callout' && callout.childCount === 1 ? { callout, after: $from.after(-1) } : null
    }
    return {
      Enter: ({ editor }) => {
        const hit = alone(editor.state)
        if (!hit) return false
        const next = editor.state.doc.nodeAt(hit.after)
        const chain = editor.chain()
        if (!(next?.type.name === 'paragraph' && next.content.size === 0)) chain.insertContentAt(hit.after, { type: 'paragraph' })
        return chain.setTextSelection(hit.after + 1).run()
      },
      Backspace: ({ editor }) => {
        const hit = alone(editor.state)
        return Boolean(hit && hit.callout.attrs.title.trim())
      },
    }
  },
  renderMarkdown: (node, h) => {
    const { type, fold, title } = node.attrs
    const head = `> [!${type}]${fold}${title ? ` ${title}` : ''}`
    const body = h.renderChildren(node.content ?? [], '\n\n').trim()
    if (!body || body === '&nbsp;') return head
    return `${head}\n${body.split('\n').map((l) => (l ? `> ${l}` : '>')).join('\n')}`
  },
})

export const obsidianExtensions = () => [
  FrontMatter, MathBlock, CommentBlock, Callout, FootnoteDef,
  WikiLink, InlineComment, InlineMath, BlockId, InlineFootnote, FootnoteRef, Highlight,
]
