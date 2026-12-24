// Small helpers the Reports charts share (DESIGN 5.25, Reports tab).

/** One decimal at most, no trailing zero: 23.5, 24. */
export const fmt = (v) => String(Math.round(v * 10) / 10)

const STEPS = [1, 2, 5, 10, 20, 25, 50, 100, 200, 250, 500, 1000, 2000, 5000, 10000]

/** The y axis for a largest value: round tick values from 0, at most four steps. */
export function scale(top) {
  const t = Math.max(top, 1)
  const step = STEPS.find((s) => t / s <= 4) ?? STEPS.at(-1)
  const max = Math.ceil(t / step) * step
  return { max, ticks: Array.from({ length: max / step + 1 }, (_, i) => i * step) }
}

/** A bar that is rounded at its top end and flat on the baseline (`base` is the baseline's y). */
export function barPath(x, y, w, base, r = 4) {
  const h = base - y
  if (h <= 0) return ''
  const k = Math.min(r, h, w / 2)
  return `M${x} ${base}V${y + k}a${k} ${k} 0 0 1 ${k} ${-k}H${x + w - k}a${k} ${k} 0 0 1 ${k} ${k}V${base}Z`
}

/** Calls `set` with the element's width now and on every window resize; returns the cleanup. Use it inside an $effect (an action's runtime would sit in the shared first load). */
export function fitWidth(node, set) {
  const measure = () => set(node.clientWidth || 640)
  measure()
  window.addEventListener('resize', measure)
  return () => window.removeEventListener('resize', measure)
}

/** A name that fits `room` pixels of 12 px text, cut with an ellipsis. */
export const clip = (text, room) => {
  const n = Math.max(3, Math.floor(room / 6.5))
  return text.length > n ? `${text.slice(0, n - 1)}…` : text
}
