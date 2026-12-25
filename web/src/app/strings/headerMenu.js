// The header's Menu (account menu from 800 px) and the skip link. Loaded with HeaderMenu (a lazy chunk). The theme, admin and log out
// strings repeat the bar's on purpose: importing app/strings/bar.js here would split it into a chunk of its own.
export const headerMenu = {
  menu: 'Menu',
  menuUnread: (count) => `Menu, ${count} unread`,
  unread: (count) => `${count} unread`,
  account: (name) => `Account menu, ${name}`,
  inbox: 'Inbox',
  profile: 'Profile',
  admin: 'Administration',
  logout: 'Log out',
  toLight: 'Switch to light theme',
  toDark: 'Switch to dark theme',
  skip: 'Skip to content',
}
