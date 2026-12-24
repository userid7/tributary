// The header's late pieces, loaded together once signed in so no first load pays for them (FRONTEND rule 11).
export { default as search } from './HeaderSearch.svelte'
export { default as bell } from './HeaderBell.svelte'
export { default as menu, skip } from './HeaderMenu.svelte'
export { default as switcher } from './SwitcherKey.svelte'
// Log out with the drafts question (DESIGN 5.6): the dialog's code loads only when Log out is pressed.
export const leave = () => import('../app/logout.js').then((m) => m.logOut())
