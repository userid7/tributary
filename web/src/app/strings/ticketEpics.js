// The Epics screen and the epic's ticket list (SPEC 17.1, DESIGN 5.25). Loaded with them.
export const epics = {
  heading: 'Epics',
  loading: 'Loading the epics…',
  errorTitle: "Couldn't load the epics.",
  error: 'Reload the page, or check that the server is running.',
  retry: 'Try again',
  createEpic: 'Create epic',
  emptyTitle: 'No epics yet.',
  emptyEditor: 'An epic groups tickets under one goal. Create the first one.',
  emptyViewer: 'An editor of this space can create the first one.',
  listLabel: 'Epics',
  tickets: (n) => (n === 1 ? '1 ticket' : `${n} tickets`),
  progressLabel: (key) => `Progress of ${key}`,
  progressLoading: 'Loading the progress…',
  progressError: "Couldn't load the progress.",
  noTickets: 'No tickets in this epic yet.',
  words: (s) => `${s.done} of ${s.total} done, ${s.points > 0 ? `${fmt(s.donePoints)} of ${fmt(s.points)} points` : 'no points'}`,
}

const fmt = (n) => String(Math.round(n * 10) / 10)

export const children = {
  heading: 'Tickets in this epic',
  loading: 'Loading the tickets of this epic…',
  error: "Couldn't load the tickets of this epic.",
}
