// Mentions on the client (SPEC 7, 11): the "you" chip, finding the @word under the cursor, and the
// people lookup behind the picker. Loaded with the comment parts and the editor, never first.
import { api } from './api.js'

// The server writes `<span class="mention" data-username="name">` for every reader alike; we add
// `mention-you` where the name is the signed-in user's (DESIGN 5.9).
export function markMentions(root, username) {
  if (!root) return
  const me = String(username ?? '').toLowerCase()
  for (const el of root.querySelectorAll('.mention')) {
    el.classList.toggle('mention-you', Boolean(me) && el.dataset.username?.toLowerCase() === me)
  }
}

// The same username rule as the server (2 to 32 letters, digits or dashes), after the start of
// the text or a character that is not part of a word, so an address like a@b is left alone.
const WORD = /(^|[^A-Za-z0-9_-])@([A-Za-z0-9-]{0,32})$/

/** The @word that ends at `caret`: { start (index of the @), end, query }, or null. */
export function mentionToken(text, caret) {
  const before = text.slice(0, caret)
  const m = WORD.exec(before)
  if (!m) return null
  return { start: before.length - m[2].length - 1, end: caret, query: m[2] }
}

/** Replaces the token with "@username " and says where the caret goes. */
export function applyMention(text, token, username) {
  const insert = `@${username} `
  return { text: text.slice(0, token.start) + insert + text.slice(token.end), caret: token.start + insert.length }
}

const PICKER_ROWS = 8

/** People for the picker (never the signed-in user). Answers { ok, people }. */
export async function findPeople(spaceKey, query, selfUsername) {
  const res = await api.get(
    `/api/spaces/${encodeURIComponent(spaceKey)}/people?q=${encodeURIComponent(query)}&limit=${PICKER_ROWS + 1}`,
  )
  if (!res.ok) return { ok: false, people: [] }
  const people = (res.data.people ?? []).filter((p) => p.username !== selfUsername)
  return { ok: true, people: people.slice(0, PICKER_ROWS) }
}

/** Display names for usernames the server said it could not reach; falls back to the username. */
export async function namePeople(spaceKey, usernames) {
  return Promise.all(
    usernames.map(async (username) => {
      const res = await findPeople(spaceKey, username, '')
      const found = res.people.find((p) => p.username.toLowerCase() === username.toLowerCase())
      return { username, display_name: found?.display_name ?? username }
    }),
  )
}

const spaceNames = new Map()
let spacesLoad = null

/** The space's name for "Can't see <space>"; the key when the list cannot be read. */
export async function spaceNameOf(key) {
  if (!spaceNames.has(key)) {
    spacesLoad ??= api.get('/api/spaces').then((res) => {
      spacesLoad = null
      for (const s of res.ok ? (res.data.spaces ?? []) : []) spaceNames.set(s.key, s.name)
    })
    await spacesLoad
  }
  return spaceNames.get(key) ?? key
}
