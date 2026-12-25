import { describe, it, expect } from 'vitest'
import { recentRuns, runSummary } from './recentRuns.js'

const change = (page_id, minutesAgo, over = {}) => ({
  page_id,
  version: 1,
  actor: 'Hanan',
  via: 'Claude Code',
  at: 100000 - minutesAgo * 60,
  ...over,
})
const sizes = (changes) => recentRuns(changes).map((r) => r.length)

describe('recentRuns', () => {
  it('folds consecutive changes by one person and key', () => {
    expect(sizes([change(1, 0), change(2, 5), change(3, 10)])).toEqual([3])
    expect(sizes([])).toEqual([])
  })

  it('keeps a window of one hour from the newest change in the run', () => {
    expect(sizes([change(1, 0), change(2, 60)])).toEqual([2])
    expect(sizes([change(1, 0), change(2, 40), change(3, 61)])).toEqual([2, 1])
  })

  it('needs the same key, or no key on both', () => {
    expect(sizes([change(1, 0), change(2, 1, { via: 'Codex' })])).toEqual([1, 1])
    expect(sizes([change(1, 0), change(2, 1, { via: null })])).toEqual([1, 1])
    expect(sizes([change(1, 0, { via: null }), change(2, 1, { via: undefined })])).toEqual([2])
  })

  it('is broken by another actor', () => {
    expect(sizes([change(1, 0), change(2, 1, { actor: 'Bayu' }), change(3, 2)])).toEqual([1, 1, 1])
  })

  it('names one kind, and says "changes" for mixed kinds or repeats of one page', () => {
    const ticket = { ticket: { key: 'T-1' } }
    expect(runSummary([change(1, 0, ticket), change(2, 1, ticket)])).toEqual({ verb: 'created', noun: 'tickets', count: 2 })
    expect(runSummary([change(1, 0, { version: 2 }), change(2, 1, { version: 5 })])).toEqual({ verb: 'edited', noun: 'pages', count: 2 })
    expect(runSummary([change(1, 0), change(2, 1, ticket)]).noun).toBe('changes')
    expect(runSummary([change(1, 0), change(2, 1, { version: 3 })]).verb).toBe('made')
    expect(runSummary([change(1, 0, { version: 3 }), change(1, 1, { version: 2 })]).verb).toBe('made')
  })
})
