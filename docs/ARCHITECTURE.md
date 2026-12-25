# Tributary data layer

How the code is split so storage can change with a small, local diff. Read [SPEC.md §5](SPEC.md#5-architecture) first. This file covers the module boundaries only. The schema itself is in SPEC §6.

## 1. Goal

Replacing or improving storage should touch the storage adapter and nothing else. That covers a new index, deltas in place of full version copies, attachments on S3, or even Postgres. The domain rules (permissions, versioning, links, mentions, notifications) and the three entry points (JSON API, MCP, CLI) stay the same.

Not a goal: supporting several databases at once, or a plugin system. Today there is one adapter. The seam exists so that the second one is cheap, not because it is planned.

## 2. Layers

```
  api/ (JSON for Svelte)  mcp/ (rmcp tools)      cli/ (trib user, trib backup)
          │                      │                         │
          └──────────────┬───────┴─────────────────────────┘
                         ▼
   domain/   use cases + rules. Sync Rust, no I/O crates.
             pages::update(tx, &ctx, input) -> Result<Saved>
                         │  calls only the port traits
                         ▼
   store/    the port: Tx traits, row types, Error mapping, contract tests
                         │
          ┌──────────────┴───────────────┐
          ▼                              ▼
   store/sqlite/  (adapter)        store/blobs.rs  (adapter, used by api/ and mcp/)
   pool, migrations, SQL,          FsBlobs: data/files/ab/cd/<sha256>
   zstd, FTS5
```

Dependencies point down only. `domain` knows the port. It never knows the adapter.

## 3. Module layout

```
web/                   Svelte 5 + Vite app. src/ is the code, dist/ is the committed build. Layout: FRONTEND.md.
migrations/
  0001_initial.sql     SPEC §6 schema (without FTS5, which arrives in a later migration)
  0002_fts.sql         FTS5 virtual table `pages_fts` (title, body, unicode61 remove_diacritics 2, prefix='2 3'), sync triggers, live-page backfill
  0003_trash_root.sql  adds `pages.trash_root_id` + `pages_trash` partial index so each deleted subtree restores as one root
  0004_space_deleted_by.sql  adds `spaces.deleted_by` REFERENCES users(id) for soft-deleted spaces
  0009_watch_notify.sql  indexes `watches_page(page_id, user_id)` and partial `notifications_unread_edit` for the edit fan-out and the watcher count
  0012_ticket_status_position.sql  index `ticket_statuses(space_id, position)`: the one-space list in rank order walks the statuses by position and reads each column from `tickets_board`, so it stops at its limit instead of sorting every ticket
  0011_tickets.sql       ticket tables, `pages.kind`, space ticket columns, `notifications.kind` gains `assigned` and `status` (table rebuilt)
  0010_edit_count.sql    adds `notifications.edit_count` and `from_version`: a collapsed edit row counts its saves and keeps the first version
  0008_comments_fts.sql  FTS5 virtual table `comments_fts` (body, unicode61 remove_diacritics 2, prefix='2 3'), sync triggers, live-comment backfill
src/
  main.rs              entry point, module wiring, delegates to cli::run()
  api/
    mod.rs             [exists] axum router, outer security headers layer (CSP, Referrer-Policy, X-Content-Type-Options), CSRF layer, error_response(), /api/health, 404 fallback
    hosts.rs           [exists] `ServeMode` (local origins and hosts, no-login, headless: how `trib serve` was started), `trusted` (the one list of hosts and origins the CSRF layer, the MCP check and the no-login host check read) and `known_host` (the no-login `Host` middleware). `router_with_mode` takes the `ServeMode`; in headless mode it answers a plain-text 404 instead of the web app.
    auth.rs            [exists] The auth mode lives here: in no-login mode `AuthUser` falls back to `domain::users::owner` and marks the request, which `SessionUser` (keys) and `AccountAdmin` (a route layer on `/api/admin/users*`) refuse. No handler checks the mode itself. Also /api/login, /api/logout, /api/me, ClientIp and AuthUser extractors. Also the public `GET`/`POST /api/welcome/{token}` (sign-in links).
    spaces.rs          [exists] GET/POST /api/spaces, GET/PATCH/DELETE /api/spaces/{key}, GET /api/spaces/{key}/people, GET /api/admin/spaces/deleted, POST /api/admin/spaces/{key}/restore, GET /api/spaces/{key}/members, PUT/DELETE /api/spaces/{key}/members/{username}, GET /api/spaces/{key}/groups, PUT/DELETE /api/spaces/{key}/groups/{group_id}. Parse, call domain::spaces, serialise.
    pages.rs           [exists] GET /api/spaces/{key}/tree, POST /api/spaces/{key}/pages, GET/PUT/DELETE /api/spaces/{key}/pages/{id}, POST /api/spaces/{key}/pages/{id}/move, POST /api/spaces/{key}/pages/{id}/link-mention, GET /api/spaces/{key}/trash, POST /api/spaces/{key}/trash/{id}/restore, DELETE /api/spaces/{key}/trash/{id}, GET /api/spaces/{key}/pages/{id}/versions, GET /api/spaces/{key}/pages/{id}/diff, POST /api/spaces/{key}/pages/{id}/versions/{n}/restore, GET /api/recent. Parse, call domain::pages, serialise. Tree: (role check via `pages::tree_space` every time, then a per-space cache of the finished JSON in `AppState.tree_cache`, valid while `Db::tree_gen` is unchanged; `SqliteTx.tree_dirty` is set by every store method that adds, renames, moves, deletes, restores or purges a page, and `Db::write` bumps the generation after commit), POST /api/spaces/{key}/pages, GET/PUT/DELETE /api/spaces/{key}/pages/{id}, POST /api/spaces/{key}/pages/{id}/move, GET /api/spaces/{key}/trash, POST /api/spaces/{key}/trash/{id}/restore, DELETE /api/spaces/{key}/trash/{id}, GET /api/spaces/{key}/pages/{id}/versions, GET /api/spaces/{key}/pages/{id}/diff, POST /api/spaces/{key}/pages/{id}/versions/{n}/restore, GET /api/recent. Parse, call domain::pages, serialise.
    tickets.rs         [exists] ticket settings, statuses (`ticket-statuses`), tickets (`tickets`, `tickets/{number}`) and `GET /api/tickets/mine`, SPEC §17.5. Thin handlers calling domain::tickets; a PATCH body with an unknown field is 400, a create body with one is 422.
    notify.rs          [exists] PUT/DELETE /api/spaces/{key}/pages/{id}/watch, GET /api/me/watches, GET /api/me/notifications, GET /api/me/notifications/count, POST /api/me/notifications/read. Thin handlers calling domain::notify; session or Bearer.
    comments.rs        [exists] GET/POST /api/spaces/{key}/pages/{id}/comments, PATCH/DELETE /api/spaces/{key}/pages/{id}/comments/{cid}. Thin handlers calling domain::comments.
    search.rs          [exists] GET /api/search?q=&space=&limit=&offset= (adds suggestion, partial, comments), GET /api/switch?q=. Thin handlers calling domain::search.
    export.rs          [exists] GET /api/spaces/{key}/export.zip: calls `domain::export::export_space` in a write transaction (it audits), then streams `export::write_zip` from `spawn_blocking` through a `BodyWriter` that hands 64 KB chunks to an `http_body_util` channel body.
    page_download.rs   [exists] GET /api/spaces/{key}/pages/{id}/markdown: the page as a Markdown file (Content-Disposition attachment, front matter); calls `domain::page_download::markdown_download`.
    attachments.rs     [exists] POST/GET /api/spaces/{key}/pages/{id}/attachments, DELETE .../attachments/{aid}, POST .../attachments/{aid}/restore, and GET /files/{sha256}/{filename} (mounted outside `/api`). Upload streams the raw body into `FsBlobs` through `spawn_blocking` writes while hashing, stops at `AppState.max_upload_bytes` (413); serving opens the blob after `domain::attachments::visible_file` and streams it in 64 KB chunks through an `http_body_util` channel body. `attachment_json` is shared with the page JSON.
    audit.rs           [exists] GET /api/admin/audit, GET /api/spaces/{key}/audit. Read-only; parse query, call domain::audit, serialise (falls back to `detail.title` when a page was purged).
    users.rs           [exists] GET/POST /api/admin/users, GET /api/admin/users/{username}, POST .../reset-password, .../deactivate, .../reactivate, PUT .../site-admin. Site admins only (also `POST .../sign-in-link`). Also `GET /api/people` (the people picker's search, any signed-in user).
    groups.rs          [exists] GET/POST /api/admin/groups, GET/PATCH/DELETE /api/admin/groups/{id}, PUT /api/admin/groups/{id}/members, DELETE /api/admin/groups/{id}/members/{username}. Site admins only.
    permissions_test.rs [exists, tests only] the SPEC section 8 table: actions by actors, with `pending` rows for actions not built yet
  assets.rs            [exists] embedded web/dist (rust-embed): serves the build-time `.gz` files when the client accepts gzip, `immutable` caching under `/assets/`, `404` for a missing asset, `index.html` fallback for other paths (SPEC section 13, Web assets)
  mcp/                 [exists] POST /mcp (rmcp 3.13, Streamable HTTP, stateless, `NeverSessionManager`) and GET /SKILL.md. Mounted by `api::router` outside the CSRF layer. Thin like api/: same domain calls, permissions inside them. `Wiki::call_tool` turns a failed tool (invalid params or internal error from `tool_error`) into a `CallToolResult` with `isError: true`.
  mcp/write.rs         [exists] `create_page`, `update_page`, `edit_section`, `move_page`: one `write_router`, same domain functions as the JSON API, run as the key owner with the key's `Client`. Tools that get only a page id find its space through `domain::pages::page_space_key` (no role, deleted page or deleted space is `NotFound`). No delete tool of any kind.
    mod.rs             `Wiki` (the rmcp handler, holds `db`, `base_url`, `Arc<FsBlobs>`, `max_upload_bytes`), Bearer middleware (401 + `WWW-Authenticate: Bearer`, via `api::authenticate_key`), `acting()` (owner + `Client` with via = key name and agent = announced client), `tool_error()` (domain error to MCP error), allowed hosts and origins from `api::hosts::trusted`, SKILL.md embedded with include_str!. Without a key in no-login mode the Bearer middleware passes the owner, and via is the client's own name. The stdio transport of `trib mcp` is here too: `Wiki::stdio` (a fixed user, read fresh on each call) and `Wiki::serve_session`; `cli` picks the user and passes `rmcp::transport::stdio()`. Tool URLs go through `Wiki::web_url`, which is `None` when headless or when `trib mcp` has no `TRIB_BASE_URL`
    spaces.rs          `list_spaces` and `list_people`. A tool file is one `#[tool_router(router = x_router, vis = "pub(super)")] impl Wiki` block; tickets 10 and 11 add their files and one `+ Self::x_router()` in `Wiki::new`.
    files.rs           `list_attachments` (`page_id`; file name, size, mime, full URL) and `upload_attachment` (`page_id`, `filename`, `content_base64`; 1 MiB decoded cap, capped by `max_upload_bytes`, `FsBlobs` inside `spawn_blocking`, `attachments::prepare_upload` + `attach` with acting client, returns metadata + ready Markdown link). Same domain functions as the API; no delete tool.
    read.rs            `search` (1..50 default 10, plain-text snippet), `page_tree` (O(n) nesting from `pages::get_tree` with `parent_id` and `depth`), `read_page` (by `page_id` or `space` + `title`, optional `section`, always returns `headings`, reuses `get_page` + `TRIB_BASE_URL` link), `backlinks`, `recent_changes` (`space?`, `since?`, `limit?`), `page_history`, `read_version`
    comments.rs        `list_comments` and `add_comment`: `comments_router`, same domain::comments calls as the JSON API, records `via` and `actor_client`
    tickets.rs         `create_ticket`, `update_ticket` (status, sprint and custom fields by name, `clear` lists fields to empty), `list_tickets` (no `space_key` means your own assigned tickets) `list_sprints` and `list_ticket_fields` (statuses, types, priorities, custom fields): `tickets_router`, same domain::tickets calls as the JSON API. `sprints.rs`: `create_sprint`, `start_sprint`, `complete_sprint` and `restore_version` (`sprints_router`; sprints by name or id, with errors that list the valid names). `read_page` takes `ticket` (a key) and returns a `ticket` block.
    notify.rs          `watch_page`, `unwatch_page`, `list_notifications` (url = `TRIB_BASE_URL` + page path + `#v<n>` or `#comment-<id>`), `mark_notifications_read`: `notify_router`, same domain::notify calls as the JSON API
    stdio_tests.rs     [tests only] a `trib mcp` session over in-memory pipes beside a headless router on the same database file (`tests/stdio.rs` runs the real process)
    tests.rs           [tests only] oneshot tests: initialize, tools/list, tools/call, 401s, host and origin, client_seen, SKILL.md
    read_tests.rs      [tests only] oneshot tests for the 7 read tools: happy paths, visibility, deleted pages/spaces, invalid inputs
  cli/
    mod.rs             [exists] Config, argument parsing, trib serve, trib user create | reset-password | deactivate, trib backup, trib restore, trib import obsidian | jira | taiga
  export/
    mod.rs             [exists] `write_zip` and `write_dir`: turn a `SpaceExport` into a stream or a folder, reading attachment blobs from `FsBlobs`; missing blobs are reported, not fatal. Sync std I/O, run inside `spawn_blocking`.
    zip.rs             [exists] a streaming stored-only zip writer with a hand-written CRC32 (no crate), data descriptors, no Zip64.
  import/
    csv.rs             [exists] Small RFC 4180 reader (quoted fields, embedded newlines, BOM) for the Jira export; no crate.
    jira_wiki.rs       [exists] Pure Jira wiki markup to Markdown converter (headings, emphasis, code, quotes, lists, links, tables); unknown markup stays as text.
    jira.rs            [exists] Reads Jira's CSV by header name into a `tracker::Source`; Jira key rewriting.
    taiga.rs           [exists] Reads Taiga's project export JSON into a `tracker::Source`; `#123` rewriting.
    tracker.rs         [exists] Shared part of both ticket importers: people matching, the plan and the report, then one transaction that writes only through `domain::tickets`, `pages`, `comments` and `attachments` (tickets first, then key rewriting, comments and files, then closing sprints). Tickets keep the source key in `external_key` (`NewTicket.external_key`, read back by `TicketStore::ticket_external_keys`).
    obsidian.rs        [exists] Obsidian vault importer: walks vault (skipping dot folders), resolves and rewrites wiki/Markdown links and embeds, stores blobs via `FsBlobs`, and writes pages/attachments only through `domain::pages` and `domain::attachments`.
  domain/
    mod.rs             [exists] Error, Result, ids (PageId, SpaceId, UserId, GroupId); Ctx planned
    attachments.rs     [exists] prepare_upload (editor, runs before the body is read), attach (editor; clean filename, mime from the extension, row, audit `attachment.uploaded`), list_attachments (viewer; `trashed` is editor), list_attachments_by_page (MCP), delete_attachment and restore_attachment (editor, audited), visible_file (one SQL visibility query; a bad hash is `NotFound`), `file_url`, `file_path`, `is_inline`, `is_sha256_hex`. It handles hashes and sizes only: it never sees file bytes.
    export.rs          [exists] `export_space`: permission (space admin, site admin or the CLI), the vault file list (paths, front matter, rewritten links; attachments as `Content::Blob(sha)`) and the `space.exported` audit. Pure: no disk, no bytes of files.
    page_download.rs   [exists] `markdown_download`: one page as a `.md` download (safe file name, front matter with title, space, version, updated, url merged into the page's own block). Pure.
    audit.rs           [exists] list_audit (AuditScope::All for site admins, AuditScope::Space via require_role(Admin); action/prefix, actor, space, time range, opaque cursor `a1_...`), parse_time
    auth.rs            [exists] create_user, check_username, login (lockout, audit), authenticate, logout. argon2 and sha2 are fine here; they do no I/O.
    groups.rs          [exists] create_group (site admins only, unique name ignoring case, audited as group.created), list_groups, group_detail, rename_group (group.renamed), delete_group (soft delete, group.deleted), add_member (group.member_added), remove_member (group.member_removed).
    pages.rs           [exists: create_page, get_page, get_page_by_id, get_page_by_title, visible_page (breadcrumbs, rendered html with @mentions, headings, SQL-filtered visible linked_from and mentioned_in, caller's role), backlinks, get_tree (all live pages via spaces::get_space + tx.tree), update_page (editor role, `base_version` checked by the store so a stale save is `Conflict` and writes nothing, then normalise, `page_links`, new `@mentions` -> `Event::PageSaved`, `mentions_without_access`, audit `page.updated`), rebuild_page_links (recomputes `page_links` without creating a version, used by batch import), link_mention (editor role on mentioning page, checks target visibility and `base_version`, replaces first plain mention with `[[Title]]` or `[[Title|as written]]`, saves via `update_page` with summary `"Linked to <Title>"`), move_page (editor role, validates live parent in same space and blocks self/descendant cycles, renumbers old and new siblings 0..n without creating a page version, audits `page.moved` with before/after `{parent_id, position}`), delete_page (editor role, soft-deletes live subtree with one `trash_root_id`, renumbers siblings, syncs FTS, audits `page.deleted`), list_trash (space admin), restore_page (space admin, restores subtree under live parent or top level at end of siblings, enforces title uniqueness, syncs FTS, audits `page.restored`), purge_page (space admin, deletes subtree, versions and links while preserving audit rows, audits `page.purged`), conflict_view, list_versions, list_versions_by_id (viewer role, newest first, opaque cursor `v1_...`), read_version, version_diff (viewer role, `domain::diff`), restore_version (editor role, `update_page` with an old version's text), recent_changes, recent_changes_filtered (newest version of each live page across spaces the actor can see, optional `space_key` and `since`, `r1_` keyset cursor)]
    search.rs          [exists] search_with(tx, actor, query, space_key, limit, offset, suggest) with the partial-match fallback and a spelling suggestion (never applied), search_with_comments (adds comment hits on the first page), find_titles(tx, actor, query, limit), fts_query sanitisation (quoted alphanumeric terms, trailing `*` on last term), extract_highlights (U+E000/U+E001 markers to UTF-16 ranges)
    sections.rs        [exists] `SectionOp`, `find_section_or_err`, `read_section`, `edit_section` (editor role; `replace` checks section text at `base_version` for conflict and keeps surrounding text byte-identical; `append` never conflicts; delegates save to `pages::update_page`)
    spaces.rs          [exists] Role, create_space (site admins only, key rules, creator becomes admin, audited as space.created), list_spaces, get_space (the effective role, read on every call; a hidden or deleted space or a deactivated user is NotFound, never Forbidden), require_role (NotFound without a role, `RoleTooLow` below the minimum), update_space, delete_space (space admins, soft delete keeping key/pages/roles/trash, audited as space.deleted), list_deleted_spaces & restore_space (site admins only, audited as space.restored), list_members, set_member_role, remove_member, list_space_groups, set_group_role, remove_group_role (space admins; audited with before and after and space_id set; the last-admin rule counts direct and live-group admins and rolls back on error)
    users.rs           [exists] list_users (search, status, opaque cursor), create_user_as_admin (one-time temp password, must_change_password, audited as user.created), user_detail (profile, spaces with role, live groups), Actor (User or Cli), reset_password, deactivate, reactivate, set_site_admin (self and last-admin guards, before/after audits)
    welcome.rs         [exists] one-time sign-in links: `make_link`, `create_user_with_link`, `peek`, `use_link` (only the sha256 of the token is stored, table `welcome_links`, migration 0013). Shares the actor and audit helpers of `users.rs`.
    tokens.rs          [exists] create_token (name rules, unique per person ignoring case, secret `trib_` + 64 hex, only sha256 stored, audited `token.created`), list_tokens, revoke_token (own keys only, `token.revoked`), lookup_token (read-only: refuses revoked keys, deactivated owners and forced password changes), needs_touch (60 s throttle), authenticate_token (lookup plus the throttled `last_used_at` write; the MCP endpoint of ticket 09 uses it). `auth::Client` gained `via` (the key name) and `label()`; every domain function that audits or saves a page reads it from the `Client`, so a key's name becomes the `via` label without any handler passing it. The API's `ClientIp` extractor builds that Client from a Bearer key.
    tickets.rs         [exists] tickets (SPEC §17): `settings` and `set_settings` (admin; default prefix from the space key, prefix fixed once a ticket exists, audited `tickets.enabled` and `tickets.prefix_set`), the status functions (`create_status`, `update_status`, `reorder_statuses`, `delete_status` with a move target; one todo and one done always remain; audited `ticket_status.*`), `create_ticket` (editor; page through `pages::create_in_space`, number from `spaces.next_ticket` in the same transaction, rank at the bottom of its column), `update_ticket` (one `ticket_events` row per changed field, `resolved_at` on entering and leaving done, sub-task and epic rules, `Event::TicketAssigned` and `Event::TicketStatus`), `get_ticket`, `get_ticket_by_key`, `ticket_of_page`, `list_tickets` and `my_tickets` (filters, sorts, offset cursor `t1_<n>`), and `link_target` and `find_by_key` for `[[ENG-42]]`, search and the quick switcher. `move_ticket` ranks a card between two neighbours (midpoint, renumbering under a 1e-9 gap). Three child modules: `reports.rs` (`velocity` and `flow`, SPEC §17.9, pure functions over `BurnTicket` and `FlowTicket` rows from the store, no tables of their own), `sprints.rs` (`create_sprint`, `update_sprint`, `start_sprint`, `close_sprint`, `list_sprints`, and `burndown`, a pure function over `BurnTicket` rows rebuilt from `ticket_events`; audited `sprint.started` and `sprint.closed`) and `fields.rs` (custom field CRUD for admins, value checks by kind, `field:<id>` events; audited `ticket_field.*`). JSON handlers and MCP tools call these.
    perms.rs           [planned] can(ctx, action, space) -> Result<()>
    comments.rs        [exists] list_comments, list_comments_by_id (threaded, oldest first; deleted parents with live replies keep `{deleted: true}` without body or author; batch mention lookup across comments), create_comment (viewer+, one-level reply check, 64 KB cap, page Markdown renderer, auto-watch + `Event::CommentAdded` with mentions and `mentions_without_access`), edit_comment (author only), delete_comment (author or space admin), all writes audited with `space_id` and `via`
    notify.rs          [exists] watch_page, unwatch_page, watched_pages, `auto_watch` (create, edit and comment call it), `resolve_mentions`, `Event` (`PageSaved` and `CommentAdded` pass `@mention` recipients in `FanOut::direct` with `NoticeKind::Mention`) and `notify` (the who-gets-what rule: event to watcher `NoticeKind` plus `direct`, then one `tx.fan_out`), list_notifications (keyset cursor `n1_...`, 1 to 100), unread_count, mark_read (ids or all; others' ids ignored). Writes rows, never sends email.
    diff.rs            [exists] two strings in, word and line diff ops out (`similar`, 200 ms), no I/O; `merge3(base, theirs, mine)` three-way line merge for save conflicts (None when edits overlap)
    markdown/          [exists] pure functions over &str, no I/O
      mod.rs           wiki_links(), headings(), mentions(), has_raw_html(), shared comrak options; re-exports the interface below
      mentions.rs      mentions(md): extract deduplicated lowercase candidate `@username` tokens outside code, front matter, `$$`/`%%` blocks, wiki links, images and link URLs
      normalise.rs     normalise(md): undo editor escaping, collapse blank runs; code, `$$`, `%%` blocks and front matter copied verbatim (ported from M0)
      plain_mention.rs has_plain_mention() and link_first_mention(): case-insensitive whole-word plain-text mention matching/linking outside links, code, comments and front matter
      render.rs        render(md, &dyn LinkResolver) and render_with_mentions(md, &dyn LinkResolver, &dyn MentionResolver): comrak with a custom node formatter
      sections.rs      sections(md) and find_section(md, anchor): `Section` byte ranges (`heading_start`, `body_start`, `end`) from comrak `sourcepos` on the `headings()` parse
      tests.rs         unit tests plus the round trip over tests/fixtures/obsidian.md and web/src/editor/fixtures/*.md
  store/
    mod.rs             [exists] the port: Tx (PageStore + PeopleStore today), row types
    tickets.rs         [exists] the TicketStore port: settings and prefix, `take_ticket_number`, statuses, ticket rows (`TicketRow`, `TicketSummary`), labels, field events, `list_tickets(TicketQuery)`, rank neighbours and column renumbering, sprints and their totals, the burndown input (`burndown_tickets`), custom fields and their values, and `rename_ticket_event_values` (a renamed status or sprint keeps one name in the history). `PageStore::save_page_kind` writes a ticket page; ticket pages are left out of the tree, the tree cache and the unique title rule.
    notice.rs          [exists] the NoticeStore port: `NoticeKind` (ordered by precedence), `FanOut`, `InboxQuery`, `Notice`, watch and inbox methods
    backup.rs          [exists] `backup` and `restore` for the CLI: the files folder by hard link or copy, the database through `sqlite/backup.rs`. `BackupError::Refused` is exit 2, `Failed` is exit 1. Restore stages the copy beside the live data and only then moves the old data to `before-restore-<stamp>/`.
    contract.rs        [exists] tests every adapter must pass
    sqlite/
      mod.rs           [exists] Db: 1 writer + 1 reader per core (2 to 8, an idle one is taken first), open(), open_in_memory(), migrate(), read()/write()
      backup.rs        [exists] the SQL of backup and restore, on its own connection to the file: `vacuum_into`, `integrity_check`, `is_unused` (can the connection switch to exclusive locking: no server has the file open)
      migrate.rs       [exists] PRAGMA user_version, migrations/0001_initial.sql, migrations/0002_fts.sql
      pages.rs         [exists] PageStore impl (zstd level 3 version bodies, FTS5 search)
      people.rs        [exists] PeopleStore impl
      groups.rs        [exists] GroupStore impl
      spaces.rs        [exists] SpaceStore impl
      files.rs         [exists] FileStore impl: attachment rows, newest first, trash flag, `visible_attachment` (role through a direct row or a live group, site admin, live page and space, active user)
      tickets.rs       [exists] TicketStore impl: the list is one dynamic SELECT over `tickets`, `ticket_statuses`, `pages` and `spaces` with bound parameters, labels read with `json_each`; `take_ticket_number` is one `UPDATE ... RETURNING`.
      notice.rs        [exists] NoticeStore impl: watches, `fan_out` (set-based watcher `UPDATE` for unread edit collapsing and `INSERT ... SELECT` skipping greater `direct` kinds, plus `direct` inserts with the same SQL visibility check), inbox, unread count, mark read. The shared `VISIBLE` filter and `HAS_SPACE_ROLE` check live here.
      talk.rs          [exists] TalkStore comment CRUD + FTS5 comment search (`comments_fts`)
    blobs.rs           [exists] `FsBlobs`: `begin()` returns a `BlobWriter` (temp file under `files/tmp/`, sha256 while writing, `finish()` renames it into `<sha[0..2]>/<sha[2..4]>/<sha>` or drops it when the hash is already stored, dropped unfinished it deletes itself) and `open(sha)` (a malformed hash is `None` before any path is built). Sync std I/O.
```

### Markdown module

`domain::markdown` is ten functions and two traits. Everything else is private.

| Function | Purpose |
|---|---|
| `normalise(md) -> String` | Runs first on every save. Idempotent. Fenced code, inline code spans and front matter are copied verbatim. |
| `render(md, &dyn LinkResolver) -> String` | Safe-mode HTML. `[[links]]` go through the resolver; `None` renders a `wikilink-missing` span. |
| `render_with_mentions(md, &dyn LinkResolver, &dyn MentionResolver) -> String` | Same safe-mode HTML, also wrapping existing `@username` mentions in `<span class="mention" data-username="NAME">@NAME</span>`. |
| `mentions(md) -> Vec<String>` | Deduplicated lowercase candidate `@username` tokens in document order, outside code, front matter, `$$`/`%%` blocks, wiki links, images and link URLs. |
| `wiki_links(md) -> Vec<WikiLink>` | Feeds the `page_links` rebuild. Ignores code and `%%` comments. |
| `headings(md) -> Vec<Heading>` | "On this page". Anchors are the same ids `render` writes. |
| `sections(md) -> Vec<Section>` | Byte ranges (`heading_start`, `body_start`, `end`) of each heading section in document order. |
| `find_section(md, anchor) -> Option<Section>` | Finds one section's byte ranges by heading anchor. |
| `has_plain_mention(md, title) -> bool` | Confirms FTS5 unlinked-mention candidates outside links, code, comments and front matter. |
| `link_first_mention(md, target_space, title) -> Option<String>` | Turns the first plain mention into `[[Title]]` (with `\|as written` when casing differs and `space:` when cross-space). |

The resolver is a trait (any `Fn(Option<&str>, &str) -> Option<String>` works). The permission check lives in the caller's resolver: a page in a space the viewer cannot see resolves to `None`, so it renders exactly like a missing page and the markdown module never learns about permissions.

## 4. The port

The port is a few traits grouped by aggregate, not one repository per table. Methods are named for what the domain means, and return domain types. No SQL types, no rows, no `rusqlite::Error` cross it.

Today `Tx` requires `PageStore + PeopleStore + SpaceStore + GroupStore + TalkStore + FileStore + NoticeStore`. Only the methods marked `[implemented]` exist in `src/store/mod.rs`; the rest are `[planned]` for M1 to M3:

```rust
// src/store/mod.rs
pub trait Tx: PageStore + PeopleStore + SpaceStore + GroupStore + TalkStore + FileStore {}

pub trait PageStore {
    fn page(&mut self, id: PageId) -> Result<Option<Page>>;                          // [implemented]
    fn tree(&mut self, space: SpaceId) -> Result<Vec<TreeNode>>;                   // [implemented]
    /// Insert when base_version is None; compare-and-swap otherwise.
    /// Writes the page row and a zstd-compressed version row in one step.
    /// Returns Error::Conflict { current } if base_version is stale.
    fn save_page(&mut self, w: &PageWrite) -> Result<Saved>;                       // [implemented]
    fn set_deleted(&mut self, id: PageId, by: Option<UserId>, at: i64) -> Result<()>; // [implemented]
    fn sync_search_index(&mut self, id: PageId) -> Result<()>;                       // [implemented]
    fn search(&mut self, q: &SearchQuery) -> Result<Vec<SearchHit>>;                 // [implemented]; q.partial_terms ranks an OR query by words matched
    fn vocab_has_prefix(&mut self, prefix: &str) -> Result<bool>;                    // [implemented] word list (fts5vocab), all spaces: never shown to a reader
    fn vocab_candidates(&mut self, first: char, min_len: usize, max_len: usize) -> Result<Vec<(String, u32)>>; // [implemented] at most VOCAB_LIMIT (4,000) words
    fn find_titles(&mut self, q: &TitleQuery) -> Result<Vec<TitleHit>>;              // [implemented] title-only FTS5 match across visible spaces, ranked with ancestor titles

    fn page_by_slug(&mut self, space: SpaceId, slug: &str) -> Result<Option<Page>>; // [planned]
    fn list_versions(&mut self, id: PageId, before_version: Option<u32>, limit: u32) -> Result<Vec<VersionMeta>>; // [implemented]
    fn page_version(&mut self, id: PageId, version: u32) -> Result<Option<PageVersion>>; // [implemented]
    fn backlinks(&mut self, to: PageId, user_id: UserId, site_admin: bool) -> Result<Vec<PageRef>>; // [implemented] live pages in live visible spaces linking to `to`
    fn mentioned_in(&mut self, page: PageId, title: &str, user_id: UserId, site_admin: bool) -> Result<Vec<PageRef>>; // [implemented] up to 20 live visible pages mentioning `title` via FTS5 phrase match + plain-text check, excluding self and `page_links`
    fn recent_changes(&mut self, q: &RecentQuery) -> Result<Vec<RecentChange>>; // [implemented] one query using pages_updated + SQL visibility filter
    fn recent_changes_filtered(&mut self, q: &RecentQuery, space_key: Option<&str>, since: Option<i64>) -> Result<Vec<RecentChange>>; // [implemented] adds optional space_key and updated_at >= since filters
    fn move_page(&mut self, id: PageId, parent: Option<PageId>, position: i64) -> Result<()>; // [implemented] moves page without creating a version, renumbering old and new siblings 0..n
    fn delete_subtree(&mut self, space: SpaceId, id: PageId, by: UserId, at: i64) -> Result<DeletedSubtree>; // [implemented] soft-deletes page + live descendants under one trash_root_id, renumbers siblings
    fn list_trash(&mut self, space: SpaceId) -> Result<Vec<TrashEntry>>; // [implemented] deleted roots in space newest first with child_count
    fn restore_subtree(&mut self, space: SpaceId, id: PageId) -> Result<RestoredSubtree>; // [implemented] restores trash root + subtree under live parent or top level at end of siblings
    fn purge_subtree(&mut self, space: SpaceId, id: PageId) -> Result<PurgedSubtree>; // [implemented] hard-deletes trash root + subtree, versions and links; keeps audit rows
}

pub trait SpaceStore {
    fn space_key_taken(&mut self, key: &str) -> Result<bool>;                      // [implemented] includes deleted spaces
    fn set_user_role(&mut self, space: SpaceId, user: UserId, role: Role) -> Result<()>; // [implemented] upsert of the direct role
    /// Live spaces the user has a role in. Highest of direct and live-group roles, site admin is admin. Filtered in SQL.
    fn spaces_for(&mut self, user: UserId, site_admin: bool) -> Result<Vec<SpaceView>>; // [implemented]
    fn space_for(&mut self, user: UserId, site_admin: bool, key: &str) -> Result<Option<SpaceView>>; // [implemented]
    fn user_role(&mut self, space: SpaceId, user: UserId) -> Result<Option<Role>>;  // [implemented] direct role row only
    fn remove_user_role(&mut self, space: SpaceId, user: UserId) -> Result<bool>;   // [implemented]
    fn update_space(&mut self, space: SpaceId, name: &str, description: &str) -> Result<()>; // [implemented]
    fn space_admin_count(&mut self, space: SpaceId) -> Result<u32>;                 // [implemented] active users, direct or live-group admin; the site admin flag does not count
    fn space_members(&mut self, space: SpaceId) -> Result<Vec<Member>>;             // [implemented] active users with a direct or group role
    fn set_group_role(&mut self, space: SpaceId, group: GroupId, role: Role) -> Result<()>; // [implemented]
    fn group_role(&mut self, space: SpaceId, group: GroupId) -> Result<Option<Role>>; // [implemented]
    fn remove_group_role(&mut self, space: SpaceId, group: GroupId) -> Result<bool>; // [implemented]
    fn space_groups(&mut self, space: SpaceId) -> Result<Vec<SpaceGroup>>;        // [implemented] live groups with a role in the space
    fn soft_delete_space(&mut self, space: SpaceId, by: UserId, at: i64) -> Result<bool>; // [implemented]
    fn list_deleted_spaces(&mut self) -> Result<Vec<DeletedSpace>>;               // [implemented]
    fn restore_space(&mut self, key: &str) -> Result<Option<RestoredSpace>>;      // [implemented]
    fn space_mention_targets(&mut self, space: SpaceId, usernames: &[String]) -> Result<Vec<MentionTarget>>; // [implemented]
    fn space_people(&mut self, space: SpaceId, query: Option<&str>, limit: u32) -> Result<Vec<SpacePerson>>; // [implemented]
}

pub trait GroupStore {
    fn create_group(&mut self, g: &NewGroup) -> Result<GroupId>;                    // [implemented]
    fn group(&mut self, id: GroupId) -> Result<Option<Group>>;                      // [implemented] live groups only
    fn group_by_name(&mut self, name: &str) -> Result<Option<Group>>;               // [implemented] live, case-insensitive
    fn list_groups(&mut self) -> Result<Vec<GroupSummary>>;                         // [implemented] live groups ordered by name
    fn rename_group(&mut self, id: GroupId, name: &str) -> Result<bool>;            // [implemented] live groups only
    fn soft_delete_group(&mut self, id: GroupId, at: i64) -> Result<bool>;          // [implemented]
    fn add_group_member(&mut self, group: GroupId, user: UserId) -> Result<bool>;   // [implemented]
    fn remove_group_member(&mut self, group: GroupId, user: UserId) -> Result<bool>; // [implemented]
    fn group_members(&mut self, group: GroupId) -> Result<Vec<GroupMember>>;        // [implemented]
    fn group_spaces(&mut self, group: GroupId) -> Result<Vec<SpaceView>>;           // [implemented]
}

pub trait PeopleStore {
    fn create_user(&mut self, u: &NewUser) -> Result<UserId>;                      // [implemented]
    fn create_space(&mut self, s: &NewSpace) -> Result<SpaceId>;                   // [implemented]

    fn user(&mut self, id: UserId) -> Result<Option<User>>;                        // [implemented]
    fn user_by_name(&mut self, username: &str) -> Result<Option<User>>;            // [implemented]
    fn users_by_names(&mut self, usernames: &[String]) -> Result<Vec<User>>;       // [implemented]
    fn list_users(&mut self, q: &UserQuery) -> Result<Vec<UserSummary>>;           // [implemented]
    fn user_summary_by_name(&mut self, username: &str) -> Result<Option<UserSummary>>; // [implemented]
    fn user_groups(&mut self, user: UserId) -> Result<Vec<UserGroup>>;             // [implemented]
    fn set_login_state(&mut self, id: UserId, failed: i64, locked_until: Option<i64>) -> Result<()>; // [implemented]
    fn set_deactivated(&mut self, id: UserId, at: Option<i64>) -> Result<()>;      // [implemented]
    fn set_site_admin(&mut self, id: UserId, is_site_admin: bool) -> Result<()>;  // [implemented]
    fn active_site_admin_count(&mut self) -> Result<u64>;                         // [implemented]
    fn set_profile(&mut self, id: UserId, display_name: &str, email: Option<&str>) -> Result<()>; // [implemented]
    fn set_password(&mut self, id: UserId, password_hash: &str, must_change: bool) -> Result<()>; // [implemented]
    fn delete_sessions(&mut self, user: UserId) -> Result<u64>;                   // [implemented]
    fn delete_other_sessions(&mut self, user: UserId, keep: &[u8; 32]) -> Result<u64>; // [implemented]
    fn create_session(&mut self, s: &Session) -> Result<()>;                       // [implemented]
    fn delete_session(&mut self, id_hash: &[u8; 32]) -> Result<()>;                // [implemented]
    /// Highest role across direct grants and groups. None means no access.
    fn role(&mut self, user: UserId, space: SpaceId) -> Result<Option<Role>>;      // [planned]
    fn session(&mut self, id_hash: &[u8; 32]) -> Result<Option<Session>>;          // [implemented]
    fn token(&mut self, hash: &[u8; 32]) -> Result<Option<ApiToken>>;              // [planned]
    /// Append-only. Called by every domain function that changes users, groups, spaces,
    /// roles or the page tree, in the same transaction (SPEC §13 Audit log).
    fn audit(&mut self, e: &NewAuditEvent) -> Result<()>;                           // [implemented] fills audit_events.space_id from NewAuditEvent.space_id (set for space events)
    fn audit_events(&mut self, limit: u32) -> Result<Vec<AuditEvent>>;             // [implemented] newest first
    fn query_audit(&mut self, q: &AuditQuery) -> Result<Vec<AuditEntry>>;          // [implemented] dynamic WHERE on audit_space / audit_actor / audit_at, newest first by id < before_id
    fn space_id_by_key(&mut self, key: &str) -> Result<Option<SpaceId>>;           // [implemented] includes deleted spaces for audit filtering
}

pub trait TalkStore {
    fn comments(&mut self, page: PageId) -> Result<Vec<Comment>>;                     // [implemented]
    fn comment(&mut self, id: CommentId) -> Result<Option<Comment>>;                  // [implemented]
    fn add_comment(&mut self, c: &NewComment) -> Result<CommentId>;                   // [implemented]
    fn update_comment(&mut self, id: CommentId, body: &str, edited_at: i64) -> Result<bool>; // [implemented]
    fn delete_comment(&mut self, id: CommentId, deleted_at: i64) -> Result<bool>;     // [implemented]
    fn search_comments(&mut self, q: &CommentSearchQuery) -> Result<Vec<CommentSearchHit>>; // [implemented]
    fn watchers(&mut self, page: PageId) -> Result<Vec<UserId>>;                      // [planned]
    fn set_watch(&mut self, user: UserId, page: PageId, on: bool) -> Result<()>;      // [planned]
    fn notify(&mut self, n: &[NewNotification]) -> Result<()>;                        // [planned]
    fn notifications(&mut self, user: UserId, unread_only: bool) -> Result<Vec<Notification>>; // [planned]
    fn mark_read(&mut self, user: UserId, ids: &[NotificationId], at: i64) -> Result<()>; // [planned]
}

pub trait FileStore {                                                         // [implemented]
    fn add_attachment(&mut self, a: &NewAttachment) -> Result<i64>;
    fn attachment(&mut self, page: PageId, id: i64) -> Result<Option<Attachment>>;   // live or trashed
    fn attachments(&mut self, page: PageId, trashed: bool) -> Result<Vec<Attachment>>; // newest first
    fn set_attachment_deleted(&mut self, page: PageId, id: i64, at: Option<i64>) -> Result<bool>;
    fn visible_attachment(&mut self, sha256: &str, user_id: UserId, site_admin: bool) -> Result<Option<Attachment>>;
}
```

**The file bytes are not on the port.** `FsBlobs` (`store/blobs.rs`) is a concrete adapter that only `api/` and `mcp/` call; the domain gets a sha256 and a size and writes the row. The seam is therefore the module boundary, not a trait: a domain function never needs the bytes, so there is nothing to fake in a domain test, and moving files to S3 means replacing `FsBlobs` and the call sites in `api/attachments.rs` (`begin`/`write`/`finish` and `open`) and `mcp/files.rs` (`begin`/`write`/`finish`). Add a trait when a second adapter exists. A failed row insert after a successful `finish()` leaves an unreferenced blob; content addressing makes that harmless and a later sweep can remove blobs no row points to.

The list above is the M1 to M3 shape, not a frozen API. Add a method when a use case needs it. Remove one when no use case calls it.

### What lives where

| Concern | Domain | Adapter |
|---|---|---|
| Can this user edit this space? | `perms::can` decides | `role()` resolves groups with one query |
| Optimistic concurrency | passes `base_version` | `UPDATE ... WHERE version = ?` and maps 0 rows to `Conflict` |
| Version body encoding | hands over the full Markdown | zstd level 3 today, deltas tomorrow |
| Links, mentions | extracts them from Markdown | stores and indexes them |
| Search ranking | builds `SearchQuery` (text, spaces the user can read) | FTS5, bm25, snippets |
| Soft delete | decides who and when | filters `deleted_at IS NULL` everywhere |
| Ids, timestamps | `Ctx.now` comes from the caller. Tests pass a fixed value. | stores it as-is |

## 5. Transactions

One use case runs as one transaction, passed in as a closure:

```rust
// api/ or mcp/
let saved = db.write(move |tx| domain::pages::update(tx, &ctx, input)).await?;
let page  = db.read(move |tx| domain::pages::view(tx, &ctx, id)).await?;
```

```rust
// store/sqlite/mod.rs
impl Db {
    pub async fn write<T, F>(&self, f: F) -> Result<T>
    where F: FnOnce(&mut dyn Tx) -> Result<T> + Send + 'static, T: Send + 'static
    {
        // spawn_blocking: lock the writer, BEGIN IMMEDIATE, run f, COMMIT or ROLLBACK
    }
    pub async fn read<T, F>(&self, f: F) -> Result<T> { /* same on a reader, PRAGMA query_only */ }
}
```

- The domain is synchronous. It never awaits, so it cannot hold a transaction open across network I/O.
- The read path hands out the same `&mut dyn Tx`, but on a `query_only` connection. A write there fails loudly, and the contract tests check that.
- Effects outside the database happen outside the transaction:
  - Blobs are written **before** the transaction that records them. They are content-addressed, so a rolled-back upload only leaves an orphan file. `trib backup --gc` can remove orphans later.
  - Email is an outbox. `notify.rs` writes `notifications` rows. A background task sends anything with `emailed_at IS NULL` and stamps it. A crash can never send mail for a save that rolled back.

## 6. Errors

```rust
pub enum Error {
    NotFound,
    Forbidden,                   // site-admin-only action by someone else: answered as 404
    RoleTooLow,                  // has a role in a visible space, not a high enough one: 403
    Unauthenticated,             // no valid session: 401, the client shows Login
    Conflict { current: u32 },   // stale base_version
    Invalid(&'static str),       // unique title, bad parent, cycle in move
    Storage(Box<dyn std::error::Error + Send + Sync>),
}
```

The adapter maps its own errors into these. For example, a SQLite UNIQUE violation on `(space_id, title)` becomes `Invalid("title taken")`. Handlers map `Error` to HTTP status codes and MCP error codes in one function each.

## 7. Testing

- **Sync domain tests:** `src/domain/` may not name `tokio`, so domain tests are plain `#[test]` functions that drive the async `Db` through `store::block_on` (a test-only helper).
- **Cheap argon2 in tests:** `domain::auth` hashes with m=8 KiB, t=1 under `cfg(test)` and with the SPEC defaults otherwise, so a login test takes milliseconds.
- **Failures that must persist:** `Db::write` rolls back on `Err`, so a failed login returns `Ok(LoginOutcome::BadCredentials | Locked | Deactivated)` after writing its audit event and counter. Only real faults are `Err`.

- **Domain tests** run against the real SQLite adapter on `:memory:`. There are no hand-written fakes to drift from reality. Each test sets up its own data through domain calls, not raw SQL.
- **Contract tests** (`store/contract.rs`) exercise the port directly: CAS conflict, soft-delete filtering, role resolution through groups, search visibility, `query_only` rejection. Every adapter runs the same suite:

  ```rust
  #[test] fn sqlite_contract() { store::contract::run(|| Db::open_in_memory().unwrap()) }
  ```

- **Entry-point tests** stay thin: one per route or tool, checking input parsing and error mapping, because the rules are already covered below them.

## 8. Rules

1. `src/domain/` imports no `rusqlite`, `axum`, `rmcp`, `tokio` or `zstd`. CI checks this with one line: `! grep -rnE 'rusqlite|axum|rmcp|tokio|zstd' src/domain`.
2. SQL lives only in `src/store/sqlite/`.
3. Port methods are named for intent and return domain types. There is no generic `insert`, `update` or `query` method.
4. One use case is one closure, which is one transaction. Effects outside the database go through the outbox or happen before the transaction.
5. A new adapter is done when `contract::run` passes. If a contract test is wrong, fix the test, not the adapter alone.
6. Upgrade path for rule 1, if grep stops being enough: move `domain` and `store` into their own workspace crate without the I/O dependencies, and the compiler enforces it.

**Crate added for MCP:** `rmcp` 3.13 with `server`, `macros` and `transport-streamable-http-server` only (no `auth`, no `reqwest`, no `local`). The reason and the rejected options are in [the stack deep dive](research/2026-12-14-stack-deep-dive.md), section 12: it is the official SDK and follows the spec. It brings about 45 transitive crates (schemars, futures, tokio-util, tracing, uuid, jiff and others); the release binary size change is recorded in the ticket.

**Feature added for `trib mcp`:** `rmcp`'s `transport-io` (the SDK's stdio transport; no new crate).

**Crate added for MCP uploads:** `base64` 0.23 as a direct dependency; already in the tree through `rmcp`.

## 9. Change recipes

What a storage change touches, by design:

| Change | Files touched | Domain changes |
|---|---|---|
| New index or PRAGMA | `migrations/00N_*.sql` | none |
| Deltas instead of full version copies | `store/sqlite/pages.rs` (`save_page`, `version`), one migration | none |
| Attachments to S3 or MinIO | new `S3Blobs` beside `FsBlobs`, one config switch | none |
| Bigger search (tantivy) | `search()` moves to a `SearchIndex` port, fed from the outbox after commit | none |
| SQLite to Postgres | new `store/postgres/`, run `contract::run` | none |
| New column the domain needs | migration, row type, adapter query, then the domain logic that uses it | yes, by definition |

Postgres note: the closure-per-transaction shape works with the sync `postgres` crate inside `spawn_blocking`. That matches today's threading, so nothing above the adapter changes.

## 10. Not done, on purpose

- No `Repository<T>` generics and no ORM. They grow an interface as large as the SQL they hide.
- No mocks of the port. In-memory SQLite is faster to write against and cannot lie about SQL behaviour.
- No unit-of-work or event-bus framework. The closure is the unit of work, and the `notifications` table is the bus.
- No async in the domain. It would add nothing while SQLite is the store.
