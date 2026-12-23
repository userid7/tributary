// The Create space dialog. Its own file so the screens that share spaces.js do not carry it in their first load.
export const create = {
  title: 'Create a space',
  name: 'Name',
  key: 'Key',
  keyHint: "Goes in the address, like /s/eng. 2 to 32 lowercase letters, numbers or dashes. It can't change later.",
  submit: 'Create space',
  busy: 'Creating space…',
  cancel: 'Cancel',
  close: 'Close',
  nameMissing: 'Enter a name for the space.',
  nameLong: 'The name can be at most 80 characters.',
  keyLength: 'The key must be 2 to 32 characters long.',
  keyChars: 'The key can only use lowercase letters, numbers and dashes.',
  failTitle: 'Space not created.',
  fail: 'Check your connection and try again. Your choices are kept.',
}
