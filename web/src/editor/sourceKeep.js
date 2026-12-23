// Saving never rewrites Markdown the user did not touch (review finding M4). The text a page
// loaded with is cut into its top-level blocks (one group per marked token). On save, a run of
// blocks that still equals a loaded group is written from the original source; only blocks that
// were edited, added or moved go through the Tiptap serialiser.
//
// This reads three members of @tiptap/markdown's MarkdownManager that its typings mark private
// (`activeParseLexer`, `parseToken`, `createImplicitEmptyParagraphsFromSpace`) so that it can
// ask how many editor nodes each token became. The package is pinned (3.35.2). Everything is
// checked: if the groups do not rebuild exactly the document the editor loaded, `ok` is false and
// `getMarkdown()` is the plain `editor.getMarkdown()`, which is the old behaviour, never worse.
import { extractAbsorbedBlankLines } from '@tiptap/markdown'

/** The loaded source as [{ nodes: ProseMirror nodes, raw: source text }], or null if it cannot be cut safely. */
function cut(editor, markdown) {
  const manager = editor.markdown
  const lexer = manager.createLexer()
  const tokens = extractAbsorbedBlankLines(lexer.lex(markdown))
  if (tokens.map((t) => t.raw ?? '').join('') !== markdown.replace(/\r\n?/g, '\n')) return null
  const real = tokens.flatMap((t, i) => (t.type === 'space' ? [] : [i]))
  const previous = manager.activeParseLexer
  manager.activeParseLexer = lexer
  const groups = []
  let lead = ''
  try {
    tokens.forEach((token, i) => {
      const raw = token.raw ?? ''
      let json
      if (token.type === 'space') {
        const before = real.filter((r) => r < i).pop() ?? -1
        const after = real.find((r) => r > i) ?? -1
        json = manager.createImplicitEmptyParagraphsFromSpace(token, before, after)
        // The blank lines belong to the block before them; the paragraphs they make are empty.
        if (groups.length) groups[groups.length - 1].raw += raw
        else lead += raw
        for (const p of json) groups.push({ json: [p], raw: '' })
        return
      }
      const parsed = manager.parseToken(token, true)
      json = parsed === null ? [] : Array.isArray(parsed) ? parsed : [parsed]
      // A token that makes no node (a link reference definition) rides with the block before it.
      if (!json.length) {
        if (groups.length) groups[groups.length - 1].raw += raw
        else lead += raw
        return
      }
      groups.push({ json, raw })
    })
  } finally {
    manager.activeParseLexer = previous
  }
  if (groups.length) groups[0].raw = lead + groups[0].raw
  try {
    return groups.map((g) => ({ nodes: g.json.map((j) => editor.schema.nodeFromJSON(j)), raw: g.raw }))
  } catch {
    return null
  }
}

/** Ties the editor to the source it loaded. `getMarkdown()` replaces `editor.getMarkdown()`. */
export function keepSource(editor, markdown) {
  const groups = markdown ? safely(() => cut(editor, markdown)) : null
  const doc = editor.state.doc
  const loaded = groups?.flatMap((g) => g.nodes) ?? []
  // The groups must rebuild the loaded document (a trailing empty paragraph may be extra).
  const ok = Boolean(groups) && loaded.length <= doc.childCount && loaded.every((n, i) => n.eq(doc.child(i)))

  const plain = () => editor.getMarkdown()
  if (!ok) return { ok: false, getMarkdown: plain }

  function getMarkdown() {
    const now = editor.state.doc
    const pieces = []
    let run = []
    const flush = () => {
      if (!run.length) return
      pieces.push({ text: editor.markdown.serialize({ type: 'doc', content: run.map((n) => n.toJSON()) }).replace(/^\n+/, ''), kept: false })
      run = []
    }
    let from = 0
    let i = 0
    while (i < now.childCount) {
      const hit = find(groups, from, now, i)
      if (hit < 0) {
        run.push(now.child(i))
        i++
        continue
      }
      flush()
      pieces.push({ text: groups[hit].raw, kept: true })
      i += groups[hit].nodes.length
      from = hit + 1
    }
    flush()
    const out = join(pieces)
    // A rewritten last block keeps the file's final newline.
    return out && markdown.endsWith('\n') && !out.endsWith('\n') ? `${out}\n` : out
  }
  return { ok: true, getMarkdown }
}

// The first group at or after `from` whose nodes are exactly the current blocks from `i` on.
function find(groups, from, now, i) {
  for (let g = from; g < groups.length; g++) {
    const { nodes } = groups[g]
    if (i + nodes.length > now.childCount) continue
    if (nodes.every((n, k) => n.eq(now.child(i + k)))) return g
  }
  return -1
}

// Original pieces tile the source and are joined as they are. A rewritten piece gets one blank
// line between it and its neighbours, unless the text already has one.
function join(pieces) {
  let out = ''
  let last = null
  for (const piece of pieces) {
    if (!piece.text) continue
    if (out && !(last.kept && piece.kept) && !out.endsWith('\n\n')) out += out.endsWith('\n') ? '\n' : '\n\n'
    out += piece.text
    last = piece
  }
  return out
}

function safely(fn) {
  try {
    return fn()
  } catch {
    return null
  }
}
