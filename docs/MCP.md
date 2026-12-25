# Connecting an agent over MCP

Tributary speaks MCP (Streamable HTTP) at `<your wiki address>/mcp`. The quickest way to set a client up is the guided page: Profile, API keys, **Connect an agent**. It creates the key, shows the exact command for your client with this server's address and the key filled in, and tells you when the first call arrives. This page is the same thing by hand.

Below, `https://wiki.example.com` is your wiki's address and `trib_XXXXXXXXXXXX` is your key. Create a key on the Connect an agent page, or on Profile, API keys. The key is shown once. Its name becomes the label ("Alex · via Claude Code") on everything the agent does, and everyone who can see those edits sees it, so keep private things out of it.

## Claude Code

```
claude mcp add --transport http --scope user trib https://wiki.example.com/mcp --header "Authorization: Bearer trib_XXXXXXXXXXXX"
```

Start a new Claude Code session and run `/mcp`; `trib` should be listed as connected.

## Claude Desktop

Desktop's config file runs local servers only, so it uses the `mcp-remote` bridge, which needs Node.js. Add this to `claude_desktop_config.json` (Settings, Developer, Edit config), then restart Claude Desktop:

```json
{
  "mcpServers": {
    "trib": {
      "command": "npx",
      "args": ["-y", "mcp-remote", "https://wiki.example.com/mcp", "--header", "Authorization:${TRIB_AUTH}"],
      "env": { "TRIB_AUTH": "Bearer trib_XXXXXXXXXXXX" }
    }
  }
}
```

## Cursor

Add this to `~/.cursor/mcp.json` and reload Cursor:

```json
{
  "mcpServers": {
    "trib": {
      "url": "https://wiki.example.com/mcp",
      "headers": { "Authorization": "Bearer trib_XXXXXXXXXXXX" }
    }
  }
}
```

Codex, Antigravity, T3 Code and other clients are on the Connect an agent page; the text for each is listed in SPEC section 12.

## Without a server (stdio)

On the machine that holds the data, the agent can start Tributary itself. No server, port or key:

```json
{
  "mcpServers": {
    "trib": { "command": "trib", "args": ["mcp"], "env": { "TRIB_DATA_DIR": "/path/to/data" } }
  }
}
```

Use the full path of `trib` if it is not on the agent's `PATH`, and an absolute `TRIB_DATA_DIR` (the default `./data` depends on where the agent starts). Add `"--user", "<username>"` to `args` to act as someone other than the owner. Edits show the name the client announces, such as "via claude-code". It can run beside `trib serve` on the same folder.

## Check it

- Open `https://wiki.example.com/SKILL.md` in a browser on the agent's machine. It needs no key. If it loads, the machine can reach the server; if not, fix the network or the address first.
- Ask the agent to call `list_spaces`. It should list the spaces you can open.
- Profile, API keys shows Last used and the client name the agent announced.

## When a tool fails

A failed tool call (not found, no access, bad input, a page that changed since you read it) comes back as a normal result with `isError: true` and the reason as text, so the agent can read it and try again. A stale `base_version` names the current version in the text and in `structuredContent` (`{"current": 3}`). Only an unknown tool or a bad key is a protocol error. The server announces itself as `tributary` with the crate version.

## Revoke

Profile, API keys, Revoke. The agent stops working at once, and the pages it edited keep their "via" label. One key per agent keeps the client name and the audit log accurate.
