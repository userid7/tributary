export const settings = {
  heading: 'Space settings',
  back: (name) => `Back to ${name}`,
  tabsLabel: 'Space settings sections',
  details: 'Details',
  members: 'Members and roles',
  trash: 'Trash',
  audit: 'Audit log',
  tickets: 'Tickets',
  loading: 'Loading the settings…',
  errorTitle: "Couldn't load the settings.",
  error: 'Reload the page, or check that the server is running.',
  retry: 'Try again',
  loadFailed: "Couldn't load the members. Reload the page to try again.",
  changed: 'Role changed.',
  added: (name) => `${name} added.`,
  removed: 'Access removed.',
  failTitle: 'Nothing changed.',
  fail: 'Check your connection and try again.',
  theme: { toLight: 'Switch to light theme', toDark: 'Switch to dark theme' },
}

export const details = {
  name: 'Name',
  description: 'Description',
  descriptionHint: 'Shown on the space home. Up to 500 characters.',
  key: 'Key',
  keyHint: "Part of the address. It can't change.",
  none: 'No description yet.',
  save: 'Save details',
  busy: 'Saving…',
  saved: 'Details saved.',
  nameMissing: 'Enter a name for the space.',
  nameLong: 'The name can be at most 80 characters.',
  descriptionLong: 'The description can be at most 500 characters.',
  failTitle: 'Details not saved.',
  fail: 'Check your connection and try again. Your changes are kept.',
  readonly: 'Only space admins can change these details.',
}

export const exportSpace = {
  heading: 'Export space',
  note: 'A zip of every page and ticket as Markdown, with attachments, links and comments. History and permissions are not included; use trib backup for a full copy. It opens as an Obsidian vault.',
  action: 'Download zip',
}

export const danger = {
  heading: 'Delete space',
  note: 'The space disappears from Home, search and links for everyone. Its pages, roles and trash stay recoverable by a site admin, and the key stays reserved.',
  action: 'Delete space',
}
