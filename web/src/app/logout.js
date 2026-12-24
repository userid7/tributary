// Log out when this device may hold the person's drafts (DESIGN 5.6). Loaded by logOut() at Log out time, never first.
import { mount, unmount } from 'svelte'
import LogoutDraftsDialog from '../parts/LogoutDraftsDialog.svelte'
import { draftKeys, deleteDrafts } from './drafts.js'
import { session, finishLogOut } from './session.svelte.js'

export async function logOut() {
  const user = session.user?.username
  const count = user ? draftKeys(user).length : 0
  if (!count) return finishLogOut()
  const dialog = mount(LogoutDraftsDialog, {
    target: document.body,
    props: {
      count,
      onlogout: (remove) => {
        if (remove) deleteDrafts(user)
        finishLogOut()
      },
      onclose: () => setTimeout(() => unmount(dialog), 0), // after the dialog has handed focus back
    },
  })
}
