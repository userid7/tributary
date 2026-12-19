import { describe, it, expect, vi, beforeEach } from 'vitest'
import { mentionToken, applyMention, markMentions, findPeople, namePeople, spaceNameOf } from './mentions.js'

const json = (body, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

describe('mentionToken', () => {
  it('finds the @word that ends at the caret, at the start or after a space', () => {
    expect(mentionToken('@', 1)).toEqual({ start: 0, end: 1, query: '' })
    expect(mentionToken('hi @ay', 6)).toEqual({ start: 3, end: 6, query: 'ay' })
    expect(mentionToken('a\n@b-1', 6)).toEqual({ start: 2, end: 6, query: 'b-1' })
  })

  it('ignores an @ inside a word, a finished mention and text after the caret', () => {
    expect(mentionToken('mail a@b', 8)).toBeNull()
    expect(mentionToken('hi @ayu ', 8)).toBeNull()
    expect(mentionToken('hi @ay and more', 6)).toEqual({ start: 3, end: 6, query: 'ay' })
    expect(mentionToken('no at sign', 10)).toBeNull()
  })

  it('replaces the word with "@username " and puts the caret after it', () => {
    const token = mentionToken('Thanks @ra for', 10)
    expect(applyMention('Thanks @ra for', token, 'rina')).toEqual({ text: 'Thanks @rina  for', caret: 13 })
  })
})

describe('markMentions', () => {
  it('adds mention-you to the signed-in name only, and removes it when the user changes', () => {
    const root = document.createElement('div')
    root.innerHTML =
      '<span class="mention" data-username="alice">@alice</span><span class="mention" data-username="bob">@bob</span>'
    markMentions(root, 'Alice')
    expect([...root.children].map((e) => e.classList.contains('mention-you'))).toEqual([true, false])
    markMentions(root, 'bob')
    expect([...root.children].map((e) => e.classList.contains('mention-you'))).toEqual([false, true])
    markMentions(root, undefined)
    expect(root.querySelector('.mention-you')).toBeNull()
  })
})

describe('people lookup', () => {
  beforeEach(() => vi.restoreAllMocks())

  it('asks for one more than it shows and leaves out the signed-in user', async () => {
    const people = Array.from({ length: 9 }, (_, i) => ({ username: i === 0 ? 'me' : `u${i}`, display_name: `U${i}`, can_see: true }))
    globalThis.fetch = vi.fn(async () => json({ people }))
    const res = await findPeople('eng', 'u', 'me')
    expect(globalThis.fetch.mock.calls[0][0]).toBe('/api/spaces/eng/people?q=u&limit=9')
    expect(res.ok).toBe(true)
    expect(res.people).toHaveLength(8)
    expect(res.people.some((p) => p.username === 'me')).toBe(false)
  })

  it('answers not ok when the server fails, and names people it can find, falling back to the username', async () => {
    globalThis.fetch = vi.fn(async () => json({ code: 'x', message: 'x' }, 500))
    expect((await findPeople('eng', 'a', 'me')).ok).toBe(false)
    globalThis.fetch = vi.fn(async (url) =>
      json({ people: String(url).includes('q=ayu') ? [{ username: 'ayu', display_name: 'Ayu Pratiwi', can_see: false }] : [] }),
    )
    expect(await namePeople('eng', ['ayu', 'ghost'])).toEqual([
      { username: 'ayu', display_name: 'Ayu Pratiwi' },
      { username: 'ghost', display_name: 'ghost' },
    ])
  })

  it('reads the space name once and falls back to the key', async () => {
    globalThis.fetch = vi.fn(async () => json({ spaces: [{ key: 'eng', name: 'Engineering' }] }))
    expect(await spaceNameOf('eng')).toBe('Engineering')
    expect(await spaceNameOf('eng')).toBe('Engineering')
    expect(await spaceNameOf('nope')).toBe('nope')
    expect(globalThis.fetch).toHaveBeenCalledTimes(2) // the second call is for the unknown key
  })
})
