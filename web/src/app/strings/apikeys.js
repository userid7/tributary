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
