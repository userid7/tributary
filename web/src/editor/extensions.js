// The editor's Tiptap config, shared by the editor part and the round-trip test so the test
// checks exactly what ships. Obsidian syntax lives in obsidian.js; Mermaid comes in a later ticket.
import StarterKit from '@tiptap/starter-kit'
import { Markdown } from '@tiptap/markdown'
import { TableKit } from '@tiptap/extension-table'
import { TaskList, TaskItem } from '@tiptap/extension-list'
import { obsidianExtensions } from './obsidian.js'
import { MermaidPreviewExtension } from './mermaidNodeView.js'
import { ImageNode } from './imageNode.js'
import { CompactTable } from './compactTable.js'
import { UploadPlaceholderNode } from './uploadNodeView.js'
import { MentionSuggestion, PageLinkSuggestion } from './mentionSuggestion.js'

export const extensions = (options = {}) => [
  StarterKit.configure({ link: { openOnClick: false } }),
  TableKit.configure({ table: false }),
  CompactTable,
  TaskList,
  TaskItem.configure({ nested: true }),
  Markdown,
  ...obsidianExtensions(),
  MermaidPreviewExtension.configure({ labels: options.mermaidLabels }),
  ImageNode,
  UploadPlaceholderNode.configure({ maxMb: options.maxMb ?? 25 }),
  // The @ picker's hooks; without them (the round-trip test) there is no suggestion.
  ...(options.mention ? [MentionSuggestion.configure(options.mention)] : []),
  // The [[ picker's hooks, the same way.
  ...(options.pageLink ? [PageLinkSuggestion.configure(options.pageLink)] : []),
]
