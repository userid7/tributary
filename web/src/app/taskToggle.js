import { api } from './api.js'
import { pushToast } from '../ui/toast.svelte.js'
import { tasks as t } from './strings/tasks.js'

// A list item line that holds a task box: quote marks and indent, a bullet or number, then `[` ` ` or `x` `]`.
const TASK = /^((?:\s*>)*\s*(?:[-*+]|\d{1,9}[.)])\s+\[)[ xX](\])/

/**
 * `markdown` with the box on `line` (1-based, the `data-line` the server writes on the box) set or cleared.
 * Only that one character changes. Returns null when the line holds no task box, so a wrong number never
 * edits some other line.
 */
export function tickLine(markdown, line, checked) {
  const lines = markdown.split('\n')
  const text = lines[line - 1]
  if (text === undefined || !TASK.test(text)) return null
  lines[line - 1] = text.replace(TASK, `$1${checked ? 'x' : ' '}$2`)
  return lines.join('\n')
}

/**
 * Saves one tick through the page update, on the version the page was read at. Returns the saved page, or
 * null after telling the person why nothing was saved (a newer version exists, or the save failed).
 */
export async function tickTask(spaceKey, page, line, checked, reload) {
  const markdown = tickLine(page.markdown, line, checked)
  const res = markdown === null
    ? { ok: false, status: 0 }
    : await api.put(`/api/spaces/${encodeURIComponent(spaceKey)}/pages/${page.id}`, {
        markdown,
        summary: checked ? t.ticked : t.unticked,
        base_version: page.version,
      })
  if (res.ok) return res.data.page
  const conflict = res.status === 409
  pushToast({ message: conflict ? t.changed : t.failed, action: conflict ? { label: t.reload, onclick: reload } : undefined })
  return null
}
