import { roles } from './spaces.js'

export const members = {
  tableLabel: 'Members and roles',
  person: 'Person',
  access: 'Access',
  direct: 'Role set here',
  actions: 'Actions',
  roleFor: (name) => `Role for ${name}`,
  groupOnly: "None. Change it on the group's row.",
  remove: 'Remove',
  cancel: 'Cancel',
  confirmRemove: 'Remove access',
  loseAccess: (space) => `They lose access to ${space} at once.`,
  keepGroup: (role, group) => `They keep ${role} through group ${group}.`,
  addHeading: 'Add a person',
  username: 'Username',
  usernameHint: 'Start typing a name or a username, then pick from the list.',
  usernameMissing: 'Enter a username.',
  role: 'Role',
  add: 'Add',
  adding: 'Adding…',
  groupTag: 'group',
  groupAccess: (n) => (n === 1 ? '1 member' : `${n} members`),
  removeGroupConfirm: (group, space) =>
    `Members who only have access through ${group} lose access to ${space} at once.`,
  addGroupHeading: 'Add a group',
  group: 'Group',
  groupRole: 'Group role',
  groupMissing: 'Choose a group.',
  addGroup: 'Add group',
  allGroupsAdded: 'Every group already has a role in this space.',
  noGroupsAvailable: 'No groups yet. Site admins create groups in Administration.',
  explain: [
    ['Viewer', 'reads pages, comments and watches.'],
    ['Editor', 'also creates, edits, moves and deletes pages.'],
    ['Admin', 'also manages members and roles, and the space itself.'],
  ],
}

const rank = { viewer: 1, editor: 2, admin: 3 }

// "editor through group Platform, viewer directly", highest first.
export function grants(m) {
  const all = [
    ...(m.direct ? [{ role: m.direct, text: `${m.direct} directly` }] : []),
    ...m.groups.map((g) => ({ role: g.role, text: `${g.role} through group ${g.name}` })),
  ]
  return all.sort((a, b) => rank[b.role] - rank[a.role]).map((g) => g.text).join(', ')
}

export const roleOptions = ['viewer', 'editor', 'admin'].map((value) => ({ value, label: roles[value] }))
