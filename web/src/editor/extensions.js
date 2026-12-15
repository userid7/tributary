// The editor's Tiptap config for standard Markdown, shared by the editor part and the
// round-trip test so the test checks exactly what ships. Wiki links, callouts and Mermaid
// nodes come in later tickets.
import StarterKit from '@tiptap/starter-kit'
import { Markdown } from '@tiptap/markdown'
import { TableKit } from '@tiptap/extension-table'
import { TaskList, TaskItem } from '@tiptap/extension-list'

export const extensions = () => [
  StarterKit.configure({ link: { openOnClick: false } }),
  TableKit,
  TaskList,
  TaskItem.configure({ nested: true }),
  Markdown,
]
