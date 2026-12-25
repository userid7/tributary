# Tributary: product and technical spec

Status: draft for phase 1, 2026-12-14.
Visual design lives in [`../DESIGN.md`](../DESIGN.md). Research behind the choices: [wiki stack research](research/2026-12-14-wiki-stack-research.md) and [stack deep dive](research/2026-12-14-stack-deep-dive.md).

## 1. What Tributary is

Tributary is a self-hosted team wiki for small companies that work with AI agents every day. People and their agents write into one shared place, and everyone can see what everyone else has figured out.

It covers the parts of Confluence a small team actually uses: spaces, a page tree, a rich editor, search, history, comments, notifications and permissions. Agents get the same abilities through a built-in MCP server.

It ships as one binary that runs in under 100 MB of RAM.

**Tagline:** Where your team's knowledge flows together. A lightweight Confluence alternative for humans and AI agents.

### Goals

1. **Discovery.** Anyone can find what a colleague (or their agent) wrote, through search, recent changes, backlinks and notifications.
2. **Humans and agents are equal writers.** Every action in the UI has an MCP equivalent, except deleting.
3. **Small and fast.** One static binary. RAM under 100 MB at peak, with a target of about 25 MB idle. Pages open in under 50 ms on weak hardware.
4. **Every change is visible.** Every change records who made it and whether an agent made it, and it can be compared and restored.

### Non-goals for phase 1

- Live co-editing (Google Docs style)
- Page-level restrictions
- Slack or webhook notifications
- Email notifications (owner decision 2026-12-19: a later phase; the digest design in §11 is kept for then)
- OAuth for MCP

Tickets moved out of this list into M4 (owner, 2026-12-20): see §17. Inline comments on selected text, PDF export (as a print stylesheet) and page templates moved out too (owner, 2026-12-25): see "Writing extras" at the end of this file.
- A hosted cloud version
- A plugin system (MCP is the extension point)
- Canvas editing, databases, Dataview or Bases queries (imported `.canvas` and `dataview` blocks are kept as files and code)
- An offline desktop app or two-way sync with a local vault

Obsidian and Notion gaps, and why these are out: [Obsidian and Notion comparison](research/2026-12-14-obsidian-notion-comparison.md).

Each of these is a later decision, not a "maybe this sprint".

Phase 2 direction (owner, 2026-12-19): Tributary as the place where people and coding agents run software work together (specs, decisions, tickets as pages, review of agent changes). Candidates and the trial questions that pick between them: [Phase 2: agentic development](research/2026-12-19-phase-2-agentic-dev.md).

## 2. Hard constraints

| Constraint | Value |
|---|---|
| Language | Rust (edition 2024, MSRV 1.89) |
| Deployment | One static binary. A container image is optional and wraps the same binary. |
| RAM | Under 100 MB peak. M0 measured 8.4 MB idle and 10.4 MB peak under load on Windows ([results](../prototype/RESULTS.md)). Recheck on Linux. M1 release build on Windows (2026-12-15, fresh database, one space, a 220 KB page and 50 small pages): 9.5 MB after setup, 26.2 MB peak working set, 13.8 MB after 400 parallel loads of the big page. Responses (p50 / p95, 100 requests each, local curl): page JSON for the big page 9.2 / 31.9 ms, a small page 2.1 / 14.2 ms, tree 1.9 / 21.6 ms, app shell 1.2 / 22.5 ms, search 5.5 / 24.1 ms. Target: under 50 ms. Load test, how to run: export the corpus once, `TRIB_BENCH_EXPORT=corpus.jsonl TRIB_BENCH_PAGES=10000 cargo test --release export_corpus`, build `cargo build --release`, then `LOADTEST_CORPUS=corpus.jsonl python scripts/loadtest.py <trib binary> <empty data dir> 0 10,60 30 --check` (it deletes the data dir; add `--allow search` to skip a budget). `--check` runs 10 and 60 users, prints a PASS/FAIL table and exits 1 when a p95 budget below is missed at 10 users, when any request errors, or when peak RSS at 60 users reaches 100 MB. RSS comes from PowerShell on Windows and from `/proc/<pid>/status` (VmRSS, VmHWM) on Linux. Simulated users are separate processes so Python's global lock cannot cap the request rate; at 10 users threads gave 599 requests/s against 562 for processes, so the client was not the limit there (`--threads` switches back). Numbers, 2026-12-15, Windows 8-core laptop shared with other builds, client and server on one machine, 10,000-page corpus (4 spaces, 52 MB database), release build, 30 s per level, users sending back to back. Before ticket 03 (20 s levels): 10 users 147 requests/s, page view p95 135 ms, tree p95 280 ms, save p95 269 ms, search p95 234 ms; part of that was the client parsing every reply and a busy machine, so read it as a rough start. After: 10 users 562 requests/s, page view p50 10.5 / p95 20.1 ms, tree 12.9 / 24.6 ms, save 30.8 / 80.9 ms, search 34.6 / 100.7 ms, peak 40.5 MB. 60 users 711 requests/s, page view p95 120 ms, tree 123 ms, save 279 ms, search 190 ms, peak RSS 50.4 MB, no errors at either level. After ticket 04 (2026-12-16, 20 s levels, 10 users, 331 requests/s): search p50 34.2 / p95 64.6 ms with the new ranking (before it, same ranking work but the old snippet step: 113 ms p95 on a quieter run), page view 28.4 / 41.6 ms, tree 14.1 / 26.1 ms, save 63.8 / 106.7 ms; 60 users search p95 203.9 ms, peak RSS 58.8 MB, no errors. `--check` passes. Machine load moves these numbers by up to 2x, so rerun when a budget looks close. The page tree is serialised straight from the rows and cached per space as finished JSON; the role check runs on every request before the cache is read, and `Db::tree_gen` (bumped after any committed write that creates, renames, moves, deletes, restores or purges a page) invalidates it. Linux numbers still to measure. |
| Speed | Performance is a release requirement, not a later polish. Budgets, checked by `scripts/loadtest.py` on its 10,000-page corpus with 10 users sending requests back to back (p95): page view 50 ms, page tree 50 ms, quick switcher 20 ms, search 100 ms, save 150 ms. With 60 users: no errors and peak RSS under 100 MB. Every MCP tool meets the budget of the API call it shares a domain function with. A change that breaks a budget is fixed before it merges. `LOADTEST_CORPUS` points the load test at the search benchmark's 2,400-page corpus and queries instead of its 15-word pages (see `docs/research/2026-12-15-search-benchmark.md`). Owner decision, 2026-12-15. |
| Storage | One SQLite file plus one attachments folder |
| Runtime dependencies | None. No Node, no Postgres, no Redis. |
| Licence | AGPL-3.0 |
| Code ownership | Built on personal time and equipment, so it can be open-sourced (owner to confirm with their employment contract) |

## 3. Glossary

| Term | Meaning |
|---|---|
| **Space** | A top-level area with its own members and page tree, e.g. "Engineering". It has a short **key** used in URLs (`eng`). |
| **Page** | A Markdown document inside a space. Pages nest: every page has at most one parent. |
| **Version** | A saved state of a page. Every save creates a new version. Versions are numbered 1, 2, 3 per page. |
| **Actor** | Who did something: a user, plus an optional **via** label when an agent did it with that user's API key. Shown as "Hanan · via Claude Code". |
| **API key** | A secret a user creates for an agent. The key's name is the **via** label. |
| **Role** | What a user can do in a space: `viewer`, `editor` or `admin`. |
| **Site admin** | A user who manages users and groups, and is admin in every space. |
| **Group** | A named set of users. Roles can be given to groups. |
| **Watch** | A user follows a page and gets notified about its edits and comments. |
| **Mention** | `@username` in a page or comment. It notifies that user. |
| **Backlink** | Page B has a backlink from page A when A contains `[[B]]`. |
| **Ticket** | A page with work fields: a key (`ENG-42`), type, status, assignee, priority and more (§17). Tickets live in a space's Tickets area, not in its page tree. |
| **Status category** | Every ticket status belongs to one of three categories: `todo`, `in_progress` or `done`. Boards, burndown and "open" filters use the category, so a space can name its statuses freely. |
| **Sprint** | A time box in a space with a start, an end and a set of tickets. At most one sprint per space is active. |
| **Epic** | A ticket of type `epic` that groups other tickets. |
| **Trash** | Soft-deleted spaces, pages, comments and attachments. Deleting a space hides it everywhere for everyone (keeping its key reserved) until a site admin restores it. The only hard delete in the UI is a space admin's **Purge** of a page already in the trash, behind a confirm step and recorded as `page.purged`. |

## 4. Phase 1 scope and milestones

Phase 1 is everything in this spec. It is built in five milestones, and each one is usable on its own.

| Milestone | Delivers | Exit criteria |
|---|---|---|
| **M0: Prototype** (1 to 2 days, thrown away) | Bare axum + rusqlite + Svelte + Tiptap 3 + Mermaid | Measured RSS idle and under load. Tiptap round-trips `> [!NOTE]`, `[[Page]]` and footnotes with the server-side fix. A Mermaid preview renders in the editor. Binary size recorded. |
| **M1: Foundation** | Login page, home after login, user management and site admin pages, groups, spaces with roles and permission checks everywhere (§8), audit log (§13), profile, space settings, page tree, editor, Mermaid, Obsidian Markdown (§7), view, search, history, diff, restore, trash. Spec: `.scratch/m1-foundation/spec.md` | The full §8 permission table passes in tests. The owner and one test user (viewer in one space, editor in another) use it daily for one week. |
| **M2: Agents** | API keys, MCP server, SKILL.md, Connect an agent page, unlinked mentions ("Mentioned in"), quick switcher (Ctrl+K), search quality (§10) and the speed budgets (§2). Recent changes, `[[links]]` and backlinks landed early, in M1. Spec: `.scratch/m2-agents/` | Claude Code creates, edits and finds pages through MCP. Search meets its quality target (§10). The load test meets every speed budget (§2). |
| **M3: Team trial** | Attachments, comments, @mentions, watch, in-app notifications, `trib import obsidian`, section edits and file uploads for agents (`edit_section`, `upload_attachment`). Spec: `.scratch/m3-team-trial/` | 3 to 5 colleagues use it for two weeks |
| **M4: Work tracking and new look** | Tickets (§17): keys, statuses, board, list, backlog, sprints, story points, burndown, epics, sub-tasks, custom fields, ticket notifications, MCP ticket tools, `trib import jira` and `trib import taiga`. A professional restyle of every screen from an approved design board (DESIGN.md). Spec: `.scratch/m4-work-tracking/` | The owner runs this project's own tickets in Tributary for a week. Then the M3 trial runs with tickets included. |
| **M5: Release** | `trib backup`, `trib export obsidian`, install docs, CI, hardening review | Proposed to the company. First public release on GitHub. |

## 5. Architecture

```
                 ┌──────────────────────── trib (one binary) ────────────────────────┐
 browser ──HTTP──▶ axum router ─┬─ /api/* JSON (session cookie, CsrfLayer)          │
                 │              ├─ /assets/* + index.html fallback (Svelte build)    │
 agent ───HTTP───▶              ├─ /mcp (rmcp, stateless, Bearer middleware)         │
                 │              └─ /files/{sha} (tower-http ServeFile, Range)        │
                 │                         │                                         │
                 │          domain functions (pages, perms, notify, ...)             │
                 │                         │ spawn_blocking                          │
                 │   Db: 1 writer + 2-8 reader connections (WAL, 1 per core)         │
                 │   background task: email digest every 5 min, PRAGMA optimize hourly│
                 └───────────────────────────────────────────────────────────────────┘
                          │                          │
                    data/tributary.db          data/files/ab/cd/<sha256>
```

**Rule: one domain layer.** JSON API handlers and MCP tools call the same functions (`pages::update`, `comments::create`, ...). Permission checks, versioning, link extraction, mention parsing and notifications happen inside those functions, never in a handler. That way the UI and MCP cannot drift apart.

**Rule: storage behind a port.** The domain talks to storage only through the `Tx` traits in `src/store/`. SQL, zstd and FTS5 live in the SQLite adapter. A storage change (indexes, deltas, S3, Postgres) touches the adapter only. Details: [ARCHITECTURE.md](ARCHITECTURE.md).

### Stack

Picked in the [stack deep dive](research/2026-12-14-stack-deep-dive.md). Read it before changing anything here.

| Layer | Choice |
|---|---|
| HTTP | axum 0.8.9 (minimal features), tokio 1.54 `current_thread`, `max_blocking_threads(8)` |
| Middleware | tower-http 0.7.1 `fs` + `csrf` + `set-header` |
| Frontend | Svelte 5 + Vite, no SvelteKit. Single-page app with a small History API router of our own (`web/src/router.ts`). Tiptap and Mermaid load with `import()` only on pages that need them. The built `web/dist/` is committed and embedded with rust-embed, so `cargo build` needs no Node. Node (or Bun) is needed only to change the frontend; CI rebuilds and fails if `web/dist/` differs. axum serves `index.html` for any path outside `/api`, `/mcp`, `/files`, `/assets`. |
| API | JSON under `/api/*`. Handlers parse input, call the same domain functions as MCP, and serialise the result. Page bodies come back as Markdown plus comrak-rendered HTML (safe mode), which the client inserts with `{@html}`. |
| Database | rusqlite 0.44 `bundled`, hand-rolled pool, `PRAGMA user_version` migrations |
| Markdown | comrak 1.4 safe mode (raw HTML dropped, no sanitizer needed), `default-features = false`. Extensions on: table, strikethrough, tasklist, autolink, footnotes, inline footnotes, highlight, math dollars, `ofm_callouts`, `ofm_comments`, `ofm_block_ids`, wikilinks (title after pipe), front matter. Module: `src/domain/markdown/`. |
| Editor | Tiptap 3 + `@tiptap/markdown`, custom nodes for `[[links]]`, callouts, footnotes, Obsidian syntax kept as atoms (§7) and Mermaid; server normalises Markdown on save. Built assets embedded with rust-embed 8.14 |
| Diagrams | mermaid 12.4.1 ESM, vendored, lazy-loaded, `securityLevel: 'strict'` |
| Search | SQLite FTS5, `unicode61 remove_diacritics 2`, `prefix='2 3'` |
| Diff | similar 3.3 (default features; word and line diffs, no `inline` feature needed) |
| Compression | zstd 0.14.5, level 3 |
| Passwords | argon2 0.6 defaults (19 MiB, t=2, p=1), one hash at a time (a one-permit semaphore around the login call). Unit tests use the smallest legal cost instead. |
| MCP | rmcp 3.13 `server` + `macros` + `transport-streamable-http-server`, stateless |
| CLI password prompt | rpassword 7 (no-echo prompt on Windows and Unix) |
| Email | SMTP client, crate not yet chosen (see §16) |

## 6. Data model

All times are unix seconds (`INTEGER`). All ids are `INTEGER PRIMARY KEY`. Soft delete is a `deleted_at` column. This is the starting schema for `migrations/001_init.sql`. Columns may change before M1 ships, and never after.

```sql
CREATE TABLE users (
  id INTEGER PRIMARY KEY,
  username TEXT NOT NULL UNIQUE,           -- immutable, used in @mentions
  display_name TEXT NOT NULL,
  email TEXT,
  password_hash TEXT NOT NULL,
  is_site_admin INTEGER NOT NULL DEFAULT 0,
  email_notifications INTEGER NOT NULL DEFAULT 1,
  failed_logins INTEGER NOT NULL DEFAULT 0,
  locked_until INTEGER,
  must_change_password INTEGER NOT NULL DEFAULT 0,  -- set when a site admin sets a temporary password
  created_at INTEGER NOT NULL,
  deactivated_at INTEGER                   -- users are deactivated, never deleted
);

CREATE TABLE groups (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  deleted_at INTEGER                       -- soft delete; its space roles stop counting
);
CREATE UNIQUE INDEX groups_name ON groups(name COLLATE NOCASE) WHERE deleted_at IS NULL;
CREATE TABLE group_members (
  group_id INTEGER NOT NULL REFERENCES groups(id),
  user_id  INTEGER NOT NULL REFERENCES users(id),
  PRIMARY KEY (group_id, user_id)
);

CREATE TABLE spaces (
  id INTEGER PRIMARY KEY,
  key TEXT NOT NULL UNIQUE,                -- [a-z0-9-]{2,32}, immutable
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  deleted_at INTEGER,
  deleted_by INTEGER REFERENCES users(id)  -- added in migrations/0004_space_deleted_by.sql
);

-- exactly one of user_id / group_id is set
CREATE TABLE space_roles (
  space_id INTEGER NOT NULL REFERENCES spaces(id),
  user_id  INTEGER REFERENCES users(id),
  group_id INTEGER REFERENCES groups(id),
  role TEXT NOT NULL CHECK (role IN ('viewer','editor','admin')),
  CHECK ((user_id IS NULL) <> (group_id IS NULL))
);
CREATE UNIQUE INDEX space_roles_user  ON space_roles(space_id, user_id)  WHERE user_id  IS NOT NULL;
CREATE UNIQUE INDEX space_roles_group ON space_roles(space_id, group_id) WHERE group_id IS NOT NULL;

CREATE TABLE pages (
  id INTEGER PRIMARY KEY,
  space_id INTEGER NOT NULL REFERENCES spaces(id),
  parent_id INTEGER REFERENCES pages(id),
  position INTEGER NOT NULL DEFAULT 0,     -- order among siblings
  slug TEXT NOT NULL,                      -- derived from title, cosmetic only
  title TEXT NOT NULL,
  body TEXT NOT NULL,                      -- current Markdown
  version INTEGER NOT NULL,                -- current version number
  created_by INTEGER NOT NULL REFERENCES users(id),
  created_at INTEGER NOT NULL,
  updated_by INTEGER NOT NULL REFERENCES users(id),
  updated_via TEXT,                        -- API key name, NULL for web
  updated_at INTEGER NOT NULL,
  deleted_at INTEGER,
  deleted_by INTEGER REFERENCES users(id)
);
CREATE INDEX pages_tree    ON pages(space_id, parent_id, position, id, slug, title, deleted_at);  -- covering, since migration 0005
CREATE INDEX pages_updated ON pages(updated_at);
CREATE UNIQUE INDEX pages_title ON pages(space_id, title) WHERE deleted_at IS NULL;

CREATE TABLE page_versions (
  page_id INTEGER NOT NULL REFERENCES pages(id),
  version INTEGER NOT NULL,
  title TEXT NOT NULL,
  body_zstd BLOB NOT NULL,                 -- full Markdown, zstd level 3
  author_id INTEGER NOT NULL REFERENCES users(id),
  via TEXT,
  summary TEXT NOT NULL DEFAULT '',        -- optional "what changed"
  created_at INTEGER NOT NULL,
  PRIMARY KEY (page_id, version)
) WITHOUT ROWID;

CREATE TABLE page_links (                  -- rebuilt for a page on every save
  from_page INTEGER NOT NULL REFERENCES pages(id),
  to_page   INTEGER NOT NULL REFERENCES pages(id),
  PRIMARY KEY (from_page, to_page)
) WITHOUT ROWID;
CREATE INDEX page_links_to ON page_links(to_page);

CREATE TABLE attachments (
  id INTEGER PRIMARY KEY,
  page_id INTEGER NOT NULL REFERENCES pages(id),
  sha256 TEXT NOT NULL,                    -- file at data/files/<sha[0..2]>/<sha[2..4]>/<sha>
  filename TEXT NOT NULL,
  mime TEXT NOT NULL,
  size INTEGER NOT NULL,
  uploaded_by INTEGER NOT NULL REFERENCES users(id),
  uploaded_via TEXT,
  created_at INTEGER NOT NULL,
  deleted_at INTEGER
);
CREATE INDEX attachments_page ON attachments(page_id);
CREATE INDEX attachments_sha  ON attachments(sha256);

CREATE TABLE comments (
  id INTEGER PRIMARY KEY,
  page_id INTEGER NOT NULL REFERENCES pages(id),
  parent_id INTEGER REFERENCES comments(id),   -- one level of replies
  author_id INTEGER NOT NULL REFERENCES users(id),
  via TEXT,
  body TEXT NOT NULL,                          -- Markdown, same renderer as pages
  created_at INTEGER NOT NULL,
  edited_at INTEGER,
  deleted_at INTEGER
);
CREATE INDEX comments_page ON comments(page_id, created_at);

CREATE TABLE watches (
  user_id INTEGER NOT NULL REFERENCES users(id),
  page_id INTEGER NOT NULL REFERENCES pages(id),
  PRIMARY KEY (user_id, page_id)
) WITHOUT ROWID;
CREATE INDEX watches_page ON watches(page_id, user_id);               -- 0009: fan-out and watcher count

CREATE TABLE notifications (
  id INTEGER PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id),     -- recipient
  kind TEXT NOT NULL CHECK (kind IN ('mention','comment','reply','edit')),
  page_id INTEGER NOT NULL REFERENCES pages(id),
  comment_id INTEGER REFERENCES comments(id),
  version INTEGER,                                   -- for 'edit' and page mentions
  actor_id INTEGER NOT NULL REFERENCES users(id),
  actor_via TEXT,
  created_at INTEGER NOT NULL,
  read_at INTEGER,
  emailed_at INTEGER,
  edit_count INTEGER NOT NULL DEFAULT 1,             -- saves a collapsed edit row covers (0010)
  from_version INTEGER                                -- first version a collapsed edit row covers (0010)
);
CREATE INDEX notifications_inbox ON notifications(user_id, read_at, created_at);
CREATE INDEX notifications_unread_edit ON notifications(user_id, page_id)   -- 0009: collapsing edits
  WHERE kind = 'edit' AND read_at IS NULL;

CREATE TABLE sessions (
  id_hash BLOB PRIMARY KEY,                -- sha256 of the cookie value
  user_id INTEGER NOT NULL REFERENCES users(id),
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
) WITHOUT ROWID;

CREATE TABLE api_tokens (
  id INTEGER PRIMARY KEY,
  hash BLOB NOT NULL UNIQUE,               -- sha256 of "trib_<64 hex>"
  user_id INTEGER NOT NULL REFERENCES users(id),
  name TEXT NOT NULL,                      -- shown as "via <name>"
  created_at INTEGER NOT NULL,
  last_used_at INTEGER,                    -- written at most once a minute per key
  revoked_at INTEGER,
  client_last_seen TEXT                    -- MCP client name without version, self-reported; filled by the MCP server (migration 0006)
);

CREATE TABLE welcome_links (               -- one-time sign-in links (§13, migration 0013)
  id INTEGER PRIMARY KEY,
  token_hash BLOB NOT NULL UNIQUE,         -- sha256 of the 64 hex characters in the link; the token itself is never stored
  user_id INTEGER NOT NULL REFERENCES users(id),
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,             -- created_at + 7 days
  used_at INTEGER                          -- set by the first and only use
);
CREATE INDEX welcome_links_user ON welcome_links(user_id);

CREATE TABLE audit_events (                -- append-only, never updated or deleted (§13)
  id INTEGER PRIMARY KEY,
  at INTEGER NOT NULL,
  actor_id INTEGER REFERENCES users(id),   -- NULL: unknown user (failed login) or the CLI
  actor_via TEXT,                          -- API key name, or 'cli'
  actor_client TEXT,                       -- MCP client name and version the agent announced, e.g. 'claude-code 2.1'; self-reported
  action TEXT NOT NULL,                    -- e.g. 'space.role_granted' (list in §13)
  space_id INTEGER REFERENCES spaces(id),  -- set when the event belongs to a space
  target_type TEXT,                        -- 'user', 'group', 'space', 'page', 'token'
  target_id INTEGER,
  detail TEXT NOT NULL DEFAULT '{}',       -- JSON: before and after values, never secrets
  ip TEXT
);
CREATE INDEX audit_at    ON audit_events(at);
CREATE INDEX audit_space ON audit_events(space_id, at);
CREATE INDEX audit_actor ON audit_events(actor_id, at);
```

FTS lives in `migrations/0002_fts.sql`, with the external-content table (`pages_fts`), triggers, and backfill from deep dive §8.

**Why `body` is on `pages` and also in `page_versions`:** reading the current page is the hot path and must not decompress. The newest version row duplicates it compressed, so history and restore never special-case "current".

## 7. Content format

Pages and comments are stored as Markdown. This exact set is supported, and agents are told about it in SKILL.md:

- CommonMark plus GFM: tables, task lists, strikethrough, autolinks, footnotes
- Callouts, Obsidian style (a superset of GitHub alerts): `> [!type]`, an optional `+` or `-` fold marker, an optional custom title (`> [!warning]- Before you deploy`). All Obsidian types and aliases are accepted; an unknown type renders as a note. Folding renders as `<details>`. comrak `ofm_callouts`.
- Mermaid: fenced code blocks with the language `mermaid`. In the editor (`web/src/editor/mermaidNodeView.js` and `MermaidPreview.svelte`), fenced `mermaid` blocks stay editable as code with a live preview below, debounced 300 ms while typing. `mermaid` (`securityLevel: 'strict'`, theme-following via `themeVariables`) is imported only when a diagram is rendered, syntax errors keep the last valid diagram (or none) alongside the error message, and blocks serialise back to the exact fenced Markdown.
- Page links: `[[Page Title]]` (same space) or `[[space-key:Page Title]]` (another space), each with optional `#Heading` or `#^block-id` and an optional `|label`: `[[Deploy guide#Rollback|how to roll back]]`. An unknown title renders as a "create this page" link. `page_links` stores the target page; headings and block ids are resolved when rendering.
- Kept as written, rendered where noted: YAML front matter (kept, not rendered in phase 1), `%% comments %%` (hidden), `==highlight==` (rendered), `$math$` and `$$math$$` (kept as text in phase 1, rendered later), `^block-id` at the end of a block (anchor), inline footnotes `^[note]` (rendered).
- **In the editor** (`web/src/editor/obsidian.js`): callouts are a real node (the body is editable blocks; the type, fold marker and title are kept as attributes and written back exactly), `==highlight==` is a mark, and footnote definitions `[^id]: text` are editable one-line blocks. These are kept as read-only atoms that write back byte for byte: front matter, `[[wiki links]]` in every form and `![[embeds]]`, `%% comments %%` (inline and `%%` blocks), `$math$` and `$$math$$` blocks, `^block-id`, `^[inline footnotes]` and `[^id]` references. Atoms are removed or moved as a whole, never edited inside; to change one, edit the Markdown source.
- Mentions: `@username`. Only matched when the username exists, and never inside code.
- Attachments and images: normal Markdown links to `/files/<sha256>/<filename>`
- Raw HTML: not supported. comrak drops it.

**Rendering decisions** (`src/domain/markdown/`):

- Wiki link target syntax: a space prefix is recognised only when the text before the first `:` is a valid space key (`[a-z0-9-]{2,32}`) and no whitespace follows the colon, so `[[Re: plan]]` is a page title, not a space link. `#^id` is a block target, `#text` a heading target (anchored with the same slug as heading ids).
- A resolved link renders `<a class="wikilink" href="...">`. An unresolved one renders `<span class="wikilink wikilink-missing" data-title data-space>`; the client (`PageContent`) turns it into a link to `/s/{key}/new?title=<title>` for editors and admins of the space (the New page form opens with that title filled in), and leaves plain text with a tooltip for viewers and for links into another space. The resolver returns `None` both for a missing page and for a space the viewer cannot see, so the two are byte-identical and reveal nothing.
- Link text: the `|label`, else the title, else `Title > Heading` for a heading link.
- Heading ids are comrak's GFM slug, unique per page (`rollback`, `rollback-1`). `# Title ^id` also emits an empty `<a id="^id">`. Other blocks get `id="^id"` directly, so `[[Page#^id]]` links to `#^id`.
- Callouts: `<div class="callout callout-LOOK" data-callout="TYPE">` with a `.callout-title` and a `.callout-content`. `+` or `-` renders `<details>` (with `open` for `+`) and the title becomes `<summary>`. LOOK is one of note, tip, important, warning, caution (DESIGN.md 5.7 mapping). An unknown type gets the note look, `data-callout="note"` and the title "Note".
- Front matter, math blocks and comments are never shown as body text. `normalise` copies a leading front matter block, fenced code, and `$$` and `%%` blocks (opened and closed by a line of just that marker) verbatim, so nothing inside them is unescaped or blank-line collapsed.
- Mentions (`src/domain/markdown/mentions.rs`): `@username` matches the `users.username` rule (2 to 32 ASCII letters, digits or dashes, matched case-insensitively), preceded by start of text or a non-word character and followed by end of text or a non-word character, outside fenced or indented code, inline code, front matter, `$$`/`%%` blocks, wiki links, images and link URLs. An existing username (active or deactivated) renders as `<span class="mention" data-username="NAME">@NAME</span>` using the canonical lowercase username, so the server HTML is identical for every viewer and caches safely while the client applies the "you" chip class; non-existent usernames stay plain text.
- Task boxes (`- [ ]`, `- [x]`, also numbered, quoted and nested) render as `<li class="task-list-item"><input type="checkbox" class="task-list-item-checkbox" data-line="N" [checked] disabled /> ...</li>` inside a list with `class="contains-task-list"`. `N` is the 1-based line of the stored Markdown that holds the box's `[ ]`; markers inside code blocks and code spans are not boxes and carry none. The page view uses it to tick a box: it changes that one character on that line and saves with the page update (`PUT /api/spaces/{key}/pages/{id}`, `base_version` the version it was read at, summary "Ticked a task" or "Unticked a task"); a `409` means the page changed, nothing is saved.
- Math renders as comrak's `<span data-math-style>` wrappers around the unrendered source, styled as code (no KaTeX); a client renderer can come later.
- **Saving keeps what you did not touch** (`web/src/editor/sourceKeep.js`): the editor remembers the source text of every top-level block the page loaded with. On save, a block that is unchanged is written from that source, byte for byte (a table keeps its padding, a list its `*` bullets, a heading its underline); only edited, added or moved blocks go through the Tiptap serialiser. If the loaded text cannot be cut into blocks that rebuild the editor's document exactly (for example tab characters, which the Markdown lexer rewrites), the editor falls back to serialising everything, as before. Tables the editor writes use the compact style of these docs: `| a | b |` rows and a `|---|---|` rule, no padding. The server still normalises on save (§7 step 1), so runs of blank lines are collapsed there.
- Editor limits: a footnote definition is one line (no multi-paragraph definitions), callout titles are plain text, edited in a field above the body (a title with Markdown keeps it as typed text), adjacent footnote definitions are separated by a blank line on save, and the toolbar's **Insert callout** wraps the current block in a note callout (change the type by editing the Markdown; the title is a field above the body). **Insert diagram** adds a starter ```` ```mermaid ```` block. Typing `[[` opens a picker of the space's page titles (arrow keys, Enter or Tab, Escape) that inserts `[[Title]]`; titles that contain `[`, `]`, `|` or `#` are not offered because a link cannot hold them, and links into other spaces are typed by hand.
- `normalise` unescapes `\$` only when two or more appear on a line, so a lone `\$5` stays a price. A trailing `\^id` is unescaped only at the end of a line.

**On every save** (web or MCP), the domain layer runs these steps in one transaction:

1. **Normalize:** undo editor escaping of callouts, `[[links]]` and the kept syntax above, and collapse blank-line runs outside code ([M0 results](../prototype/RESULTS.md)).
2. **Write the new version:**
   - if the title changed, update `slug`
   - write `pages`
   - insert into `page_versions`
3. **Rebuild `page_links`** for this page.
4. **Find new mentions:** mentions in the new body that were not in the previous version.
5. **Create notifications** (§11), then auto-watch the page for the author.

**Renaming a page** rewrites `[[Old Title]]` to `[[New Title]]` in every page that links to it. Each rewrite is a new version by the renamer, with the summary "Link updated after rename". This keeps links readable as plain text for agents.

## 8. Permissions

**Effective role** of a user in a space:
- the highest of their direct role and the roles of every group they belong to
- a site admin is always `admin`
- deactivated users have no role

| Action | viewer | editor | admin |
|---|:-:|:-:|:-:|
| See the space, read pages, history, attachments | ✓ | ✓ | ✓ |
| Search (results only from visible spaces) | ✓ | ✓ | ✓ |
| Comment, reply, watch | ✓ | ✓ | ✓ |
| Create, edit, move, restore old version | | ✓ | ✓ |
| Upload attachments | | ✓ | ✓ |
| Delete pages and attachments (to trash) | | ✓ | ✓ |
| Delete any comment (authors can always delete their own) | | | ✓ |
| Restore from trash (pages, and attachments from their page), manage members and roles | | | ✓ |
| Rename space, delete space | | | ✓ |

Site admins also manage users, groups and API keys of others (revoke only).

**People search:** any signed-in user can look up people by name for the people picker (`GET /api/people`, section 15). It answers only `username` and `display_name` of active users, so it reveals no more than an `@mention` picker or a group member list already does.

**Who creates spaces:** site admins, in phase 1. The new space has no members until roles are given; site admins are admin everywhere anyway. Opening space creation to everyone is a later decision.

**Site admin powers** (all audited): create users, set a temporary password, deactivate and reactivate users, grant and revoke site admin, create, rename and delete groups and their members, create spaces, list and restore deleted spaces, see the whole audit log. A site admin cannot remove their own site admin flag or deactivate themselves, so a site never loses its last admin by accident. A site must always keep at least one active site admin: deactivating or revoking the flag of the last active site admin (including via the CLI) is refused with "The site needs at least one active site admin." Revoking another user's site admin asks for confirmation first.

**Deleted spaces:** deleting a space sets `spaces.deleted_at` and `spaces.deleted_by` without touching its pages, roles or page trash. While deleted, the space behaves as not found (`404`) on every space-scoped call for every user (site admins included), disappears from Home, search, recent changes, backlinks and wiki links (which render as missing), and keeps its key reserved (`POST /api/spaces` refuses it with `422`). Only site admins can list and restore deleted spaces; restoring clears `deleted_at` and `deleted_by` so the space returns with its pages, roles and page trash intact.

**Last space admin:** a space must always keep at least one admin role (direct or through a group). Removing or lowering the last one is refused with "This space needs at least one admin." Site admins can still manage the space.

**Groups:** names are unique among live groups, ignoring case.

**Rules that prevent leaks:**
- A space you have no role in **does not exist for you**: it returns 404, not 403, in both the UI and MCP.
- Search, recent changes, backlinks, notifications and `[[link]]` autocomplete filter by visible spaces **in SQL**, not after the query.
- An agent has exactly the permissions of the token owner, read at request time. Revoking a role takes effect on the next request.
- `@mention` of a user who cannot see the space creates no notification, and the editor warns the author.

**Status codes:** no role in the space is `404` (the same body as a space that does not exist). A role that is too low for the action is `403` with code `forbidden`, because the space is already visible to that user. A deactivated user's session stops working at once (`401`).

**Implementation:** one function computes the effective role on every request (`domain::spaces::get_space`, and `require_role` for the minimum a caller needs); nothing caches it across requests. It reads the direct role, the live group roles, the site admin flag and the deactivated state from the store, with the visibility filter in SQL. Every space-scoped domain function starts with it. Tests cover the full table above (§14): `src/api/permissions_test.rs` is one table of actions by actors. Actions that do not exist yet are `pending` rows in that table, and the ticket that builds the action turns its row live.

## 9. History, diff and restore

- Every save creates a full compressed version. There is no squashing or merging of quick saves in phase 1.
- **Optimistic concurrency:** every save sends the `base_version` it started from. If `pages.version` moved on, the save is rejected with 409. The web editor then shows "Changed by X while you were editing" with a diff and the choice to keep their version or yours. MCP returns a failed tool result (`isError: true`) telling the agent to re-read and retry.
- **Merging non-overlapping edits:** when the other change and yours touch different parts of the page, the conflict can be resolved without losing either. `domain::diff::merge3(base, theirs, mine)` is a three-way merge by lines: `base` is the version the editor started from, `theirs` the current text, `mine` the text being saved. Each of theirs and mine is diffed against base with `similar` (line granularity); when every changed region of one side is disjoint from every region of the other, or identical to it, the result is the base with both sets of changes applied, otherwise None. Two regions that touch the same or adjacent base lines overlap, and so do two inserts at the same place (both appending at the end: the order is ambiguous), unless they are identical. CRLF is read as LF. Nothing is ever merged silently: the merge is only offered, and saving it is the user's choice (the 409 below, DESIGN 5.8).
- **Diff view:** the default is a word diff of the Markdown text (the "Words" view, not a rendered page) with additions in green and removals in red and struck through. A toggle switches to a line diff ("Lines"). Any two versions can be compared. Built with `similar`, timeout 200 ms (`domain::diff`). The API returns diff operations as JSON; Svelte renders them as text, so nothing is inserted as raw HTML.
- **Diff operations (JSON):** `{inline: [{op, text}], lines: [{op, text, old_no, new_no}]}` with `op` one of `equal`, `insert`, `delete`. `inline` is a word-level diff whose adjacent same-op runs are merged (join `equal` + `delete` for the old text, `equal` + `insert` for the new). `lines` is the raw view: one row per line without its newline, 1-based line numbers, `null` on the side where the line does not exist. Past the 200 ms timeout `similar` returns a coarser but still correct diff.
- **Restore** creates a new version with the old content and the summary "Restored from version N". History is never rewritten. The title stays as it is now (only the text is restored). Restoring text equal to the current text saves nothing (fix round 4): the caller is told "Version N is already the current text. Nothing to do." and the history gets no identical copy.

## 10. Search

- FTS5 over `title` (weight 10) and `body` (weight 1), tokenizer `unicode61 remove_diacritics 2`, plus `highlight()` and `snippet()` highlights.
- Ranking order, each step breaking the ties of the one before: (1) the page title starts with the query words, as a phrase (`rollb` finds "Rollback procedure" before "Mobile app release rollback"); (2) all query words are in the title; (3) bm25 over title and body; (4) newest edit; (5) page id. Steps 1 and 2 are two extra title-column scans of the same index, so the ranking step still reads the index only and never loads page text. Page text is loaded for the shown rows only (snippets).
- Word forms: a query word that ends in `ing`, `ied`, `ies`, `ed`, `es` or `s` (and keeps at least 4 letters) is cut to its stem and matched as a prefix, so "deploying" finds "deploy", "deployment" and "deploys", and "rotating" finds "rotation". This is done in the query, not the index, so there is no migration and typing half a word still works. Stemming in the index (porter) was tried and rejected: it stems "deployment" to `deploy` but a typed `deploy*` to `deploi*`, so typing the start of a word stopped finding it (`docs/research/2026-12-15-search-benchmark.md`).
- **Forgiving search (ticket 05, changed by review2 m2).** Search never rewrites what was typed. The partial fallback runs only when the normal AND search returns no hits on the first page, so a normal search costs nothing extra: stopwords (a fixed English and Indonesian list in `domain/search.rs`) are dropped and the rest, at most 8 words, are searched with OR, ranked by how many of the words a page has, then by the normal ranking. A word that is in some page keeps its own results: "please" and "review" return the pages that have them and are never replaced. The quick switcher (`/api/switch`) has no fallbacks.
- **Spelling suggestion (review2 m2).** Only when the words as typed found nothing at all (no page, no partial match, and on `GET /api/search` no comment), the response carries one `suggestion`: a query word that is in no page (checked against `pages_fts_vocab`, an `fts5vocab` table over the index, migration 0007) is replaced by the closest indexed word: same first letter, edit distance at most 1 for words of 4 letters or fewer and 2 for longer (a swap of two neighbouring letters counts as one edit; words under 3 letters are never corrected), nearest first, then the word in the most pages. Up to 3 variants per word are tried, one search each, and the first that has hits is the suggestion. The results stay empty. The screen shows the empty state for the words typed plus one line "Search for <suggestion> instead?" as a link to `/search?q=<suggestion>`. Before this change the corrected results replaced the typed ones ("please review" became "place review"). Test: `zero_hit_search_suggests_a_spelling_and_never_applies_it`, `real_words_keep_their_own_results_and_are_never_replaced`.
- **A suggestion never appears when something matched (review fix).** "Matched" counts live pages (also partly) and, on `GET /api/search`, comments: a query whose words are in a visible comment but in no page gets no suggestion ("please check this" must not offer "place check this"). The MCP `search` tool searches pages only. Test: `a_comment_hit_for_the_typed_words_stops_the_suggestion`.
- **Snippets are plain text everywhere (review fix, review2 n8).** The domain strips Markdown from a page or comment snippet before it computes the highlight ranges, so the ranges still line up, and the UI and the MCP `search` tool both get the same text. Removed per line: code fence lines (the text inside a fence stays as prose), table separator rows and rules, heading `#`, quote `>`, list bullets and numbers, task boxes (`[ ]`, `[x]`) and table pipes (the cell text stays). Removed inline: backticks, `**`, `__`, `~~`, a single `*` or `_` that opens or closes a word (`snake_case` and `2*3` stay), `[text](url)` and `![alt](url)` (the text stays) and `[[Title]]` brackets (the title stays). Whitespace runs become one space, so a snippet is one line. Known limit: `__` is also dropped in `__init__`, and a link cut by the snippet window leaves its tail. Tests: `snippets_are_plain_text_and_highlights_still_line_up`, `snippets_drop_headings_tables_list_markers_and_fences`, `highlights_survive_the_removal_of_block_syntax`.
- **Synonyms: later (owner decision, 2026-12-19).** "oncall" for "on-call", "postmortem" for "incident review" and "k8s" for "kubernetes" need a list someone keeps up to date, so they wait until there is a way for a team to maintain one. The benchmark's `oncall` and `postmortem` queries stay as known misses.
- **Permission rule for suggestions.** The word list sees every space, so it is never shown. A suggestion is offered only if the search for the suggested words, with the reader's space filter, has hits, and the suggested words are matched exactly (no prefix, no stem), so the suggested word itself is in a page the reader can see. A word that exists only in a space the reader has no role in is never suggested. Tests: `fallbacks_never_offer_or_use_a_word_only_a_hidden_space_has`, the API test and the MCP search test.
- **Response fields.** `GET /api/search` and the MCP `search` tool (same domain function) return `suggestion` (null unless nothing matched and a close spelling would; the results are then empty) and `partial` (true when the results are pages with most of the words). The `exact` parameter of the API and the MCP tool is gone: with no automatic correction there is nothing to switch off (an extra `exact` is ignored). A "Did you mean" line for queries that do have hits is not built.
- **Tickets in results (review2 n7).** Tickets are pages, so they are found like pages; what changes is how a ticket row is told apart. The domain fills `ticket` (`{key, number, type}`, one `ticket_summaries` read for the shown rows) on every result of `GET /api/search`, on every change of `GET /api/recent` and, for the MCP tools `search` and `recent_changes`, `ticket_key` (null for a page) and `url` (the ticket screen for a ticket). A typed ticket key (`ENG-42`) still puts that ticket first. Tests: `search_and_recent_changes_mark_tickets`, `an_agent_searches_and_lists_changes_with_ticket_keys`.
- **The `[[` picker offers tickets (review2 n6).** The editor lists the space's pages from its tree, then up to 5 tickets from `GET /api/search?q=<typed>&space=<key>&limit=50` (the rows that carry `ticket`; no new route): a typed key (`[[ENG-7`) finds that ticket, other words find ticket titles. Choosing a ticket inserts `[[ENG-7]]`, a typed ticket link (§17). No ticket request is sent for an empty query, and a failed one leaves the pages.
- The user's input is sanitised into alphanumeric terms, quoted word by word, with `*` on the last word (search as you type). Empty or punctuation-only queries return no results without error.
- Store snippets carry U+E000 and U+E001 markers. The domain layer converts those markers into plain text plus UTF-16 `[start, end)` highlight ranges; the JSON API returns data (`{text, ranges}`), never HTML, and Svelte builds `<mark>` elements directly from text so `<script>` and `<img onerror>` payloads cannot execute (deep dive §8 explains the XSS trap).
- Results are filtered in SQL to live pages in live spaces visible to the actor (site admins see all, deactivated users nothing). There is an optional filter to one space key.
- **Quality target (M2, owner decision 2026-12-15):** search must find what people mean, and stay within its speed budget (§2) while doing it. A fixed set of at least 50 test queries over a realistic test corpus, each with the page a person would expect, is checked by a test: the expected page is in the top 3 for at least 90% of queries and first for at least 70%. A ranking change that lowers either number does not merge. Typos and natural-language questions are scored on the hits the reader sees, after the partial fallback and after following a spelling suggestion once (the reader clicks the line). The queries cover exact titles, title words, words from headings and body, phrases, partial words while typing, wrong case and accents, typos, and words in Indonesian and English.
- Comment search uses `comments_fts` (migration 0008, FTS5 over `comments.body`, same tokenizer and prefix index as `pages_fts`, maintained by SQLite triggers). `GET /api/search` returns matching live comments on live pages in live visible spaces after page hits as `"comments": [{comment_id, page_id, space_key, page_title, slug, snippet}]` (where `snippet` uses the same `{text, ranges}` data structure), only for the first page of results (`offset` 0). The comment query is one indexed FTS lookup capped at 20 rows, so it always runs; results never depend on server load. Attachment file contents are not searched in phase 1.

## 11. Notifications, watches and mentions

**Watching:**
- You auto-watch a page when you create it, edit it (a save, a restore of an old version, a link-a-mention save) or comment on it. Imports and agents with your key count as you.
- A **Watch / Unwatch** button sits on every page and every ticket (a ticket is a page underneath, so the same routes and the ticket's page id work). MCP has `watch_page` / `unwatch_page`; they take a ticket's `page_id` too.
- Any role can watch (viewer and above). Watching and unwatching are personal and are not audited.

**What notifies whom:**

| Event | Recipients |
|---|---|
| `@you` in a page save (new mentions only) | you |
| `@you` in a comment | you |
| Comment on a page | watchers |
| Reply to a comment | the parent comment's author + watchers |
| Page edited | watchers |

**Rules:**
- **Never notify the actor.** That includes when the actor's own agent did it with their key.
- One event creates at most one notification per recipient. A mention wins over a reply, a reply wins over a comment, and a comment wins over an edit.
- **Edits are collapsed.** If an unread `edit` notification for the same page and recipient exists, update it instead of inserting a new one. A busy page then gives you one line, not fifty.
- **Only people who can still see the space are told.** The role check is in the same SQL that writes the rows, and deactivated people are skipped. A reader only ever lists notifications for live pages in live spaces they can see now, so a trashed page or a lost role removes the line (and its share of the unread count) until access returns.
- Creating a page notifies nobody: it has no watchers yet.
- Agent actions read "Hanan (via Claude Code) mentioned you in *Deployment Guide*".

**In-app:**
- A bell in the header shows the unread count.
- The inbox page lists notifications newest first, with **Mark all read** and a link to each target (the comment anchor or the version diff).
- The unread count refreshes when the tab regains focus and on every navigation. No timer, so idle tabs never poll (owner decision 2026-12-19).
- A collapsed edit row keeps how many saves it covers and the first version it covers, so it reads "edited 5 times" with "Compare v12 and v17" (owner decision 2026-12-19; `edit_count` and `from_version`, migration 0010).
- The @mention picker lists every active user of the site, people who can see the space first (owner decision 2026-12-19).

**Email** (later phase, owner decision 2026-12-19; not built in phase 1. When built: only when SMTP is configured, and the user has not turned it off):
- A background task runs every 5 minutes.
- It sends each user **one digest email** with their unread, un-emailed notifications, then sets `emailed_at`.
- Mentions are flagged at the top of the email.
- Plain text, with links to `TRIB_BASE_URL`.

## 12. MCP server

- **Endpoint:** `POST {TRIB_BASE_URL}/mcp`, Streamable HTTP, stateless.
- **Auth:** `Authorization: Bearer trib_...` (the JSON API takes it too, see API keys JSON below). The key's name becomes the `via` label on everything the agent does, visible to everyone who can see that content.
- **Client name:** the name and version the MCP client announces at `initialize` (for example `claude-code 2.1`) is recorded as `actor_client` on every audit event the agent causes, and a new name on a key writes `token.client_seen`. It is self-reported, so it is a signal, not proof; the key name stays the label shown in the UI. The UI shows client names without versions (owner decision 2026-12-15): a known client shows its name from the Connect an agent list (`claude-code` shows as "Claude Code"), an unknown one shows the name it announced; the audit log keeps name and version. The audit JSON carries it as `actor.client` and the audit detail panel shows it as "Agent client (as it named itself)". Tool schemas describe integers without unsigned formats (`int64`, never `uint32`): Claude Code warns on formats it does not know, and a test checks `tools/list` for them.
- **Config gotcha:** `allowed_hosts` and `allowed_origins` are set from `TRIB_BASE_URL`: the host (with and without its port) and the origin, plus `localhost`, `127.0.0.1` and `::1`. Without that, rmcp rejects every non-localhost request. A wrong `Host` or `Origin` is `403`.
- **Stateless, and the session manager (decided in ticket 09):** `legacy_session_mode(false)` and `json_response(true)`, with `NeverSessionManager`. In this mode rmcp never asks the session manager for a session, so `LocalSessionManager` would be a store that is never used. `NeverSessionManager` states the intent, holds no state, and makes a stray session impossible. Each POST is one request and one JSON reply; there is no `Mcp-Session-Id`, no GET stream and no DELETE.
- **Bearer middleware:** runs before rmcp and uses the same functions as the JSON API (`tokens::lookup_token`, the 60 second `last_used_at` throttle). A missing, unknown or revoked key, a deactivated owner, and an owner who still holds a temporary password are all `401` with `WWW-Authenticate: Bearer`. The owner and the key are read on every request, so a role change or a deactivation takes effect on the next call.
- **How the client name is captured:** the server keeps no session, so the name and version a legacy client sends at `initialize` are seen only on that request. At `initialize` the server writes `token.client_seen` (and sets `client_last_seen`, name only) when the key has not used that name before. Later calls from a legacy client carry no client info, so the audit events they cause take the key's `client_last_seen` as `actor_client` (name, no version). A client that sends `clientInfo` in each request's `_meta` (the 2026-07-28 draft) gives name and version on every call, and those are used and recorded the same way. Limit: if two different clients share one key, calls from the one that did not initialize last are labelled with the other's name. One key per agent avoids that, and the Connect an agent page creates one.
- **Errors:** a tool that fails (not found or no access, a low role, invalid input, a stale `base_version`) returns a normal `CallToolResult` with `isError: true` and the message as text content, not a JSON-RPC `-32602` error, because many clients show protocol errors as transport failures and hide the text (owner decision 2026-12-23, review finding Minor 3). `tool_error` in `src/mcp/mod.rs` writes the text for the agent, and `Wiki::call_tool` turns it into the result: not found or no access is "Not found", a low role says to ask a space admin, a conflict names the current version and carries `structuredContent` `{current}`. "There is no such status" lists the valid status names (in `create_ticket`, `update_ticket` and `list_tickets`); "There is no such person." adds "Call list_people to see who is in the space." (the web screens keep the short text); a duplicate page title names the id of the page that has it. A parameter of the wrong JSON type (a string for `page_id`) is a tool failure that names it: "The page_id parameter must be an integer, not a string. Fix it and call read_page again." `Wiki::call_tool` checks the arguments against the tool's own input schema before rmcp parses them (rmcp's serde text names no parameter); only parameters whose schema has a plain `type` are checked, the rest keep rmcp's message (review2 n15). Only an unknown tool, a request that is not a valid tool call, and a missing or bad key stay JSON-RPC errors (the key is `401` before MCP starts). `serverInfo` is `tributary` with the crate version.
- **Arguments** (fix round 5, TRIB-82): every tool that takes a space accepts both `space` and `space_key`; giving both is refused ("Give space or space_key, not both."). An argument the tool does not know is refused and named with the accepted ones ("create_page does not take `foo`. It takes: ..."). Both are done once in `Wiki::call_tool`, against the tool's input schema (a rename there, not a serde alias, so the missing and wrong-type checks see the same names). A ticket key whose prefix no visible space uses answers "No ticket ENGINEERING-1. Ticket keys here start with ENG, TRIB." (`read_page`, `update_ticket`, `restore_version`, and `from` of `link_tickets` and `unlink_tickets`). `update_page` and `edit_section` answer the ticket screen URL (`/s/<space>/t/<n>`) for a ticket.
- **Parameter errors (fix round 4):** a required parameter that is missing answers "The <name> parameter is missing. <what the schema says it is>. Add it and call <tool> again." and a parameter of the wrong JSON type answers "The <name> parameter must be <type>, not <type>. Fix it and call <tool> again.", for every tool, from one check in `src/mcp/mod.rs` that reads the tool's schema. rmcp's own "failed to deserialize parameters" text is never shown.

**Tools** (all go through the same domain functions as the UI, so permissions are identical):

| Tool | Input | Returns |
|---|---|---|
| `search` | `query`, `space?`, `limit?` (1 to 50, default 10) | `{results: [{id, space, title, snippet, updated_at, ticket_key, url}], has_more, suggestion, partial}`: plain-text snippet (no markers); `ticket_key` is `ENG-42` for a ticket and null for a page; `url` is `TRIB_BASE_URL` + the ticket screen (`/s/<space>/t/<n>`) for a ticket, the page path otherwise |
| `list_spaces` | | key, name, your role |
| `page_tree` | `space`, `parent_id?`, `depth?` (>= 1) | nested titles, slugs and ids |
| `read_page` | `page_id`, `ticket` (a key such as `ENG-42`) or `space` + `title`, `section?` (a heading anchor) | id, space, parent_id, title, slug, version, Markdown (only that section, heading included, when `section` is given), `headings` (`{level, text, anchor}` in page order), author, via, updated_at, url (the ticket screen `/s/<space>/t/<n>` for a ticket, the page otherwise), `ticket_key` (null for a page), backlinks, `ticket` (the work fields when the page is a ticket, else null) |
| `create_page` | `space`, `title`, `markdown`, `parent_id?` | page id, version, URL, `mentions_without_access` |
| `update_page` | `page_id`, `base_version`, `markdown`, `title?`, `summary?` | page id, version, URL, `mentions_without_access`, or a conflict error |
| `edit_section` | `page_id`, `op` (`replace` or `append`), `markdown`, `section?` (a heading anchor), `base_version?`, `summary?` | same as `update_page` |
| `move_page` | `page_id`, `new_parent_id?`, `position?` | ok |
| `recent_changes` | `space?`, `since?` (unix seconds), `limit?` (1 to 100, default 20) | `{changes: [{page: {id, space, title, slug}, version, actor, via, summary, time, ticket_key, url}]}`; `ticket_key` and `url` as in `search` |
| `page_history` | `page_id` | version list with title, actor, via, summary, created_at |
| `read_version` | `page_id`, `version` (>= 1) | Markdown of that version, title, actor, via, summary, created_at |
| `backlinks` | `page_id` | live visible pages linking here |
| `list_comments` | `page_id` | `{page_id, comments}` (threaded; deleted parents with live replies keep `{deleted: true}` without body or author) |
| `add_comment` | `page_id`, `markdown`, `parent_id?` | `{comment_id, mentions_without_access, unknown_mentions, note?}` |
| `list_attachments` | `page_id` | filename, size, mime, URL (`TRIB_BASE_URL` + `/files/...`) |
| `upload_attachment` | `page_id`, `filename`, `content_base64` (at most 1 MiB once decoded) | attachment id, filename, size, mime, URL, `markdown` (a ready link: `![name](url)` for images, `[name](url)` otherwise) |
| `list_notifications` | `unread_only?`, `limit?` (1 to 100, default 30) | `{notifications: [{id, kind, page_id, space, title, version, comment_id, actor: {username, display_name}, via, created_at, read, url, edit_count, from_version, others_count, snippet}], has_more}` (`others_count` and `snippet` as in the inbox JSON, SPEC §16); `url` is `TRIB_BASE_URL` + page path + `#v<version>` (the version diff) or `#comment-<id>` |
| `mark_notifications_read` | `ids?` or `all: true` | `{count}` (how many changed; ids that are not yours are ignored) |
| `watch_page` / `unwatch_page` | `page_id` | `{ok, watching}` |
| `create_ticket` | `space_key`, `title`, `markdown?`, `type?`, `status?` (name), `assignee?` (username or `me`), `priority?`, `labels?`, `due?`, `points?`, `sprint?` (name), `epic?` (key), `parent?` (key), `fields?` (`{field name: value}`) | page id, version, title, URL (the ticket screen `/s/<space>/t/<n>`, not the page path), `ticket` (the fields in §17.6) |
| `update_ticket` | `ticket` (key), any of `type`, `status` (name), `assignee`, `priority`, `labels`, `due`, `points`, `sprint` (name), `fields` (`{field name: value}`, null clears), `epic`, `parent`, and `clear?` (a list of `assignee`, `due`, `points`, `sprint`, `epic`, `parent`) | same as `create_ticket` |
| `list_tickets` | `space_key?` (left out: your assigned tickets in every space you can see), `status?`, `category?`, `assignee?`, `type?`, `label?`, `priority?`, `sprint?` (name, `active` or `backlog`), `epic?`, `parent?`, `q?`, `sort?`, `order?`, `limit?`, `cursor?` | `{tickets: [{key, page_id, title, type, status, category, assignee, priority, labels, due, points, epic_key, url}], next_cursor}` (`epic` also takes `none`; `url` is the ticket screen) |
| `list_sprints` | `space_key` | `{sprints: [{id, name, goal, starts_on, ends_on, state, tickets, done_tickets, points, done_points}]}` |
| `create_sprint` / `start_sprint` / `complete_sprint` / `restore_version` | see §17.9 | create, start and close a sprint, and restore an old version of a page or ticket (editor); each returns the sprint row or the saved version |
| `list_ticket_fields` | `space_key` | `{statuses: [{name, category}], types, priorities, fields: [{name, kind, options}]}`: what `status`, `type`, `priority` and `fields` accept in this space (read-only, viewer and above) |
| `list_people` | `space_key`, `query?` (start of a username or display name), `limit?` (1 to 20, default 8) | `{people: [{username, display_name, can_see_space}]}`: names to use as `assignee` (people who can see the space first) |
| `link_tickets` / `unlink_tickets` | `from`, `to` (ticket keys of one space), `kind` (`blocks`, `relates` or `duplicates`) | `{links}`: the links of `from` now, `[{relation, ticket, title, status, category}]` (§17.6d) |

**Section edits** (`edit_section`, M3 ticket 10, owner decision 2026-12-19): a long page changes without the agent sending it all back, and agents on different sections of one page do not conflict.
- A section is a heading and everything below it up to the next heading of the same or a higher level. It is named by the heading's anchor, the same id the page URL uses (`setup`, then `setup-1` for a second "Setup"). Headings in code blocks and front matter are not sections, nor are headings inside a callout, quote or list (they still count when numbering anchors). An unknown anchor is an error that lists the page's anchors.
- `replace` swaps the section's body and keeps its heading line. `append` adds the Markdown at the end of the section, or at the end of the page when `section` is left out; `replace` needs a `section`.
- `replace` needs `base_version`. When the page has moved on, the edit is still saved if the section's text at `base_version` equals its text now (someone changed another part); otherwise it is the usual conflict error. `append` never drops text, so it needs no `base_version` and never conflicts.
- The result is an ordinary save through the same domain function as `update_page`: a new version, history, diff, via label, audit, @mentions and watcher notifications. With no `summary`, history shows "Edited section: <heading>" or "Appended to: <heading>".

**Agent uploads** (owner decision 2026-12-19, M3 ticket 11): agents attach files to pages, as editors can.
- `upload_attachment` is for files the agent makes itself (a generated diagram, a CSV, a log excerpt). The content travels base64 inside the tool call, so it is capped at 1 MiB decoded; a bigger one is an error that points to the HTTP route.
- Files already on disk go through the same JSON route the browser uses, with the agent's key: `POST /api/spaces/{key}/pages/{id}/attachments?filename=<name>`, raw bytes in the body, `Authorization: Bearer trib_...`, up to `TRIB_MAX_UPLOAD`. SKILL.md shows the `curl --data-binary @file` line.
- Both run the same domain checks and store (editor role, file name rules, `attachment.uploaded` audit with the agent client), and the attachment keeps the key name as `uploaded_via`, so it shows the key mark.
- To show the file in a page, the agent puts the returned `markdown` into the text with `edit_section` or `update_page`.

**Not exposed:** delete of anything (attachments included), restoring from the trash, user and space admin. (`restore_version` only saves an old text as a new version; it deletes nothing.)

**Guide:** `SKILL.md` (repo root, embedded in the binary) is sent as the server's `instructions`, and served at `GET /SKILL.md`. It covers:
- the content format (§7)
- "search before you create"
- always pass `base_version`
- prefer `edit_section` for a change inside one section of a long page
- attach files with `upload_attachment`, or the HTTP route for files on disk
- write a `summary` on every update
- use `@mentions` only when a human must act
- where to put agent session notes (a convention the team sets per space)

### Connect an agent

Setting up an agent must take one copy and one paste. A guided page under Profile, API keys:

1. **Pick the agent:** Claude Code, Claude Desktop, Codex, Antigravity, T3 Code, Cursor, or "Other MCP client" (supported clients below).
2. **Name and create the key:** the name defaults to the agent's name and becomes the `via` label. The field says plainly that this name is your agent's identity and that **everyone who can see your edits sees it**, as "<your name> · via <key name>", in history, recent changes, diffs and notifications. Nothing private belongs in it.
3. **Copy one of two things,** both prefilled with this server's URL and the new key, shown once:
   - the exact setup command or config snippet for that agent, or
   - a ready-made prompt to paste into the agent, asking it to add the server, confirm by calling `list_spaces`, and read `/SKILL.md`.
4. **Check it:** the page checks `last_used_at` every 5 seconds and says "Connected: Claude Code made its first call." (the client name it announced, without its version). After 2 minutes with no call it lists the likely causes and fixes, without stopping the check.

The page lives at `/profile/agents/connect`. It uses the address the browser is on as this server's URL, which is `TRIB_BASE_URL` (the server rejects writes from any other origin), so no config endpoint is needed. The "first call" check reads `GET /api/me/tokens` every 5 seconds. `docs/MCP.md` is the same setup by hand for Claude Code, Claude Desktop and Cursor.

The key is a secret: the page says so next to every copy button, and it is never shown again after the page is left. Key names are unique per person, ignoring case.

`GET /SKILL.md` needs no key: it holds no secrets, and opening it in a browser is the quickest "can this machine reach the server?" check.

**Supported clients** (setup text checked against each client's docs in December 2026; check again when M2 ships):

| Client | How it connects |
|---|---|
| Claude Code | `claude mcp add --transport http --scope user trib <url>/mcp --header "Authorization: Bearer <key>"` |
| Claude Desktop | Its config file runs local servers only, so it uses the `mcp-remote` bridge (`npx -y mcp-remote <url>/mcp --header Authorization:${TRIB_AUTH}`), which needs Node.js. Sign-in through Desktop's own connector settings needs OAuth: a later decision. |
| Codex | `codex mcp add trib --url <url>/mcp --bearer-token-env-var TRIB_TOKEN`, or `[mcp_servers.trib]` with `url` and `bearer_token_env_var` in `~/.codex/config.toml`. The key lives in the `TRIB_TOKEN` environment variable, not in the file. |
| Antigravity | `~/.gemini/config/mcp_config.json` (global) or `<workspace>/.agents/mcp_config.json`, with `serverUrl` and an `Authorization` header in `headers`; then Restart the server in its MCP Servers list. The CLI equivalent is `agy mcp add --type http -H "Authorization: Bearer <key>" trib <url>/mcp`. |
| T3 Code | Runs other agents, so connect the agent you use inside it (Codex or Claude Code). Or add `mcp-remote` as a local server in its MCP Gateway (Labs), which shares it with every agent in T3 Code. |
| Cursor | `~/.cursor/mcp.json` with `url` and an `Authorization` header. |
| Other MCP client | Name, URL, Streamable HTTP transport, and the `Authorization: Bearer` header. |

Adding a client is one entry in the UI's strings for this page; nothing on the server changes.

## 13. Security and operations

### Auth

- **Passwords:** argon2id, one hash at a time (semaphore). After 10 failures, lock for 15 minutes.
- **Password rule:** at least 12 characters, no other composition rules. The same rule applies to the forced change, Profile and the CLI.
- **Session cookie:** `HttpOnly; SameSite=Lax` always, plus `Secure` only when `TRIB_BASE_URL` starts with `https://` (a browser drops a Secure cookie from a plain-http origin that is not localhost, so login would silently fail on a LAN address). 30-day expiry, stored hashed. With an `http://` base URL and a non-loopback `TRIB_BIND`, startup logs one warning that traffic is unencrypted and Tributary belongs behind HTTPS.
- **CSRF:** tower-http `CsrfLayer` (Fetch-Metadata / Origin check) on `/api/*`, plus a `SameSite=Lax` session cookie. `TRIB_BASE_URL` is the one trusted origin, so a proxy that rewrites `Host` still works. Not on `/mcp`, which uses Bearer tokens. A cross-origin write gets `403` before any handler runs, unknown `/api` paths included. The layer lets through writes that carry neither `Sec-Fetch-Site` nor `Origin` (curl, scripts); they still need a valid session cookie.
- **API keys over Bearer (ticket 08):** `/api/*` also accepts `Authorization: Bearer trib_...` instead of the session cookie. Decision: yes, because it is a few lines in the one `AuthUser` extractor, the key already acts as its owner, and it lets scripts and tests use the same routes as the browser. CSRF is not needed for Bearer requests: a browser never adds that header by itself, so a cross-site page cannot make one, and the `CsrfLayer` already lets requests without `Sec-Fetch-Site` and `Origin` through. A request that carries a cookie and no Bearer header is checked exactly as before. A bad, unknown or revoked key, or a deactivated owner, is `401`, like a bad cookie. The owner's permissions are read on every request. Keys cannot make or revoke keys: `/api/me/tokens` routes answer `403 session_required` to a Bearer request, so a leaked key cannot mint more.
- **Login API:** `POST /api/login` (`{username, password}`), `POST /api/logout`, `GET /api/me`. The cookie is `trib_session`, a random 256-bit token; only its sha256 is stored. `POST /api/login` and `GET /api/me` also answer `max_upload_bytes` (the server's `TRIB_MAX_UPLOAD_MB` in bytes), so the browser can refuse a file that is too large before sending it. Answers: `401 bad_credentials` (same for an unknown user and a wrong password), `423 locked` with `until` (unix seconds), `403 deactivated`. A deactivated account is only named after the correct password, so strangers can't probe which usernames exist. While locked, even the right password is refused and the lock is not extended.
- **Own account API:** `PATCH /api/me` (`{display_name, email}`, an empty email clears it; `422 invalid` for a bad value) and `POST /api/me/password` (`{current_password?, new_password}`). `/api/me` JSON includes `email` and `must_change_password`. The password call needs `current_password` unless the forced change is pending; a wrong one answers `422 wrong_password` and counts as a failed login: it writes `auth.login_failed` (reason `wrong_current_password`), shares the login failure counter, and the tenth failure locks the account (`423 locked` with `until`, `auth.locked`) exactly as at login. A good change resets the counter.
- **Forced change guard:** while `must_change_password` is set, every `/api/*` call except `POST /api/me/password` and `POST /api/logout` answers `403 password_change_required` (including `GET /api/me`; the app treats that answer as "show only Choose a new password"). The guard is `domain::auth::authenticate`; only the password endpoint uses `authenticate_any`.
- **Audit details:** `auth.password_changed` carries `{forced, sessions_ended}`; `user.updated` (Profile) carries `{fields: [...]}` naming only the changed fields (`display_name`, `email`), never values; admin `user.created` carries `{username, display_name, site_admin}`; `user.password_reset`, `user.deactivated`, `user.reactivated`, `user.site_admin_granted`, and `user.site_admin_revoked` record `username` plus `before` and `after` objects (and `sessions_ended` where sessions end). No event contains a password. A save that changes nothing writes no event.
- **API keys:** shown once at creation, stored as sha256, revocable, with `last_used_at` shown.
- **Temporary passwords:** when a site admin creates a user or resets a password, Tributary generates a random temporary password (24 characters from 120 random bits via `getrandom`, shown once), and sets `must_change_password`. The user must choose a new password on next login before anything else. There is no email reset in phase 1 (no SMTP until M3; a sign-in link, below, is the email-free way); the login page says "Forgot your password? Ask a site admin to reset it."
- **Sign-in links:** the way to add someone, or to help someone who forgot their password, without reading a password aloud and without email. A site admin makes a link (when creating a user, from User detail, or with `trib user reset-password <username> --link`). The link is `<TRIB_BASE_URL>/welcome/<token>`. The token is 32 random bytes from `getrandom` as 64 hex characters, shown once; only its sha256 is stored in `welcome_links` with the user, `created_at`, `expires_at` (7 days) and `used_at`. It works once: the person opens it, sees "Welcome, <display name>" and chooses a password (the same 12-character rule), which also ends their other sessions, clears `must_change_password` and any lockout, signs them in and sends them Home. Making a new link for a user deletes that user's unused older links. A link that is unknown, used, expired or belongs to a deactivated user gets one answer (`404 link_invalid`, "This link has expired or was already used. Ask your admin for a new one.") that never says which. A password that breaks the rule is `422` and the link stays usable. A link for a new user comes with a random password nobody knows and `must_change_password` set, so the account cannot be used before the link is. A link for an existing user leaves the current password and sessions alone until the link is used. Deactivated users get no link (`422`). The welcome routes are public but sit behind the same CSRF layer, the same one-hash-at-a-time gate and the same cookie as login. Audit: `user.signin_link_created` (actor: the admin or the command line; target: the user; detail `{username, expires_at}`) and, when used, `user.signin_link_used` (actor and target: the person, with their IP; detail `{username, sessions_ended}`) followed by `auth.login`, so "last sign-in" stays true. No event holds the token.
- **Session ends:** changing your password ends your other sessions. Deactivating a user ends all their sessions and stops their API keys at once.

### Audit log

An append-only record of security and administration events, separate from page history (which already records every content change with its actor).

- **Written** by the domain layer in the same transaction as the change it records, so an event exists if and only if the change committed. Failed logins are written in their own transaction.
- **Never updated or deleted**, kept forever. At about 200 bytes an event it stays small.
- **Who sees it:** site admins see every event. Space admins see the events of their spaces (`space_id`). Nobody else.
- **No secrets** in `detail`: never passwords, tokens or session ids. Failed logins record the username that was tried.
- **IP:** the peer address, or the first `X-Forwarded-For` hop when `TRIB_TRUST_PROXY=1`. Events from the `trib` CLI store no IP and show "Local".
- **Phase 1 actions:**
  - auth: `auth.login`, `auth.login_failed`, `auth.locked`, `auth.logout`, `auth.password_changed`
  - users: `user.created`, `user.updated`, `user.password_reset`, `user.deactivated`, `user.reactivated`, `user.site_admin_granted`, `user.site_admin_revoked`, `user.signin_link_created`, `user.signin_link_used`
  - groups: `group.created`, `group.renamed`, `group.deleted`, `group.member_added`, `group.member_removed`
  - spaces: `space.created`, `space.updated`, `space.deleted`, `space.restored`, `space.exported` (detail `{key, pages, tickets, attachments}`), `space.role_granted`, `space.role_changed`, `space.role_revoked`
  - tickets (M4, SPEC §17): `tickets.enabled` (detail `{enabled}`, on and off), `tickets.prefix_set`, `ticket_status.created`, `ticket_status.updated`, `ticket_status.deleted`
  - pages: `page.created`, `page.updated` (both with `title` and `version` in the detail; the text of each version is in history), `page.moved`, `page.deleted`, `page.restored`, `page.purged`
  - comments: `comment.created`, `comment.updated`, `comment.deleted` (with `space_id` set and `{page_id, title}` in `detail`)
  - attachments: `attachment.uploaded`, `attachment.deleted`, `attachment.restored` (with `space_id` set)
  - site (fix round 4): `site.backed_up` and `site.restored`, written by `trib backup` and `trib restore` with the command line as actor, no space, and the folder as `detail` `{dir}`. The log reads "Backed up to <dir>" and "Restored from <dir>", so a site admin can see when the last backup ran. A backup does not contain its own event (it is written to the live database after the copy). A restore writes its event into the restored database, after the copy, so the restored log ends with the restore.
  - from M2: `token.created`, `token.revoked`, `token.client_seen` (written the first time a key connects with an MCP client name it has not used before, so a key named "Claude Code" being used from Cursor shows up)
- **Screen:** a filterable list (by action, actor, space, date) in Site admin, and the same list scoped to one space in Space settings.

### Content safety

- No raw HTML in Markdown.
- Mermaid `strict`.
- Attachments are served with `Content-Disposition: attachment`, except for images and PDF, plus `X-Content-Type-Options: nosniff`. SVG is not treated as an image here: it can carry script, so it downloads. The type comes from the file extension only (ticket 02).

### Security headers

Every response (API JSON, embedded assets, the SPA fallback, errors) has:
- `Content-Security-Policy`: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'`. Scripts: no inline scripts, so the Mermaid loader is a file. Styles allow `'unsafe-inline'` because Mermaid's SVG output carries its own `<style>` element and `style` attributes, which a strict `style-src` blocks (found while building the content view, 2026-12-14). The risk is limited to injected CSS, since comrak drops raw HTML from pages; our own components still use no inline styles, enforced by a test.
- `Referrer-Policy: same-origin`
- `X-Content-Type-Options: nosniff`

### Web assets (review finding M10)

The built web app is embedded in the binary and served by `src/assets.rs`.
- **Precompressed at build time.** A small Vite plugin (`web/scripts/precompress.js`, `node:zlib`, no package) writes `<file>.gz` next to every emitted `.js`, `.css`, `.svg` and `.html` file over 1 KB. The server never compresses per request. When the request's `Accept-Encoding` allows gzip (listed and not `q=0`) and a `.gz` exists, it sends that with `Content-Encoding: gzip`; a file that has a `.gz` always carries `Vary: Accept-Encoding`. Brotli is not built.
- **Caching.** Files under `/assets/` have a content hash in the name: `Cache-Control: public, max-age=31536000, immutable`. `index.html` and every other path: `Cache-Control: no-cache`.
- **Missing files.** A missing path under `/assets/` is `404` (so a stale chunk name after an upgrade fails cleanly instead of loading HTML as a script). Any other unknown path is the SPA's `index.html`, so the browser router can handle it.

### First user

`trib user create --site-admin <username>` on the CLI. There is no web setup page, so a fresh install exposed to the internet can't be claimed by a stranger. The only exception is no-login mode and `trib mcp`, which create `owner` themselves; both are switched on by someone on the machine.

### Config

Environment variables, each with a default:

| Variable | Default | Meaning |
|---|---|---|
| `TRIB_DATA_DIR` | `./data` | Database and files |
| `TRIB_BIND` | `127.0.0.1:8080` | Listen address |
| `TRIB_BASE_URL` | `http://` + `TRIB_BIND` | Public URL. Used for MCP hosts, email links and CSRF. An `https://` value also turns on `Secure` for the session cookie. |
| `TRIB_MAX_UPLOAD_MB` | `25` | Per-file upload limit |
| `TRIB_SMTP_URL` | not read yet (email is a later phase, nothing sends mail today) | e.g. `smtps://user:pass@smtp.example.com:465` |
| `TRIB_SMTP_FROM` | not read yet | Sender address |
| `TRIB_TRUST_PROXY` | `0` | `1` trusts the first `X-Forwarded-For` hop for the client IP in the audit log and login lockout |
| `TRIB_NO_LOGIN` | `0` | `1` is the same as `trib serve --no-login` (see "Personal and agent-only use" below) |
| `TRIB_HEADLESS` | `0` | `1` is the same as `trib serve --headless` |

`trib serve -H` / `-p` win over `TRIB_BIND`. When the host is `0.0.0.0` or `::` and `TRIB_BASE_URL` is not set, the base URL is not `http://0.0.0.0:...`; see "Personal and agent-only use".

### CLI

| Command | What it does |
|---|---|
| `trib serve [-H [<addr>]] [-p <port>] [--no-login] [--headless]` | Runs migrations, then serves. `-H`/`--host` sets the host (`-H` alone means `0.0.0.0`), `-p`/`--port` the port; both win over `TRIB_BIND`. `--no-login` and `--headless`: see "Personal and agent-only use". |
| `trib mcp [--user <username>]` | MCP over standard input and output on `TRIB_DATA_DIR`, with no server, port or key. See "Personal and agent-only use". |
| `trib backup <dir>` | `VACUUM INTO <dir>/tributary.db`, then the files folder into `<dir>/files` (hard links where the file system allows, else copies; `files/tmp`, where uploads in flight live, is left out). Safe while serving: the database copy is one read transaction, so a write open elsewhere neither blocks it nor leaks in half done. `<dir>` must not exist or be empty, else exit 2. Prints the database size, the file count and the restore command. Then writes the audit event `site.backed_up` into the live database. `trib backup` with no folder prints the usage of `backup` (exit 2). |
| `trib restore <dir>` | Puts a backup back into `TRIB_DATA_DIR`. Refuses with exit 2 and "Stop trib serve and trib mcp first, then run restore again." when it cannot take an exclusive lock on the live database. Checks the backup with `PRAGMA integrity_check` before anything changes (a failure exits 1 and leaves the data alone), copies it next to the live data, then moves the current database and files folder to `<data>/before-restore-<YYYYMMDD-HHMMSS>/` (UTC; never deleted) and renames the copy into place. Prints where the old data went. Writes the audit event `site.restored` into the restored database after the copy. `trib restore` with no folder prints the usage of `restore` (exit 2). |
| `trib user create [--site-admin] [--display-name <name>] <username>` / `trib user reset-password [--link] <username>` / `trib user deactivate <username>` | Manage users. `create` asks for the password twice without echo on a terminal, or reads one line from a pipe. `reset-password` generates a new one-time temporary password, sets `must_change_password`, ends all sessions for that user, and prints the temporary password once. `reset-password --link` instead prints a one-time sign-in link built on `TRIB_BASE_URL` (works once, expires in 7 days), leaves the current password and sessions alone, and audits `user.signin_link_created`. `deactivate` sets `deactivated_at`, ends all sessions, and refuses the last active site admin. Each writes its audit event (`user.created`, `user.password_reset` or `user.signin_link_created`, `user.deactivated`) with the command line as actor (no user, no IP, shown as "Local"). Needs no running server. |
| `trib user create-key <username> <name>` | Makes an API key for an active user (a missing or deactivated user is refused and named) and prints the secret once on standard output, the confirmation on standard error, so a script can put it straight into an environment variable for an MCP client without showing it. Same name rule and audit event as Profile, API keys (`token.created`, via `cli`); the user can revoke it there. Needs no running server. |
| `trib import obsidian <vault-dir> --space <key> [--as <username>]` | Folders become the page tree (folder notes `Folder/Folder.md` supply the folder page body; a folder with no notes below it, such as an attachments folder, gets no page), notes become pages (front matter kept), attachments are uploaded once by sha256 (respecting `TRIB_MAX_UPLOAD_MB`), and wiki/Markdown links and embeds are resolved and rewritten. The space must already exist. Pages and attachments are written as `--as` (defaulting to the oldest active site admin) with `via` "Obsidian import" and page version summary "Imported from Obsidian". Prints a report: pages created, already imported, renamed pages, unresolved links, note embeds turned into links, kept files (`.canvas` and unreferenced files), skipped large files, and notes with dropped HTML. Safe to rerun (existing title and parent pairs are skipped). |
| `trib import jira <export.csv> --space <key> [--as <username>] [--users <map.csv>] [--dry-run]` | Reads Jira's "Export CSV (all fields)" and creates tickets in an existing space (section 17.7): types, statuses with their category, priorities, sprints, epics, sub-tasks, points, labels, custom fields, comments and attachment links, with Jira wiki markup turned into Markdown. Written as the matching user, or `--as` (default the oldest active site admin), with `via` "Jira import". Prints a report; safe to rerun; `--dry-run` writes nothing. |
| `trib import taiga <project-export.json> --space <key> [--as <username>] [--users <map.csv>] [--dry-run]` | Reads Taiga's project export (JSON) and creates tickets in an existing space (section 17.7): epics, stories, tasks as sub-tasks, issues as bugs, milestones as sprints, points, tags, custom attributes, comments and attachments (stored once by sha256, respecting `TRIB_MAX_UPLOAD_MB`), with `via` "Taiga import". Same report, rerun and `--dry-run` rules as the Jira import. |

CLI errors (fix round 5, TRIB-81): each message is a whole sentence written where it is made, and names the person typed (folders, usernames, files) stay as typed. The `trib user` commands say "There is no user called <name>.", "There is already a user called <name>. Pick another name." (checked before the password is asked), "The password is too short. Use at least 12 characters." and "Enter a name for the key."

Usage and errors (fix round 4): a command that is missing its arguments prints its own usage on stderr and exits 2 (`trib backup`, `trib restore`, `trib user`, `trib import`, `trib export` and each subcommand), never the top-level list; `--help` or `-h` after a command prints that command's usage and exits 0 (`trib user --help` lists `create`, `reset-password` and `deactivate`). Error messages start with a capital letter and end with a full stop ("No space with the key 'nosuch'."), after the `error: ` prefix.
| `trib export obsidian <space-key> <dir>` | Writes the space as a vault (layout in "Space export" below): one `.md` per page in the tree's folders, tickets in `tickets/`, attachments in `attachments/`, links in Obsidian form. `<dir>` must not exist or be empty, else exit 2; an unknown space is exit 2. Needs no running server and no user: the command line is the actor. Audits `space.exported`. |
| `trib --version` (or `-V`) | Prints `trib <version>`. `trib --help` prints the command list and `trib <command> --help` that command's usage, both on stdout with exit code 0; an incomplete command prints the list on stderr and exits 2, and an unknown one (with or without `--help`) first prints `Unknown command: <name>` the same way |

TLS is out of scope. Run behind Caddy or nginx. The proxy must pass `Host` and `Origin` unchanged.

The install and operations guide is [`docs/install.md`](install.md): running `trib serve` as a systemd service on Linux or a Scheduled Task on Windows, a nightly `trib backup` that keeps 7 copies, `trib restore`, and the upgrade steps. Every command in it is one of the commands above.

### Space export (growth round: ops)

Owner decision, 2026-12-25: a space can be taken out as Markdown by the people who run it, without a release pipeline and without the command line.

- **Who and how.** The web route `GET /api/spaces/{key}/export.zip` (session or Bearer key) is for space admins and site admins: editors and viewers `403`, no role or unknown or deleted space `404`, not signed in `401`. The CLI command above does the same without a user. One domain function (`domain::export::export_space`) decides the permission, builds the file list and writes the `space.exported` audit event, so the zip, the folder and any later caller list the same files; the handler only streams. It audits only a successful export.
- **Response.** `200`, `Content-Type: application/zip`, `Content-Disposition: attachment; filename="<key>-export-<YYYYMMDD>.zip"`, `Cache-Control: no-store`, chunked (no `Content-Length`). The zip is written as it streams: files stored without compression, sizes and CRC32 after each file (a data descriptor), attachments read from disk 64 KB at a time. The zip writer is ours (`src/export/zip.rs`, no new crate) and has no Zip64, so an export over 4 GiB or 65535 files fails half way. A failure after the first byte cannot change the status: the zip then has no end record and every unzip tool reports it as broken.
- **Layout.** A page with children becomes a folder `<Title>/` holding `<Title>.md` (its own text, the folder note the importer reads back) and its children; a page without children is `<Title>.md` in its parent's folder. Tickets are `tickets/<KEY-n> <title>.md`, flat. Attachments are `attachments/<name>`, one file per sha256 (the first name wins; a different file with a taken name becomes `name (2).ext`). Trashed pages, trashed attachments and deleted spaces are left out. Not exported: page and ticket history (old versions), space roles and members, custom field definitions, saved filters and watchers. Ticket links and comments are exported (below).
- **File names.** `<>:"/\|?*` and control characters are removed, trailing dots and spaces are trimmed, Windows device names (`CON`, `NUL`, `COM1` ...) get a leading `_`, names are cut at 120 characters, and a name that is empty afterwards is `untitled`. A name already taken in the same folder, compared ignoring case, gets ` (2)`, ` (3)` ... .
- **Links.** Page links stay `[[Title]]`. When the file name differs from the title, `[[Title]]` becomes `[[File name|Title]]`; a ticket link `[[ENG-42]]` becomes `[[ENG-42 Fix login|ENG-42]]`, because Obsidian finds the file by its name. `/files/<sha256>/<name>` links in the text become relative paths to `attachments/<name>`; absolute URLs and files of other spaces stay as they are. Code blocks are not skipped.
- **Front matter** (YAML, first thing in each file; strings are double-quoted, a field with no value is left out). Pages: `id`, `created` and `updated` (ISO 8601, UTC), `author` (the creator's username). Tickets add `key`, `type`, `status`, `assignee`, `priority`, `labels` (a list), `sprint`, `points`, `due`, `epic` (a key) and `parent` (a key). A page whose text already starts with front matter gets ours in front of it, so exporting an imported vault stacks blocks; Obsidian reads the first.
- **Ticket links** (owner decision, 2026-12-25, review 4 finding s9). A ticket note's front matter gets one list for each link kind that has links, in this order and with these keys: `blocks`, `blocked_by`, `relates_to`, `duplicates`, `duplicated_by`. Each item is a double-quoted wiki link to the other ticket's note name without `.md`, such as `"[[TRIB-75 Task list items show a bullet and a checkbox]]"`, so Obsidian's graph and backlinks see the link. A kind with no links has no key. A link to a ticket in the trash is left out.
- **Comments.** Every page and ticket note ends with a `## Comments` section when it has comments (none: no section). Each comment is a line `**<display name>**, <YYYY-MM-DD HH:MM> UTC` (`, resolved` added when it is resolved), a blank line, then the comment's Markdown; a comment on selected text starts with a line `> <quoted text>` and a blank line. Replies follow their parent as `Reply from **<name>**, <date> UTC`. A comment made with an agent key names the key after the person: `**<display name>** via <key name>, <date> UTC`. Oldest first. Deleted comments are left out, and so are the comments of trashed pages (they go with the page).
- **Round trip.** `trib import obsidian` of an export gives the same titles, the same tree and the same text under each front matter block (the importer keeps front matter in the body). A re-imported note's `## Comments` section comes back as part of the page text, not as comments. Tickets come back as ordinary pages under a `tickets` page, with their fields only in the front matter: the importer does not create tickets from a vault. Page order among siblings follows the importer's alphabetical sort, not the original tree order.
- **Memory.** The page texts of one space are held in memory while the list is built (a space of 10,000 pages is tens of megabytes); attachments never are.

### Personal and agent-only use (epic TRIB-91, owner decision 2026-12-25)

Three switches for one person who doesn't want accounts, or who only uses Tributary through an agent. A team instance doesn't change: with none of them set, everything above holds.

**Listening on every address (TRIB-92).**
- `trib serve -H` listens on `0.0.0.0`; `-H <addr>` on that address; `-p <n>` sets the port. Flags win over `TRIB_BIND`; the default stays `127.0.0.1:8080`.
- When the host is `0.0.0.0` or `::` and `TRIB_BASE_URL` is not set, the server works out its own addresses: the loopback names (`localhost`, `127.0.0.1`, `[::1]`) and its primary network address, found by connecting a UDP socket towards a public address (no packet is sent; standard library only). These are the **local hosts**. CSRF trusts an `Origin` whose host is a local host on the bound port. Built links (sign-in links, MCP answers) use the primary address, or `127.0.0.1` when there is none.
- Startup prints `Local: http://127.0.0.1:<port>` and `Network: http://<primary>:<port>`, the way Vite does.
- `TRIB_BASE_URL`, when set, still wins: it is the only trusted origin and the only host in built links.
- With `-H <addr>` on one address, that address is a local host too.
- One function (`api::hosts::trusted`) builds the CSRF origins, the MCP `allowed_hosts` and `allowed_origins`, and the no-login host list, so they cannot drift.
- Limit: only the primary address counts. A second network card's address is refused by the CSRF check (and, in no-login mode, by the host check). Set `TRIB_BASE_URL` to use that address.

**No-login mode (TRIB-93).** `trib serve --no-login` (or `TRIB_NO_LOGIN=1`).
- Every web, API and MCP request without a session or key acts as the **owner**: the oldest active site admin. On an instance with no users, startup creates `owner` (display name "Owner", site admin) with a random password nobody knows and `must_change_password` not set, and writes `user.created` with the command line as actor.
- It works on any address. Loopback is only the default, so `--no-login` alone stays on this machine, and `--no-login -H` is the explicit choice to open it. On a non-loopback address, startup logs one warning: anyone who can reach the address has full admin rights.
- A stale or unknown session cookie counts as none. A bad or revoked key is still `401`: it is never turned into the owner.
- **Refuses a team instance:** it won't start when more than one active user exists. It says how many there are, and that you either deactivate them with `trib user deactivate` or drop the flag (exit 2). It also refuses (exit 2) when there are users but no active site admin to act as.
- **Host check on every route.** Every request's `Host` must be a local host, or the `TRIB_BASE_URL` host when that is set, with or without the port. The check compares the host name and ignores the port; a request with no `Host`, or two, is refused. Anything else gets `403` before any handler runs, for `/api`, `/files`, `/mcp`, `/health` and the web app alike. Reason: no cookie protects these routes, so without the check a website could rebind its own domain to this machine and read the API from a visitor's browser (DNS rebinding).
- **No keys from a no-login request.** It is not a signed-in session: the `/api/me/tokens` routes answer `403 session_required` to it, as they do to a Bearer request. Reason: nobody who can reach the server can mint a key that outlives the flag. Keys come from `trib user create-key` on the machine. A request that does carry a valid session or key still acts as that user.
- **No accounts from a no-login request.** Every `/api/admin/users*` route, reads and writes (list, detail, create, reset password, sign-in link, deactivate, reactivate, site admin), answers `403 session_required` to it. A request with a valid session or key works as usual. Reason: a new admin, a new password or a sign-in link would outlive the flag, and could then make keys. On the machine, `trib user` does the same jobs. The other ways to a credential already need one: changing a password needs a session, and a sign-in link must have been made before.
- CSRF (Origin) checks stay on.
- `GET /api/me` adds `no_login: true`. The web app then hides sign-in, Log out, Change password, creating API keys (Profile shows the `trib user create-key` command instead), and the Users and Groups admin screens. Profile says "This Tributary runs without sign-in."
- An MCP session without a key records `via <name>` from the client's own `clientInfo` (or `via MCP client` when it sends none), so history still tells an agent from a person. It writes no `token.client_seen`, since there is no key. The HTTP endpoint keeps no sessions, so a legacy client that names itself only at `initialize` is remembered in memory: the last one to initialize names every keyless call after it, the same limit as two clients sharing a key (§12). After a restart it is `via MCP client` until a client initializes again. A client that calls itself `web` or `cli` gets `via MCP client`, because those two mean a person.
- Turning the flag off needs no migration. Run `trib user reset-password owner` (or `--link`) to give the owner a password.

**Headless mode (TRIB-94).** `trib serve --headless` (or `TRIB_HEADLESS=1`).
- Serves `/mcp`, `/api`, `/files` and `/health`, and no web app. Any other path answers `404` in plain text: "This Tributary runs without a web app. Agents connect at <base>/mcp." That includes `/SKILL.md`: the guide still travels as the MCP `instructions`. `/health` answers like `/api/health`.
- MCP answers carry `url: null` (the field stays, so the answer has the same shape), because no page would open.
- With `--no-login`, headless HTTP needs no key either. Headless with login works as today: keys come from `trib user create-key`.

**MCP over stdio: `trib mcp [--user <username>]`.**
- The agent starts it itself, for example `.mcp.json` `{"command": "trib", "args": ["mcp"], "env": {"TRIB_DATA_DIR": "..."}}`. It is the same tools and domain functions as `/mcp`, over rmcp's stdio transport.
- It acts as `--user`, or by default the owner as defined above; on an instance with no users it creates `owner`. An unknown or deactivated `--user` is refused on stderr with exit 2.
- Standard output carries only JSON-RPC. Logs and warnings go to standard error.
- Answers carry web URLs only when `TRIB_BASE_URL` is set; otherwise `url: null`.
- Edits record `via <clientInfo name>`, as in no-login mode.
- It can run beside a running `trib serve` on the same data. Writers wait on SQLite's 5-second busy timeout. The server's page tree cache keys on `PRAGMA data_version` (which changes when another connection commits) together with its own counter, so a page made over stdio shows in the server's tree on the next request. `data_version` is per connection, so it is always read on the writer connection, where the server's own commits do not move it.
- `trib restore` refuses while either process holds the database: "Stop trib serve and trib mcp first, then run restore again."

**Not in scope:** several network interfaces in the trusted list, a web setup page, and per-client identities in no-login mode (every keyless caller is the owner).

## 14. Quality bar

Because this goes to a company and to the public, "done" means all of the following.

**Tests** (`cargo test`, in-memory SQLite, axum driven with `tower::ServiceExt::oneshot`):
- the full permission table from §8, for UI routes **and** MCP tools
- the save pipeline: version written, links rebuilt, mentions found, notifications created, actor never notified
- conflict on stale `base_version`
- the search XSS case (`<script>` in a page shows up escaped in snippets)
- the alert round-trip normalization
- backup + restore produces an identical database

**CI** (GitHub Actions):
- `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`
- a musl release build
- record the binary size and the idle RSS after startup
- fail if RSS goes over 60 MB

**Docs:**
- README: what it is, a 5-minute install, screenshots
- `docs/install.md`: binary, systemd, Windows Scheduled Task, nightly backup, restore, upgrade, Caddy example (Docker is not covered yet)
- `docs/MCP.md`: connecting Claude Code, Claude Desktop and Cursor
- `SKILL.md`

**UI:** meets `DESIGN.md` and its delivery gate, including keyboard use, AA contrast, mobile layouts, and empty, loading and error states.

## 15. Screens (phase 1)

These are the screens `DESIGN.md` must cover. Nothing else goes in the navigation.

1. Login, plus the forced "choose a new password" step after a temporary password
2. Home (the first screen after login): your spaces, recent changes across visible spaces, and from M3 unread notifications. A site admin on an empty site sees "Create the first space".
3. Space: page tree sidebar, space home page
4. Page view: content, breadcrumbs, watch button, comments, backlinks, "Mentioned in", attachments
5. Page edit: Tiptap editor, title, summary field, Mermaid preview
6. History list and diff view
7. Search results
8. Notifications inbox
9. Profile: display name, password, email setting, API keys, watched pages
10. Space settings: details, members and roles, trash, the space's audit log
11. Site admin: users, groups, spaces, audit log
12. Quick switcher: a Ctrl+K overlay on every screen, jump to a page by title
13. Connect an agent (M2): a guided page under Profile, API keys. See §12 "Connect an agent".

**Routes and JSON:** `/` Home, `/login`, `/s/{key}` a space (space home, and the empty space), `/admin/users` and `/admin/users/{username}` site admin users list and detail. Space keys never collide with other routes because they live under `/s/`. `GET /api/spaces` lists the spaces you have a role in, each with `key`, `name`, `description` and your `role`. `GET /api/spaces/{key}` is one of them plus `tickets_enabled` and `ticket_prefix` (§17), or 404 when you have no role. `POST /api/spaces` (`{key, name}`) is site admins only and answers `201`, or `422` with one message per rule: key length, key characters (lowercase letters, numbers, dashes), key taken (deleted spaces keep their key), blank name, name over 80 characters. The creator gets a direct `admin` role, and `space.created` is audited with the key and name.

People picker (any signed-in user; `401` when unauthenticated): `GET /api/people?q=<text>&limit=<n>` answers `200` with `{people: [{username, display_name}]}`: active users whose `username` or `display_name` contains the text, ignoring case (ASCII), people whose name starts with the text first, then by `username`. `limit` defaults to 10 and is held between 1 and 25. A blank `q` lists the first people by `username`. Deactivated users never appear. Domain function `domain::users::search_people`, store method `search_people`.

Sign-in link routes (§13): `/welcome/{token}` is a public screen (no session): "Welcome, <display name>", the new-password fields, "Save password"; it shows the one expired-or-used message for any link that cannot be used. `GET /api/welcome/{token}` answers `200 {display_name, username}` or `404 link_invalid`; the screen says "Your username is <username>. You will use it to log in next time." under the greeting, and focuses the first password field. `POST /api/welcome/{token}` (`{new_password}`) sets the password, uses the link up, signs the person in with the normal session cookie and answers `200 {user, max_upload_bytes}` like login, or `404 link_invalid`, or `422` for a password under 12 characters. Both are outside the session guard.

Site admin user endpoints answer `404` for non-admins and `401` when unauthenticated:
- `GET /api/admin/users`: query params `q` (search by username or display name), `status` (`all`, `active`, `deactivated`), `cursor` (opaque cursor, ordered by `username`), `limit` (1 to 100, default 50). Returns `{users: [{id, username, display_name, email, is_site_admin, must_change_password, status, created_at, deactivated_at, last_login_at}], next_cursor}`. `last_login_at` comes from the latest `auth.login` audit event.
- `POST /api/admin/users/{username}/sign-in-link`: makes a sign-in link for an active user, ends that user's older unused links, audits `user.signin_link_created`, and returns `200` with `{user, link: {url, expires_at}}` (`422` for a deactivated user, `404` when not found). The `url` is shown once.
- `POST /api/admin/users` also takes `sign_in_link: true` (default false, so existing callers are unchanged): the user is made with a password nobody knows and the answer is `201 {user, link: {url, expires_at}}` with no `temporary_password`.
- `POST /api/admin/users` (`{username, display_name, is_site_admin?}`): validates username length (2 to 32), username characters (lowercase letters, numbers, dashes), uniqueness, and display name (1 to 80 characters), with one message per rule (`422`). Generates a one-time temporary password, sets `must_change_password`, audits `user.created` without the password, and returns `201` with `{user, temporary_password}` once.
- `GET /api/admin/users/{username}`: returns `{user, spaces: [{key, name, role}], groups: [{id, name}]}` or `404` when not found. Never includes `password_hash` or temporary passwords.
- `POST /api/admin/users/{username}/reset-password`: generates a new one-time temporary password, sets `must_change_password`, clears login lockout, ends all sessions for the user, audits `user.password_reset` without the password, and returns `200` with `{user, temporary_password}` once (or `404` when not found).
- `POST /api/admin/users/{username}/deactivate`: sets `deactivated_at`, ends all sessions for the user in the same transaction so the next request is refused, keeps the user's name on everything they wrote, audits `user.deactivated`, and returns `200` with `{user}` (or `422` when targeting yourself or the last active site admin, or `404` when not found).
- `POST /api/admin/users/{username}/reactivate`: clears `deactivated_at` so the same account regains access with its existing history, audits `user.reactivated`, and returns `200` with `{user}` (or `404` when not found).
- `PUT /api/admin/users/{username}/site-admin` (`{site_admin: bool}`): grants or revokes the site admin flag, audits `user.site_admin_granted` or `user.site_admin_revoked`, and returns `200` with `{user}` (or `422` when revoking your own flag or the last active site admin, or `404` when not found).

**Pages JSON and routes (ticket 18):** `POST /api/spaces/{key}/pages` (`{title, markdown?, summary?, parent_id?}`) needs the editor role; viewers and people with no role get `404`. It stores version 1 with the Markdown and answers `201 {page}`; a blank or over-long title, a taken title or a parent outside the space is `422`. `GET /api/spaces/{key}/pages/{id}` answers `{page}` for anyone with a role. Every page response carries `id`, `space_key`, `parent_id`, `title`, `slug`, `version`, `markdown`, `html` (comrak, safe mode), `role` (the caller's), `breadcrumbs` (ancestors, top first: `id`, `title`, `slug`), `updated_by`, `updated_via` and `updated_at`. Routes: `/s/{key}/p/{id}-{slug}` shows a page (only the id counts: an old or wrong slug still opens it and the address bar is corrected to the current slug) and `/s/{key}/new` creates one at the top of the space, or under a page with `?parent={id}`; `?title=` fills in the title field. New page uses the same rich editor as Edit (title field, editor with the toolbar, same save path), not a Markdown box. Viewers see no create or edit controls; opening `/s/{key}/new` as a viewer shows "You can't create pages here".

**Page tree JSON (ticket 19):** `GET /api/spaces/{key}/tree` returns the whole tree of live pages in one request for anyone with a role in the space (`404` when missing or no role, `401` when unauthenticated): `{pages: [{id, parent_id, title, slug, position}]}` ordered by `parent_id` (nulls first), `position`, then `id`; the client nests it.

**Recent changes JSON (ticket 31):** `GET /api/recent` (query params `space` (a space key: only that space; a space the caller cannot see gives an empty list), `limit` 1 to 100, default 20; opaque keyset `cursor` `r1_...`; `401` when unauthenticated, `422` for an invalid cursor) returns `{changes: [{page_id, slug, title, space_key, space_name, version, actor, via, at, summary, ticket}], next_cursor}` (`ticket` is `{key, number, type}` when the page is a ticket, else `null`; the screens then show the type icon and key before the title and link to `/s/<space>/t/<number>`, review2 n7) for the newest version of each live page across live spaces the caller has a role in (site admins all; deactivated nothing), ordered by `updated_at` descending then `page_id` descending. Space visibility is filtered in SQL using the existing `pages_updated` index.

**Edit a page (ticket 20):** `PUT /api/spaces/{key}/pages/{id}` (`{title?, markdown, summary?, base_version}`; `base_version` is required) needs the editor role (viewers `403`, no role or a page in another space `404`). It runs the §7 save steps: normalise the Markdown, write a new version (the `summary` is trimmed and stored on it; a title change also changes the slug), rebuild `page_links`, audit `page.updated`. It answers `200 {page}` with the new `version`. A blank, over-long or taken title is `422`. If `base_version` is not the page's current version nothing is written and the answer is `409 {code: "conflict", message, current}`, where `current` is the version now stored (ticket 21 adds the fields below). Saving unchanged text still makes a new version. Renaming does not yet rewrite `[[links]]` in other pages (§7, renaming), and moving a page is not part of this endpoint. Route: `/s/{key}/p/{id}-{slug}/edit` (lazy; editors and admins only, viewers see "You can't edit this page"); the page view shows **Edit page** (primary) next to **New page** to editors and admins only.

**Move a page (ticket 25):** `POST /api/spaces/{key}/pages/{id}/move` (`{parent_id?, position?}`) needs the editor role (viewers `403`, no role or a page in another space `404`). `parent_id` is `null` for the top level or the id of a live page in the same space; moving a page under itself or any descendant is `422` (`invalid`). `position` is the 0-based index among the target parent's other live children (defaults to the end when omitted; negative is `422`; values past the end clamp to the end). Moving renumbers both old and new sibling lists densely `0..n` without gaps. Because the content and title do not change, moving does not create a `page_versions` row or bump `version` or `updated_at`; instead it writes a `page.moved` audit event with `space_id`, `target_type: "page"`, `target_id`, and `{title, before: {parent_id, position}, after: {parent_id, position}}` when parent or position changed. Answers `200 {page}` with fresh `breadcrumbs`.

**Page trash (ticket 29):** `migrations/0003_trash_root.sql` adds `pages.trash_root_id` (plus partial index `pages_trash`) so each deletion records one trash root and restores together.
- `DELETE /api/spaces/{key}/pages/{id}` (editor role; viewers `403`, no role or missing/deleted/foreign page `404`): moves the page and its whole live subtree to the trash in one transaction (`deleted_at`, `deleted_by`, and `trash_root_id` set on every live page in the subtree), renumbers remaining live siblings densely `0..n`, removes deleted pages from `pages_fts` and the page tree (`linked_from` ignores deleted pages, wiki links to them render as missing), and audits `page.deleted` with `space_id`, `target_type: "page"`, `target_id`, and `{title, children}`. Answers `200 {ok: true, id, title, child_count}`.
- `GET /api/spaces/{key}/trash` (space admin; editor/viewer `403`, no role `404`): lists deleted roots in the space newest first: `{pages: [{id, title, deleted_by, deleted_at, child_count}]}`.
- `POST /api/spaces/{key}/trash/{id}/restore` (space admin; editor/viewer `403`, no role or missing/non-root `404`): restores the trash root and all pages sharing its `trash_root_id` under its old parent if live in the same space, or at the top level (`parent_id: null`) if the parent is gone or deleted, at the end of siblings (`0..n`), re-indexes `pages_fts`, and audits `page.restored` with `space_id` and `{title, children, parent_id, restored_to_top_level}`. Refuses with `422` (`invalid`) if any restored page title collides with a live page in the space. Answers `200 {page, restored_to_top_level}`.
- `DELETE /api/spaces/{key}/trash/{id}` (space admin; editor/viewer `403`, no role or missing/non-root `404`): permanently removes the trash root, its trashed subtree, `page_versions`, and `page_links` (`from_page` or `to_page`) in one transaction (setting `parent_id: null` on any separately trashed pages whose parent was in the purged subtree), preserves `audit_events` rows (audit `target.label` falls back to `detail.title`), and audits `page.purged` with `space_id` and `{title, children}`. Answers `200 {ok: true, id, title, child_count}`.

**Space settings JSON (space admins; ticket 15):** `PATCH /api/spaces/{key}` (`{name, description}`; name rules as on create, description at most 500 characters; key never changes) answers the space, and writes `space.updated` with `before` and `after` of the fields that changed (nothing when nothing changed). `GET /api/spaces/{key}/members` lists active users with a direct or group role: `username`, `display_name`, effective `role`, `direct` role or null, and `groups` (`name`, `role`). `PUT /api/spaces/{key}/members/{username}` (`{role}`) gives the user a direct role or changes it (`space.role_granted` or `space.role_changed`, with `user`, `before`, `after`); an unknown or deactivated username is `422`. `DELETE` on the same path removes the direct role (`space.role_revoked`). Lowering or removing the last admin is `422` "This space needs at least one admin." and changes nothing. Audit events for these use `target_type` `space` and `target_id` the space id. Routes: `/s/{key}/settings` (Details), `/s/{key}/settings/members`, `/s/{key}/settings/trash`, and `/s/{key}/settings/audit`. Editors and viewers can open Details read-only; the Members, Trash and Audit tabs and every edit control are not shown to them.

**Space delete and restore (ticket 30):**
- `DELETE /api/spaces/{key}` (space admin via `require_role`: viewer/editor `403`, no role or missing/already deleted `404`, unauthenticated `401`): soft-deletes the space (`spaces.deleted_at` and `spaces.deleted_by` set; pages, roles and page trash stay intact), audits `space.deleted` (`space_id` set, `target_type` `space`, `target_id` the space id, detail `{key, name, before: {deleted_at: null}, after: {deleted_at}}`), and answers `200 {ok: true}`. Once deleted, every space-scoped call returns `404` for everyone (site admins included), the space disappears from Home, search, recent changes, backlinks and wiki links (which render as missing), and the space key stays reserved.
- `GET /api/admin/spaces/deleted` (site admins only; `404` for everyone else, `401` when unauthenticated): lists deleted spaces newest deleted first: `{spaces: [{key, name, description, deleted_by, deleted_at, page_count}]}`. UI route: `/admin/spaces`.
- `POST /api/admin/spaces/{key}/restore` (site admins only; `404` for everyone else or when missing/not deleted, `401` when unauthenticated): clears `spaces.deleted_at` and `spaces.deleted_by`, bringing the space back with its pages, roles and page trash intact, audits `space.restored` (`space_id` set, `target_type` `space`, `target_id` the space id, detail `{key, name, before: {deleted_at}, after: {deleted_at: null}}`), and answers `200 {space: {key, name, description, role}}`.

**Audit log JSON (ticket 17):** `GET /api/admin/audit` (site admins only; `404` for everyone else, `401` when unauthenticated) and `GET /api/spaces/{key}/audit` (space admins via `require_role`, so no role is `404` and a lower role is `403`), plus the UI route `/admin/audit`. Both endpoints are read-only (no `POST`, `PUT`, `PATCH`, or `DELETE` exists for audit events) and accept the same query parameters: `action` (exact action such as `auth.login` or category prefix such as `auth` / `auth.`), `actor` (username or `cli`), `space` (space key; site-wide only, ignored/scoped on space audit), `from` and `to` (inclusive unix seconds), `cursor` (opaque cursor `a1_...`, newest first by `id`), and `limit` (1 to 100, default 50). Both return `{events: [{id, at, action, actor: {username, display_name, via}, space: {key, name} | null, target: {type, id, label} | null, detail, ip}], next_cursor}`. CLI events store no IP and return `"Local"` for `ip` with `actor: {username: null, display_name: "Command line", via: "cli"}`. `detail` is parsed JSON (`before`, `after`, and metadata; never passwords, temporary passwords, session tokens, or hashes).

**Groups and space group roles (ticket 16):** Site admin group endpoints answer `404` for non-admins and `401` when unauthenticated. Routes: `/admin/groups` and `/admin/groups/{id}`.
- `GET /api/admin/groups`: returns `{groups: [{id, name, description, created_at, member_count}]}` ordered by `name` ignoring case (live groups only).
- `POST /api/admin/groups` (`{name, description?}`): validates name (1 to 80 characters after trimming, unique ignoring case among live groups) and description (at most 500 characters), audits `group.created` (`target_type` `group`, `target_id` the group id), and returns `201` with `{group}`.
- `GET /api/admin/groups/{id}`: returns `{group, members: [{id, username, display_name, status}], spaces: [{key, name, role}]}` or `404` when missing or deleted.
- `PATCH /api/admin/groups/{id}` (`{name}`): validates name rules and uniqueness ignoring case among live groups, updates the name, audits `group.renamed` with `before` and `after` when changed (nothing when unchanged), and returns `200` with `{group}`.
- `DELETE /api/admin/groups/{id}`: soft-deletes the group (`deleted_at` set) so its space roles stop counting on the next request, audits `group.deleted`, and returns `200` with `{ok: true}` (or `404` when missing or already deleted).
- `PUT /api/admin/groups/{id}/members` (`{username}`): adds an active user to the group (`422` when unknown or deactivated), audits `group.member_added` when newly added, and returns `200` with `{ok: true}`.
- `DELETE /api/admin/groups/{id}/members/{username}`: removes a member (`404` when group, user, or membership is missing), audits `group.member_removed`, and returns `200` with `{ok: true}`.
- Space group roles (space admins, `require_role Admin`): `GET /api/spaces/{key}/groups` returns `{groups: [{id, name, description, role, member_count}], available_groups: [{id, name, description, member_count}]}`. `PUT /api/spaces/{key}/groups/{group_id}` (`{role}`) grants or changes the group's role (`space.role_granted` or `space.role_changed` with `group`, `group_id`, `before`, `after`, `space_id` set). `DELETE /api/spaces/{key}/groups/{group_id}` removes the group's role (`space.role_revoked` with `space_id` set). Lowering or removing the last admin role (direct or through a live group) is refused with `422` "This space needs at least one admin.".

**Search JSON and route (ticket 28):** `GET /api/search?q=&space=&limit=&offset=` (`401` when unauthenticated, `403 password_change_required` during forced password change; available to any active signed-in user, filtered in SQL to visible spaces) accepts `q` (search text), optional `space` (space key), `limit` (1 to 50, default 20), and `offset` (default 0). It returns `{results: [{id, slug, title, title_ranges: [{start, end}], space: {key, name}, snippet: {text, ranges: [{start, end}]}, version, updated_by, updated_via, updated_at, ticket}], has_more, suggestion, partial, comments}`; `ticket` is `{key, number, type}` for a ticket and `null` for a page (review2 n7: search results show the key and type icon before the title and link to `/s/<space>/t/<number>`), `suggestion` is described in §10. Empty or punctuation-only queries and spaces the caller cannot see return `200 {results: [], has_more: false}`. UI route: `/search?q=&space=`.

**Quick switcher JSON (ticket 06):** `GET /api/switch?q=` (`401` when unauthenticated, `403 password_change_required` during forced password change; available to any active signed-in user, filtered in SQL to live pages in live spaces visible to the caller) returns `200 {pages: [{id, space_key, space_name, title, slug, parent_path}]}` (up to 8 hits, where `parent_path` lists ancestor titles top-first). When `q` is empty or whitespace, it returns up to 8 recent live pages across visible spaces ordered newest `updated_at` first. When `q` is non-empty, it queries `pages_fts` restricted to `title` (`{title} : (...)` with quoted alphanumeric words and trailing `*` on the last word) and orders hits by exact title match (ignoring case), then titles starting with the query (ignoring case), then `bm25` on `title`, then shorter titles, then `updated_at` descending. Punctuation-only queries return `200 {pages: []}`.

**Quick switcher rows and tickets (polish round, review3 r4):** every row of `GET /api/switch` also has `ticket`, the same `{key, number, type}` object `/api/search` and `/api/recent` use, and `null` for a page. The quick switcher shows the type icon and key before the title and opens `/s/<space>/t/<number>` for a ticket. Typing a ticket key (`TRIB-80`) puts that ticket first. The domain function `search::find_titles` fills `ticket`, the store leaves it `None`.

## 16. Open items

| Item | Decide by |
|---|---|
| SMTP crate (lettre with rustls is the likely pick, but it adds about 30 crates) | When email is built (a later phase, owner decision 2026-12-19) |
| Tokenizer for Indonesian stemming | After real use. Phase 1 uses prefix search only. |
| Employment contract check on code ownership | Owner, before the first public commit |
| Deployment target (one VM, Kubernetes, small VPS) | Owner, before M4 |

**Attachments (ticket 02):** no migration: the `attachments` table of 0001 is enough. File bytes live in `<TRIB_DATA_DIR>/files/<sha[0..2]>/<sha[2..4]>/<sha256>`, once per hash; the same bytes uploaded twice make two rows and one file. Delete never removes a file (other rows may share it); there is no garbage collection yet.
- `POST /api/spaces/{key}/pages/{id}/attachments?filename=<name>` (editor; viewer `403`, no role or missing or deleted page `404`, empty body `422`). The request body is the raw file (any `Content-Type`), not multipart: a multipart parser needs a new crate (`multer`) and the browser can send a `File` as a raw body with `fetch`. The role is checked before the body is read. The body is streamed to a temp file under `files/tmp/` while the sha256 is computed; past `TRIB_MAX_UPLOAD_MB` (checked on `Content-Length` and again while streaming) the answer is `413 {code: "too_large", message}` and nothing is kept. The name keeps what the person chose minus any folder part (`/` and `\`) and control characters, at most 200 characters; the type comes from the extension from a small fixed table (unknown is `application/octet-stream`). `201 {id, filename, mime, size, url, uploaded_by: {id, username, display_name}, via, created_at}` where `url` is `/files/<sha256>/<percent-encoded filename>` and `via` is the key name when an agent acts. Audit `attachment.uploaded` (target type `attachment`, `space_id` set, detail `{title: filename, page_id, size}`).
- `GET /api/spaces/{key}/pages/{id}/attachments` (viewer) answers `{attachments: [...]}` newest first, live only. `?trashed=true` lists the deleted ones (space admin, `deleted_at` added to each item; owner decision 2026-12-19, like page trash). The page JSON (`GET .../pages/{id}` and every `page` object) also carries `attachments` in the same shape: one indexed query on `attachments_page`, inside the page view budget.
- `DELETE /api/spaces/{key}/pages/{id}/attachments/{aid}` (editor) sets `deleted_at` and answers `{ok: true, id, filename}`; a missing, foreign or already deleted row is `404`. `POST .../attachments/{aid}/restore` (space admin) answers the attachment JSON. The page trash (`/trash`, space admins) only holds pages, so attachments have their own restore. A page's trash and restore carry its attachments with it, since the rows stay. Audit `attachment.deleted` and `attachment.restored`.
- `GET /files/{sha256}/{filename}` (session cookie or Bearer; `401` when not signed in) is `200` only when one query finds a live attachment with that hash on a live page in a live space where the caller has a role (site admins: any live space; deactivated users: nothing). Anything else, including a hash that is not 64 lowercase hex digits (checked before the disk is touched), is the same `404` JSON. The filename in the URL is not used for the lookup; the response carries the stored name. Headers: `Content-Type` from the row, `Content-Length`, `Content-Disposition` (`inline` for `image/*` except SVG and for `application/pdf`, `attachment` for everything else, with an ASCII `filename` and a UTF-8 `filename*`), `X-Content-Type-Options: nosniff`, `Cache-Control: private, max-age=31536000, immutable`. The file is streamed in 64 KB chunks. No `Range` support yet. A browser may keep a cached copy after the attachment is deleted.
- MCP `list_attachments` uses the same domain function; an unseen or deleted page is `Not found`. There is no upload tool.

**Watch and inbox (ticket 04):** migration `0009_watch_notify.sql` adds two indexes and no table: `watches_page(page_id, user_id)` (the fan-out and the watcher count read it without touching the table) and the partial `notifications_unread_edit(user_id, page_id) WHERE kind = 'edit' AND read_at IS NULL` (collapsing an edit is one probe per recipient, however many unread lines the person has). Migration `0010_edit_count.sql` adds `edit_count` and `from_version`: the collapse UPDATE adds one to the count and keeps the first version, and notification JSON and MCP `list_notifications` carry both (`from_version` is the row's own version when it covers one save). Everything below answers `401` when not signed in; `/api/me/*` takes a session or a Bearer key, and only ever touches the caller's own rows.
- `PUT /api/spaces/{key}/pages/{id}/watch` and `DELETE` on the same path need the viewer role (no role, a deleted page or a page in another space is `404`) and are idempotent. Both answer `200 {watching: true|false}`.
- The page JSON (every `page` object) gains `watching` (bool) and `watchers: {count, you}`. Both come from one indexed query on `watches_page` (active, non-deactivated watchers, and whether the reader is one), so the page view budget is unaffected. `count` includes watchers who have since lost access to the space: it is a number, not a list.
- `GET /api/me/watches` answers `{pages: [{id, space_key, title, slug}]}`: your watched pages that you can still see (live page, live space, role or site admin), ordered by title ignoring case.
- A page save (web, MCP, a restore of an old version, link-a-mention) notifies every watcher except the actor with a `kind: "edit"` notification (the actor's own agent is the actor too, because a key acts as its owner). The save runs `INSERT ... SELECT` from `watches` joined to `users`, `pages`, `spaces` and the role rows (active user, live page and space, a role through a direct row, a live group or the site admin flag), plus one `UPDATE` that moves an existing unread `edit` of that page forward (`version`, `actor_id`, `actor_via`, `created_at`); the insert skips anyone the update just served. That is two statements however many watchers there are, inside the save's own transaction. After a person reads the line, the next save inserts a new one.
- `GET /api/me/notifications?unread_only=&cursor=&limit=` (limit 1 to 100, default 30; `422` outside that range or for a bad cursor `n1_<created_at>_<id>`) answers `{notifications: [{id, kind, page: {id, space_key, title, slug}, version, comment_id, actor: {username, display_name}, via, created_at, read_at}], next_cursor}`, newest first, only for live pages in live spaces you can see now (filtered in SQL). `via` is the key name when an agent did it, else `null`. `kind` is `edit`, `comment`, `reply` or `mention` (only `edit` is written until tickets 05 and 06).
- Each notification also carries `edit_count`, `from_version`, `others_count` and `snippet` (M3 inbox UI). `others_count` is, for an `edit` row, the number of distinct people other than the shown `actor` who saved a version from `from_version` to `version` of that page, computed in the inbox `SELECT` (0 for every other kind). `snippet` is, for `comment`, `reply` and comment `mention` rows, the first 140 characters of the comment's Markdown (trimmed, line breaks turned into spaces), and `null` for edits, page mentions and a deleted comment. The inbox UI reads "Rina Putri and 2 others edited Runbook 5 times" from `actor`, `others_count` and `edit_count`; the server does not send the parent comment author's name, so a reply to someone else's comment reads "commented on".
- `GET /api/me/notifications/count` answers `{unread}`: one indexed `COUNT` over `notifications_inbox` with the same visibility.
- `POST /api/me/notifications/read` (`{ids: [..]}` up to 500, or `{all: true}`; neither is `422`) answers `{count}`, the number of your unread rows that changed. An id that belongs to someone else, or does not exist, is ignored and counts 0, so it reveals nothing. `all` also clears lines that are hidden right now, so they do not come back unread when access returns.
- The "who gets what" rule lives in one domain function, `domain::notify::notify`, which maps an event to a `NoticeKind` and asks the store to write. `NoticeKind` is ordered (edit < comment < reply < mention) so tickets 05 and 06 add their events there and the precedence of section 11 stays in one place.
- Import by one user (ticket 08) calls the same page-create function: they auto-watch what they import and no notification is created.

**Save conflicts (ticket 21):** no extra endpoint: the `409` of the edit endpoint carries everything the conflict screen needs, so the client makes no second request and a viewer has no new way to read a page. Body: `{code: "conflict", message, current, page, theirs, yours, merged}`. `current` is still the bare version number. `page` is the page as it is now (the same JSON as a `200`: `version`, `title`, `markdown`, `updated_by`, `updated_via`, `updated_at`, `html`). `theirs` is the diff (section 9) from the version the editor started from (`base_version`) to the current one; if that version no longer exists it starts from empty text. `yours` is the diff from the current version to the text that was sent (normalised, as it would be saved). Built in `domain::pages::conflict_view` (editor role, like the save itself), after `update_page` returned `Error::Conflict`; the diff itself is `domain::diff`. The server writes nothing on a conflict. The web editor replaces its body with the conflict screen (DESIGN 5.8): **Keep my text** saves the text again with `base_version` set to `page.version`, which makes a new version on top of theirs (a third save in between gives a fresh conflict screen); **Take their version** (after "Drop your edits?") puts `page.markdown` and `page.title` into the editor and saves nothing; **Copy my text** copies the Markdown. `merged` is the text with both sets of changes from `domain::diff::merge3` (section 9), computed from the `base_version` text, the current text and the sent text, or `null` when they overlap or the base version no longer exists. With `merged` present the screen leads with **Keep both changes** (primary, "Your edits and theirs touch different parts of the page, so both can be kept."), which saves `merged` with `base_version` set to `page.version`; the other choices follow in the same order and **Keep my text** is no longer primary. A new conflict on that save shows the screen again. MCP `update_page` keeps the plain conflict error with `current`, except when a merge exists: then the error text is "Your change and the newer version touch different lines; call update_page again with base_version <current> and the text from read_page plus your change." (same `current` data; no new tool, and the server never saves the merge for an agent).

**History and diff (ticket 26):** `GET /api/spaces/{key}/pages/{id}/versions?cursor=&limit=` and `GET /api/spaces/{key}/pages/{id}/diff?from=&to=` need the viewer role (`404` for no role, deleted page, or a page in another space; `401` when unauthenticated). `GET .../versions` lists saved versions newest first with opaque cursor `v1_...` (default limit 50, max 100): `{versions: [{version, title, author, via, summary, created_at}], next_cursor}`. `GET .../diff` compares any two versions using `domain::diff`: `to` defaults to the page's current version when omitted; `from` defaults to `to - 1` when omitted (or `null` with empty base text when `to == 1`). Response: `{from: VersionMeta | null, to: VersionMeta, diff: {inline, lines}}`. Bad version parameters return `422 invalid` only after space visibility passes. Routes: `/s/{key}/p/{id}-{slug}/history` and `/s/{key}/p/{id}-{slug}/diff?from=&to=`.

**Restore a version (ticket 27):** `POST /api/spaces/{key}/pages/{id}/versions/{n}/restore` (no body) needs the editor role: no role, a page in another space, a deleted page or a version that does not exist is `404`; a viewer is `403` (section 8: a role that is too low is `403`, never `404`); `401` when unauthenticated. It is `update_page` with the text of version `n`, the current title, `base_version` = the current version (one transaction, so no `409`) and the summary "Restored from version N". Answers `200 {page}` with the new version number. When version `n` has the same text as the current version nothing is saved: it answers `200 {page, unchanged: true}` with the current version, and the web toast reads "Version N is already the current text. Nothing to do." Audit event `page.updated` as for any save. The web Diff screen restores its From version: editors and admins see "Restore version N" (N is the From version), a confirm dialog says "Restore saves the text of vN as a new version", then a toast "Restored v2 as v5" and the page opens. Viewers see no control.

**Wiki links, backlinks and On this page (ticket 24):** `GET /api/spaces/{key}/pages/{id}` (and `page` returned on create, update, move and conflict) also carries `headings` (`[{level, text, id}]` in document order, where `id` matches the comrak GFM anchor written in `html`) and `linked_from` (`[{id, space_key, title, slug}]`: live pages in live spaces visible to the caller that link to this page, filtered in SQL and ordered by title). Same-page anchor links (`[[#Heading]]`, `[[#^block]]`, with optional `|label`) resolve to `#heading` and `#%5Eblock` directly. Links to missing pages and links into spaces the reader cannot see both render as identical `<span class="wikilink wikilink-missing" ...>` elements with no existence leak.

**MCP write tools (ticket 11):** `create_page` and `update_page` return `{page_id, version, url}` (`url` is `TRIB_BASE_URL` + `/s/{key}/p/{id}-{slug}`); `move_page` returns `{ok: true}` and `position` defaults to last. They run the same domain functions as the JSON API as the key's owner, with the key's name as `via` and the announced client name in `actor_client`. A tool that takes a page id finds the space with `domain::pages::page_space_key`: no role, a deleted page or a page in a deleted space is the same "Not found" as a page that never existed; a viewer gets "Forbidden: your role in this space is viewer". A stale `base_version` is a tool failure (`isError: true`, see Errors above) whose text names the current version and whose `structuredContent` is `{current}`; nothing is saved. No tool deletes, purges, trashes or restores anything.

**API keys JSON (ticket 08):** `GET /api/me/tokens` answers `{tokens: [{id, name, created_at, last_used_at, client_last_seen}]}` (the caller's own live keys, newest first; revoked keys are gone from the list; never the secret or hash). `POST /api/me/tokens` (`{name}`) answers `201 {token, secret}`; the secret is `trib_` plus 64 hex characters from `getrandom` and appears only in this response, only its sha256 is stored. A name is trimmed, 1 to 60 characters, and unique among the caller's live keys ignoring case (a revoked key frees its name); otherwise `422` with one message. `DELETE /api/me/tokens/{id}` answers `200 {ok: true}`; someone else's key, a missing key and an already revoked key are all `404`. All three need a cookie session (a Bearer request is `403 session_required`); any signed-in user may use them. `last_used_at` is written by the first request with a key and then at most once every 60 seconds, so reads stay on the reader pool. `client_last_seen` is `null` until the MCP server (ticket 09) records the client name. Audit: `token.created` and `token.revoked` (target type `token`, target the key id, detail `{name}`, never the secret); `actor_via` is the key name when a key did it, else `web`. Everything an agent saves with a key records the key name as `via`: `pages.updated_via`, `page_versions.via` and `audit_events.actor_via`. The Profile screen has the API keys section (DESIGN 5.23): a table with Name ("Edits show via <name>"), Created, Last used, Client last seen and Revoke with an inline confirm, an empty state and **Connect an agent**, which today opens a create key dialog with the one-time secret reveal; ticket 12 replaces it with the Connect an agent page.

**Mentioned in (unlinked mentions, ticket 07):** `GET /api/spaces/{key}/pages/{id}` (and `page` returned on create, update, move, restore, link-mention and conflict) also carries `mentioned_in` (`[{id, space_key, title, slug}]`: up to 20 live pages in live spaces visible to the caller, ordered by title, whose body contains this page's title as a plain-text phrase outside `[[...]]` links, Markdown links, code spans/blocks, comments, and front matter, excluding the page itself and pages already in `page_links`). Candidates come from `pages_fts` using a quoted-word FTS5 phrase match on `body` filtered by visible spaces and `page_links` in SQL, then confirmed in Rust with a case-insensitive whole-word plain-text check. `POST /api/spaces/{key}/pages/{id}/link-mention` (`{target_id, base_version}`) requires the editor role on the mentioning page `{key}/{id}` (`403` for viewer, `404` when `{key}/{id}` or `target_id` is missing or in an invisible space), replaces the first plain mention of the target title with `[[Title]]` (or `[[Title|as written]]` when casing differs, and `[[space_key:Title...]]` when linking across spaces), saves through `update_page` with summary `"Linked to <Title>"`, and returns `200 {page}` or `409` on a stale `base_version`.

**Comments (ticket 03):** any user with at least the viewer role in a space can read and add comments on live pages (`404` when no role, deleted page or deleted space; `401` when unauthenticated).
- `GET /api/spaces/{key}/pages/{id}/comments` returns `{comments: [...]}` with top-level comments oldest first, each carrying `replies: [...]` oldest first (one level deep). A soft-deleted top-level comment with live replies remains in place as `{id, parent_id: null, author: null, via: null, html: null, markdown: null, created_at, edited_at: null, deleted: true, replies}`; deleted comments without live replies are omitted.
- `POST /api/spaces/{key}/pages/{id}/comments` (`{markdown, parent_id?}`) normalises Markdown, renders HTML with the page Markdown renderer (resolving `[[wiki links]]` as the caller), records `via` when an API key acts, auto-watches the page for the commenter (ticket 04), audits `comment.created`, and returns `201 {comment}`. Empty or whitespace-only `markdown` returns `400` (`bad_request`); bodies over 64 KB (65,536 bytes) return `413` (`payload_too_large`); replying to a reply or to a missing/foreign/deleted parent returns `422` (`invalid`).
- `PATCH /api/spaces/{key}/pages/{id}/comments/{cid}` (`{markdown}`) allows only the comment author (`403` `forbidden` for everyone else, including space admins, once space visibility passes), sets `edited_at`, audits `comment.updated`, and returns `200 {comment}` (same `400` / `413` validation).
- `DELETE /api/spaces/{key}/pages/{id}/comments/{cid}` allows the comment author or a space admin (`403` `forbidden` for others), soft-deletes the comment (`deleted_at`), audits `comment.deleted`, and returns `200 {ok: true}`.
- Comment JSON shape: `{id, parent_id, author: {id, username, display_name} | null, via, html, markdown, created_at, edited_at, deleted}` (plus `replies` on top-level items in `GET`).
- Comment search (migration `0008_comments_fts.sql`, `comments_fts` table): `GET /api/search` runs `search_with_comments`, returning `"comments": [{comment_id, page_id, space_key, page_title, slug, snippet}]` (live comments on live pages in live visible spaces only, filtered in SQL). Page search ranking and code paths are untouched; the comment query runs only for the first page (`offset` 0).

**Comment notifications (ticket 05):** `comments::create_comment` (JSON API and MCP `add_comment`) calls `notify::notify` with `Event::CommentAdded { page, comment, parent_author }` after storing the comment and auto-watching, in the same transaction; editing or deleting a comment notifies nobody.
- Watchers receive `kind: "comment"` and the parent comment's author receives `kind: "reply"` even if they do not watch the page. Each recipient gets at most one row per event with the greatest `NoticeKind` (`reply` > `comment`), never the actor (or their own agent), filtered in SQL to active users who still have a role in the live space (including group roles). Comment and reply rows never collapse; edit collapsing (`kind: "edit"`) stays unchanged.
- `FanOut` carries `direct: Vec<(UserId, NoticeKind)>` so ticket 06 can pass `@mention` recipients (`NoticeKind::Mention`) through the same `fan_out` port method. Inbox JSON includes `kind`, `comment_id`, `version: null`, and `via`; MCP `list_notifications` links to `#comment-<id>`.

**Mentions (ticket 06):** server-side parsing, rendering, notifications, people lookup and warnings.
- Parsing and rendering (`src/domain/markdown/mentions.rs`, `render_with_mentions`): `@username` (2 to 32 ASCII letters, digits or dashes, matched case-insensitively) preceded and followed by start/end of text or a non-word character, outside code, front matter, `$$`/`%%` blocks, wiki links, images and link URLs. Candidate usernames in a body are resolved in one `IN` query (`users_by_names` on read/render, `space_mention_targets` on save). Existing users (including deactivated) render as `<span class="mention" data-username="NAME">@NAME</span>`; unknown names stay plain text.
- People lookup: `GET /api/spaces/{key}/people?q=&limit=` (viewer role via session or Bearer; no role or deleted space `404`; `q` matches `username` or `display_name` prefix ignoring case; `limit` 1 to 20, default 8) returns `{people: [{username, display_name, can_see}]}` for active users only, ordered with `can_see: true` first then `username`. `can_see` lets the editor warn before saving.
- Save responses: `POST /api/spaces/{key}/pages`, `PUT /api/spaces/{key}/pages/{id}`, `POST /api/spaces/{key}/pages/{id}/versions/{n}/restore`, `POST /api/spaces/{key}/pages/{id}/link-mention`, and `POST /api/spaces/{key}/pages/{id}/comments` add top-level `mentions_without_access: [username]` (existing mentioned users who cannot see the space, in document order). MCP `create_page`, `update_page` and `add_comment` return the same `mentions_without_access` list so an agent learns nobody was notified for them.
- Unknown mentions (polish round, review3 r8): `POST /api/spaces/{key}/pages/{id}/comments` and MCP `add_comment` also return `unknown_mentions: [username]`, the `@names` in the comment that nobody has, in document order. The comment still posts. MCP adds `note` ("Nobody is called @nosuchperson. Call list_people to find the right username.") only when the list is not empty. `notify::resolve_mentions` decides who is unknown; the handlers only shape the output. Page saves are unchanged.
- Notifications: `Event::PageSaved` passes newly mentioned active users with space access (present in the new body and absent from the previous version's body; all mentions on create) in `FanOut.direct` with `NoticeKind::Mention`; `Event::CommentAdded` passes all mentioned active users with space access. Restores, `link_mention` saves and `trib import obsidian` (which creates pages through `create_page`) follow the same rule. The actor (or their own agent) is never notified; deactivated users and people without space access get no notification; `Mention > Reply > Comment > Edit` gives each recipient at most one row per event.

## 17. Tickets (M4)

Owner decision, 2026-12-20: Tributary gets a ticketing system in the spirit of Jira and Taiga, with the full scope below. Design choice: **a ticket is a page with work fields.** It reuses comments, @mentions, version history, diffs, restore, attachments, watching, search, backlinks and the MCP page tools, and specs and tickets link with `[[ENG-42]]`.

### 17.1 Model

- **Tickets per space.** A space admin turns tickets on in space settings. The space then gets a **prefix** (uppercase, `[A-Z][A-Z0-9]{1,9}`, default the space key in capitals without dashes) and a counter. The prefix can change only while the space has no tickets; after that it is fixed like the space key. Keys are never reused, even after a ticket is purged.
- **A ticket is a page** (`pages.kind = 'ticket'`). Its title and body are versioned like any page. Ticket pages are left out of the page tree, the tree cache and the unique title rule (two tickets may share a title); they appear in search, recent changes, the quick switcher, backlinks and the inbox like pages.
- **Fields** (on `tickets`, not in the body): `number` (the key's digits), `type`, `status`, `assignee`, `reporter` (the creator), `priority`, `labels`, `due` (a date), `points` (story points, a non-negative number with at most one decimal), `sprint`, `epic`, and the space's **custom fields**. Field changes do **not** create page versions; each one is a `ticket_events` row, so history shows both.
- **Types:** `task`, `story`, `bug`, `epic`, `subtask`. A sub-task's page parent is its parent ticket (`pages.parent_id`), which must be a non-sub-task ticket in the same space. An epic cannot have an epic. Any non-epic ticket may name one epic in the same space.
- **Statuses** are per space and ordered. Each has a name and a category (`todo`, `in_progress`, `done`). New spaces get To do (todo), In progress (in_progress), In review (in_progress), Done (done). A status can be deleted only by moving its tickets to another status. A space needs at least one status in `todo` and one in `done`. Entering a `done` status sets `resolved_at`; leaving one clears it.
- **Priorities:** `lowest`, `low`, `medium` (default), `high`, `highest`.
- **Board order:** `rank` (a REAL). A move between two cards takes the midpoint; when the gap falls below 1e-9 the column is renumbered in one statement. New tickets go to the bottom of their column.
- **Custom fields** per space (at most 20): `text`, `number`, `date`, `select` (options list), `user`. A space admin adds, renames, reorders and deletes them; deleting a field deletes its values after a confirm.
- **Sprints** per space: `name`, `goal`, `starts_on`, `ends_on` (dates), `state` (`planned`, `active`, `closed`). Starting a sprint needs dates and no other active sprint in the space. Closing one moves its unfinished tickets (status not in `done`) to the backlog or to a planned sprint, the closer's choice. A ticket is in at most one sprint; the **backlog** is open tickets with no sprint.
- **Burndown** for a sprint: from its start to its end, one point per day, remaining = the points of the sprint's tickets whose status is not `done`, rebuilt from `ticket_events` (points, status and sprint changes). A sprint whose tickets carry no points burns down by ticket count instead, and says so. An ideal line runs from the start total to zero.
- **Epic progress:** done child tickets over all child tickets, by count and by points.

### 17.2 Schema (migration `0011_tickets.sql`)

```sql
ALTER TABLE spaces ADD COLUMN tickets_enabled INTEGER NOT NULL DEFAULT 0;
ALTER TABLE spaces ADD COLUMN ticket_prefix TEXT;            -- unique among spaces when set
ALTER TABLE spaces ADD COLUMN next_ticket INTEGER NOT NULL DEFAULT 1;
CREATE UNIQUE INDEX spaces_ticket_prefix ON spaces(ticket_prefix) WHERE ticket_prefix IS NOT NULL;

ALTER TABLE pages ADD COLUMN kind TEXT NOT NULL DEFAULT 'page' CHECK (kind IN ('page','ticket'));
DROP INDEX pages_title;
CREATE UNIQUE INDEX pages_title ON pages(space_id, title) WHERE deleted_at IS NULL AND kind = 'page';
-- pages_tree gains kind so the tree query stays covered

CREATE TABLE ticket_statuses (
  id INTEGER PRIMARY KEY,
  space_id INTEGER NOT NULL REFERENCES spaces(id),
  name TEXT NOT NULL,
  category TEXT NOT NULL CHECK (category IN ('todo','in_progress','done')),
  position INTEGER NOT NULL
);
CREATE UNIQUE INDEX ticket_statuses_name ON ticket_statuses(space_id, name COLLATE NOCASE);

CREATE TABLE sprints (
  id INTEGER PRIMARY KEY,
  space_id INTEGER NOT NULL REFERENCES spaces(id),
  name TEXT NOT NULL,
  goal TEXT NOT NULL DEFAULT '',
  starts_on TEXT,                          -- YYYY-MM-DD
  ends_on TEXT,
  state TEXT NOT NULL DEFAULT 'planned' CHECK (state IN ('planned','active','closed')),
  closed_at INTEGER
);
CREATE UNIQUE INDEX sprints_active ON sprints(space_id) WHERE state = 'active';

CREATE TABLE tickets (
  page_id INTEGER PRIMARY KEY REFERENCES pages(id),
  space_id INTEGER NOT NULL REFERENCES spaces(id),
  number INTEGER NOT NULL,
  type TEXT NOT NULL CHECK (type IN ('task','story','bug','epic','subtask')),
  status_id INTEGER NOT NULL REFERENCES ticket_statuses(id),
  assignee_id INTEGER REFERENCES users(id),
  priority TEXT NOT NULL DEFAULT 'medium' CHECK (priority IN ('lowest','low','medium','high','highest')),
  due TEXT,                                -- YYYY-MM-DD
  points REAL,
  sprint_id INTEGER REFERENCES sprints(id),
  epic_id INTEGER REFERENCES tickets(page_id),
  rank REAL NOT NULL,
  resolved_at INTEGER,
  external_key TEXT                        -- the Jira or Taiga key an import came from
);
CREATE UNIQUE INDEX tickets_key ON tickets(space_id, number);
CREATE INDEX tickets_board ON tickets(space_id, status_id, rank);
CREATE INDEX tickets_assignee ON tickets(assignee_id, resolved_at);
CREATE INDEX tickets_sprint ON tickets(sprint_id);
CREATE INDEX tickets_epic ON tickets(epic_id);

CREATE TABLE ticket_labels (
  page_id INTEGER NOT NULL REFERENCES tickets(page_id),
  label TEXT NOT NULL,                     -- 1 to 40 chars, no spaces, stored lower case
  PRIMARY KEY (page_id, label)
) WITHOUT ROWID;
CREATE INDEX ticket_labels_label ON ticket_labels(label, page_id);

CREATE TABLE ticket_fields (
  id INTEGER PRIMARY KEY,
  space_id INTEGER NOT NULL REFERENCES spaces(id),
  name TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('text','number','date','select','user')),
  options TEXT NOT NULL DEFAULT '[]',      -- JSON array of strings, for select
  position INTEGER NOT NULL
);
CREATE TABLE ticket_field_values (
  page_id INTEGER NOT NULL REFERENCES tickets(page_id),
  field_id INTEGER NOT NULL REFERENCES ticket_fields(id),
  value TEXT NOT NULL,
  PRIMARY KEY (page_id, field_id)
) WITHOUT ROWID;

CREATE TABLE ticket_events (               -- append-only field history
  id INTEGER PRIMARY KEY,
  page_id INTEGER NOT NULL REFERENCES tickets(page_id),
  at INTEGER NOT NULL,
  actor_id INTEGER REFERENCES users(id),
  actor_via TEXT,
  field TEXT NOT NULL,                     -- 'status', 'assignee', 'points', 'sprint', ... or 'field:<id>'
  old TEXT,
  new TEXT
);
CREATE INDEX ticket_events_page ON ticket_events(page_id, at);
```

The `notifications.kind` check gains `assigned` and `status` (a table rebuild in the same migration).

### 17.3 Permissions

| Action | Viewer | Editor | Admin |
|---|---|---|---|
| See tickets, board, backlog, sprints, burndown | yes | yes | yes |
| Create tickets, edit fields and text, move on the board, comment | | yes | yes |
| Create, edit, start and close sprints | | yes | yes |
| Delete a ticket (to the trash, as a page) | | yes | yes |
| Turn tickets on, set the prefix, manage statuses and custom fields | | | yes |

A ticket screen has **Watch / Unwatch** and **Move to trash**, like a page. They call the page routes with the ticket's page id (`PUT` / `DELETE /api/spaces/{key}/pages/{id}/watch`, `DELETE /api/spaces/{key}/pages/{id}`), so the page permissions apply: any reader watches, an editor trashes, only a space admin lists the trash and restores (Space settings, Trash and restore, where a trashed ticket shows its key: the trash JSON has `key`, `null` for a page). Trashing asks first and then returns to the ticket list. Sub-tasks are children of their parent and go to the trash with it. MCP has no delete, by design.

The checks live in `domain::tickets` and go through `get_space` and `require_role` like pages. Ticket settings, status and custom field changes are audited (`tickets.enabled`, `tickets.prefix_set`, `ticket_status.created/updated/deleted`, `ticket_field.created/updated/deleted`, `sprint.started/closed`). Field changes on single tickets go to `ticket_events`, not the audit log.

### 17.4 Notifications

- The assignee and the reporter watch the ticket automatically (they can unwatch).
- Being assigned (by someone else or their agent) sends `kind: "assigned"` to the new assignee.
- A status change sends `kind: "status"` to watchers, collapsed per ticket while unread like edits.
- Text edits, comments and mentions on tickets notify exactly as on pages (§11).

### 17.5 JSON API

- `GET` / `PUT /api/spaces/{key}/tickets/settings`: `{enabled, prefix}`.
- `GET` / `POST /api/spaces/{key}/ticket-statuses`, `PATCH` / `DELETE .../{id}` (`DELETE` takes `?move_to=<id>`), `POST .../order` (`{ids}`).
- `GET` / `POST /api/spaces/{key}/ticket-fields` (`{name, kind, options?}`), `PATCH .../{id}` (`{name?, options?}`), `DELETE .../{id}?confirm=true`, `POST .../order` (`{ids}`).
- `GET /api/spaces/{key}/tickets?status=&category=&assignee=&type=&label=&priority=&sprint=&epic=&parent=&q=&sort=&order=&limit=&cursor=`: `assignee=me` and `assignee=none`, `sprint=active` and `sprint=backlog`, `epic=<key>` and `epic=none` (tickets in no epic), `category=open` (not done), `field:<id>=<value>` (one per custom field, all must match). Sorts: `rank` (default), `key`, `updated`, `priority`, `due`, `points`.
- **List rows** (`tickets` of that route and of `/api/tickets/mine`): `{id, key, number, space_key, title, slug, type, status: {id, name, category}, assignee, priority, labels, due, points, sprint, epic_id, epic_key, parent_id, rank, resolved_at, updated_at, fields, progress?}`. `epic_key` is the key of the epic (`null` when none). `fields` is `[{id, name, kind, value}]` for the custom fields that are set, in field order, the same shape as the ticket JSON (a number as a JSON number); it is `[]` on `/api/tickets/mine`, whose rows come from many spaces. `progress` is on epic rows only (other rows have no `progress` key): `{done, total, done_points, total_points}` over the epic's live child tickets (`epic_id` = the epic; trashed ones are not counted; `done` is a status of category done; a child without points adds 0). An epic with no children is `0 / 0`. The store fills `fields` and `progress` for the whole page with one query each, never one per row; this removes the reads the list and Epics screens made per ticket and per epic. The MCP `list_tickets` rows gain `epic_key` only.
- `POST /api/spaces/{key}/tickets`: `{title, markdown?, type?, status_id?, assignee?, priority?, labels?, due?, points?, sprint_id?, epic?, parent?, fields?}`. `assignee`, `epic` and `parent` take a username or a key (`ENG-12`).
- `GET /api/spaces/{key}/tickets/{number}`: the page JSON plus `ticket: {key, number, type, status, assignee, reporter, priority, labels, due, points, sprint, epic, parent, subtasks, fields, resolved_at, external_key}` and `events`.
- `PATCH /api/spaces/{key}/tickets/{number}`: any field above; each changed field writes one event. Text and title still save through `PUT /api/spaces/{key}/pages/{id}` with `base_version`.
- `POST /api/spaces/{key}/tickets/{number}/move`: `{status_id, before?, after?}` (keys of the neighbouring cards; `after` is the card that ends up above, `before` the one below).
- `GET /api/tickets/mine?category=open`: tickets assigned to you across your spaces.
- `GET` / `POST /api/spaces/{key}/sprints`, `PATCH .../{id}`, `POST .../{id}/start`, `POST .../{id}/close` (`{move_to: "backlog" | <sprint id>}`), `GET .../{id}/burndown[?today=YYYY-MM-DD]` (`{unit, days: [{date, remaining}], ideal: [{date, remaining}], total}`; `today` is the asker's own calendar day, see Burndown below).
- `[[ENG-42]]` resolves to the ticket in any space the reader can see; search for a key opens that ticket first.

### 17.6 MCP tools

Built in M4 ticket 02: `create_ticket`, `update_ticket`, `list_tickets` and `read_page` with `ticket` (the table in §12 has their exact inputs). `list_sprints` and the `sprint` and `fields` inputs came with M4 tickets 07 and 09. A ticket's fields come back as `{key, type, status, category, assignee, reporter, priority, labels, due, points, sprint, epic, parent, subtasks, resolved_at, fields}` with usernames, keys and the sprint name; `fields` is `[{name, kind, value}]` for every custom field of the space.

| Tool | What it does |
|---|---|
| `create_ticket` | `space_key, title, markdown?, type?, status?, assignee?, priority?, labels?, due?, points?, sprint?, epic?, parent?, fields?`; status and sprint by name; returns the key and URL |
| `update_ticket` | `ticket` (key), then any field; `status` by name moves the card to the bottom of that column |
| `list_tickets` | the filters of the list API, with `assignee: "me"` meaning the key's owner; compact rows |
| `list_sprints` | sprints of a space with dates, state and totals |

`read_page` takes `ticket: "ENG-42"` as well as `page_id`, and returns the ticket fields with the page. Text edits use `update_page` and `edit_section`. Agents act as their key's owner, and every change carries the key mark.

### 17.6a Built in M4 ticket 02 (refinements)

- **Reporter** is `pages.created_by`; there is no reporter column, so it cannot be changed.
- **Settings.** `PUT .../tickets/settings` takes `{enabled?, prefix?}`; a prefix is upper-cased before it is checked. The first time tickets are turned on the space gets the default statuses and a prefix from its key (dashes removed and upper-cased; kept whole when it has at most 4 characters, otherwise cut to the first 3, so `engineering` gives `ENG` and `trib` stays `TRIB`; `S` put in front of a leading digit; padded to two characters with `X`; then `2`, `3` ... added if another space has it). Spaces that already have a prefix keep it. Turning tickets off keeps every ticket and reads still work; creating and editing say "Tickets are turned off in this space."
- **Types.** Changing a ticket to `epic` clears its epic; leaving `subtask` clears its page parent; a ticket with sub-tasks or epic children cannot change type. Labels with spaces or longer than 40 characters are refused, not rewritten; they are lower-cased and de-duplicated.
- **Paging.** The list cursor is `t1_<offset>`, not a keyset: a list that changes while you page can repeat or skip a row.
- **Notifications.** `assigned` goes only to the new assignee (never as a watcher row) and `status` goes to watchers, collapsed per ticket while unread.
- **Keys.** `[[ENG-42]]` (any letter case) resolves to the ticket before a page of that title, only without a `space:` prefix and only in a space the reader can see; the link is a backlink on the ticket. A search whose whole query is a key puts that ticket first (on the first page), and the quick switcher does the same.
- **Page route.** `GET /api/spaces/{key}/pages/{id}` for a ticket page (`page.kind` is `"ticket"`) also returns `ticket`: the same fields object as the ticket route, so the page view can send the reader to `/s/{key}/t/{number}` (built in M4 ticket 04; plain pages have no `ticket` key).
- **Not yet built:** the epics and custom field screens (the board, backlog and sprint report are built: FRONTEND.md §11).

### 17.6b Built in M4 tickets 05, 07 and 09 (backend refinements)

- **Move.** `after` is the card that ends up directly above the moved card, `before` the card directly below it; both are keys of tickets of this space that sit in the target column and are not the moved card itself, else 422. With only `after` the card goes right below it, with only `before` right above it (the top of the column when `before` is the first card), with neither to the bottom. The rank is the midpoint of the two neighbours; when they are closer than 1e-9 the column is renumbered 1024, 2048, ... in one statement and the midpoint is taken again. Giving the neighbours in the wrong order is a 422. A move to another column writes the `status` event, sets or clears `resolved_at` and sends the `status` notice exactly like PATCH; a move inside a column writes no event and no notice.
- **Sprints.** Names are unique in a space, ignoring case, and a sprint lasts at most 366 days. Dates are optional until the sprint starts; an active sprint cannot lose a date and a closed sprint cannot change. Only a planned sprint starts and only the active one closes. `move_to` of a close is `"backlog"` or the id (a number or numeric text) of a planned sprint of the space. A ticket's `sprint_id` (create and PATCH, `null` clears) must name a planned or active sprint of the space; a ticket already in a closed sprint may keep it. Every sprint change of a ticket writes a `sprint` event holding sprint names, and so does the unfinished-ticket move of a close. Renaming a sprint or a status rewrites the old name inside the `sprint` and `status` events of the space's tickets, so the history reads with one name. The list filter `sprint=` takes an id, a name, `active` or `backlog`. Starting and closing are audited as `sprint.started` and `sprint.closed`; creating and editing are not. Sprint JSON: `{id, name, goal, starts_on, ends_on, state, closed_at, totals: {tickets, done_tickets, points, done_points}}` (totals count live tickets). The ticket JSON keeps `sprint` as the id and adds `sprint_name`.
- **Burndown.** One point per day from `starts_on` to the earlier of the end date, today and the day the sprint closed ("today" is the server's UTC date, or the `today` query parameter when the web client sends the browser's local date: it must be within one day of the server's UTC date, otherwise the route answers 400 with "today must be within one day of the server's date, <date>.", and a value that is not a date answers 400 too; the day `today` names is read as of now even when that UTC day has ended, so a team west of UTC sees its current state; the MCP tools send no `today`); `remaining` is the state at the end of that day (UTC), rebuilt from `ticket_events` (`sprint`, `status` and `points`; before a ticket's first event of a field the old value of that event counts, and a ticket counts only after its page exists). Scope added or points changed on the start day belong to the starting scope: `total` is the remaining at the end of the start day, and the ideal line runs from it to 0 over every day of the sprint. `unit` is `points` when any ticket of the sprint ever had points above 0, else `count`. A closed sprint is read as it stood the second before it closed, so the unfinished tickets that moved out at the close still show. A sprint without both dates has no burndown (422). Status names are matched to categories by their current names (a deleted status counts as not done).
- **Custom fields.** Only space admins define fields; names are unique in a space, ignoring case, and the kind never changes. A `select` has 1 to 50 distinct options of at most 60 characters and an option that tickets still use cannot be removed. Values are stored in one canonical form and an empty text clears the value: text (at most 500 characters), number (finite, `3.50` is stored as `3.5`), date (`YYYY-MM-DD`), select (the option, matched ignoring case), user (the username of an active person who can see the space, `me` allowed). The JSON API keys `fields` by field id and the MCP tools by field name; `null` clears. The ticket JSON `fields` lists every field of the space in order as `{id, name, kind, value}` (a number as a JSON number). Creating a ticket writes no events; each later change writes `field:<id>` with the old and new text. Deleting a field needs `?confirm=true`, deletes every value (the old `field:<id>` events stay) and returns `{ok, values_removed}`; it is audited as `ticket_field.deleted`, with `created` and `updated` (rename, options, order) beside it. The list filter `field:<id>=value` matches the stored form (a select ignoring case) and every such filter must match.
- **Migrations.** The tables `sprints`, `ticket_fields` and `ticket_field_values` from migration 0011 are enough; no migration was added.

### 17.6c Built after M4 ticket 11 (list rows and the ticket load test)

- **List rows** carry `fields`, `epic_key` and (epics) `progress` as in §17.5, and `epic=none` filters to tickets in no epic. The UI no longer reads each ticket for a custom column or each epic's children for its progress. The board and the list have an Epic filter (`epic=KEY` or `epic=none` in the address and the request).
- **Migration 0012** adds `ticket_statuses(space_id, position)`. The list of one space in rank order (the default, and the board's) starts from that space's statuses and orders by `st.position, st.id, t.rank`, so SQLite reads `tickets_board` in order and stops at the limit. Before, it joined and sorted every ticket of the space on each request, and even a one-row list cost 15 ms with 5,000 tickets. Keep the `st.id` term: without it SQLite sorts the first column in full (5 ms for 1,700 tickets).
- **Load test.** `scripts/loadtest.py <bin> <dir> <pages> <levels> <seconds> --tickets N` turns tickets on in "eng", creates N tickets through the API (all default statuses, about half with points, about 1 in 7 in one active sprint, about 1 in 3 under one of 20 epics), then times at 10 users the list (`GET .../tickets?limit=50`) and the board load (the active-sprint pages of 200, one after the other; printed as the whole load and per page request). It also prints two reference requests (a cached tree and a list of one row) so a busy machine shows. `LOADTEST_TICKET_USERS` changes the 10. With `--check` a p95 over 50 ms for the list or for a board page request fails the run (`--allow tickets-list` and `--allow tickets-board` skip one). Numbers, 2026-12-20, Windows 8-core laptop at 43 to 90% load from other work, release build, 5,000 tickets (711 in the active sprint, so the board is 4 requests): one user: list p50 11.5 / p95 16.4 ms (a one-row list 5.0 ms, a cached tree 3.0 ms), board page p50 23.1 / p95 47.3 ms, whole board p50 103 / p95 150 ms. Ten users: list p50 96.8 / p95 158 ms, board page 96.7 / 158 ms, whole board p50 399 / p95 519 ms, peak RSS 51.8 MB, no errors; in the same run the cached tree took p50 48.9 / p95 113 ms, so the machine alone is over the 50 ms line and the ten-user budget is not shown met. Rerun on a quiet machine.

### 17.6d Ticket links (growth round, owner decision 2026-12-25)

- **Kinds.** `blocks` (the other ticket reads "is blocked by"), `relates` ("relates to" on both sides) and `duplicates` ("is duplicated by" on the other). A link is `from` `kind` `to`: "ENG-1 blocks ENG-2" is `from` ENG-1, `to` ENG-2. Both tickets must be live tickets of the **same space** (cross-space links are out of scope: a key of another space answers "There is no such ticket in this space. A link joins two tickets of one space; check the key."). No self links. A pair can carry each kind once, and the reverse of an existing link of the same kind is refused with the key and a hint ("ENG-2 already blocks ENG-1. Remove that link first if you meant it the other way round."); a `relates` link therefore exists once per pair, whichever side made it.
- **Schema (migration `0014_ticket_links_filters.sql`).** `ticket_links(id, from_ticket, to_ticket, kind, created_by, created_at)`, both ends `tickets(page_id)`, `unique(from_ticket, to_ticket, kind)`, a check against self links, and an index on `to_ticket`. Purging a ticket from the trash deletes its links.
- **Permissions.** Viewers see links; editors and admins add and remove them (the editor role in the tickets' space, tickets turned on). The checks live in `domain::tickets` (`link_tickets`, `unlink_tickets`), so the JSON API and the MCP tools share them.
- **History.** Adding or removing a link writes one `link` event on each ticket (`new` or `old` is the phrase with the other key: "blocks ENG-2" on ENG-1, "is blocked by ENG-1" on ENG-2), with the key mark for agents. The activity list shows them like other field changes.
- **Trash.** A link to a ticket in the trash is hidden from the other ticket, from `links` and from `blocked_by`; restoring the ticket brings it back.
- **Ticket JSON.** The `ticket` object (ticket route and page route) gains `links: [{kind, direction, phrase, ticket: {id, key, title, type, status}}]`, oldest first. `direction` is `out` when this ticket is the `from` side, `in` otherwise; `phrase` is the words to show.
- **List rows** gain `blocked_by`: the keys of live tickets that block the row (`blocks` links into it) and are not in a `done` status, `[]` otherwise. A row that is itself done always has `[]`. It comes with the same list query (one more query per page, never one per row), so the board, the backlog and the list read it from the rows they already load. The MCP `list_tickets` rows do not carry it; `read_page` does carry `links`.
- **Routes.** `POST /api/spaces/{key}/tickets/{number}/links` with `{kind, to}` (this ticket links to `to`) or `{kind, from}` (`from` links to this ticket), exactly one of the two; answers 201 with `{links}` for this ticket. `DELETE .../links?kind=&to=` or `?kind=&from=` removes one (a `relates` link in either order) and answers `{links}`. A missing link is a 400 that names it.
- **MCP.** `link_tickets {from, to, kind}` and `unlink_tickets {from, to, kind}` (keys; to say "is blocked by", swap `from` and `to`), both return `{links}` of `from`. `link_tickets` for a link that already exists is a success, not an error: nothing is written and the result adds `message` ("ENG-1 already blocks ENG-2. Nothing changed."), so an agent that retries sees no failure; the web route still answers `400` with the same words, and the reverse of an existing link is still refused. `read_page` of a ticket, `create_ticket` and `update_ticket` return `ticket.links: [{relation, ticket, title, status, category}]` where `relation` is the phrase read from this ticket. Errors say what to do next (the kind list, "swap from and to", "check the key", "read the ticket to see its links").
- **Screens.** The ticket screen has a **Links** section; board cards and list rows show a **Blocked** marker. See DESIGN §5.25 (Links and Blocked).

### 17.6e Bulk edit of tickets (growth round, owner decision 2026-12-25)

- **What.** One change to up to **100** tickets of one space at once: **status**, **assignee**, **sprint**, **priority**, or **move to trash**. It is for the ticket list; the board and the backlog keep their own drag and menus.
- **Route.** `POST /api/spaces/{key}/tickets/bulk` with `{numbers: [1, 2, ...], set: {status_id?, assignee?, sprint_id?, priority?}}` or `{numbers, trash: true}` (not both). `set` takes the same values as a single edit (`assignee` and `sprint_id` accept `null` to clear). Answers `{ok, count, numbers}`. No numbers, more than 100, nothing to change, or a key outside those four is refused with what to do.
- **Undo keeps rank.** With a status change the body may also carry `ranks`, a map of ticket number to rank (`{numbers: [3], set: {status_id: 1}, ranks: {"3": 2048}}`). A ticket that changes status goes to that rank in its new column; one without a rank goes to the bottom, as before. `ranks` with any other field, or with `trash`, is refused. Ranks need not be unique (ties list by page id). Undo of a bulk status change sends each ticket the rank its row had before the change.
- **Same path as a single edit.** `domain::tickets::bulk_update` applies each change through `update_ticket` (trash through `pages::delete_page`), so the rules, the `ticket_events` rows (one per ticket and field, with the key mark for agents), the status and assignment notices, and the sprint rules are exactly those of editing one ticket. A ticket that already has the value is left alone and writes nothing. Repeated numbers count once. Editors and admins only (the editor role of the space); permission is checked in the domain function.
- **All or nothing.** The route is one transaction. The first refusal (a missing ticket, a status the space does not have, a sprint that is closed, a ticket that may not take the change) rolls everything back and the answer names it: "ENG-9: <reason> Nothing was changed."
- **Trash.** A ticket in the trash with its parent is skipped; a ticket and its sub-task in one batch is fine. Restoring goes through the trash as always.
- **Screen.** See DESIGN §5.25 (Bulk edit). The screen's Undo sends the earlier value of each ticket back with the same route, one call per distinct earlier value (so an undo of mixed earlier values is several transactions, not one).

### 17.6f Saved filters (growth round, owner decision 2026-12-25)

- **What.** A person saves the ticket list's current filters and sort under a name and opens them later. **Personal only**: nobody else sees or opens them, admins included. One list per person per space.
- **Schema (migration `0014`).** `saved_filters(id, user_id, space_id, name, query, created_at)`; a unique index on `(user_id, space_id, name COLLATE NOCASE)`. `query` is the list's address query without the `?` (`type=bug&assignee=me`; empty is the default list). Up to **50** per person per space.
- **Rules.** A name is 1 to 60 characters after trimming and unique for that person in that space, ignoring case ("You already have a saved filter with this name."); a query is at most 1,000 characters (a leading `?` is dropped) and is stored as given: the list reads it like any address, so a key it does not know is ignored. The 51st is refused ("You have 50 saved filters in this space. Delete one before saving another."). Anyone who can see the space (viewer and above) can save; another person's id, or one that does not exist, is a 404.
- **Routes.** `GET /api/spaces/{key}/filters` answers `{filters: [{id, name, query, created_at}]}` by name; `POST` with `{name, query}` answers 201 `{filter}`; `PATCH /api/spaces/{key}/filters/{id}` with `{name}` renames (the query stays) and answers `{filter}`; `DELETE` answers `{ok: true}`. The checks live in `domain::tickets` (`list_filters`, `save_filter`, `rename_filter`, `delete_filter`).
- **Screen.** Save filter and Saved filters sit in the ticket list's filter row (DESIGN §5.25). Opening one puts its query in the list's address. There is no MCP tool: a filter is a screen convenience, and agents pass the filters to `list_tickets` themselves.

### 17.7 Imports (CLI, files only, no network)

- `trib import jira <export.csv> --space <key> [--as <username>] [--users <map.csv>] [--dry-run]`: Jira's "Export CSV (all fields)". Columns by header: Summary, Issue key, Issue Type, Status, Status Category, Priority, Assignee, Reporter, Created, Resolved, Due date, Description, Labels, Sprint, Story Points or Story point estimate, Parent, Epic Link, Comment, Attachment, and custom fields (`Custom field (Name)`). Repeated columns (Labels, Sprint, Comment, Attachment) are all read.
- `trib import taiga <project-export.json> --space <key> [--as <username>] [--users <map.csv>] [--dry-run]`: Taiga's project export. Epics become epics, user stories stories, tasks sub-tasks of their story, issues bugs, milestones sprints, the story's total points its points, tags labels, custom attributes custom fields, attachments (inline in the export) attachments, and comments comments.
- Both: tickets are turned on for the space if needed; statuses are created by name with their category (Jira's Status Category; Taiga's `is_closed`); users match by username, then email, then display name, then `--users` (`source,username` rows); unmatched people become the `--as` user with "Originally by <name>" in the text. Original keys go to `external_key` (shown in the ticket JSON; searching by it is not built), and `[[PROJ-123]]` or `#123` references are rewritten to the new keys. Jira wiki markup becomes Markdown for headings, emphasis, lists, code, quotes, links and tables; anything else stays as text. Jira attachments are URLs in the CSV, so they become links, not files. Writes go through the same domain functions as the API with `via` "Jira import" or "Taiga import". Safe to rerun: tickets whose `external_key` already exists are skipped. `--dry-run` prints the report without writing.

### 17.7a Built in M4 tickets 10 and 11 (refinements)

- **Who runs it.** The space must exist. Turning tickets on and creating statuses, custom fields and sprints need the space admin role, so `--as` must be a space admin (the default, the oldest active site admin, is). The whole import is one transaction: an error rolls everything back. Importing writes through `domain::tickets`, `pages`, `comments` and `attachments`; `NewTicket.external_key` is set only by the importers.
- **People.** A name matches when exactly one active user has it (two users with one display name are no match until `--users` settles it). A matched user with the editor role or above is the author of their tickets and comments; a matched viewer, or no match, means the importer writes the text with an "Originally by <name>." line (comments add the date). An assignee who can see the space is assigned (the usual assignment notice goes out); anyone else leaves the assignee empty and the text gets "Was assigned to <name>.". The report lists matched, unmatched and viewer-only names.
- **Order and links.** Tickets are created epics first, then everything else, then sub-tasks, in file order inside each group, so new numbers follow that order. A sub-task whose parent is not in the file (or is itself a sub-task) becomes a task with a report note; a link to something that is not an epic is dropped with a note. In Jira, a parent that is an epic becomes the epic link, and an id in Parent or Epic Link is looked up in "Issue id". A comment author given as an account id gets the name from the Assignee Id or Reporter Id column when the file has one.
- **Statuses, sprints, fields.** A status that exists (ignoring case) is reused. Jira without a Status Category column takes the category from the words in the name (done, closed, resolved, complete; progress, review). A ticket that went through several Jira sprints sits in the last one. A sprint is created planned, or closed when the source says so (Taiga `closed`) or every ticket in it is done (Jira) and it has dates (Jira: from its tickets' created and resolved days); a sprint that cannot be closed is created planned with a note; closing moves unfinished tickets to the backlog. Sprints are never active, a ticket is never put in an existing closed sprint, and a span over 366 days is cut. Custom fields over the space limit of 20, or whose name is taken by a field of another kind, are left out with a note; Jira columns for story points, epic link and name, rank, sprint and parent link are not custom fields. A Jira custom field is a number only when every value is a number.
- **Text.** Titles are cut at 200 characters, labels at 40 (spaces become `-`, at most 20), comments at 64 KB. Key rewriting runs on the text and the comments after every ticket exists; it leaves a key after a letter, digit, `-` or `/` (web addresses) alone, rewrites each key once, and counts only keys that changed.
- **Taiga details.** A story's points are the sum of its role points looked up in the export's point table (`?` counts nothing). Tasks without a story become tasks. Epics list their stories in `related_user_stories`. Attachments are decoded from base64, stored by sha256 before the transaction (a dry run stores nothing) and attached to the ticket page; files over `TRIB_MAX_UPLOAD_MB` are skipped and listed. The people in `owner` and `assigned_to` are e-mail addresses, so they match by e-mail; comment authors match by user name or name.
- **Rerun.** A key already in the space, in the trash too, is skipped and listed as already imported; a key that appears twice in one file is created once.
- **Report.** The report also lists notes (cut texts, dropped links) and, for the Jira and Taiga creation dates, a "not stored" section: tickets get the time of the import.

### 17.8 Screens

- **Space → Tickets** (when on): **Board** (the active sprint, or all open tickets when no sprint is active; columns are statuses; filters for assignee, type, label, epic; drag to move and rank), **Backlog** (sprints and backlog, drag between them, start and close sprint, point totals), **List** (a sortable table with every filter, including custom fields), **Epics** (each with progress), and a sprint report with the burndown.
- **Ticket view**: key and title, the text and comments, the fields in a side column (each edits in place), sub-tasks, and an activity list that merges events, versions and comments.
- **Create ticket** dialog from anywhere in the space (button, and `c` on ticket screens).
- **My tickets** on Home and at `/tickets`.
- **Space settings → Tickets**: on or off, prefix, statuses, custom fields.
- Speed: the board and the list meet the page view budget (50 ms p95) for a space with 5,000 tickets.

### 17.9 Reports and sprint tools (growth round, owner decision 2026-12-25)

A team lead sees how the team is doing without leaving the space, and an agent can run a sprint and undo a bad edit. No migration: both reports are rebuilt from `ticket_events` and `pages` on every request, like the burndown (§17.1).

- **Reports tab.** The ticket screens' tabs gain **Reports** at `/s/:key/tickets/reports`. Viewers see it. It shows two charts, each under a heading that states its question, one plain sentence that answers it, the chart, and the same numbers as a table under **Show the numbers**.
- **Velocity.** The last 7 closed sprints (fewer if there are fewer), oldest first. For each: **committed**, the scope at the end of the sprint's start day (the same number as the burndown's `total`: tickets that were in the sprint then, created by then, with the points they had then), and **completed**, the scope of tickets in a done status when the sprint closed (read one second before the close, so tickets moved out to the backlog at the close do not count and tickets added mid-sprint that finished do). A ticket removed from the sprint mid-sprint stays in committed and is not in completed. Points count when any ticket of those sprints ever had points; otherwise the report counts tickets and says so (the unit is `points` or `count`, as in the burndown). `GET /api/spaces/{key}/reports/velocity` returns `{unit, sprints: [{id, name, starts_on, ends_on, closed_at, committed, completed}]}`.
- **Cumulative flow.** For each of the last `days` days (14, 30 or 90; default 30; anything else is `400`), the number of live tickets per status category at the end of that day: `{date, todo, in_progress, done}`. A ticket counts from the day it was created; its category on a day is the category of the status it had then (from `status` events; a status name that no longer exists counts as to do). Trashed tickets are left out of every day. Days are the asker's own calendar days: the series ends on `today` (`YYYY-MM-DD`, the same rule as the burndown: within one day of the server's UTC date, otherwise `400`), and today is read as of now. Day boundaries inside the series are UTC, like the burndown. `GET /api/spaces/{key}/reports/flow?days=30&today=YYYY-MM-DD` returns `{days: [...]}`.
- **Permissions:** both routes are viewer and above (§17.3, "See tickets, board, backlog, sprints, burndown"); a non-member gets 404.
- **MCP sprint and restore tools** (an agent acts as its key's owner through the same domain functions as the web app; permissions are checked there):

| Tool | Input | What it does |
|---|---|---|
| `create_sprint` | `space_key`, `name`, `start?`, `end?` (`YYYY-MM-DD`) | creates a planned sprint (editor). Dates default as in the web app: `start` today (server UTC date), `end` two weeks after `start` |
| `start_sprint` | `space_key`, `sprint` (name or id) | starts a planned sprint (editor). Refuses when another sprint is active: "<name> is already running. Complete it before starting another." An unknown sprint answers "There is no such sprint in this space. Call list_sprints to see the sprints." and lists the names (the same sentence answers an unknown `sprint` in `create_ticket` and `update_ticket`) |
| `complete_sprint` | `space_key`, `sprint`, `move_open_to` (`backlog` or the name of a planned sprint) | closes the active sprint (editor); its tickets not in a done status move to the backlog or that sprint. Returns the closed sprint plus `committed`, `completed` and `unit` (`points` or `count`), the numbers of its row in the velocity report (same domain function) |
| `restore_version` | `page_id` or `ticket` (a key), `version` | saves the text of an old version as a new version on top (editor), exactly as the web **Restore** does; the new version carries the key mark and the summary "Restored from version N" (ticket activity and page history read "restored version N"). Returns the saved version and its URL (`/s/<key>/t/<n>` for a ticket, like every ticket tool). Restoring the version that is already current saves nothing and answers (not an error) "Version N is already the current text. Nothing to do." A viewer is refused; an unknown version says to call `page_history`; a missing or wrongly typed parameter is named in plain words (this holds for every tool) |

## Writing extras: templates, comments on selected text, taking a page out (growth round, owner 2026-12-25)

Three features that were non-goals for phase 1 (§1). Migration `0015_templates_inline_comments.sql` adds `pages.template INTEGER NOT NULL DEFAULT 0`, `comments.anchor TEXT` (JSON), `comments.resolved_at INTEGER` and `comments.resolved_by INTEGER REFERENCES users(id)`.

### Page templates

- **A template is a page with `template = 1`.** Any editor or space admin marks or unmarks a page: `PUT /api/spaces/{key}/pages/{id}/template` with `{"template": true|false}` answers `{page}` (`200`); a viewer gets `403`, a ticket `422` ("Only pages can be templates."). It writes no new version (like a move), audits `page.template_set` or `page.template_cleared`, and bumps the tree cache. The page JSON carries `template`, and so does each tree node (`GET /api/spaces/{key}/tree`), so the tree shows a small "Template" label. Template pages stay in the tree, search and history like any page.
- **The list:** `GET /api/spaces/{key}/templates` (viewer and above) answers `{templates: [{name, builtin, id, markdown}]}`: this space's template pages first (by title, `id` set, `builtin: false`), then the built-ins (`id: null`, `builtin: true`). `markdown` is the stored text, placeholders not yet filled. A template page that is in the trash is not listed.
- **Built-ins** are defined in the server (`src/domain/templates.rs`): "Meeting notes", "Decision record" and "How-to guide". Short Markdown with headings and a task list, written in the voice of DESIGN §8.
- **Placeholders:** `{{date}}`, `{{title}}`, `{{author}}`. They are replaced when the page is created, never in the template itself: `{{date}}` is `YYYY-MM-DD`, `{{title}}` the new page's title, `{{author}}` the creator's display name. Unknown `{{...}}` text is left alone. One function (`templates::fill`) does it for the web and for MCP.
- **Web:** New page offers "Start from" (Blank by default). Picking a template fills the editor with its Markdown; nothing is saved until the person saves. The web app sends its local date: `POST /api/spaces/{key}/pages` takes an optional `template_date` (`YYYY-MM-DD`, else `422`); when it is present the server fills the placeholders in `markdown` with that date. Without it nothing is replaced, so a plain page can contain `{{date}}` as text.
- **MCP:** `create_page` gains an optional `template` (a template page's title in that space, matched ignoring case, or a built-in name). The template text is the start of the page, filled with today's date in UTC (an agent has no local date), the title and the key owner's display name. `markdown` becomes optional: given with a template, it is added after the template text. A name that matches neither is an error that lists the names.

### Comments on selected text

- **Anchor.** A top-level comment may carry `anchor` `{quote, prefix, suffix}`: the selected plain text (whitespace runs collapsed to one space, 1 to 500 characters) and up to 32 characters of plain text before and after it. Prefix and suffix pick the right occurrence when the quote appears more than once. Replies have no anchor (`anchor` with `parent_id` is `422`). A quote or context over the limits is `422` ("Select at most 500 characters to comment on."). The server does not check that the quote is on the page for the web (the page may have changed since the selection was drawn); MCP does (below).
- **Plain text of a page** is its rendered text with whitespace runs collapsed to one space, blocks separated by a space, code blocks included for MCP matching. `markdown::plain_text` computes it.
- **JSON.** Comments carry `anchor` (object or null) and `resolved_at` (unix seconds or null). `POST /api/spaces/{key}/pages/{id}/comments` takes `anchor` next to `markdown`. `PUT /api/spaces/{key}/pages/{id}/comments/{cid}/resolved` with `{"resolved": true|false}` resolves or reopens and answers `{comment}`.
- **Who resolves:** editors and space admins, and the comment's author (also when they are a viewer). Anyone else `403`. Only a comment with an anchor can be resolved (`422` "Only comments on selected text can be resolved."). Resolving audits `comment.resolved` and `comment.reopened`; it sends no notification. Replies stay with their thread. Mentions and notifications for the comment are as for any comment.
- **MCP:** `list_comments` returns `anchor` and `resolved` on each comment. `add_comment` accepts an optional `quote`: it must occur in the page's current plain text (matched after collapsing whitespace), else the tool fails with "That quote is not in the page text. Quote text as it reads on the page, without Markdown marks." The server then stores prefix and suffix from the first occurrence. `quote` with `parent_id` is an error.
- **The page view** finds the quote again in the current text each time (prefix and suffix choose among several matches), marks it, and says "The text this comment was on has changed." when it is gone. Nothing is rewritten when a page is edited: the anchor keeps the text it had.

### Taking a page out

- **Markdown:** `GET /api/spaces/{key}/pages/{id}/markdown` (viewer and above) answers `text/markdown; charset=utf-8` with `Content-Disposition: attachment; filename="<title>.md"` (characters that are unsafe in a file name become `-`; a `filename*=UTF-8''` form carries non-ASCII titles). The body is the stored Markdown with front matter `title`, `space` (the key), `version`, `updated` (ISO 8601, UTC) and `url` (`TRIB_BASE_URL` plus the page path). A page that already starts with front matter gets these keys added at the top of its block instead of a second block. A ticket page is refused: `404` with the message "This is a ticket. Use /api/spaces/<key>/tickets/<n>/markdown.".
- **Ticket Markdown** (review 4 finding s8, owner decision 2026-12-25): `GET /api/spaces/{key}/tickets/{number}/markdown` (viewer and above; no role or no such ticket `404` "There is no ticket <number> in this space.") answers the ticket's note exactly as the space export writes it (front matter with key, fields and links, the text, and the `## Comments` section; see "Space export"), `text/markdown; charset=utf-8`, `Content-Disposition: attachment; filename="<KEY-n> <title>.md"` with the export's file name rule (Windows-safe, at most 120 characters of name). The note builder is the export's own function, so the two cannot drift.
- **PDF:** there is no server-side PDF. The page view has "Print or save as PDF", which opens the browser's print dialog, and a print stylesheet (DESIGN §5.24a). The ticket view has the same two items in its More menu (Download Markdown is the ticket route above), and a ticket print stylesheet that leaves out every edit control (DESIGN §5.25).
