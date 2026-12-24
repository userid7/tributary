// Turn on tickets on the space home (DESIGN 5.22). Loaded with the space home, not with Home.
export const turnOn = {
  done: (prefix) => `Tickets are on. The first key is ${prefix}-1.`,
  open: 'Open tickets',
  fail: 'Tickets are still off. Check your connection and try again.',
}
