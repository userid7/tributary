// Inbox, bell and Home unread block (DESIGN 5.24). Loaded with the components that use them.
const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`

export const inbox = {
  heading: 'Inbox',
  intro: 'Mentions of you, replies, and comments and edits on pages you watch. Newest first.',
  markAll: 'Mark all read',
  marking: 'Marking read…',
  marked: (n) => `Marked ${plural(n, 'notification', 'notifications')} read.`,
  markFailedTitle: 'Not marked read.',
  markFailed: 'Check your connection and try again.',
  loading: 'Loading your notifications…',
  errorTitle: "Couldn't load your notifications.",
  error: 'Reload the page, or check that the server is running.',
  retry: 'Load notifications again',
  emptyTitle: "You're all caught up",
  empty: 'Nothing new since you last looked. Watch a page to hear when it changes.',
  showOlder: 'Show older notifications',
  loadingOlder: 'Loading…',
  olderError: "Couldn't load older notifications. Check your connection and try again.",
  end: "That's every notification.",
  today: 'Today',
  yesterday: 'Yesterday',
  unread: 'Unread:',
  // The words between the actor (and its key mark) and the page title.
  head: (n) => {
    if (n.kind === 'comment') return ' commented on '
    if (n.kind === 'reply') return ' replied to your comment on '
    if (n.kind === 'mention') return n.comment_id ? ' mentioned you in a comment on ' : ' mentioned you in '
    if (n.kind === 'assigned') return ' assigned you '
    if (n.kind === 'status') return ' changed the status of '
    const others = n.others_count ?? 0
    return `${others > 0 ? ` and ${plural(others, 'other', 'others')}` : ''} edited `
  },
  tail: (n) => (n.kind === 'edit' && n.edit_count > 1 ? ` ${n.edit_count} times` : ''),
  compare: (from, to) => `Compare v${from} and v${to}`,
}

export const bell = {
  label: (count) => (count > 0 ? `Inbox, ${count} unread` : 'Inbox, nothing unread'),
  badge: (count) => (count > 99 ? '99+' : String(count)),
}

export const unreadBlock = {
  heading: 'Unread for you',
  open: 'Open inbox',
  loading: 'Loading notifications…',
  error: "Couldn't load your notifications. Your spaces and recent changes still work.",
  retry: 'Try again',
}
