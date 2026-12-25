// The page view's More menu (DESIGN 7 and 5.24a). Loaded with PageActions.
export const actions = {
  saved: (version) => `Saved as v${version}.`,
  created: (title) => `Created ${title}.`,
  more: 'More',
  stopWatching: 'Stop watching',
  useTemplate: 'Use as a template',
  stopTemplate: 'Stop using as a template',
  templateOn: (title) => `${title} is now a template. It shows under Start from on New page.`,
  templateOff: (title) => `${title} is no longer a template.`,
  templateFailed: "Couldn't change the template setting. Check your connection and try again.",
  downloadMarkdown: 'Download Markdown',
  print: 'Print or save as PDF',
  printLine: (version, at) =>
    `Version ${version}, last updated ${new Date(at * 1000).toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric' })}`,
  commentOnSelection: 'Comment on selection',
  commentShortcut: '(Ctrl+Alt+M)',
}
