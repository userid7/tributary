export const keys = {
  heading: 'API keys',
  tableLabel: 'Your API keys',
  connect: 'Connect an agent',
  columns: { name: 'Key', created: 'Created', lastUsed: 'Last used', actions: 'Actions' },
  agent: (client) => `Agent: ${client}`,
  bridge: ', the bridge Claude Desktop and T3 Code use',
  neverUsed: 'Never used',
  noClient: 'No agent has connected yet',
  noteBefore: 'Your edits made with a key show',
  noteAfter:
    'beside your name; pointing at it, tapping it or tabbing to it shows the key\'s name. "Agent" is the name the agent gave itself when it last connected; site admins see it in the audit log.',
  revoke: 'Revoke',
  revoking: 'Revoking…',
  confirmRevoke: 'Revoke key',
  cancel: 'Cancel',
  revokeConfirm: (name) =>
    `Agents using ${name} stop working at once. Their past edits keep the key mark that names ${name}.`,
  revoked: (name) => `${name} revoked.`,
  revokeFailTitle: 'Key not revoked.',
  revokeFail: 'Check your connection and try again.',
  loading: 'Loading your API keys…',
  errorTitle: "Couldn't load your API keys.",
  error: 'Reload the page, or check that the server is running.',
  retry: 'Load keys again',
  emptyTitle: 'No API keys yet',
  empty:
    "A key lets an agent like Claude Code or Codex search, read and edit this wiki for you, with exactly your permissions. Everything it changes carries a key mark that names the key.",
}
