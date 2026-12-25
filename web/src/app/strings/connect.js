// One entry per client (SPEC section 12, Supported clients). Adding a client is one entry here.
// `announces` are the names the client sends at initialize; `snippets(url, key)` return the exact text to copy.
const mcp = (url) => `${url}/mcp`
const bridgeConfig = (url, key) =>
  JSON.stringify(
    {
      mcpServers: {
        trib: {
          command: 'npx',
          args: ['-y', 'mcp-remote', mcp(url), '--header', 'Authorization:${TRIB_AUTH}'],
          env: { TRIB_AUTH: `Bearer ${key}` },
        },
      },
    },
    null,
    2,
  )
const headerConfig = (field, url, key) =>
  JSON.stringify({ mcpServers: { trib: { [field]: mcp(url), headers: { Authorization: `Bearer ${key}` } } } }, null, 2)

export const clients = [
  {
    id: 'claude-code',
    name: 'Claude Code',
    announces: ['claude-code'],
    snippets: (url, key) => [
      {
        label: 'Run this in a terminal',
        text: `claude mcp add --transport http --scope user trib ${mcp(url)} --header "Authorization: Bearer ${key}"`,
      },
    ],
  },
  {
    id: 'claude-desktop',
    name: 'Claude Desktop',
    announces: ['claude-ai', 'claude-desktop'],
    bridge: true,
    note: 'Claude Desktop runs local servers only, so it connects through the mcp-remote bridge, which needs Node.js.',
    snippets: (url, key) => [
      {
        label: 'Add this to claude_desktop_config.json, then restart Claude Desktop',
        text: bridgeConfig(url, key),
      },
    ],
  },
  {
    id: 'codex',
    name: 'Codex',
    announces: ['codex', 'codex-mcp-client'],
    snippets: (url, key) => [
      {
        label: 'Run this in a terminal',
        text: `export TRIB_TOKEN=${key}\ncodex mcp add trib --url ${mcp(url)} --bearer-token-env-var TRIB_TOKEN`,
      },
      {
        label: 'Or add this to ~/.codex/config.toml (the key stays in the TRIB_TOKEN environment variable)',
        text: `[mcp_servers.trib]\nurl = "${mcp(url)}"\nbearer_token_env_var = "TRIB_TOKEN"`,
      },
    ],
  },
  {
    id: 'antigravity',
    name: 'Antigravity',
    announces: ['antigravity', 'agy'],
    snippets: (url, key) => [
      {
        label: 'Add this to ~/.gemini/config/mcp_config.json, or <workspace>/.agents/mcp_config.json, then Restart the server in its MCP Servers list',
        text: JSON.stringify(
          { mcpServers: { trib: { serverUrl: mcp(url), headers: { Authorization: `Bearer ${key}` } } } },
          null,
          2,
        ),
      },
      {
        label: 'Or run this in a terminal',
        text: `agy mcp add --type http -H "Authorization: Bearer ${key}" trib ${mcp(url)}`,
      },
    ],
  },
  {
    id: 't3-code',
    name: 'T3 Code',
    announces: [],
    bridge: true,
    note: 'T3 Code runs other agents. Connect the agent you use inside it (Codex or Claude Code), or add the mcp-remote bridge as a local server in its MCP Gateway (Labs) to share it with every agent in T3 Code.',
    snippets: (url, key) => [{ label: 'Add this as a local server in the MCP Gateway', text: bridgeConfig(url, key) }],
  },
  {
    id: 'cursor',
    name: 'Cursor',
    announces: ['cursor', 'cursor-vscode'],
    snippets: (url, key) => [{ label: 'Add this to ~/.cursor/mcp.json', text: headerConfig('url', url, key) }],
  },
  {
    id: 'other',
    name: 'Other MCP client',
    announces: [],
    snippets: (url, key) => [
      {
        label: 'Enter these in your client',
        text: `Name: trib\nURL: ${mcp(url)}\nTransport: Streamable HTTP\nHeader: Authorization: Bearer ${key}`,
      },
    ],
  },
]

// A prompt for agents that can edit their own config. Desktop and T3 Code get the config route instead.
export const promptFor = (url, key) =>
  `Add an MCP server to yourself. Name: trib. URL: ${mcp(url)}. Transport: Streamable HTTP. Header: Authorization: Bearer ${key}. ` +
  `Then call the list_spaces tool to confirm it works, read ${url}/SKILL.md and follow it, and tell me which spaces you can see.`

// The name shown for a client_last_seen: a known client by its display name, anything else as announced.
export function clientName(seen) {
  const known = clients.find((c) => c.announces.includes(seen?.toLowerCase()))
  return known ? known.name : seen
}

export const connect = {
  title: 'Connect an agent',
  back: 'Back to API keys',
  scopeLabel: 'What an agent can do',
  scopeCan: 'It can',
  scopeCant: "It can't",
  can: [
    'Search and read pages and tickets you can open',
    'Create, edit and move pages you can edit',
    'Create, update, move and comment on tickets you can edit',
    'Link tickets to each other',
    'Run sprints: create, start and complete them',
    'Restore an older version of a page or ticket',
    'Attach files to pages',
    'Comment on pages, watch them and read your notifications',
  ],
  cant: ['Delete anything', 'Manage users, groups or spaces'],
  scopeEnd: 'Same permissions as you, never more.',
  steps: ['Pick your agent', 'Name the key', 'Connect it', 'Check the connection'],
  agentLabel: 'Agent',
  name: 'Key name',
  hint: (person) =>
    `This name is your agent's identity. Everyone who can see your edits sees it in the key mark: "Made by <key name> with ${person}'s API key". Nothing private belongs in it.`,
  nameMissing: 'Enter a name for the key.',
  nameLong: 'The name can be at most 60 characters.',
  create: 'Create key',
  creating: 'Creating key…',
  failTitle: 'Key not created.',
  fail: 'Your choices are kept. Check your connection and try again.',
  secretLabel: 'API key',
  copyKey: 'Copy key',
  keyCopied: 'Key copied',
  notice: "Copy it now. You won't see this key again.",
  shownAs: (person, name) => `Edits made with this key show the key mark: "Made by ${name} with ${person}'s API key".`,
  tabsLabel: 'How to connect',
  tabSetup: 'Setup',
  tabPrompt: 'Prompt',
  copy: 'Copy',
  copied: 'Copied',
  promptIntro: 'Paste this into the agent. It adds the server, calls list_spaces and reads SKILL.md.',
  noPromptNote: (agent) => `${agent} can't configure itself from a prompt.`,
  showConfig: 'Show the config',
  waiting: (name) =>
    `Waiting for the first call from ${name}. Leave this page open; it checks every 5 seconds.`,
  connected: (client) => `Connected: ${client} made its first call.`,
  connectedUnknown: 'Connected: your agent made its first call.',
  slowTitle: 'Still checking',
  slow: 'No call yet. The usual causes, and the fix for each:',
  causes: [
    ['The agent has not loaded the server.', 'Restart the agent, or open a new session, so it reads its config.'],
    ['The URL is wrong.', 'Compare it with the address you use to open this wiki.'],
    ["The agent's machine can't reach this server.", 'Open /SKILL.md in a browser on that machine. If it does not load, the network is the problem.'],
    ['The key was pasted wrong.', 'Copy the setup text again from above. Leave out spaces and line breaks.'],
  ],
  failedTitle: "Couldn't check the key just now,",
  failed: 'because this page lost touch with the wiki. It tries again every 5 seconds.',
  revokedTitle: 'Key revoked.',
  revoked: 'This key was revoked, so it can no longer connect.',
  startAgain: 'Start again',
}
