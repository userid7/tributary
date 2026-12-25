// The Reports tab and its two charts (DESIGN 5.25). Loaded with them.
export const reports = {
  showNumbers: 'Show the numbers',
  retry: 'Try again',
  error: 'Reload the page, or check that the server is running.',
  busy: 'Updating…',
  legendLabel: 'Legend',
}

export const velocity = {
  title: 'How much did we finish in each sprint?',
  loading: 'Loading velocity…',
  errorTitle: "Couldn't load velocity.",
  emptyTitle: 'No finished sprints yet.',
  empty: 'Velocity shows up after you complete a sprint.',
  openBacklog: 'Open the Backlog',
  noPoints: 'These sprints have no points, so this counts tickets.',
  committed: 'Committed',
  completed: 'Completed',
  sprint: 'Sprint',
  chart: (unit) => `Committed and completed ${unit} per sprint`,
  one: (name, done, all, unit) => `${name}: ${done} ${unit} done of ${all} committed.`,
  many: (k, avg, min, max, unit) => `Last ${k} sprints: ${avg} ${unit} done on average, between ${min} and ${max}.`,
  manySame: (k, avg, unit) => `Last ${k} sprints: ${avg} ${unit} done in each.`,
  tip: (name, what, v, unit) => `${name}, ${what}: ${v} ${unit}`,
}

export const flow = {
  title: 'How is work moving from to do to done?',
  loading: 'Loading the flow…',
  errorTitle: "Couldn't load the flow.",
  emptyTitle: 'No tickets yet.',
  empty: 'The chart fills in as tickets are created and move through the statuses.',
  range: 'Time range',
  days: (k) => `${k} days`,
  todo: 'To do',
  inProgress: 'In progress',
  done: 'Done',
  day: 'Day',
  chart: (days) => `Tickets per status over the last ${days} days`,
  summary: (todo, prog, done, delta, days) => {
    const moved = delta === 0 ? 'Done did not change' : `Done ${delta > 0 ? 'grew' : 'fell'} by ${Math.abs(delta)}`
    return `Now: ${todo} to do, ${prog} in progress, ${done} done. ${moved} in the last ${days} days.`
  },
}

