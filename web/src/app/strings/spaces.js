export const roles = { admin: 'Admin', editor: 'Editor', viewer: 'Viewer' }

export const space = {
  // here, not in settings.js, so the Space first load does not pull every settings string
  openSettings: 'Space settings',
  back: 'Your spaces',
  logout: 'Log out',
  loading: 'Loading the space…',
  notFoundTitle: 'Not found',
  notFound: "This page doesn't exist, or you don't have access to it.",
  home: 'Back to Home',
  errorTitle: "Couldn't load this space.",
  error: 'Reload the page, or check that the server is running.',
  retry: 'Try again',
  noDescription: 'No description yet.',
  pagesHeading: 'Top-level pages',
  emptyTitle: 'This space has no pages yet.',
  emptyEditor: 'Create the first page to start writing.',
  emptyViewer: 'An editor of this space can add the first page.',
  createPage: 'Create the first page',
  subpages: (n) => (n === 1 ? '1 subpage' : `${n} subpages`),
  recentHeading: (name) => `Recent changes in ${name}`,
  ticketsOff: 'Tickets are off in this space.',
  ticketsOn: 'Turn on tickets',
  ticketsOnDone: (prefix) => `Tickets are on. The first key is ${prefix}-1.`,
  openTickets: 'Open tickets',
  ticketsOnFail: 'Tickets are still off. Check your connection and try again.',
}
