// Ticket links (DESIGN 5.25, SPEC 17.6d). Loaded with the Links section. The Blocked marker's words are in BlockedMark.
export const links = {
  heading: 'Links',
  add: 'Link ticket',
  none: 'No links yet.',
  // The groups in the order they are listed; `phrase` is what the server sends for the other side too.
  groups: [
    { id: 'blocks:out', phrase: 'blocks' },
    { id: 'blocks:in', phrase: 'is blocked by' },
    { id: 'relates:out', phrase: 'relates to' },
    { id: 'duplicates:out', phrase: 'duplicates' },
    { id: 'duplicates:in', phrase: 'is duplicated by' },
  ],
  remove: 'Remove',
  removeFor: (key) => `link to ${key}`,
  removeFailed: 'Link not removed. Check your connection and try again.',
  list: (phrase) => `Tickets this ticket ${phrase}`,
}

export const picker = {
  heading: 'Link a ticket',
  how: 'This ticket',
  find: 'Find a ticket',
  hint: 'A key such as ENG-7, or words from its title.',
  searching: 'Finding tickets…',
  none: (q) => `No ticket matches "${q}". Check the key, or try words from the title.`,
  resultsLabel: 'Tickets found',
  cancel: 'Cancel',
  adding: 'Linking…',
  addFailed: 'Link not added. Check your connection and try again.',
}

// The activity sentences for a `link` event ("blocks ENG-2", "is blocked by ENG-1").
export const activity = {
  linkAdded: (link) => `added a link: this ticket ${link}`,
  linkRemoved: (link) => `removed a link: this ticket ${link}`,
}
