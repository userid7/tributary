export const pageView = {
  loading: 'Loading the page…',
  notFoundTitle: 'Not found',
  notFound: "This page doesn't exist, or you don't have access to it.",
  backToSpace: 'Back to the space',
  errorTitle: "Couldn't load this page.",
  error: 'Reload the page, or check that the server is running.',
  retry: 'Try again',
  newPage: 'New page',
  edit: 'Edit page',
  breadcrumbs: 'Breadcrumbs',
}

export const actor = {
  created: 'Created by',
  edited: 'Edited by',
  via: (client) => `via ${client}`,
}

export const content = {
  copy: 'Copy',
  copied: 'Copied',
  diagram: 'Mermaid diagram',
  openDiagram: 'Open full size',
  loadingDiagram: 'Rendering diagram…',
  diagramError: 'Diagram error',
  close: 'Close',
}

export const create = {
  heading: 'New page',
  underParent: (title) => `Under ${title}`,
  title: 'Title',
  markdown: 'Content (Markdown)',
  submit: 'Create page',
  busy: 'Creating page…',
  cancel: 'Cancel',
  titleMissing: 'Enter a title for the page.',
  titleLong: 'The title can be at most 200 characters.',
  failTitle: 'Page not created.',
  fail: 'Check your connection and try again. Your text is kept.',
  deniedTitle: "You can't create pages here",
  denied: 'Only editors and admins of this space can create pages.',
  loading: 'Loading the space…',
}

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
