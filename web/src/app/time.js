const units = [
  ['year', 31536000],
  ['month', 2592000],
  ['day', 86400],
  ['hour', 3600],
  ['minute', 60],
]

// "2 hours ago" for a unix-seconds timestamp; `nowSec` is injectable for tests.
export function relativeTime(sec, nowSec = Date.now() / 1000) {
  const diff = sec - nowSec
  const rtf = new Intl.RelativeTimeFormat('en', { numeric: 'auto' })
  for (const [unit, size] of units) {
    if (Math.abs(diff) >= size) return rtf.format(Math.round(diff / size), unit)
  }
  return rtf.format(0, 'second')
}

export const exactTime = (sec) => new Date(sec * 1000).toLocaleString('en')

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
