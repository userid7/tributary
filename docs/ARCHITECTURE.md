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
   store/sqlite/  (adapter)        store/blobs.rs  (adapter)
   pool, migrations, SQL,          FsBlobs: data/files/ab/cd/<sha256>
   zstd, FTS5
```

Dependencies point down only. `domain` knows the port. It never knows the adapter.

## 3. Module layout

```
web/                   Svelte 5 + Vite app. src/ is the code, dist/ is the committed build. Layout: FRONTEND.md.
src/
  main.rs              config, wiring, runtime
  api/                 axum JSON handlers for the Svelte app. Parse input, call domain, serialise.
  assets.rs            embedded web/dist (Svelte + Vite build), index.html fallback
  mcp/                 rmcp tools. Same domain calls as api/.
  cli/                 trib subcommands
  domain/
    mod.rs             Ctx { actor, via, now }, Error, ids (PageId, SpaceId, UserId)
    pages.rs           create, update, move, restore, delete (soft)
    perms.rs           can(ctx, action, space) -> Result<()>
    comments.rs
    notify.rs          who gets told, what kind. Writes rows, never sends email.
    markdown.rs        normalise (alerts, [[links]]), extract links and @mentions
  store/
    mod.rs             the port: Tx and its four traits, row types
    contract.rs        tests every adapter must pass
    sqlite/
      mod.rs           Db: 1 writer + N readers, read()/write()
      migrate.rs       PRAGMA user_version, migrations/*.sql
      pages.rs people.rs talk.rs files.rs   one impl block per port trait
    blobs.rs           BlobStore trait + FsBlobs
```

## 4. The port

The port is a few traits grouped by aggregate, not one repository per table. Methods are named for what the domain means, and return domain types. No SQL types, no rows, no `rusqlite::Error` cross it.

```rust
// src/store/mod.rs
pub trait Tx: PageStore + PeopleStore + TalkStore + FileStore {}

pub trait PageStore {
    fn page(&mut self, id: PageId) -> Result<Option<Page>>;
    fn page_by_slug(&mut self, space: SpaceId, slug: &str) -> Result<Option<Page>>;
    fn tree(&mut self, space: SpaceId) -> Result<Vec<TreeNode>>;
    /// Compare-and-swap. Writes the page row, the version, and the outgoing links
    /// in one step. Returns Error::Conflict { current } if base_version is stale.
    fn save_page(&mut self, w: &PageWrite) -> Result<Saved>;
    fn history(&mut self, id: PageId) -> Result<Vec<VersionMeta>>;
    fn version(&mut self, id: PageId, v: u32) -> Result<Option<Version>>;
    fn backlinks(&mut self, id: PageId) -> Result<Vec<PageRef>>;
    fn search(&mut self, q: &SearchQuery) -> Result<Vec<Hit>>;
    fn recent(&mut self, spaces: &[SpaceId], limit: u32) -> Result<Vec<Change>>;
    fn set_deleted(&mut self, id: PageId, by: Option<UserId>, at: i64) -> Result<()>;
    fn move_page(&mut self, id: PageId, parent: Option<PageId>, position: f64) -> Result<()>;
}

pub trait PeopleStore {
    fn user(&mut self, id: UserId) -> Result<Option<User>>;
    fn user_by_name(&mut self, username: &str) -> Result<Option<User>>;
    /// Highest role across direct grants and groups. None means no access.
    fn role(&mut self, user: UserId, space: SpaceId) -> Result<Option<Role>>;
    fn session(&mut self, id_hash: &[u8; 32]) -> Result<Option<Session>>;
    fn token(&mut self, hash: &[u8; 32]) -> Result<Option<ApiToken>>;
    // spaces, groups, grants, users: create/update in the same style
    /// Append-only. Called by every domain function that changes users, groups, spaces,
    /// roles or the page tree, in the same transaction (SPEC §13 Audit log).
    fn audit(&mut self, e: &NewAuditEvent) -> Result<()>;
    fn audit_events(&mut self, q: &AuditQuery) -> Result<Vec<AuditEvent>>;
}

pub trait TalkStore {
    fn comments(&mut self, page: PageId) -> Result<Vec<Comment>>;
    fn add_comment(&mut self, c: &NewComment) -> Result<CommentId>;
    fn watchers(&mut self, page: PageId) -> Result<Vec<UserId>>;
    fn set_watch(&mut self, user: UserId, page: PageId, on: bool) -> Result<()>;
    fn notify(&mut self, n: &[NewNotification]) -> Result<()>;
    fn notifications(&mut self, user: UserId, unread_only: bool) -> Result<Vec<Notification>>;
    fn mark_read(&mut self, user: UserId, ids: &[NotificationId], at: i64) -> Result<()>;
}

pub trait FileStore {
    fn attach(&mut self, a: &NewAttachment) -> Result<AttachmentId>;
    fn attachments(&mut self, page: PageId) -> Result<Vec<Attachment>>;
}

pub trait BlobStore: Send + Sync {
    fn put(&self, bytes: &[u8]) -> Result<Sha256>;          // idempotent
    fn open(&self, sha: &Sha256) -> Result<Option<std::fs::File>>;
}
```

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
    Forbidden,
    Conflict { current: u32 },   // stale base_version
    Invalid(&'static str),       // unique title, bad parent, cycle in move
    Storage(Box<dyn std::error::Error + Send + Sync>),
}
```

The adapter maps its own errors into these. For example, a SQLite UNIQUE violation on `(space_id, title)` becomes `Invalid("title taken")`. Handlers map `Error` to HTTP status codes and MCP error codes in one function each.

## 7. Testing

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
