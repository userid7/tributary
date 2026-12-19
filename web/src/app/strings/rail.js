export const rail = {
  label: 'Page navigation and backlinks',
  onThisPage: 'On this page',
  linkedFrom: 'Linked from',
  linkedCount: (n) => (n === 1 ? '1 page links here' : `${n} pages link here`),
  mentionedIn: 'Mentioned in',
  mentionedCount: (n) => (n === 1 ? '1 page mentions this' : `${n} pages mention this`),
  linkIt: 'Link it',
  linking: 'Linking…',
  linkedToast: (title) => `Linked in ${title}`,
  linkConflict: 'That page changed while you were reading. Reload and try again.',
  reload: 'Reload',
  linkErrorTitle: "Couldn't link mention.",
  linkError: 'Check your connection and try again.',
  linkForbidden: "You don't have permission to edit that page.",
  linkNotFound: "That page doesn't exist, or the mention was already removed.",
  watchers: 'Watchers',
  watchersText: (count, you) => {
    if (you) return count <= 1 ? 'Only you' : `You and ${count - 1} ${count === 2 ? 'other' : 'others'}`
    return count === 1 ? '1 person' : `${count} people`
  },
  attachments: 'Attachments',
  attachmentsCount: (n) => (n === 1 ? '1 file' : `${n} files`),
}
