// True under 800 px: the width where the header folds into the Menu button (DESIGN 5.2) and the ticket
// filters and the page actions fold into one button each (DESIGN 7). Without matchMedia (tests) it stays
// false; a test sets `narrow.on` directly.
export const narrow = $state({ on: false })
if (typeof matchMedia === 'function') {
  const query = matchMedia('(max-width: 799px)')
  narrow.on = query.matches
  query.addEventListener?.('change', (e) => (narrow.on = e.matches))
}
