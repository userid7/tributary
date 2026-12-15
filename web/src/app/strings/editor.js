// Edit screen and toolbar (ticket 20). Own file so the page view does not load it.
export const edit = {
  heading: 'Edit page',
  title: 'Title',
  summary: 'What changed (optional)',
  summaryHint: 'Shown in the page history.',
  save: 'Save page',
  saving: 'Saving…',
  cancel: 'Cancel',
  loading: 'Loading the page…',
  loadingEditor: 'Loading the editor…',
  deniedTitle: "You can't edit this page",
  denied: 'Only editors and admins of this space can edit pages.',
  titleMissing: 'Enter a title for the page.',
  titleLong: 'The title can be at most 200 characters.',
  failTitle: 'Not saved.',
  fail: 'Your changes are still here. Check your connection and save again.',
  staleTitle: 'Not saved: someone saved this page first.',
  stale: 'Your changes are still here. Copy your text, open the page again to see their version, then edit again.',
  editorFailTitle: "Couldn't load the editor.",
  editorFail: 'Reload the page to try again.',
}

export const toolbar = {
  label: 'Formatting',
  editor: 'Page content',
  heading1: 'Heading 1',
  heading2: 'Heading 2',
  heading3: 'Heading 3',
  bold: 'Bold',
  italic: 'Italic',
  strike: 'Strikethrough',
  code: 'Inline code',
  link: 'Link',
  linkPrompt: 'Link address (leave empty to remove the link)',
  bulletList: 'Bulleted list',
  orderedList: 'Numbered list',
  taskList: 'Task list',
  table: 'Insert table',
  codeBlock: 'Code block',
}

export const mermaidEditor = {
  diagram: 'Mermaid diagram',
  preview: 'Live preview',
  rendering: 'Rendering diagram…',
  errorTitle: 'Diagram error',
  empty: 'Type Mermaid syntax above to preview.',
}
