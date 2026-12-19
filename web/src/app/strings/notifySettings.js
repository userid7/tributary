// Notification settings: watched pages (DESIGN 5.24). Email is a later phase, so there is no email setting here.
export const notifySettings = {
  heading: 'Notifications',
  intro: 'How Tributary tells you about mentions, replies and changes to pages you watch.',
  watchedHeading: 'Watched pages',
  hint: 'You watch a page when you create it, edit it or comment on it. You get a notification when someone else edits or comments.',
  loading: 'Loading watched pages…',
  errorTitle: "Couldn't load your watched pages.",
  error: 'Reload the page, or check that the server is running.',
  retry: 'Load watched pages again',
  emptyTitle: "You're not watching any pages",
  empty: 'Press Watch on a page, or edit or comment on it, to get notified when it changes.',
  unwatch: 'Unwatch',
  unwatchLabel: (title) => `Unwatch ${title}`,
  stopped: (title) => `Stopped watching ${title}.`,
  watchAgain: 'Watch again',
  failed: "Couldn't change watching. Check your connection and try again.",
}
