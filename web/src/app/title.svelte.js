import { route } from './router.svelte.js'
import { session } from './session.svelte.js'
import { spaceInfo, loadSpaceInfo } from './spaceTree.svelte.js'
import { detail } from './titleDetail.svelte.js'
import { titles as t } from './strings/title.js'

/** The parts of the tab title for a path, most specific first, without the app name. ctx: { space, detail }. */
export function titleParts(path, ctx = {}) {
  const [a, b, c, d, e] = path.split('/').filter(Boolean)
  if (a === undefined) return []
  const one = { login: t.login, search: t.search, inbox: t.inbox, tickets: t.mine, _showcase: t.showcase }
  if (!b && Object.hasOwn(one, a)) return [one[a]]
  if (a === 'welcome' && b && !c) return [t.welcome]
  if (a === 'profile') {
    if (!b) return [t.profile]
    if (b === 'notifications' && !c) return [t.notifications]
    if (b === 'agents' && c === 'connect' && !d) return [t.connect]
  }
  if (a === 'admin') {
    const list = { users: t.users, groups: t.groups, spaces: t.spaces, audit: t.audit }[b]
    if (list && !d && (!c || b === 'users' || b === 'groups')) return [b === 'users' ? c : '', list, t.admin]
  }
  if (a === 's' && b) {
    const space = ctx.space ?? ''
    if (!c) return [space || b]
    if (c === 'new' && !d) return [t.newPage, space]
    if (c === 'p' && d && [undefined, 'edit', 'history', 'diff'].includes(e))
      return [{ edit: t.edit, history: t.history, diff: t.diff }[e ?? ''], ctx.detail, space]
    if (c === 't' && d && !e) return [ctx.detail || t.ticket]
    if (c === 't' && d && e === 'edit') return [t.edit, ctx.detail, space]
    if (c === 'tickets') {
      const label = d ? t.tabs[d] : t.tickets
      if (label) return [label, space]
    }
    if (c === 'settings') {
      const tab = { '': '', members: t.members, trash: t.trash, audit: t.audit, tickets: t.tickets }[d ?? '']
      if (tab !== undefined) return [tab, t.settings, space]
    }
  }
  return [t.notFound]
}

export const titleOf = (parts) => {
  const all = [...parts.filter(Boolean), t.app]
  // A space called like the app would repeat it: "Tickets · Tributary", not "... · Tributary · Tributary".
  if (all.length > 1 && all.at(-2).toLowerCase() === t.app.toLowerCase()) all.pop()
  return all.join(' · ')
}

/** Sets document.title for the route. Reads reactive state, so call it inside an $effect. */
export function applyTitle(path, status) {
  const key = /^\/s\/([^/]+)/.exec(path)?.[1]
  let space
  if (key) {
    const k = decodeURIComponent(key)
    space = spaceInfo(k)?.name
    // Not on the space home: its sidebar asks once the space is known to be there, so a missing one is asked for once.
    if (!space && !/^\/s\/[^/]+\/?$/.test(path)) loadSpaceInfo(k)
  }
  const mine = detail.path === path ? detail.text : ''
  if (mine === false) return void (document.title = titleOf([t.notFound])) // a screen found nothing at this address
  // The title says what is shown: not found for Administration to others, Details to non space admins.
  let shown = session.user?.is_site_admin === false && path.startsWith('/admin') ? '/-' : path
  const role = key && spaceInfo(decodeURIComponent(key))?.role
  if (role && role !== 'admin') shown = shown.replace(/settings.*/, 'settings')
  document.title = titleOf(status === 'must_change' ? [t.choosePassword] : titleParts(shown, { space, detail: mine }))
}

/** Keeps the tab title in step with the route for the life of the app. */
export const watchTitle = () =>
  $effect.root(() => {
    $effect(() => applyTitle(route.path, session.status))
  })
