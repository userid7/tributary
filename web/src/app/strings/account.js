export const choose = {
  heading: 'Choose a new password',
  intro: 'You signed in with a temporary password. Choose your own to continue.',
  submit: 'Save new password',
  busy: 'Saving…',
  failedTitle: 'Password not changed.',
  failed: 'Your temporary password still works, so try again.',
}

export const fields = {
  newPassword: 'New password',
  hint: 'At least 12 characters.',
  confirm: 'New password again',
  tooShort: 'Use at least 12 characters.',
  mismatch: 'The two passwords do not match.',
}

export const bar = {
  logout: 'Log out',
  toLight: 'Switch to light theme',
  toDark: 'Switch to dark theme',
  profile: 'Profile',
  admin: 'Administration',
}

export const profile = {
  heading: 'Profile',
  username: 'Username',
  usernameHint: 'Your username is fixed.',
  displayName: 'Display name',
  displayNameMissing: 'Enter a display name.',
  email: 'Email',
  emailPlaceholder: 'you@company.com',
  save: 'Save profile',
  saving: 'Saving…',
  saved: 'Profile saved.',
  saveFailedTitle: 'Profile not saved.',
  saveFailed: "Check your connection and try again.",
  passwordHeading: 'Change password',
  current: 'Current password',
  currentMissing: 'Enter your current password.',
  wrongCurrent: 'That is not your current password.',
  sessionsNote: 'Your other sessions will end. This one stays signed in.',
  change: 'Change password',
  changing: 'Changing password…',
  changed: 'Password changed. Your other sessions have ended.',
  changeFailedTitle: 'Password not changed.',
  changeFailed: 'Check your connection and try again.',
  lockedTitle: 'Account locked.',
  locked: (time) => `Too many failed attempts. Try again at ${time}.`,
}
