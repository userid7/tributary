// The Create ticket row at the end of a backlog box and a board column (DESIGN 5.25). Loaded with the backlog and the board.
export const quick = {
  open: 'Create ticket',
  placeholder: 'What needs doing?',
  inputLabel: (where) => `Title of the new ticket in ${where}`,
  typeLabel: 'Type',
  fail: 'Ticket not created. Check your connection and try again.',
  created: (key, where) => `${key} created in ${where}.`,
}
