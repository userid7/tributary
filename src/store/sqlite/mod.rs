mod groups;
pub mod migrate;
mod pages;
mod people;
mod spaces;

use std::path::Path;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use rusqlite::{Connection, ErrorCode, OpenFlags, TransactionBehavior};

use crate::domain::{Error, Result};
use crate::store::Tx;

const READER_COUNT: usize = 3;
#[allow(dead_code)]
static MEM_DB_COUNTER: AtomicU64 = AtomicU64::new(0);

struct DbInner {
    writer: Mutex<Connection>,
    #[allow(dead_code)]
    readers: Vec<Mutex<Connection>>,
    #[allow(dead_code)]
    next_reader: AtomicUsize,
}

#[derive(Clone)]
pub struct Db(Arc<DbInner>);

pub(super) struct SqliteTx<'a> {
    conn: &'a Connection,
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

        let mut readers = Vec::with_capacity(READER_COUNT);
        for _ in 0..READER_COUNT {
            let reader = Connection::open(path).map_err(storage_err)?;
            configure_reader(&reader)?;
            readers.push(Mutex::new(reader));
        }

        Ok(Self(Arc::new(DbInner {
            writer: Mutex::new(writer),
            readers,
            next_reader: AtomicUsize::new(0),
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

        let mut readers = Vec::with_capacity(READER_COUNT);
        for _ in 0..READER_COUNT {
            let reader = Connection::open_with_flags(&uri, flags).map_err(storage_err)?;
            configure_reader(&reader)?;
            readers.push(Mutex::new(reader));
        }

        Ok(Self(Arc::new(DbInner {
            writer: Mutex::new(writer),
            readers,
            next_reader: AtomicUsize::new(0),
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

    /// Test seeding for tables that have no store methods yet (groups, ticket 16).
    #[cfg(test)]
    pub fn exec_raw(&self, sql: &str) {
        let conn = self.0.writer.lock().expect("writer lock");
        conn.execute_batch(sql).expect("raw test SQL");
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
            let result = {
                let mut stx = SqliteTx { conn: &tx };
                f(&mut stx)
            };
            match result {
                Ok(val) => {
                    tx.commit().map_err(storage_err)?;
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
            let idx = inner.next_reader.fetch_add(1, Ordering::Relaxed) % inner.readers.len();
            let mut conn = inner.readers[idx]
                .lock()
                .map_err(|e| Error::Storage(e.to_string().into()))?;
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Deferred)
                .map_err(storage_err)?;
            let mut stx = SqliteTx { conn: &tx };
            f(&mut stx)
        })
        .await
        .map_err(|e| Error::Storage(Box::new(e)))?
    }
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
        assert_eq!(version, 1);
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
