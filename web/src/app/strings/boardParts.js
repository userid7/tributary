// The board's cards and columns (DESIGN 5.25). Loaded with those parts.
export const card = {
  moveGroup: (key) => `Move ${key}`,
  move: 'Move',
  moveTo: (status) => `Move to ${status}`,
  up: 'Move up',
  down: 'Move down',
  unassigned: 'Unassigned',
  points: (n) => `${n} points`,
  moreLabels: (n) => `+${n}`,
  labels: 'Labels',
}

export const column = {
  empty: 'No tickets',
  points: (n) => `${n} pts`,
  count: (n) => `${n} ${n === 1 ? 'ticket' : 'tickets'}`,
  tabs: 'Board columns',
  tab: (name, n) => `${name} ${n}`,
}
