// The @ suggestion: a ProseMirror plugin that reports the @word before the cursor and hands
// arrow, Enter, Tab and Escape keys to the picker while it is open. There is no suggestion
// package in the stack, and the rule is small (app/mentions.js has the shared part).
import { Extension } from '@tiptap/core'
import { Plugin, PluginKey } from '@tiptap/pm/state'
import { mentionToken } from '../app/mentions.js'

/** { from, to, query } for the @word that ends at an empty cursor in plain text, else null. */
export function tokenAt(state) {
  const { selection } = state
  if (!selection.empty) return null
  const { $from } = selection
  const block = $from.parent
  if (!block.isTextblock || block.type.spec.code) return null
  if ($from.marks().some((m) => m.type.name === 'code')) return null
  // Atoms (wiki links, images) count as one character that is never part of a name.
  const before = block.textBetween(0, $from.parentOffset, undefined, '\ufffc')
  const token = mentionToken(before, before.length)
  if (!token) return null
  return { from: $from.pos - (token.end - token.start), to: $from.pos, query: token.query }
}

export const MentionSuggestion = Extension.create({
  name: 'mentionSuggestion',
  addOptions: () => ({ onchange: () => {}, onkeydown: () => false }),
  addProseMirrorPlugins() {
    const options = this.options
    return [
      new Plugin({
        key: new PluginKey('mentionSuggestion'),
        view: () => ({
          update: (view) => options.onchange(tokenAt(view.state), view),
          destroy: () => options.onchange(null, null),
        }),
        props: { handleKeyDown: (_view, event) => options.onkeydown(event) },
      }),
    ]
  },
})
