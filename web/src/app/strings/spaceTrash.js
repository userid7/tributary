export const deleteSpaceDialog = {
  title: 'Delete space',
  close: 'Close',
  cancel: 'Cancel',
  confirm: 'Delete space',
  busy: 'Deleting…',
  message: (name, key) =>
    `Delete "${name}" (${key})? It will disappear from Home, search and links for everyone. Its pages, roles and trash stay recoverable by a site admin, and the key stays reserved.`,
  typeLabel: (key) => `Type ${key} to confirm`,
  failTitle: 'Space not deleted.',
  fail: 'Check your connection and try again.',
  deletedToast: (name) => `Deleted "${name}".`,
}

export const deletedSpaces = {
  heading: 'Deleted spaces',
  note: 'Spaces deleted by a space admin stay hidden everywhere while keeping their key reserved. Restoring brings back the space with its pages, roles and trash.',
  tableLabel: 'Deleted spaces',
  columns: {
    space: 'Space',
    deletedBy: 'Deleted by',
    deletedAt: 'When',
    actions: 'Actions',
  },
  pageCount: (n) => (n === 1 ? '1 page' : `${n} pages`),
  unknownUser: 'Unknown',
  restore: 'Restore',
  restoring: 'Restoring…',
  loading: 'Loading deleted spaces…',
  emptyTitle: 'No deleted spaces.',
  empty: 'Spaces deleted by a space admin show up here until a site admin restores them.',
  errorTitle: "Couldn't load deleted spaces.",
  error: 'Reload the page, or check that the server is running.',
  retry: 'Try again',
  restoreFailTitle: 'Space not restored.',
  actionFail: 'Check your connection and try again.',
  restoredToast: (name) => `Restored "${name}".`,
}
