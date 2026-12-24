// Comments on selected text (DESIGN 5.24a): turn a selection into an anchor {quote, prefix, suffix}, and
// an anchor back into marks on the page. Loaded only after the first selection, or when the page has
// inline comments. The text is the rendered text with whitespace runs collapsed to one space, outside
// code blocks, which is what the server's `markdown::plain_text` also produces.

export const CONTEXT = 32
export const MAX_QUOTE = 500
const SKIP = 'pre, button, script, style'

// The page text as one string, with where each character sits in the DOM.
export function build(root) {
  const nodes = []
  const offs = []
  const pos = new Map() // text node -> for each raw offset, the index in `text` of the next character
  let text = ''
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
    acceptNode: (n) => (n.parentElement.closest(SKIP) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT),
  })
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const raw = node.data
    const at = new Int32Array(raw.length + 1)
    for (let i = 0; i < raw.length; i++) {
      at[i] = text.length
      if (/\s/.test(raw[i])) {
        if (text && !text.endsWith(' ')) {
          text += ' '
          nodes.push(node)
          offs.push(i)
        }
      } else {
        text += raw[i]
        nodes.push(node)
        offs.push(i)
      }
    }
    at[raw.length] = text.length
    pos.set(node, at)
  }
  return { text: text.endsWith(' ') ? text.slice(0, -1) : text, nodes, offs, pos }
}

// The index in `text` of a DOM boundary (a text node and offset, or an element and child index): the
// first kept character at or after it.
function indexOf(idx, node, offset) {
  if (node.nodeType === Node.TEXT_NODE) return idx.pos.get(node)?.[offset]
  const child = node.childNodes[offset]
  const k = idx.nodes.findIndex((n) =>
    child
      ? n === child || child.compareDocumentPosition(n) & Node.DOCUMENT_POSITION_FOLLOWING
      : !node.contains(n) && node.compareDocumentPosition(n) & Node.DOCUMENT_POSITION_FOLLOWING,
  )
  return k < 0 ? idx.text.length : k
}

// The anchor of the current selection inside `root`, or null (empty, outside the content, in code, too long).
export function anchorOf(root, selection = getSelection()) {
  if (!selection || selection.rangeCount === 0 || selection.isCollapsed) return null
  const range = selection.getRangeAt(0)
  if (!root.contains(range.commonAncestorContainer)) return null
  const el = range.commonAncestorContainer.nodeType === Node.TEXT_NODE ? range.commonAncestorContainer.parentElement : range.commonAncestorContainer
  if (el.closest(SKIP)) return null
  const idx = build(root)
  let start = indexOf(idx, range.startContainer, range.startOffset)
  let end = indexOf(idx, range.endContainer, range.endOffset)
  if (start === undefined || end === undefined) return null
  while (start < end && idx.text[start] === ' ') start++
  while (end > start && idx.text[end - 1] === ' ') end--
  if (end <= start || end - start > MAX_QUOTE) return null
  return {
    quote: idx.text.slice(start, end),
    prefix: idx.text.slice(Math.max(0, start - CONTEXT), start),
    suffix: idx.text.slice(end, end + CONTEXT),
  }
}

const tail = (a, b) => {
  let n = 0
  while (n < a.length && n < b.length && a[a.length - 1 - n] === b[b.length - 1 - n]) n++
  return n
}
const head = (a, b) => {
  let n = 0
  while (n < a.length && n < b.length && a[n] === b[n]) n++
  return n
}

// Where the anchor's quote sits now: the occurrence whose surroundings match best, or null.
export function find(idx, { quote, prefix = '', suffix = '' }) {
  let best = null
  for (let at = idx.text.indexOf(quote); at !== -1; at = idx.text.indexOf(quote, at + 1)) {
    const end = at + quote.length
    const score = tail(idx.text.slice(Math.max(0, at - CONTEXT), at), prefix) + head(idx.text.slice(end, end + CONTEXT), suffix)
    if (!best || score > best.score) best = { start: at, end, score }
  }
  return best
}

export function clearMarks(root) {
  for (const m of root.querySelectorAll('mark.inline-mark')) m.replaceWith(...m.childNodes)
  root.normalize()
}

// Marks every open anchored comment (`items`: [{ id, anchor }]) and answers the ids it found.
// `name` is the accessible name of a mark.
export function markAll(root, items, name) {
  clearMarks(root)
  const found = new Set()
  for (const { id, anchor } of items) {
    const idx = build(root)
    const hit = find(idx, anchor)
    if (!hit) continue
    found.add(id)
    // One mark per text node the quote crosses (a mark cannot span elements).
    const pieces = []
    for (let k = hit.start; k < hit.end; k++) {
      const last = pieces[pieces.length - 1]
      if (last && last.node === idx.nodes[k]) last.to = idx.offs[k] + 1
      else pieces.push({ node: idx.nodes[k], from: idx.offs[k], to: idx.offs[k] + 1 })
    }
    for (const { node, from, to } of pieces.reverse()) {
      const range = document.createRange()
      range.setStart(node, from)
      range.setEnd(node, to)
      const mark = document.createElement('mark')
      mark.className = 'inline-mark'
      mark.dataset.comment = String(id)
      mark.tabIndex = 0
      mark.setAttribute('role', 'button')
      mark.setAttribute('aria-label', name)
      range.surroundContents(mark)
    }
  }
  return found
}
