export const keys = {
  heading: 'API keys',
  tableLabel: 'Your API keys',
  connect: 'Connect an agent',
  columns: { name: 'Name', created: 'Created', lastUsed: 'Last used', client: 'Client last seen', actions: 'Actions' },
  editsShow: (name) => `Edits show via ${name}`,
  neverUsed: 'Never used',
  noClient: 'None yet',
  clientNote:
    'The client last seen is reported by the agent itself. Site admins see it in the audit log.',
  revoke: 'Revoke',
  revoking: 'Revoking…',
  confirmRevoke: 'Revoke key',
  cancel: 'Cancel',
  revokeConfirm: (name) =>
    `Agents using ${name} stop working at once. Pages they edited keep the "via ${name}" label.`,
  revoked: (name) => `${name} revoked.`,
  revokeFailTitle: 'Key not revoked.',
  revokeFail: 'Check your connection and try again.',
  loading: 'Loading your API keys…',
  errorTitle: "Couldn't load your API keys.",
  error: 'Reload the page, or check that the server is running.',
  retry: 'Load keys again',
  emptyTitle: 'No API keys yet',
  empty:
    "A key lets an agent like Claude Code or Codex search, read and edit this wiki for you, with exactly your permissions. Everything it changes is marked with the key's name, like 'via Claude Code'.",
}

export const createKey = {
  title: 'Create an API key',
  close: 'Close',
  name: 'Key name',
  namePlaceholder: 'Claude Code',
  hint: (person) =>
    `This name is your agent's identity. Everyone who can see your edits sees it, as "${person} · via <key name>". Nothing private belongs in it.`,
  nameMissing: 'Enter a name for the key.',
  nameLong: 'The name can be at most 60 characters.',
  submit: 'Create key',
  busy: 'Creating key…',
  cancel: 'Cancel',
  failTitle: 'Key not created.',
  fail: 'Your choices are kept. Check your connection and try again.',
  secretLabel: 'API key',
  copy: 'Copy key',
  copied: 'Key copied',
  notice: "Copy it now. You won't see this key again.",
  shownAs: (person, name) => `Edits made with this key show as "${person} · via ${name}".`,
  done: 'Done',
}
