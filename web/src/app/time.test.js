import { describe, it, expect } from 'vitest'
import { exactTime, relativeTime } from './time.js'

describe('exactTime', () => {
  it('names the month, never US numbers', () => {
    // 2026-12-24 13:40 UTC; the day can shift with the machine's zone, the shape cannot.
    const text = exactTime(Date.UTC(2026, 11, 24, 13, 40) / 1000).replace(/\s/g, ' ')
    expect(text).toMatch(/^Dec (23|24|25), 2026, \d{1,2}:\d{2} (AM|PM)$/)
    expect(text).not.toMatch(/\d\/\d/)
    expect(text).not.toMatch(/:\d{2}:\d{2}/)
  })
})

describe('relativeTime short', () => {
  const now = new Date(2026, 11, 28, 12, 0).getTime() / 1000
  const short = (age) => relativeTime(now - age, { short: true, now })

  it('steps from now to minutes, hours and days', () => {
    expect(short(-30)).toBe('now')
    expect(short(59)).toBe('now')
    expect(short(60)).toBe('1 min')
    expect(short(19 * 60)).toBe('19 min')
    expect(short(3 * 3600)).toBe('3 h')
    expect(short(2 * 86400)).toBe('2 d')
    expect(short(6 * 86400 + 86399)).toBe('6 d')
  })

  it('names the date after six days, with the year only when it differs', () => {
    expect(short(8 * 86400)).toBe('Dec 20')
    expect(relativeTime(new Date(2025, 11, 20, 12).getTime() / 1000, { short: true, now })).toBe('Dec 20, 2025')
  })
})
