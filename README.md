<h1 align="center">Tributary</h1>

<p align="center"><b>An open-source Confluence and Jira for small teams and their AI agents.</b><br>
Docs and tickets in one place that your team uses in the browser and your agents use over MCP.<br>
One binary and one SQLite file. Free under AGPL-3.0.</p>

<p align="center"><a href="#quick-start">Quick start</a> · <a href="#connect-an-agent">Connect an agent</a> · <a href="#what-you-get">Screenshots</a></p>

<p align="center"><img src="docs/images/board.png" alt="The Tributary board: tickets for Tributary itself in To do, In progress, In review and Done columns" width="900"></p>

## Why I built it

At my last company we used Jira and Confluence, and I thought they were too much: too many screens, too many settings, too much process. Then I changed jobs, lost them, and learned what they had been doing for us. Specs, decisions and the tickets that come out of them lived in one place, linked to each other, and the whole team read the same page.

That shared place matters more now that AI agents write a good part of our code and docs. An agent that cannot read the spec or update the ticket works from a stale copy on someone's laptop.

Tributary is that pair of tools, made small enough for a team that has no time to run another big system, and built so agents can work in it next to people.

## Why teams pick it

- **You already know how it works.** Spaces, a page tree, tickets with keys like `TRIB-42`, a board, a backlog, sprints, epics and sub-tasks. If your team has used Confluence and Jira, there is nothing new to learn.
- **Agents are teammates, not an add-on.** The built-in MCP server gives an agent the same actions you have in the browser: search, read, write and move pages, comment, upload files, create and update tickets. Every change shows whether a person or an agent made it, and through which key.
- **Small enough to say yes to.** One binary with no Node, Postgres or Redis behind it. It idles at 9.5 MB of RAM and stayed under 60 MB with 60 simulated users on 10,000 pages (numbers [below](#small-and-fast-measured)). Two commands take you from a fresh build to a running server.
- **Your data stays yours.** Everything lives in one SQLite file and a files folder on your machine. Pages are stored as Markdown, and you can bring in an Obsidian vault, a Jira export or a Taiga project.
- **Docs and work link to each other.** A ticket is a page with fields, so `[[TRIB-12]]` in a spec and `[[Page title]]` in a ticket both work, and both show up as backlinks.

We build Tributary in Tributary: its tickets, sprints and docs live in a Tributary space, and the screenshots below are that space.

## What you get

### A wiki

<img src="docs/images/page.png" alt="A Tributary page: the page tree on the left, the SPEC page in the middle with who edited it and through which agent, and its outline on the right" width="900">

- Spaces with roles (viewer, editor, admin) for people and groups.
- A page tree you can rearrange, and a rich editor that stores Markdown: tables, task lists, code blocks, callouts and Mermaid diagrams.
- Full-text search over pages and comments, plus a quick switcher (Ctrl+K) on every screen.
- Every version kept: compare any two, restore any one.
- Comments with replies, @mentions, watching, and an inbox that tells you what changed since you last looked.
- Unsaved text is kept as a draft in your browser, and leaving with unsaved changes asks first.
- Page templates (your own and three built-in ones), and comments on selected text that you can resolve.
- Backlinks, recent changes and an audit log.
- Import an Obsidian vault with its folders, links, embeds and attachments, and export a space back as one, with ticket links and comments. Download a page or a ticket as Markdown, or print it to PDF.

### Tickets

<img src="docs/images/ticket.png" alt="A Tributary ticket: its description on the left, and its status, epic, sprint, points and labels on the right" width="900">

- Tickets per space with their own keys (`TRIB-42`), statuses you define, priorities, labels, due dates and story points.
- A board with drag and drop (and a keyboard menu), a backlog, sprints with a burndown report, epics with progress, and sub-tasks.
- Links between tickets (blocks, relates to, duplicates) with a Blocked marker on the board and list, bulk edit with undo, and saved filters.
- Velocity and cumulative flow charts on a Reports tab.
- Up to 20 custom fields per space (text, number, date, select, person), with filters and columns.
- Assignment and status-change notifications, and "My tickets" across every space.
- Import from Jira (CSV export) and Taiga (project export).

### Agents

- An MCP server at `/mcp`, with tools to read, search, write and comment on pages and tickets, link tickets, run sprints and restore an old version. Deleting stays in the web app.
- Each person makes API keys for their agents in **Connect an agent**, which prints the setup line for Claude Code, Claude Desktop, Codex, Antigravity, T3 Code, Cursor and any other MCP client.
- An agent's edits show its key's name next to the person who owns the key, so you always know who to ask.
- A `SKILL.md` that teaches an agent how to use the wiki well.

### A light and a dark theme

<img src="docs/images/dark.png" alt="The Epics screen in the dark theme: each milestone with its progress bar, done count and status" width="900">

## Small and fast, measured

Measured with `scripts/loadtest.py` on a Windows laptop shared with other work, release build, client and server on one machine:

| Test | Result |
|---|---|
| Idle, after setup | 9.5 MB of RAM |
| 10,000 pages, 10 users sending requests back to back | page view p95 41.6 ms, page tree 26.1 ms, search 64.6 ms, save 106.7 ms |
| Same corpus, 60 users | peak 58.8 MB of RAM, no errors |
| 5,000 tickets, 1 user | ticket list p95 16.4 ms, one board page p95 47.3 ms |

Speed budgets are part of the [spec](docs/SPEC.md) (section 2) and the load test checks them with `--check`. The 5,000-ticket numbers at 10 users are still being measured on a quiet machine.

## Quick start

You need Rust 1.89 or newer and git. The web app is already built into the repository, so Node is not needed. Tributary is developed and used daily on Windows; Linux and macOS should build the same way but are not tested yet.

```sh
git clone https://github.com/userid7/tributary
cd tributary
cargo build --release
```

The binary is `target/release/trib` (`trib.exe` on Windows). Put it on your PATH; the commands below call it `trib`. With no settings, it keeps its data in `./data` and listens on http://127.0.0.1:8080.

Create the first site admin (it asks for a password), then start the server:

```sh
trib user create --site-admin --display-name "Your Name" yourname
trib serve
```

Open http://127.0.0.1:8080, log in, and create a space. There is no web setup page on purpose, so a fresh server on the internet cannot be claimed by a stranger.

Tickets are off in a new space. A space admin turns them on in **Space settings, Tickets**; the space home offers the button.

Prebuilt binaries and a Docker image are coming with the first release (M5).

### Run it for your team

On a trusted office network, let other machines reach it and tell it the address they use:

```sh
trib serve -H
```

It prints the address other machines use (`Network: http://192.168.1.20:8080`). `-p` changes the port, and `-H <address>` listens on one address only. To give people a name instead of the address, set `TRIB_BASE_URL` (or `TRIB_BIND` for the listen address) in the environment:

```sh
TRIB_BIND=0.0.0.0:8080 TRIB_BASE_URL=http://your-server:8080 trib serve
```

Plain HTTP works but is not encrypted, so passwords cross the network in the clear. For anything beyond a trusted network, put Tributary behind an HTTPS proxy and set `TRIB_BASE_URL` to the `https://` address; the login cookie is then sent over HTTPS only. With Caddy, which gets the certificate for you:

```
wiki.example.com {
    reverse_proxy 127.0.0.1:8080
}
```

Add people from **Administration, Users**: it gives you a one-time sign-in link to send them, and they choose their own password (the link works once and expires in 7 days). Someone who forgot their password gets a new link from their user page, or from `trib user reset-password <username> --link`. You can also make users with `trib user create <username>`.

### Connect an agent

In Tributary, open **Connect an agent**, make a key, and copy the line it shows. For Claude Code it is:

```sh
claude mcp add --transport http --scope user trib http://127.0.0.1:8080/mcp --header "Authorization: Bearer <your key>"
```

Then ask your agent to "search the wiki for our deploy steps" or "create a ticket for the login bug in TRIB".

### Agent only

For one person who only uses Tributary through an agent there is no server to run, no account and no key. Put this in the agent's `.mcp.json`:

```json
{
  "mcpServers": {
    "trib": { "command": "trib", "args": ["mcp"], "env": { "TRIB_DATA_DIR": "/path/to/data" } }
  }
}
```

The agent starts `trib mcp` itself. To read what it wrote, run `trib serve --no-login` on the same folder and open http://127.0.0.1:8080; it can run while the agent works. `--no-login` is for one person: anyone who can reach the address has full rights.

For a server that only agents talk to, `trib serve --headless` serves `/mcp` and the API with no web app; every other address answers 404. Make the agent's key with `trib user create-key <username> <key name>`.

### Bring your data

```sh
trib import obsidian ~/vault --space eng
trib import jira jira-export.csv --space eng --dry-run
trib import taiga taiga-project.json --space eng
```

Each import prints a report and is safe to run again: pages and tickets it already brought in are skipped. The Jira and Taiga imports write nothing with `--dry-run`.

### Back it up

`trib backup <folder>` copies the database and attachments while the server keeps running. To put a backup back, stop the server (and any `trib mcp`) and run `trib restore <folder>`; it checks the backup first and moves the current data aside instead of deleting it. [docs/install.md](docs/install.md) shows how to run Tributary as a service on Linux or Windows, take a nightly backup that keeps seven copies, and upgrade.

## Configuration

| Variable | Default | Meaning |
|---|---|---|
| `TRIB_DATA_DIR` | `./data` | Database and files |
| `TRIB_BIND` | `127.0.0.1:8080` | Listen address |
| `TRIB_BASE_URL` | `http://` + `TRIB_BIND` | Public URL, used for MCP, links and CSRF checks. Set it when Tributary is behind a proxy or a domain |
| `TRIB_MAX_UPLOAD_MB` | `25` | Per-file upload limit |
| `TRIB_TRUST_PROXY` | `0` | `1` trusts the first `X-Forwarded-For` hop |

Tributary does not terminate TLS. Put it behind Caddy or nginx, and pass `Host` and `Origin` through unchanged. Set `TRIB_BASE_URL` to the `https://` address: that turns on the `Secure` flag of the login cookie. Over plain `http://` on another machine login still works, but passwords and pages travel unencrypted, and the server logs a warning at startup.

## How it is built

- **Server:** Rust (axum), one process, one SQLite database with FTS5 for search and zstd-compressed page history. Attachments are stored once per content hash.
- **Web app:** Svelte 5 with a Tiptap editor, embedded in the binary. Each screen's own code is capped at 35 to 40 KB gzipped; a first visit downloads about 75 to 140 KB of scripts and styles to read a page or ticket (about 245 KB once the editor opens), plus the fonts, and the browser caches them after that.
- **MCP:** served from the same process at `/mcp`, calling the same domain functions as the JSON API, so permission checks live in one place.
- **Storage port:** the domain code talks to a storage interface with its own contract tests; SQL lives in one module.

The [spec](docs/SPEC.md), the [design system](DESIGN.md), the [architecture](docs/ARCHITECTURE.md) and the [frontend guide](docs/FRONTEND.md) describe every decision and why it was made.

## Status

Tributary is young and not yet at 1.0. The wiki, agents, comments, notifications and tickets are built (milestones M1 to M4) and the team building it uses it every day. Before the first release (M5): prebuilt binaries, a Docker image, CI and a security review. Expect breaking changes until then, and keep backups.

Not planned for now: live co-editing, page-level restrictions, email notifications (a later phase), a hosted version, and a plugin system (MCP is the extension point).

## License

AGPL-3.0 (full text in [LICENSE](LICENSE)). You can run, change and self-host it freely; if you offer a changed version to others over a network, you share your changes under the same licence.
