const units = [
  ['year', 31536000],
  ['month', 2592000],
  ['day', 86400],
  ['hour', 3600],
  ['minute', 60],
]

// "2 hours ago" for a unix-seconds timestamp. `options` is { short, now }; a bare number is `now` (tests).
// short (DESIGN 5.3): "now", "19 min", "3 h", "2 d", then "Dec 20" ("Dec 20, 2025" in another year).
export function relativeTime(sec, options = {}) {
  const { short = false, now = Date.now() / 1000 } = typeof options === 'number' ? { now: options } : options
  if (short) return shortTime(sec, now)
  const diff = sec - now
  const rtf = new Intl.RelativeTimeFormat('en', { numeric: 'auto' })
  for (const [unit, size] of units) {
    if (Math.abs(diff) >= size) return rtf.format(Math.round(diff / size), unit)
  }
  return rtf.format(0, 'second')
}

function shortTime(sec, now) {
  const age = now - sec
  if (age < 60) return 'now'
  if (age < 3600) return `${Math.floor(age / 60)} min`
  if (age < 86400) return `${Math.floor(age / 3600)} h`
  if (age < 7 * 86400) return `${Math.floor(age / 86400)} d`
  const date = new Date(sec * 1000)
  const year = date.getFullYear() === new Date(now * 1000).getFullYear() ? undefined : 'numeric'
  return date.toLocaleDateString('en', { month: 'short', day: 'numeric', year })
}

// "Dec 24, 2026, 1:40 PM": the month in words, so "12/04" is never ambiguous (tooltips and hints).
export const exactTime = (sec) =>
  new Date(sec * 1000).toLocaleString('en', {
    month: 'short',
    day: 'numeric',
    year: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  })

// Calendar-day grouping key and label in local time; `nowSec` is injectable for tests.
export function dayBucket(sec, nowSec = Date.now() / 1000) {
  const dt = new Date(sec * 1000)
  const key = `${dt.getFullYear()}-${dt.getMonth()}-${dt.getDate()}`
  const today = new Date(nowSec * 1000)
  const todayKey = `${today.getFullYear()}-${today.getMonth()}-${today.getDate()}`
  if (key === todayKey) return { key, kind: 'today' }
  const yest = new Date(today.getFullYear(), today.getMonth(), today.getDate() - 1)
  const yestKey = `${yest.getFullYear()}-${yest.getMonth()}-${yest.getDate()}`
  if (key === yestKey) return { key, kind: 'yesterday' }
  return {
    key,
    kind: 'date',
    label: dt.toLocaleDateString('en', {
      month: 'short',
      day: 'numeric',
      ...(dt.getFullYear() === today.getFullYear() ? {} : { year: 'numeric' }),
    }),
  }
}
