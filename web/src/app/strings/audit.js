export const actionLabels = {
  'auth.login': 'Signed in',
  'auth.login_failed': 'Failed sign-in',
  'auth.locked': 'Account locked',
  'auth.logout': 'Signed out',
  'auth.password_changed': 'Password changed',
  'user.created': 'User created',
  'user.updated': 'Profile updated',
  'user.password_reset': 'Password reset',
  'user.signin_link_created': 'Sign-in link made',
  'user.signin_link_used': 'Sign-in link used',
  'user.deactivated': 'User deactivated',
  'user.reactivated': 'User reactivated',
  'user.site_admin_granted': 'Site admin granted',
  'user.site_admin_revoked': 'Site admin revoked',
  'group.created': 'Group created',
  'group.updated': 'Group updated',
  'group.deleted': 'Group deleted',
  'group.member_added': 'Group member added',
  'group.member_removed': 'Group member removed',
  'space.created': 'Space created',
  'space.updated': 'Space updated',
  'space.deleted': 'Space deleted',
  'space.restored': 'Space restored',
  'space.role_granted': 'Role granted',
  'space.role_changed': 'Role changed',
  'space.role_revoked': 'Role removed',
  'page.created': 'Page created',
  'page.updated': 'Page edited',
  'page.moved': 'Page moved',
  'page.deleted': 'Page deleted',
  'page.restored': 'Page restored',
  'page.purged': 'Page purged',
  'attachment.uploaded': 'File attached',
  'attachment.deleted': 'File moved to trash',
  'attachment.restored': 'File restored',
  'token.created': 'API key created',
  'token.revoked': 'API key revoked',
  'token.client_seen': 'Agent client seen',
  'site.backed_up': 'Backup made',
  'site.restored': 'Backup restored',
}

export function actionLabel(action) {
  return actionLabels[action] ?? action
}

export const filters = {
  label: 'Audit log filters',
  event: 'Event',
  allEvents: 'All events',
  actor: 'Actor',
  actorPlaceholder: 'Username or cli',
  space: 'Space',
  allSpaces: 'All spaces',
  from: 'From',
  to: 'To',
  clear: 'Clear filters',
  actionOptions: [
    { value: '', label: 'All events' },
    { value: 'auth.', label: 'All sign-in and password events' },
    { value: 'auth.login', label: 'Signed in (auth.login)' },
    { value: 'auth.login_failed', label: 'Failed sign-in (auth.login_failed)' },
    { value: 'auth.locked', label: 'Account locked (auth.locked)' },
    { value: 'auth.logout', label: 'Signed out (auth.logout)' },
    { value: 'auth.password_changed', label: 'Password changed (auth.password_changed)' },
    { value: 'user.', label: 'All user events' },
    { value: 'user.created', label: 'User created (user.created)' },
    { value: 'user.updated', label: 'Profile updated (user.updated)' },
    { value: 'user.password_reset', label: 'Password reset (user.password_reset)' },
    { value: 'user.signin_link_created', label: 'Sign-in link made (user.signin_link_created)' },
    { value: 'user.signin_link_used', label: 'Sign-in link used (user.signin_link_used)' },
    { value: 'user.deactivated', label: 'User deactivated (user.deactivated)' },
    { value: 'user.reactivated', label: 'User reactivated (user.reactivated)' },
    { value: 'user.site_admin_granted', label: 'Site admin granted (user.site_admin_granted)' },
    { value: 'user.site_admin_revoked', label: 'Site admin revoked (user.site_admin_revoked)' },
    { value: 'space.', label: 'All space events' },
    { value: 'space.created', label: 'Space created (space.created)' },
    { value: 'space.updated', label: 'Space updated (space.updated)' },
    { value: 'space.deleted', label: 'Space deleted (space.deleted)' },
    { value: 'space.restored', label: 'Space restored (space.restored)' },
    { value: 'space.role_granted', label: 'Role granted (space.role_granted)' },
    { value: 'space.role_changed', label: 'Role changed (space.role_changed)' },
    { value: 'space.role_revoked', label: 'Role removed (space.role_revoked)' },
    { value: 'group.', label: 'All group events' },
    { value: 'page.', label: 'All page events' },
    { value: 'site.', label: 'Backups and restores' },
  ],
}

export const table = {
  label: 'Audit log',
  columns: {
    at: 'When',
    actor: 'Actor',
    action: 'Event',
    space: 'Space',
    target: 'Target',
    summary: 'Change',
    ip: 'IP address',
  },
  unknownActor: 'Unknown',
  cliActor: 'Command line',
  localIp: 'Local',
  none: 'none', // read aloud for an empty cell; nothing is drawn
  viaLabel: (via) => {
    if (!via || via === 'web') return 'Web app'
    if (via === 'cli') return 'Command line'
    return `API key: ${via}`
  },
  detail: {
    time: 'Time',
    code: 'Event code',
    ip: 'IP address',
    through: 'Made through',
    client: 'Agent client (as it named itself)',
    changesLabel: 'Before and after values',
    field: 'Field',
    before: 'Before',
    after: 'After',
    none: 'No before and after values for this event.',
    emptyVal: 'None',
    addedPrefix: 'added:',
    removedPrefix: 'removed:',
  },
}

export const states = {
  heading: 'Audit log',
  loading: 'Loading events…',
  errorTitle: "Couldn't load events.",
  error: 'Reload the page, or check that the server is running.',
  retry: 'Try again',
  emptyTitle: 'No events yet.',
  empty: 'Logins and every change to users, groups, spaces, roles and the page tree show up here.',
  emptyFilteredTitle: 'No matching events',
  emptyFiltered: 'No events match these filters.',
  clearFilters: 'Clear filters',
  loadMore: 'Load older events',
  loadingMore: 'Loading more…',
  loadMoreError: "Couldn't load older events. Check your connection and try again.",
  endOfLog: "That's every event.",
}

function formatScalar(val) {
  if (val === null || val === undefined) return ''
  if (typeof val === 'boolean') return val ? 'true' : 'false'
  if (typeof val === 'object') return JSON.stringify(val)
  return String(val)
}

export function diffRows(row) {
  const d = row?.detail ?? {}
  if (d.before !== undefined || d.after !== undefined) {
    const b = d.before
    const a = d.after
    const isObj = (v) => v !== null && typeof v === 'object' && !Array.isArray(v)
    if (isObj(b) || isObj(a)) {
      const bObj = isObj(b) ? b : {}
      const aObj = isObj(a) ? a : {}
      const keys = [...new Set([...Object.keys(bObj), ...Object.keys(aObj)])]
      return keys.map((field) => {
        const hasBefore = bObj[field] !== undefined && bObj[field] !== null
        const hasAfter = aObj[field] !== undefined && aObj[field] !== null
        return {
          field,
          hasBefore,
          before: formatScalar(bObj[field]),
          hasAfter,
          after: formatScalar(aObj[field]),
        }
      })
    }
    const fieldName = d.user ? `role (${d.user})` : 'value'
    return [
      {
        field: fieldName,
        hasBefore: b !== undefined && b !== null,
        before: formatScalar(b),
        hasAfter: a !== undefined && a !== null,
        after: formatScalar(a),
      },
    ]
  }
  return []
}

export function summarizeEvent(row) {
  const d = row?.detail ?? {}
  if (d.before !== undefined || d.after !== undefined) {
    const diffs = diffRows(row)
    if (diffs.length === 1) {
      const item = diffs[0]
      if (item.hasBefore && item.hasAfter) return `${item.field}: ${item.before} -> ${item.after}`
      if (item.hasAfter) return `${item.field}: ${item.after}`
      if (item.hasBefore) return `${item.field}: removed ${item.before}`
    }
    if (diffs.length > 1) return diffs.map((i) => i.field).join(', ')
  }
  if (Array.isArray(d.fields) && d.fields.length > 0) {
    return d.fields.join(', ')
  }
  if (row.action === 'auth.login_failed' && d.username) {
    return d.reason ? `${d.username} (${d.reason})` : d.username
  }
  if (row.action === 'site.backed_up' && d.dir) return `Backed up to ${d.dir}`
  if (row.action === 'site.restored' && d.dir) return `Restored from ${d.dir}`
  if (row.action === 'auth.password_changed') {
    const kind = d.forced ? 'Forced change' : 'Changed'
    return d.sessions_ended ? `${kind}, ${d.sessions_ended} sessions ended` : kind
  }
  if (d.key && d.name) return `${d.key}: ${d.name}`
  if (d.username) return d.username
  return ''
}
