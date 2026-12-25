// What the board, backlog and sprint report show before their own content is there (DESIGN 6). Small: it is in their first load.
export const gate = {
  loading: 'Loading tickets…',
  errorTitles: { Board: "Couldn't load the board.", Backlog: "Couldn't load the backlog.", 'Sprint report': "Couldn't load the sprint report.", Reports: "Couldn't load reports." },
  error: 'Reload the page, or check that the server is running.',
  retry: 'Try again',
  offTitle: 'Tickets are off in this space.',
  offAdmin: 'Turn them on in Space settings, Tickets.',
  offOther: 'A space admin can turn them on in Space settings.',
  openSettings: 'Open ticket settings',
}
