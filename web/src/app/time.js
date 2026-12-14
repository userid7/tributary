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
