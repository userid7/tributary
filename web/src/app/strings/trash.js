export const deleteDialog = {
  title: 'Move to trash',
  close: 'Close',
  cancel: 'Cancel',
  confirm: 'Move to trash',
  busy: 'Moving…',
  message: (title, childCount) => {
    if (childCount === 0) {
      return `Move "${title}" to the trash? It has no child pages. A space admin can restore it from the trash.`
    }
    if (childCount === 1) {
      return `Move "${title}" and 1 child page to the trash? A space admin can restore them from the trash.`
    }
    return `Move "${title}" and ${childCount} child pages to the trash? A space admin can restore them from the trash.`
  },
  ticketMessage: (key, title, subtasks) => {
    const tail = subtasks === 0 ? '' : subtasks === 1 ? ' Its 1 sub-task goes with it.' : ` Its ${subtasks} sub-tasks go with it.`
    return `Move ${key} "${title}" to the trash?${tail} A space admin can restore it from the trash.`
  },
  failTitle: 'Page not moved to trash.',
  ticketFailTitle: 'Ticket not moved to trash.',
  fail: 'Check your connection and try again.',
  moved: (title) => `Moved "${title}" to the trash.`,
  undo: 'Undo',
  undone: (title) => `Restored "${title}".`,
  undoFail: 'Not restored. Open the trash in Space settings to restore it.',
}

export const trash = {
  tableLabel: 'Deleted pages',
  columns: {
    title: 'Page',
    deletedBy: 'Deleted by',
    deletedAt: 'When',
    actions: 'Actions',
  },
  childCount: (n) => (n === 1 ? '1 child page' : `${n} child pages`),
  unknownUser: 'Unknown',
  restore: 'Restore',
  restoring: 'Restoring…',
  purge: 'Purge',
  loading: 'Loading the trash…',
  emptyTitle: 'The trash is empty.',
  empty: 'Pages deleted in this space show up here until an admin restores or purges them.',
  errorTitle: "Couldn't load the trash.",
  error: 'Reload the page, or check that the server is running.',
  retry: 'Try again',
  purgeTitle: 'Purge page',
  purgeMessage: (title, childCount) => {
    if (childCount === 0) {
      return `Purge "${title}" permanently? Its versions and links are removed for good. This can't be undone.`
    }
    if (childCount === 1) {
      return `Purge "${title}" and 1 child page permanently? Their versions and links are removed for good. This can't be undone.`
    }
    return `Purge "${title}" and ${childCount} child pages permanently? Their versions and links are removed for good. This can't be undone.`
  },
  purgeConfirm: 'Purge permanently',
  purgeCancel: 'Cancel',
  restoreFailTitle: 'Page not restored.',
  purgeFailTitle: 'Page not purged.',
  actionFail: 'Check your connection and try again.',
  restored: (title) => `Restored "${title}".`,
  restoredTopLevel: (title) => `Restored "${title}" to the top level.`,
  purged: (title) => `Purged "${title}".`,
}
