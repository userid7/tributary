// Tables are written the way the docs write them: `| a | b |` rows and a `|---|---|` rule, with
// no padding, so an edited table stays close to the source (review finding M4). Tiptap's own
// renderer pads every cell to the column width and writes `| --- |`; this trims its output.
import { Table, renderTableToMarkdown } from '@tiptap/extension-table'

const cells = (line) => line.slice(1, line.endsWith('|') ? -1 : undefined).split(/(?<!\\)\|/)
const rule = (cell) => {
  const c = cell.trim()
  return `${c.startsWith(':') ? ':' : ''}${c.startsWith(':') && c.endsWith(':') ? '-' : c.startsWith(':') || c.endsWith(':') ? '--' : '---'}${c.endsWith(':') ? ':' : ''}`.replace(/^:--:$/, ':-:')
}

/** `| a    | b |\n| ---- | --- |` becomes `| a | b |\n|---|---|`. */
export function compactTable(markdown) {
  const lines = markdown.split('\n')
  let seen = 0
  return lines
    .map((line) => {
      if (!line.startsWith('|')) return line
      seen++
      const parts = cells(line)
      if (seen === 2) return `|${parts.map(rule).join('|')}|`
      return `| ${parts.map((c) => c.trim()).join(' | ')} |`
    })
    .join('\n')
}

export const CompactTable = Table.extend({
  renderMarkdown: (node, h) => compactTable(renderTableToMarkdown(node, h)),
})
