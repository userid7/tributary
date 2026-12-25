// True under 1024 px, where the ticket view is one column (DESIGN 7.1 P3, P4). Without matchMedia (tests)
// it stays false; a test sets `stacked.on` directly.
export const stacked = $state({ on: false })
if (typeof matchMedia === 'function') {
  const query = matchMedia('(max-width: 1023px)')
  stacked.on = query.matches
  query.addEventListener?.('change', (e) => (stacked.on = e.matches))
}
