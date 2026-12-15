export const search = {
  label: 'Search pages',
  placeholder: 'Search pages',
  shortcut: '/',
  resultsLabel: 'Search results',
  seeAll: 'See all results',
  heading: 'Search',
  queryLabel: 'Search query',
  queryPlaceholder: 'Search page titles and text',
  submit: 'Search',
  spaceLabel: 'Space',
  allSpaces: 'All spaces',
  count: (n, hasMore) =>
    hasMore
      ? `Showing the first ${n} matching pages.`
      : n === 1
        ? '1 matching page.'
        : `${n} matching pages.`,
  loading: 'Searching…',
  promptTitle: 'Search your spaces',
  prompt: 'Type a word or phrase to search page titles and text across spaces you can see.',
  noMatchTitle: 'No matching pages',
  noMatch: (q) => `No pages match "${q}". Try fewer words.`,
  noMatchInSpace: (q) => `No pages match "${q}". Try fewer words, or search all spaces.`,
  searchAllSpaces: 'Search all spaces',
  errorTitle: 'Search failed.',
  error: 'Search failed. Your query is kept, try again.',
  retry: 'Try again',
  showingFor: 'Showing results for',
  searchInstead: (q) => `Search for ${q} instead`,
  partial: 'No page has all these words. Showing pages with most of them.',
}
