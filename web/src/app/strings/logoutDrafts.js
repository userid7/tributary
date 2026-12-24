// The question Log out asks when this device holds the person's unsaved drafts (DESIGN 5.6). Loaded with the dialog.
export const logoutDrafts = {
  title: 'Log out with unsaved drafts?',
  message: (count) => `You have ${count} unsaved ${count === 1 ? 'draft' : 'drafts'} on this device.`,
  hint: 'Drafts stay in this browser in plain text. Delete them if others use this computer.',
  deleteAndLogOut: 'Delete drafts and log out',
  keepAndLogOut: 'Keep drafts and log out',
  cancel: 'Cancel',
  close: 'Close',
}
