// Drafts on this device and the leave question (DESIGN 5.6). Loaded with the editors that use them.
export const drafts = {
  region: 'Saved draft',
  notice: (when) => `You have unsaved changes from ${when}.`,
  justNow: 'a moment ago',
  restore: 'Restore',
  discard: 'Discard',
}

// The editor's save state: shown while the text differs from the last save. Nothing after a save.
export const saveState = {
  unsaved: 'Unsaved changes',
  drafted: 'Draft saved on this device',
}

export const leave = {
  title: 'Leave without saving?',
  body: 'Your changes stay on this device as a draft.',
  keep: 'Keep editing',
  leave: 'Leave',
}
