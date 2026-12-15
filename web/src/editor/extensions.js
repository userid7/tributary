// The editor's Tiptap config, shared by the editor part and the round-trip test so the test
// checks exactly what ships. Obsidian syntax lives in obsidian.js; Mermaid comes in a later ticket.
import StarterKit from '@tiptap/starter-kit'
import { Markdown } from '@tiptap/markdown'
import { TableKit } from '@tiptap/extension-table'
import { TaskList, TaskItem } from '@tiptap/extension-list'
import { obsidianExtensions } from './obsidian.js'

export const extensions = () => [
  StarterKit.configure({ link: { openOnClick: false } }),
  TableKit,
  TaskList,
  TaskItem.configure({ nested: true }),
  Markdown,
  ...obsidianExtensions(),
]
