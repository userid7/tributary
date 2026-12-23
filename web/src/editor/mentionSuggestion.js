// The @ and [[ suggestions: ProseMirror plugins that report the word before the cursor and hand
// arrow, Enter, Tab and Escape keys to the picker while it is open. There is no suggestion
// package in the stack, and the rule is small (app/mentions.js has the shared part).
import { Extension } from '@tiptap/core'
import { Plugin, PluginKey } from '@tiptap/pm/state'
import { mentionToken } from '../app/mentions.js'

// The plain text before an empty cursor, or null in code and for a range selection. Atoms (wiki
// links, images) count as one character that is never part of a name.
function textBefore(state) {
  const { selection } = state
  if (!selection.empty) return null
  const { $from } = selection
  const block = $from.parent
  if (!block.isTextblock || block.type.spec.code) return null
  if ($from.marks().some((m) => m.type.name === 'code')) return null
  return { $from, before: block.textBetween(0, $from.parentOffset, undefined, '\ufffc') }
}

/** { from, to, query } for the @word that ends at an empty cursor in plain text, else null. */
export function tokenAt(state) {
  const text = textBefore(state)
  if (!text) return null
  const token = mentionToken(text.before, text.before.length)
  if (!token) return null
  return { from: text.$from.pos - (token.end - token.start), to: text.$from.pos, query: token.query }
}

// `[[` and what follows it, up to the cursor. A `]`, `|`, `#` or line end closes it: from there on
// the user is writing an alias or a heading, which the picker does not help with.
const OPEN_LINK = /\[\[([^[\]|#\n]*)$/

/** { from, to, query } for the [[word that ends at an empty cursor in plain text, else null. */
export function linkAt(state) {
  const text = textBefore(state)
  const m = text && OPEN_LINK.exec(text.before)
  if (!m) return null
  return { from: text.$from.pos - m[0].length, to: text.$from.pos, query: m[1] }
}

function suggestion(name, find) {
  return Extension.create({
    name,
    addOptions: () => ({ onchange: () => {}, onkeydown: () => false }),
    addProseMirrorPlugins() {
      const options = this.options
      return [
        new Plugin({
          key: new PluginKey(name),
          view: () => ({
            update: (view) => options.onchange(find(view.state), view),
            destroy: () => options.onchange(null, null),
          }),
          props: { handleKeyDown: (_view, event) => options.onkeydown(event) },
        }),
      ]
    },
  })
}

export const MentionSuggestion = suggestion('mentionSuggestion', tokenAt)
export const PageLinkSuggestion = suggestion('pageLinkSuggestion', linkAt)
