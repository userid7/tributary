import { describe, expect, it } from 'vitest'
import { mergeActivity } from './ticketActivity.js'

const version = (n, summary = '') => ({ version: n, created_at: n, author: 'Ed', via: null, summary })

describe('mergeActivity', () => {
  it('names priorities as they are shown everywhere else', () => {
    const e = (old, nu) => ({ id: 1, at: 1, field: 'priority', old, new: nu })
    expect(mergeActivity({ events: [e('highest', 'medium')] })[0].text).toBe('changed priority from Highest to Medium')
    expect(mergeActivity({ events: [e(null, 'low')] })[0].text).toBe('set priority to Low')
  })

  it('says "restored version N" for a restore and "edited the text" for an edit', () => {
    const list = mergeActivity({ versions: [version(1), version(2, 'typo'), version(3, 'Restored from version 1')], pagePath: '/s/x/p/1-a' })
    expect(list.map((i) => i.text)).toEqual(['restored version 1', 'edited the text (v2)', 'created this ticket'])
  })
})
