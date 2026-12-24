// Comments, the comment box, the mention picker and its warning (DESIGN 5.24). Loaded with the
// comment parts, never with the page's first load.
const names = (list) =>
  list.length < 2 ? list.join('') : `${list.slice(0, -1).join(', ')} and ${list[list.length - 1]}`

// Comments on selected text (DESIGN 5.24a).
export const inline = {
  button: 'Comment',
  buttonName: 'Comment on selection',
  commentingOn: 'Commenting on',
  removeQuote: 'Remove quote',
  showInPage: 'Show in page',
  changed: 'The text this comment was on has changed.',
  resolve: 'Resolve',
  reopen: 'Reopen',
  resolveFor: ' this comment',
  resolvedHeading: (n) => `Resolved comments (${n})`,
  resolvedToast: 'Comment resolved.',
  reopenedToast: 'Comment reopened.',
  resolveFailed: "Couldn't resolve the comment. Check your connection and try again.",
  reopenFailed: "Couldn't reopen the comment. Check your connection and try again.",
  markName: 'Comment on this text, show comment',
}

export const comments = {
  heading: 'Comments',
  loading: 'Loading comments…',
  errorTitle: "Couldn't load the comments.",
  error: 'Check your connection and try again. The page itself is fine.',
  retry: 'Load comments again',
  empty: 'No comments yet.',
  list: 'Comments on this page',

  deleted: 'Comment deleted',
  edited: 'Edited',
  by: (name) => `Comment by ${name}`,
  reply: 'Reply',
  // The rest of each action's name for screen readers: "Reply" plus " to Alice".
  replyFor: (name) => ` to ${name}`,
  edit: 'Edit',
  editOwn: 'Edit your comment',
  editFor: ' your comment',
  delete: 'Delete',
  deleteFor: (own, name) => (own ? ' your comment' : ` ${name}'s comment`),
  replyInThread: 'Reply in this thread',
  save: 'Save comment',
  saving: 'Saving…',
  cancel: 'Cancel',
  saveFailed: 'Comment not saved. Your text is kept, try again.',
  confirmOwn: "Delete your comment? This can't be undone.",
  confirmOwnWithReplies: 'Delete your comment? Its replies stay, under "Comment deleted".',
  confirmAdmin: (name) =>
    `Delete ${name}'s comment? You can do this as a space admin. This can't be undone.`,
  confirmDelete: 'Delete comment',
  deletedToast: 'Comment deleted.',
  deleteFailed: 'Comment not deleted. Check your connection and try again.',

  addLabel: 'Add a comment',
  replyBoxLabel: (name) => `Reply to ${name}`,
  hint: 'Markdown works. Type @ to mention someone. Attach a file, or drop or paste one here. Ctrl+Enter posts.',
  hintViewer: 'Markdown works. Type @ to mention someone. Ctrl+Enter posts.',
  post: 'Post comment',
  postReply: 'Post reply',
  posting: 'Posting…',
  emptyError: 'Write a comment first.',
  postFailed: 'Comment not posted. Your text is kept, try again.',
  tooLong: 'That comment is too long. Comments can be up to 64 KB, so split it or shorten it.',
  badParent: "That comment is gone or can't take replies. Add a new comment instead.",
  postedToast: 'Comment posted.',

  attachFile: 'Attach file',
  dropTitle: (title) => `Drop to attach to ${title}`,
  dropHint: (mb) => `It joins the page's files and a link goes in your comment. Up to ${mb} MB.`,
  uploading: (name, loadedMb, totalMb) => `Uploading ${name}, ${loadedMb} of ${totalMb} MB`,
  cancelUpload: 'Cancel upload',
  attached: (name) => `Attached ${name} to this page and linked it in your comment.`,
  tooLarge: (name, size) => `Not attached: ${name} is ${size}.`,
  tooLargeBody: (mb) =>
    `Files can be up to ${mb} MB on this wiki. Your comment is kept; share a link to the file instead.`,
  uploadFailed: (name) => `Couldn't upload ${name}.`,
  uploadFailedBody: 'Your comment is kept. Check your connection and try again.',
  uploadRetry: 'Try again',
  dismiss: 'Dismiss',
  waitForUpload: (name) => `Wait for ${name} to finish uploading, or cancel it.`,
  viewerDrop: "Viewers can't attach files to this page. Your comment is kept.",

  // After a page save that mentioned someone the server could not notify (EditPage).
  saved: { title: 'Page saved', open: 'Open the page' },

  // Comment matches in /search (the first page of results only).
  hits: {
    heading: 'Comments',
    count: (n) => (n === 1 ? '1 matching comment' : `${n} matching comments`),
    list: 'Matching comments',
    on: (title) => `Comment on ${title}`,
  },

  picker: {
    label: 'People to mention',
    finding: 'Finding people…',
    none: (q) => `No one called "${q}". Check the spelling, or keep typing.`,
    error: "Couldn't load people. Keep typing to try again, or finish the name yourself.",
    cantSee: (space) => `Can't see ${space}`,
    cantSeeNote: "They won't be notified, because they have no role in this space.",
  },

  // `people` is a list of { username, display_name }. "before" is the box under the field while you
  // write; "after" says what the server did once the comment or the page was saved.
  warning: {
    title: 'Not everyone will be told',
    text: (people, space, context, done) => {
      const handles = names(people.map((p) => `@${p.username}`))
      const full = names(people.map((p) => p.display_name || p.username))
      const verb = done ? "didn't get" : "won't get"
      const tail = done
        ? 'Ask a space admin to add them.'
        : context === 'save'
          ? 'Ask a space admin to add them, or save without them.'
          : 'Ask a space admin to add them, or post without them.'
      const when = done || context === 'comment' ? '' : ' when you save'
      return `${handles} can't see ${space}, so ${full} ${verb} a notification${when}. ${tail}`
    },
  },
}
