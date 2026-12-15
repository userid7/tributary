export const pageView = {
  loading: 'Loading the page…',
  notFoundTitle: 'Not found',
  notFound: "This page doesn't exist, or you don't have access to it.",
  backToSpace: 'Back to the space',
  errorTitle: "Couldn't load this page.",
  error: 'Reload the page, or check that the server is running.',
  retry: 'Try again',
  newPage: 'New page',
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

export const tree = {
  pages: 'Pages',
  label: 'Pages',
  newPage: 'New page',
  close: 'Close',
  loading: 'Loading pages…',
  empty: 'This space has no pages yet.',
  createFirst: 'Create the first page',
  error: "Couldn't load pages. Reload the page, or check that the server is running.",
  retry: 'Try again',
}
