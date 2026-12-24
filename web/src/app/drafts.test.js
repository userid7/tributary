import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import { readDraft, writeDraft, clearDraft, createDrafts } from './drafts.js'

const DAY = 24 * 60 * 60 * 1000

// Storage that refuses everything, like a full or blocked one.
function blockStorage() {
  const boom = () => {
    throw new Error('blocked')
  }
  vi.stubGlobal('localStorage', { getItem: boom, setItem: boom, removeItem: boom })
}

describe('drafts storage', () => {
  beforeEach(() => localStorage.clear())
  afterEach(() => vi.unstubAllGlobals())

  it('writes under trib:draft:<user>:<kind>:<id> and reads it back', () => {
    expect(writeDraft('bob', 'page', 7, { text: 'Hello', title: 'Deploys', baseVersion: 4 }, 1000)).toBe(true)
    expect(Object.keys(localStorage)).toEqual(['trib:draft:bob:page:7'])
    expect(readDraft('bob', 'page', 7, 2000)).toEqual({ text: 'Hello', title: 'Deploys', baseVersion: 4, savedAt: 1000 })
  })

  it('keeps one draft per user, kind and id', () => {
    writeDraft('bob', 'page', 7, { text: 'bob page 7' })
    writeDraft('amy', 'page', 7, { text: 'amy page 7' })
    writeDraft('bob', 'comment', '7:new', { text: 'bob comment' })
    expect(readDraft('bob', 'page', 7).text).toBe('bob page 7')
    expect(readDraft('amy', 'page', 7).text).toBe('amy page 7')
    expect(readDraft('bob', 'comment', '7:new').text).toBe('bob comment')
    expect(readDraft('bob', 'page', 8)).toBeNull()
  })

  it('drops a draft older than 30 days when it is read', () => {
    writeDraft('bob', 'page', 7, { text: 'old' }, 1000)
    expect(readDraft('bob', 'page', 7, 1000 + 30 * DAY - 1)).not.toBeNull()
    expect(readDraft('bob', 'page', 7, 1000 + 30 * DAY)).toBeNull()
    expect(localStorage.length).toBe(0)
  })

  it('treats a broken entry as no draft and removes it', () => {
    localStorage.setItem('trib:draft:bob:page:7', '{nope')
    expect(readDraft('bob', 'page', 7)).toBeNull()
    localStorage.setItem('trib:draft:bob:page:8', JSON.stringify({ title: 'no text' }))
    expect(readDraft('bob', 'page', 8)).toBeNull()
    expect(localStorage.getItem('trib:draft:bob:page:8')).toBeNull()
  })

  it('clearDraft removes it', () => {
    writeDraft('bob', 'page', 7, { text: 'x' })
    clearDraft('bob', 'page', 7)
    expect(readDraft('bob', 'page', 7)).toBeNull()
  })

  it('carries on when storage throws: reads give null, writes say false, nothing throws', () => {
    blockStorage()
    expect(writeDraft('bob', 'page', 7, { text: 'x' })).toBe(false)
    expect(readDraft('bob', 'page', 7)).toBeNull()
    expect(() => clearDraft('bob', 'page', 7)).not.toThrow()
  })
})

describe('createDrafts', () => {
  beforeEach(() => {
    localStorage.clear()
    vi.useFakeTimers()
  })
  afterEach(() => vi.useRealTimers())

  it('writes about one second after the last change, not before', () => {
    const onwrite = vi.fn()
    const d = createDrafts('bob', 'page', 7, { onwrite })
    d.queue(() => ({ text: 'a' }))
    vi.advanceTimersByTime(900)
    d.queue(() => ({ text: 'ab' }))
    vi.advanceTimersByTime(900)
    expect(readDraft('bob', 'page', 7)).toBeNull()
    vi.advanceTimersByTime(100)
    expect(readDraft('bob', 'page', 7).text).toBe('ab')
    expect(onwrite).toHaveBeenCalledOnce()
    expect(onwrite).toHaveBeenCalledWith('saved')
    d.stop()
  })

  it('writes once more when the tab hides or unloads', () => {
    const d = createDrafts('bob', 'page', 7)
    d.queue(() => ({ text: 'typed' }))
    window.dispatchEvent(new Event('pagehide'))
    expect(readDraft('bob', 'page', 7).text).toBe('typed')
    d.queue(() => ({ text: 'typed more' }))
    window.dispatchEvent(new Event('beforeunload'))
    expect(readDraft('bob', 'page', 7).text).toBe('typed more')
    d.stop()
  })

  it('removes the draft when there is nothing to keep, and reports failed writes', () => {
    writeDraft('bob', 'page', 7, { text: 'old' })
    const onwrite = vi.fn()
    const d = createDrafts('bob', 'page', 7, { onwrite })
    d.queue(() => null)
    vi.advanceTimersByTime(1000)
    expect(readDraft('bob', 'page', 7)).toBeNull()
    expect(onwrite).toHaveBeenLastCalledWith('cleared')
    blockStorage()
    d.queue(() => ({ text: 'x' }))
    vi.advanceTimersByTime(1000)
    expect(onwrite).toHaveBeenLastCalledWith('failed')
    vi.unstubAllGlobals()
    d.stop()
  })

  it('clear cancels a pending write, and a getter that throws changes nothing', () => {
    writeDraft('bob', 'page', 7, { text: 'keep' })
    const d = createDrafts('bob', 'page', 7)
    d.queue(() => {
      throw new Error('editor gone')
    })
    vi.advanceTimersByTime(1000)
    expect(readDraft('bob', 'page', 7).text).toBe('keep')
    d.queue(() => ({ text: 'late' }))
    d.clear()
    vi.advanceTimersByTime(1000)
    expect(readDraft('bob', 'page', 7)).toBeNull()
    d.stop()
  })

  it('stop writes what is pending and stops listening', () => {
    const d = createDrafts('bob', 'page', 7)
    d.queue(() => ({ text: 'last words' }))
    d.stop()
    expect(readDraft('bob', 'page', 7).text).toBe('last words')
    d.queue(() => ({ text: 'after stop' }))
    window.dispatchEvent(new Event('pagehide'))
    expect(readDraft('bob', 'page', 7).text).toBe('last words')
  })

  it('does nothing without a user', () => {
    const d = createDrafts(undefined, 'page', 7)
    d.queue(() => ({ text: 'x' }))
    vi.advanceTimersByTime(1000)
    expect(localStorage.length).toBe(0)
    expect(d.read()).toBeNull()
  })
})
