export const roles = { admin: 'Admin', editor: 'Editor', viewer: 'Viewer' }

export const home = {
  heading: 'Your spaces',
  logout: 'Log out',
  loading: 'Loading your spaces…',
  emptyTitle: 'No spaces yet',
  emptyAdmin: "A space holds one team's pages and the people who can use them.",
  emptyAdminAction: 'Create the first space',
  emptyMember: "You don't have any spaces yet.",
  emptyMemberAction: 'Ask a site admin for access.',
  createSpace: 'Create space',
  errorTitle: "Couldn't load your spaces.",
  error: 'Check your connection, or check that the server is running, then try again.',
  retry: 'Try again',
}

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

export const space = {
  // here, not in settings.js, so the Space first load does not pull every settings string
  openSettings: 'Space settings',
  back: 'Your spaces',
  logout: 'Log out',
  loading: 'Loading the space…',
  notFoundTitle: 'Not found',
  notFound: "This page doesn't exist, or you don't have access to it.",
  home: 'Back to Home',
  errorTitle: "Couldn't load this space.",
  error: 'Reload the page, or check that the server is running.',
  retry: 'Try again',
  noDescription: 'No description yet.',
  pagesHeading: 'Top-level pages',
  emptyTitle: 'This space has no pages yet.',
  emptyEditor: 'Create the first page to start writing.',
  emptyViewer: 'An editor of this space can add the first page.',
  createPage: 'Create the first page',
  subpages: (n) => (n === 1 ? '1 subpage' : `${n} subpages`),
  recentHeading: (name) => `Recent changes in ${name}`,
  recentEmpty: 'No changes yet. Edits by you and your team will show up here.',
}
