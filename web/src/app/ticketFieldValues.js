// One custom field value (SPEC 17.1 and 17.6b): what a person typed becomes the JSON value, or a reason.
import { value as t } from './strings/ticketFields.js'

/** { ok: true, value } with `null` for empty, or { ok: false, message }. The server checks it again. */
export function parseValue(kind, raw) {
  const v = String(raw ?? '').trim()
  if (!v) return { ok: true, value: null }
  if (kind === 'number') return /^-?\d+(\.\d+)?$/.test(v) ? { ok: true, value: Number(v) } : { ok: false, message: t.numberInvalid }
  if (kind === 'date') return /^\d{4}-\d{2}-\d{2}$/.test(v) && !Number.isNaN(Date.parse(`${v}T00:00:00`)) ? { ok: true, value: v } : { ok: false, message: t.dateInvalid }
  if (kind === 'text' && v.length > 500) return { ok: false, message: t.textTooLong }
  return { ok: true, value: v }
}

/** The text of a value in a row or a column; null when it is not set. */
export function showValue(kind, value) {
  if (value == null || value === '') return null
  if (kind === 'date') return new Date(`${value}T00:00:00`).toLocaleDateString('en', { month: 'short', day: 'numeric', year: 'numeric' })
  if (kind === 'user') return `@${value}`
  return String(value)
}

/** The draft text of a stored value. */
export const draftOf = (value) => (value == null ? '' : String(value))
