// Sign-in links (DESIGN 5.11, 5.14, 5.16): the Welcome screen, the choice when creating a user and the
// one-time reveal on User detail. Loaded with those screens and dialogs, never first.
export const welcome = {
  checking: 'Checking your link…',
  welcomeShort: 'Welcome',
  heading: (name) => `Welcome, ${name}`,
  username: (username) => `Your username is ${username}. You will use it to log in next time.`,
  intro: 'Choose a password for your account. You will be signed in as soon as you save it.',
  submit: 'Save password and sign in',
  busy: 'Saving…',
  failedTitle: 'Password not saved.',
  failed: 'Check your connection and try again. Your link still works.',
  invalidHeading: "This link can't be used",
  invalid: 'This link has expired or was already used. Ask your admin for a new one.',
  toLogin: 'Go to log in',
  errorTitle: "Couldn't check this link.",
  error: 'Check your connection and try again.',
  retry: 'Try again',
}

// The Create user dialog's first-sign-in choice and its result for a link.
export const createLink = {
  method: 'First sign-in',
  link: 'Sign-in link',
  password: 'Temporary password',
  linkHint: 'They open the link and choose their own password. Nothing to read out loud.',
  passwordHint: 'You give them a temporary password. They must change it when they first log in.',
  createdSummary: (name, username) => `Created ${name} (${username}). Send them this link.`,
  label: 'Sign-in link',
  copy: 'Copy link',
  copied: 'Copied',
  notice: "Copy it now. You won't see this link again. The link works once and expires in 7 days.",
}

// What User detail reveals once after Reset password and after Make a sign-in link.
export const secret = {
  close: 'Close',
  done: 'Done',
  copied: 'Copied',
  password: {
    title: 'Temporary password',
    summary: (name, username) => `Reset password for ${name} (${username}).`,
    label: 'Temporary password',
    copy: 'Copy password',
    notice: "Copy it now. You won't see this password again.",
  },
  link: {
    title: 'Sign-in link',
    summary: (name, username) =>
      `Sign-in link for ${name} (${username}). Send it to them and they choose their own password. Their older links stop working.`,
    label: 'Sign-in link',
    copy: 'Copy link',
    notice: "Copy it now. You won't see this link again. The link works once and expires in 7 days.",
  },
}
