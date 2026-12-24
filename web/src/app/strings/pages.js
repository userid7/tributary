export const pageView = {
  loading: 'Loading the page…',
  notFoundTitle: 'Not found',
  notFound: "This page doesn't exist, or you don't have access to it.",
  backToSpace: 'Back to the space',
  errorTitle: "Couldn't load this page.",
  error: 'Reload the page, or check that the server is running.',
  retry: 'Try again',
  attachFile: 'Attach file',
  history: 'History',
  watch: 'Watch',
  watching: 'Watching',
  newPage: 'New page',
  moveTo: 'Move to',
  moveToTrash: 'Move to trash',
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
  createPageLink: (title) => `Create the page "${title}"`,
  missingPage: 'No page has this title.',
}

export const create = {
  heading: 'New page',
  underParent: (title) => `Under ${title}`,
  title: 'Title',
  loadingEditor: 'Loading the editor…',
  editorFailTitle: "Couldn't load the editor.",
  editorFail: 'Check your connection and try again. Nothing has been created.',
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
