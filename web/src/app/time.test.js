import { describe, it, expect } from 'vitest'
import { exactTime } from './time.js'

describe('exactTime', () => {
  it('names the month, never US numbers', () => {
    // 2026-12-24 13:40 UTC; the day can shift with the machine's zone, the shape cannot.
    const text = exactTime(Date.UTC(2026, 11, 24, 13, 40) / 1000).replace(/\s/g, ' ')
    expect(text).toMatch(/^Dec (23|24|25), 2026, \d{1,2}:\d{2} (AM|PM)$/)
    expect(text).not.toMatch(/\d\/\d/)
    expect(text).not.toMatch(/:\d{2}:\d{2}/)
  })
})
