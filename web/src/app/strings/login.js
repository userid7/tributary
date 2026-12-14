export const login = {
  tagline: "Your team's wiki. Log in with the account a site admin made for you.",
  heading: 'Log in',
  username: 'Username',
  password: 'Password',
  submit: 'Log in',
  busy: 'Logging in…',
  help: 'Forgot your password? Ask a site admin to reset it.',
  usernameMissing: 'Enter your username.',
  passwordMissing: 'Enter your password.',
  badCredentialsTitle: 'Not logged in.',
  badCredentials: 'Wrong username or password. Check both and try again.',
  lockedTitle: 'Account locked.',
  locked: (time) => `Too many failed attempts. Try again at ${time}.`,
  deactivatedTitle: 'Account deactivated.',
  deactivated: 'Ask a site admin to turn it back on.',
  networkTitle: 'Not logged in.',
  network: "Couldn't reach the server. Check your connection, or check that the server is running, then try again.",
}

export const home = {
  heading: 'Your spaces',
  emptyAdmin: 'No spaces yet. Create the first space so your team has somewhere to write.',
  emptyMember: "You don't have any spaces yet. Ask a site admin for access.",
  logout: 'Log out',
}
