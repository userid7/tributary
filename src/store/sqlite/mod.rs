pub mod backup;
mod files;
mod groups;
pub mod migrate;
mod notice;
mod pages;
mod people;
mod spaces;
mod talk;
mod tickets;

use std::path::Path;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use rusqlite::{Connection, ErrorCode, OpenFlags, TransactionBehavior};

use crate::domain::{Error, Result};
use crate::store::Tx;

#[allow(dead_code)]
static MEM_DB_COUNTER: AtomicU64 = AtomicU64::new(0);

struct DbInner {
    writer: Mutex<Connection>,
    #[allow(dead_code)]
    readers: Vec<Mutex<Connection>>,
    #[allow(dead_code)]
    next_reader: AtomicUsize,
    /// Bumped after every committed write that changed any page tree (see `tree_gen`).
    tree_gen: AtomicU64,
}

#[derive(Clone)]
pub struct Db(Arc<DbInner>);

pub(super) struct SqliteTx<'a> {
    conn: &'a Connection,
    /// Set by every method that adds, removes, moves or renames a live page.
    tree_dirty: bool,
}

impl Tx for SqliteTx<'_> {}

impl Db {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| Error::Storage(Box::new(e)))?;
        }

        let mut writer = Connection::open(path).map_err(storage_err)?;
        writer
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA synchronous = NORMAL;
                 PRAGMA foreign_keys = ON;
                 PRAGMA busy_timeout = 5000;",
            )
            .map_err(storage_err)?;
        migrate::apply(&mut writer)?;

        let mut readers = Vec::with_capacity(reader_count());
        for _ in 0..reader_count() {
            let reader = Connection::open(path).map_err(storage_err)?;
            configure_reader(&reader)?;
            readers.push(Mutex::new(reader));
        }

        Ok(Self(Arc::new(DbInner {
            writer: Mutex::new(writer),
            readers,
            next_reader: AtomicUsize::new(0),
            tree_gen: AtomicU64::new(0),
        })))
    }

    #[allow(dead_code)]
    pub fn open_in_memory() -> Result<Self> {
        let id = MEM_DB_COUNTER.fetch_add(1, Ordering::Relaxed);
        let uri = format!("file:trib_mem_{id}?mode=memory&cache=shared");
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_URI;

        let mut writer = Connection::open_with_flags(&uri, flags).map_err(storage_err)?;
        writer
            .execute_batch(
                "PRAGMA foreign_keys = ON;
                 PRAGMA busy_timeout = 5000;",
            )
            .map_err(storage_err)?;
        migrate::apply(&mut writer)?;

        let mut readers = Vec::with_capacity(reader_count());
        for _ in 0..reader_count() {
            let reader = Connection::open_with_flags(&uri, flags).map_err(storage_err)?;
            configure_reader(&reader)?;
            readers.push(Mutex::new(reader));
        }

        Ok(Self(Arc::new(DbInner {
            writer: Mutex::new(writer),
            readers,
            next_reader: AtomicUsize::new(0),
            tree_gen: AtomicU64::new(0),
        })))
    }

    pub fn migrate(&self) -> Result<()> {
        let mut writer = self
            .0
            .writer
            .lock()
            .map_err(|e| Error::Storage(e.to_string().into()))?;
        migrate::apply(&mut writer)
    }

    /// Changes whenever a committed write may have changed a page tree: this process's own counter
    /// (page created, renamed, moved, deleted, restored or purged) and SQLite's `data_version`, which
    /// moves when another process commits (`trib mcp` beside `trib serve`). A cached tree is valid
    /// while this is the pair read before it was built.
    pub async fn tree_gen(&self) -> Result<(u64, i64)> {
        let inner = self.0.clone();
        tokio::task::spawn_blocking(move || {
            // `data_version` is per connection: always the writer, whose own commits leave it alone.
            let conn = inner
                .writer
                .lock()
                .map_err(|e| Error::Storage(e.to_string().into()))?;
            let others = conn
                .query_row("PRAGMA data_version", [], |r| r.get(0))
                .map_err(storage_err)?;
            Ok((inner.tree_gen.load(Ordering::Acquire), others))
        })
        .await
        .map_err(|e| Error::Storage(Box::new(e)))?
    }

    #[allow(dead_code)]
    pub async fn write<T, F>(&self, f: F) -> Result<T>
    where
        F: FnOnce(&mut dyn Tx) -> Result<T> + Send + 'static,
        T: Send + 'static,
    {
        let inner = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let mut conn = inner
                .writer
                .lock()
                .map_err(|e| Error::Storage(e.to_string().into()))?;
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(storage_err)?;
            let (result, tree_dirty) = {
                let mut stx = SqliteTx {
                    conn: &tx,
                    tree_dirty: false,
                };
                (f(&mut stx), stx.tree_dirty)
            };
            match result {
                Ok(val) => {
                    tx.commit().map_err(storage_err)?;
                    // After the commit, so a reader that sees the new number also sees the data.
                    if tree_dirty {
                        inner.tree_gen.fetch_add(1, Ordering::Release);
                    }
                    Ok(val)
                }
                Err(err) => Err(err),
            }
        })
        .await
        .map_err(|e| Error::Storage(Box::new(e)))?
    }

    #[allow(dead_code)]
    pub async fn read<T, F>(&self, f: F) -> Result<T>
    where
        F: FnOnce(&mut dyn Tx) -> Result<T> + Send + 'static,
        T: Send + 'static,
    {
        let inner = self.0.clone();
        tokio::task::spawn_blocking(move || {
            // Take any idle reader so a quick read never queues behind a slow one;
            // wait on the next one in turn only when all are busy.
            let start = inner.next_reader.fetch_add(1, Ordering::Relaxed);
            let n = inner.readers.len();
            let idle = (0..n).find_map(|i| inner.readers[(start + i) % n].try_lock().ok());
            let mut conn = match idle {
                Some(conn) => conn,
                None => inner.readers[start % n]
                    .lock()
                    .map_err(|e| Error::Storage(e.to_string().into()))?,
            };
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Deferred)
                .map_err(storage_err)?;
            let mut stx = SqliteTx {
                conn: &tx,
                tree_dirty: false,
            };
            f(&mut stx)
        })
        .await
        .map_err(|e| Error::Storage(Box::new(e)))?
    }
}

/// One read connection per core, 2 to 8: reads run in parallel, each connection costs about 2 MB of cache.
fn reader_count() -> usize {
    std::thread::available_parallelism().map_or(3, |n| n.get().clamp(2, 8))
}

fn configure_reader(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "PRAGMA query_only = ON;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;",
    )
    .map_err(storage_err)
}

fn storage_err(err: rusqlite::Error) -> Error {
    Error::Storage(Box::new(err))
}

fn map_constraint(err: rusqlite::Error, msg: &'static str) -> Error {
    if let rusqlite::Error::SqliteFailure(ref sqlite_err, _) = err
        && sqlite_err.code == ErrorCode::ConstraintViolation
    {
        return Error::Invalid(msg);
    }
    storage_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_contract() {
        crate::store::contract::run(|| Db::open_in_memory().expect("open in-memory db"));
    }

    #[test]
    fn reader_rejects_write_and_writer_rolls_back() {
        let db = Db::open_in_memory().expect("open in-memory db");

        // Reader connection must reject writes because PRAGMA query_only = ON.
        let reader = db.0.readers[0].lock().unwrap();
        let err = reader
            .execute(
                "INSERT INTO spaces (key, name, created_at) VALUES ('eng', 'Eng', 1)",
                [],
            )
            .unwrap_err();
        assert!(
            err.to_string().contains("readonly"),
            "unexpected error: {err}"
        );
        drop(reader);

        // Writer transaction rollback leaves no rows.
        {
            let mut writer = db.0.writer.lock().unwrap();
            let tx = writer
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .unwrap();
            tx.execute(
                "INSERT INTO spaces (key, name, created_at) VALUES ('eng', 'Eng', 1)",
                [],
            )
            .unwrap();
            drop(tx);
        }

        let reader = db.0.readers[0].lock().unwrap();
        let count: i64 = reader
            .query_row("SELECT count(*) FROM spaces", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn migrate_sets_user_version() {
        let db = Db::open_in_memory().expect("open in-memory db");
        let reader = db.0.readers[0].lock().unwrap();
        let version: u32 = reader
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 15);
    }

    #[test]
    fn migration_0002_backfills_live_pages_only_and_tracks_saves_and_deletes() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        // Simulate an existing v1 database before FTS5 arrived.
        conn.execute_batch(include_str!("../../../migrations/0001_initial.sql"))
            .unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
        conn.execute(
            "INSERT INTO users (username, display_name, password_hash, created_at)
             VALUES ('alice', 'Alice', 'hash', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO spaces (key, name, created_at) VALUES ('eng', 'Engineering', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO pages (space_id, position, slug, title, body, version, created_by, created_at, updated_by, updated_at, deleted_at)
             VALUES (1, 0, 'live', 'Live Runbook', 'alpha deployment guide', 1, 1, 1, 1, 1, NULL)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO pages (space_id, position, slug, title, body, version, created_by, created_at, updated_by, updated_at, deleted_at)
             VALUES (1, 1, 'gone', 'Deleted Note', 'ghostly secret text', 1, 1, 1, 1, 1, 50)",
            [],
        )
        .unwrap();

        migrate::apply(&mut conn).unwrap();
        let version: u32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 15);

        let fts_sql: String = conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'pages_fts'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(fts_sql.contains("unicode61 remove_diacritics 2"));
        assert!(fts_sql.contains("prefix='2 3'"));

        let live_hits: Vec<i64> = conn
            .prepare("SELECT rowid FROM pages_fts WHERE pages_fts MATCH '\"alpha\"'")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap();
        assert_eq!(live_hits, vec![1]);

        let deleted_hits: Vec<i64> = conn
            .prepare("SELECT rowid FROM pages_fts WHERE pages_fts MATCH '\"ghostly\"'")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap();
        assert!(deleted_hits.is_empty());

        // Integrity check passes after backfill and after update + soft delete.
        conn.execute(
            "UPDATE pages SET title = 'Live Updated', body = 'beta release' WHERE id = 1",
            [],
        )
        .unwrap();
        let old_hits: i64 = conn
            .query_row(
                "SELECT count(*) FROM pages_fts WHERE pages_fts MATCH '\"alpha\"'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(old_hits, 0);
        let new_hits: i64 = conn
            .query_row(
                "SELECT count(*) FROM pages_fts WHERE pages_fts MATCH '\"beta\"'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(new_hits, 1);

        conn.execute("UPDATE pages SET deleted_at = 99 WHERE id = 1", [])
            .unwrap();
        let after_delete: i64 = conn
            .query_row(
                "SELECT count(*) FROM pages_fts WHERE pages_fts MATCH '\"beta\"'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(after_delete, 0);

        conn.execute(
            "INSERT INTO pages_fts(pages_fts) VALUES('integrity-check')",
            [],
        )
        .unwrap();

        let trash_root: Option<i64> = conn
            .query_row("SELECT trash_root_id FROM pages WHERE id = 2", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(trash_root, Some(2));
    }

    #[test]
    fn migration_0008_backfills_live_comments_only_and_tracks_updates_and_deletes() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        conn.execute_batch(include_str!("../../../migrations/0001_initial.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../../../migrations/0002_fts.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../../../migrations/0003_trash_root.sql"))
            .unwrap();
        conn.execute_batch(include_str!(
            "../../../migrations/0004_space_deleted_by.sql"
        ))
        .unwrap();
        conn.execute_batch(include_str!(
            "../../../migrations/0005_covering_indexes.sql"
        ))
        .unwrap();
        conn.execute_batch(include_str!(
            "../../../migrations/0006_api_token_client.sql"
        ))
        .unwrap();
        conn.execute_batch(include_str!("../../../migrations/0007_fts_vocab.sql"))
            .unwrap();
        conn.pragma_update(None, "user_version", 7).unwrap();

        conn.execute(
            "INSERT INTO users (username, display_name, password_hash, created_at)
             VALUES ('alice', 'Alice', 'hash', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO spaces (key, name, created_at) VALUES ('eng', 'Engineering', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO pages (space_id, position, slug, title, body, version, created_by, created_at, updated_by, updated_at)
             VALUES (1, 0, 'doc', 'Doc', 'body', 1, 1, 1, 1, 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO comments (page_id, author_id, body, created_at, deleted_at)
             VALUES (1, 1, 'alpha live comment', 10, NULL)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO comments (page_id, author_id, body, created_at, deleted_at)
             VALUES (1, 1, 'ghost deleted comment', 11, 50)",
            [],
        )
        .unwrap();

        migrate::apply(&mut conn).unwrap();
        let version: u32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 15);

        let live_hits: Vec<i64> = conn
            .prepare("SELECT rowid FROM comments_fts WHERE comments_fts MATCH '\"alpha\"'")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap();
        assert_eq!(live_hits, vec![1]);

        let deleted_hits: Vec<i64> = conn
            .prepare("SELECT rowid FROM comments_fts WHERE comments_fts MATCH '\"ghost\"'")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap();
        assert!(deleted_hits.is_empty());

        conn.execute(
            "UPDATE comments SET body = 'beta edited comment', edited_at = 20 WHERE id = 1",
            [],
        )
        .unwrap();
        let old_hits: i64 = conn
            .query_row(
                "SELECT count(*) FROM comments_fts WHERE comments_fts MATCH '\"alpha\"'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(old_hits, 0);
        let new_hits: i64 = conn
            .query_row(
                "SELECT count(*) FROM comments_fts WHERE comments_fts MATCH '\"beta\"'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(new_hits, 1);

        conn.execute("UPDATE comments SET deleted_at = 99 WHERE id = 1", [])
            .unwrap();
        let after_delete: i64 = conn
            .query_row(
                "SELECT count(*) FROM comments_fts WHERE comments_fts MATCH '\"beta\"'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(after_delete, 0);

        conn.execute(
            "INSERT INTO comments_fts(comments_fts) VALUES('integrity-check')",
            [],
        )
        .unwrap();
    }

    #[test]
    fn migration_0011_keeps_notifications_and_accepts_the_new_kinds() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        // A version 10 database: run every migration before 0011 by hand.
        for sql in [
            include_str!("../../../migrations/0001_initial.sql"),
            include_str!("../../../migrations/0002_fts.sql"),
            include_str!("../../../migrations/0003_trash_root.sql"),
            include_str!("../../../migrations/0004_space_deleted_by.sql"),
            include_str!("../../../migrations/0005_covering_indexes.sql"),
            include_str!("../../../migrations/0006_api_token_client.sql"),
            include_str!("../../../migrations/0007_fts_vocab.sql"),
            include_str!("../../../migrations/0008_comments_fts.sql"),
            include_str!("../../../migrations/0009_watch_notify.sql"),
            include_str!("../../../migrations/0010_edit_count.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 10).unwrap();
        conn.execute_batch(
            "INSERT INTO users (username, display_name, password_hash, created_at) VALUES ('alice', 'Alice', 'h', 1);
             INSERT INTO spaces (key, name, created_at) VALUES ('eng', 'Engineering', 1);
             INSERT INTO pages (space_id, position, slug, title, body, version, created_by, created_at, updated_by, updated_at)
               VALUES (1, 0, 'doc', 'Doc', 'body', 1, 1, 1, 1, 1);
             INSERT INTO notifications (user_id, kind, page_id, version, actor_id, created_at, edit_count, from_version)
               VALUES (1, 'edit', 1, 3, 1, 5, 2, 2);",
        )
        .unwrap();

        migrate::apply(&mut conn).unwrap();

        let (kind, version, edit_count, from_version): (String, i64, i64, i64) = conn
            .query_row(
                "SELECT kind, version, edit_count, from_version FROM notifications WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(
            (kind.as_str(), version, edit_count, from_version),
            ("edit", 3, 2, 2)
        );
        for kind in ["assigned", "status"] {
            conn.execute(
                "INSERT INTO notifications (user_id, kind, page_id, actor_id, created_at) VALUES (1, ?1, 1, 1, 9)",
                [kind],
            )
            .unwrap();
        }
        assert!(
            conn.execute(
                "INSERT INTO notifications (user_id, kind, page_id, actor_id, created_at) VALUES (1, 'nope', 1, 1, 9)",
                [],
            )
            .is_err()
        );
        let indexes: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'index' AND tbl_name = 'notifications' AND name IN ('notifications_inbox', 'notifications_unread_edit')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(indexes, 2);
    }

    #[test]
    fn open_file_enables_wal_and_transactions_run() {
        let dir = std::env::temp_dir().join(format!("trib_test_{}", std::process::id()));
        let db_path = dir.join("test.db");
        let db = Db::open(&db_path).expect("open file db");

        let mode: String = db.0.readers[0]
            .lock()
            .unwrap()
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode.to_lowercase(), "wal");

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let err = db
                .write(|_tx| Err::<(), _>(Error::Invalid("rollback")))
                .await
                .unwrap_err();
            assert!(matches!(err, Error::Invalid("rollback")));
            let val = db.read(|_tx| Ok(42)).await.unwrap();
            assert_eq!(val, 42);
        });

        drop(db);
        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_file(dir.join("test.db-wal"));
        let _ = std::fs::remove_file(dir.join("test.db-shm"));
        let _ = std::fs::remove_dir(&dir);
    }
}
