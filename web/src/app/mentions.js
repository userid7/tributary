// Mentions on the client (SPEC 7): the server writes `<span class="mention" data-username="name">`
// for every reader alike; we add `mention-you` where the name is the signed-in user's.
export function markMentions(root, username) {
  if (!root) return
  const me = String(username ?? '').toLowerCase()
  for (const el of root.querySelectorAll('.mention')) {
    el.classList.toggle('mention-you', Boolean(me) && el.dataset.username?.toLowerCase() === me)
  }
}
