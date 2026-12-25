// Page tree sidebar and drawer (ticket 19).
export const tree = {
  pages: 'Pages',
  label: 'Pages',
  newPage: 'New page',
  close: 'Close',
  bar: (name) => `${name}: pages and tickets`,
  loading: 'Loading pages…',
  empty: 'This space has no pages yet.',
  createFirst: 'Create the first page',
  error: "Couldn't load pages. Reload the page, or check that the server is running.",
  retry: 'Try again',
  spaceLine: (n) => (n === undefined ? 'Space' : `Space · ${n} ${n === 1 ? 'page' : 'pages'}`),
  footLabel: 'Space',
  tickets: 'Tickets',
  // The same words as app/strings/ticketNav.js: importing it here would split it into a chunk of its own.
  views: { board: 'Board', backlog: 'Backlog', list: 'List', epics: 'Epics', reports: 'Reports' },
  recent: 'Recent changes',
  trash: 'Trash',
  settings: 'Space settings',
  template: 'Template',
}
