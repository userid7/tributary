// The [[ page picker's data (review finding M9): the space's page titles from the tree the
// sidebar already loads, filtered on the client. Loaded with the picker, never with a first load.
import { loadTree } from './spaceTree.svelte.js'

const ROWS = 8
// A [[link]] cannot hold these (the editor and the server read them as an alias, a heading or a
// bracket), so pages with them in the title are not offered.
const LINKABLE = /^[^[\]|#\n]+$/

/** Up to eight { id, title }: titles starting with the text first, then those with a word that does, then the rest. */
export function matchPages(pages, query) {
  const q = query.trim().toLowerCase()
  const rank = (title) => {
    const t = title.toLowerCase()
    return t.startsWith(q) ? 0 : t.includes(` ${q}`) || t.includes(`-${q}`) ? 1 : t.includes(q) ? 2 : -1
  }
  return pages
    .filter((p) => LINKABLE.test(p.title))
    .map((p) => ({ id: p.id, title: p.title, rank: rank(p.title) }))
    .filter((p) => p.rank >= 0)
    .sort((a, b) => a.rank - b.rank || a.title.localeCompare(b.title))
    .slice(0, ROWS)
    .map(({ id, title }) => ({ id, title }))
}

/** { ok, pages } for the space's picker. */
export async function findPages(spaceKey, query) {
  const tree = await loadTree(spaceKey)
  return tree.status === 'ready' ? { ok: true, pages: matchPages(tree.pages, query) } : { ok: false, pages: [] }
}
