// Diff view and the save-conflict screen (ticket 21). Own file so only the edit screen loads it.
export const diff = {
  inlineLabel: 'Changes in the text',
  rawLabel: 'Changes line by line',
  same: 'No differences.',
  added: 'Added',
  removed: 'Removed',
  view: 'View',
  viewInline: 'Words',
  viewRaw: 'Lines',
}

export const conflict = {
  title: (name) => `Changed by ${name} while you were editing`,
  titleVia: (name, via) => `Changed by ${name} via ${via} while you were editing`,
  message: 'Nothing has been saved. Choose what to do with your text.',
  switchLabel: 'Which changes to show',
  theirs: 'Their changes',
  yours: 'Your changes',
  theirsHint: 'What changed since you opened the page.',
  yoursHint: 'What saving your text would change in their version.',
  copy: 'Copy my text',
  copied: 'Copied',
  take: 'Take their version',
  dropQuestion: 'Drop your edits?',
  dropConfirm: 'Drop my edits',
  dropCancel: 'Keep editing',
  both: 'Keep both changes',
  bothHint: 'Your edits and theirs touch different parts of the page, so both can be kept.',
  keep: 'Keep my text',
  keeping: 'Saving…',
  keepFailTitle: 'Not saved.',
  keepFail: 'Your text is still here. Check your connection and try again.',
}
