// The people picker (DESIGN 5.24, People picker). Loaded with the picker, never first.
export const people = {
  label: 'People',
  finding: 'Finding people…',
  none: (q) => `No one matches "${q}". Check the spelling, or type the exact username.`,
  error: "Couldn't search people. Type the exact username instead, or keep typing to try again.",
  count: (n) => (n === 1 ? '1 person found' : `${n} people found`),
}

// The add-a-member form of Group detail, loaded with its part so the screen's first load stays small.
export const groupAdd = {
  heading: 'Add a member',
  username: 'Username',
  hint: 'Start typing a name or a username, then pick from the list.',
  missing: 'Enter a username.',
  add: 'Add member',
  adding: 'Adding…',
}
