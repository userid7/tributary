export function splitHighlightRanges(text, ranges = []) {
  if (!text) return []
  if (!ranges || ranges.length === 0) return [{ text, mark: false }]
  const parts = []
  let cursor = 0
  for (const r of ranges) {
    const start = Math.max(cursor, Math.min(r.start, text.length))
    const end = Math.max(start, Math.min(r.end, text.length))
    if (start > cursor) parts.push({ text: text.slice(cursor, start), mark: false })
    if (end > start) parts.push({ text: text.slice(start, end), mark: true })
    cursor = end
  }
  if (cursor < text.length) parts.push({ text: text.slice(cursor), mark: false })
  return parts
}

export function hasSearchTerm(raw) {
  return /[\p{L}\p{N}]/u.test(raw ?? '')
}
