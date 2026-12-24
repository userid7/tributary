export const search = {
  label: 'Search pages and tickets',
  placeholder: 'Search',
  shortcut: '/',
  resultsLabel: 'Search results',
  seeAll: 'See all results',
  heading: 'Search',
  queryLabel: 'Search query',
  queryPlaceholder: 'Search titles and text',
  submit: 'Search',
  spaceLabel: 'Space',
  allSpaces: 'All spaces',
  count: (n, hasMore) =>
    hasMore
      ? `Showing the first ${n} results.`
      : n === 1
        ? '1 result.'
        : `${n} results.`,
  loading: 'Searching…',
  promptTitle: 'Search your spaces',
  prompt: 'Type a word or phrase to search titles and text across spaces you can see.',
  noMatchTitle: 'No results',
  noMatch: (q) => `No results for "${q}". Try fewer words.`,
  noMatchInSpace: (q) => `No results for "${q}". Try fewer words, or search all spaces.`,
  searchAllSpaces: 'Search all spaces',
  errorTitle: 'Search failed.',
  error: 'Search failed. Your query is kept, try again.',
  retry: 'Try again',
  searchInstead: (q) => `Search for ${q} instead?`,
  partial: 'No result has all these words. Showing the results with most of them.',
}
