// The board screen and its filters (DESIGN 5.25). Loaded with the board.
export const board = {
  heading: 'Board',
  loading: 'Loading the board…',
  errorTitle: "Couldn't load the board.",
  error: 'Reload the page, or check that the server is running.',
  retry: 'Try again',
  filterError: (message) => `These filters did not work: ${message}`,
  clearFilters: 'Clear filters',
  createTicket: 'Create ticket',
  filteredEmpty: 'No tickets match these filters.',
  emptyTitle: 'No tickets on the board.',
  emptySprint: 'No tickets are in this sprint yet. Add them from the Backlog.',
  emptyOpen: 'Create the first ticket, or import from Jira or Taiga with trib import.',
  emptyViewer: 'An editor of this space can create the first one.',
  openBacklog: 'Open the Backlog',
  tooMany: (n) => `Showing the first ${n} tickets. Use a filter to narrow the board.`,
  moveFailed: 'Not moved. Check your connection and try again.',
  moveRefused: (message) => `Not moved. ${message}`,
  moved: (key, status, pos, total) => `${key} moved to ${status}, position ${pos} of ${total}.`,
  dismiss: 'Dismiss',
}

export const boardFilters = {
  label: 'Board filters',
}
