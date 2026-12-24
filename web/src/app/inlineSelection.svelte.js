// The selection that can become a comment on selected text (DESIGN 5.24a). InlineComments writes `anchor`
// while text in the page is selected; the page More menu reads it, and `compose` counts the requests to open
// the comment box with the quote (the floating Comment button, the menu item and Ctrl+Alt+M all add one).
export const inline = $state({ anchor: null, compose: 0 })
