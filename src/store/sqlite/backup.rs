//! The SQL side of `trib backup` and `trib restore`: each function opens its own connection to a
//! database file, so it works while `trib serve` has the same file open.

use std::path::Path;

use rusqlite::{Connection, OpenFlags};

fn open_existing(path: &Path, flags: OpenFlags) -> Result<Connection, String> {
    Connection::open_with_flags(path, flags)
        .map_err(|e| format!("cannot open {}: {e}", path.display()))
}

/// A consistent copy of the live database, taken in one read transaction (writers are not blocked).
pub fn vacuum_into(db: &Path, dest: &Path) -> Result<(), String> {
    let conn = open_existing(db, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    conn.busy_timeout(std::time::Duration::from_secs(30))
        .map_err(|e| e.to_string())?;
    conn.execute("VACUUM INTO ?1", [dest.to_string_lossy().as_ref()])
        .map(|_| ())
        .map_err(|e| format!("cannot copy the database: {e}"))
}

/// `Ok(())` when `PRAGMA integrity_check` says ok; otherwise what it found.
pub fn integrity_check(db: &Path) -> Result<(), String> {
    let conn = open_existing(db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut stmt = conn
        .prepare("PRAGMA integrity_check")
        .map_err(|e| e.to_string())?;
    let lines: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .and_then(|rows| rows.collect())
        .map_err(|e| e.to_string())?;
    if lines == ["ok"] {
        Ok(())
    } else {
        Err(lines.join("; "))
    }
}

/// True when no other process has the database open: the connection can switch to exclusive locking.
pub fn is_unused(db: &Path) -> Result<bool, String> {
    let conn = open_existing(db, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    conn.busy_timeout(std::time::Duration::ZERO)
        .map_err(|e| e.to_string())?;
    let locked = conn
        .execute_batch("PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE; COMMIT;")
        .is_err();
    Ok(!locked)
}
