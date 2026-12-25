//! `trib backup` and `trib restore` (SPEC section 13): the database through SQLite, the files
//! folder through the file system. Sync std I/O; the CLI calls it directly.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::store::sqlite::backup as sql;

const DB_NAME: &str = "tributary.db";
const FILES_DIR: &str = "files";

#[derive(Debug)]
pub enum BackupError {
    /// The request cannot be done as asked (exit 2): nothing was changed.
    Refused(String),
    /// Something broke along the way (exit 1).
    Failed(String),
}

impl fmt::Display for BackupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Self::Refused(m) | Self::Failed(m)) = self;
        f.write_str(m)
    }
}

fn io_err(what: &str, path: &Path, e: io::Error) -> BackupError {
    BackupError::Failed(format!("{what} {}: {e}", path.display()))
}

#[derive(Debug, PartialEq, Eq)]
pub struct BackupSummary {
    pub db_bytes: u64,
    pub files: u64,
    pub hard_linked: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct RestoreSummary {
    pub db_bytes: u64,
    pub files: u64,
    /// Where the previous database and files went; `None` when the data folder had none.
    pub moved_to: Option<PathBuf>,
}

/// Copies the live database and files folder into `dest`. Safe while the server runs.
pub fn backup(data_dir: &Path, dest: &Path) -> Result<BackupSummary, BackupError> {
    let db = data_dir.join(DB_NAME);
    if !db.is_file() {
        return Err(BackupError::Refused(format!(
            "No database at {}. Set TRIB_DATA_DIR to the data folder.",
            db.display()
        )));
    }
    require_empty_dir(dest)?;
    sql::vacuum_into(&db, &dest.join(DB_NAME))
        .map_err(|e| BackupError::Failed(format!("Cannot copy the database: {e}")))?;
    // After the database copy: every file row in it already has its file on disk.
    let (files, hard_linked) = copy_tree(&data_dir.join(FILES_DIR), &dest.join(FILES_DIR), true)?;
    let db_bytes = fs::metadata(dest.join(DB_NAME))
        .map_err(|e| io_err("Cannot read", dest, e))?
        .len();
    Ok(BackupSummary {
        db_bytes,
        files,
        hard_linked,
    })
}

/// Makes `dir` when it does not exist; refuses one that has anything in it. Shared by the
/// commands that write a new folder (backup, export).
pub fn require_empty_dir(dir: &Path) -> Result<(), BackupError> {
    match fs::read_dir(dir) {
        Ok(mut entries) => {
            if entries.next().is_some() {
                return Err(BackupError::Refused(format!(
                    "The folder {} is not empty. Pick an empty folder.",
                    dir.display()
                )));
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::create_dir_all(dir).map_err(|e| io_err("Cannot create", dir, e))?;
        }
        Err(e) => return Err(io_err("Cannot read", dir, e)),
    }
    Ok(())
}

/// Puts the backup in `src` into `data_dir`. The old database and files move to
/// `before-restore-<stamp>` inside it; nothing is deleted. `stamp` is `YYYYMMDD-HHMMSS`.
pub fn restore(data_dir: &Path, src: &Path, stamp: &str) -> Result<RestoreSummary, BackupError> {
    let backup_db = src.join(DB_NAME);
    if !backup_db.is_file() {
        return Err(BackupError::Refused(format!(
            "There is no {DB_NAME} in {}. Give the folder that `trib backup` wrote.",
            src.display()
        )));
    }
    sql::integrity_check(&backup_db).map_err(|e| {
        BackupError::Failed(format!(
            "The backup failed its integrity check ({e}). Nothing was changed."
        ))
    })?;
    let live_db = data_dir.join(DB_NAME);
    if live_db.is_file()
        && !sql::is_unused(&live_db)
            .map_err(|e| BackupError::Failed(format!("Cannot check the database: {e}")))?
    {
        // shortcut: the lock is dropped before the move, so a server started in between is not caught; fine for a manual command.
        return Err(BackupError::Refused(
            "Stop trib serve and trib mcp first, then run restore again.".into(),
        ));
    }

    // Copy next to the live data first: if that breaks, the live data was never touched.
    fs::create_dir_all(data_dir).map_err(|e| io_err("Cannot create", data_dir, e))?;
    let staged_db = data_dir.join(format!("{DB_NAME}.restoring"));
    let staged_files = data_dir.join(format!("{FILES_DIR}.restoring"));
    let staged = (|| {
        remove_tree(&staged_files)?;
        fs::copy(&backup_db, &staged_db).map_err(|e| io_err("Cannot copy", &backup_db, e))?;
        copy_tree(&src.join(FILES_DIR), &staged_files, false)
    })();
    let (files, _) = match staged {
        Ok(v) => v,
        Err(e) => {
            let _ = fs::remove_file(&staged_db);
            let _ = remove_tree(&staged_files);
            return Err(e);
        }
    };

    let aside = data_dir.join(format!("before-restore-{stamp}"));
    let mut moved = false;
    for name in [DB_NAME, "tributary.db-wal", "tributary.db-shm", FILES_DIR] {
        let from = data_dir.join(name);
        if from.exists() {
            fs::create_dir_all(&aside).map_err(|e| io_err("Cannot create", &aside, e))?;
            fs::rename(&from, aside.join(name)).map_err(|e| io_err("Cannot move", &from, e))?;
            moved = true;
        }
    }
    fs::rename(&staged_db, &live_db).map_err(|e| io_err("Cannot put in place", &live_db, e))?;
    let live_files = data_dir.join(FILES_DIR);
    fs::rename(&staged_files, &live_files)
        .map_err(|e| io_err("Cannot put in place", &live_files, e))?;
    let db_bytes = fs::metadata(&live_db)
        .map_err(|e| io_err("Cannot read", &live_db, e))?
        .len();
    Ok(RestoreSummary {
        db_bytes,
        files,
        moved_to: moved.then_some(aside),
    })
}

fn remove_tree(p: &Path) -> Result<(), BackupError> {
    match fs::remove_dir_all(p) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(io_err("Cannot remove", p, e)),
        _ => Ok(()),
    }
}

/// Copies `from` to `to` (made even when `from` is missing). Skips `tmp`, where uploads in flight
/// live. With `link`, hard-links each file and falls back to a copy where the file system refuses.
/// Returns the file count and whether every file was linked.
fn copy_tree(from: &Path, to: &Path, link: bool) -> Result<(u64, bool), BackupError> {
    fs::create_dir_all(to).map_err(|e| io_err("Cannot create", to, e))?;
    let (mut count, mut all_linked) = (0, link);
    let entries = match fs::read_dir(from) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok((0, link)),
        Err(e) => return Err(io_err("Cannot read", from, e)),
    };
    for entry in entries {
        let entry = entry.map_err(|e| io_err("Cannot read", from, e))?;
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        let kind = entry
            .file_type()
            .map_err(|e| io_err("Cannot read", &src, e))?;
        if kind.is_dir() {
            if entry.file_name() == "tmp" {
                continue;
            }
            let (n, linked) = copy_tree(&src, &dst, link)?;
            count += n;
            all_linked &= linked;
        } else if kind.is_file() {
            if !(link && fs::hard_link(&src, &dst).is_ok()) {
                fs::copy(&src, &dst).map_err(|e| io_err("Cannot copy", &src, e))?;
                all_linked = false;
            }
            count += 1;
        }
    }
    Ok((count, all_linked))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use rusqlite::Connection;

    use super::*;
    use crate::store::sqlite::Db;

    fn fresh(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("trib-backup-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn put_file(root: &Path, rel: &str, bytes: &[u8]) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }

    /// A data folder with a migrated database (one space) and two blobs; the `Db` is dropped.
    fn data_dir(name: &str) -> PathBuf {
        let data = fresh(name).join("data");
        drop(Db::open(data.join(DB_NAME)).unwrap());
        let conn = Connection::open(data.join(DB_NAME)).unwrap();
        conn.execute(
            "INSERT INTO spaces (key, name, created_at) VALUES ('eng', 'Eng', 1)",
            [],
        )
        .unwrap();
        put_file(&data, "files/ab/cd/abcd01", b"first");
        put_file(&data, "files/ef/01/ef0123", b"second");
        put_file(&data, "files/tmp/upload-1-0", b"half an upload");
        data
    }

    /// Every table's rows as text, so two databases compare with one `assert_eq!`.
    fn dump(db: &Path) -> BTreeMap<String, Vec<String>> {
        let conn = Connection::open(db).unwrap();
        let tables: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let mut out = BTreeMap::new();
        for t in tables {
            let mut stmt = conn.prepare(&format!("SELECT * FROM \"{t}\"")).unwrap();
            let n = stmt.column_count();
            let mut rows: Vec<String> = stmt
                .query_map([], |r| {
                    Ok((0..n)
                        .map(|i| match r.get_ref(i).unwrap() {
                            rusqlite::types::ValueRef::Text(t) => {
                                String::from_utf8_lossy(t).into_owned()
                            }
                            other => format!("{other:?}"),
                        })
                        .collect::<Vec<_>>()
                        .join("|"))
                })
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            rows.sort();
            out.insert(t, rows);
        }
        out
    }

    fn files_of(root: &Path) -> BTreeMap<String, Vec<u8>> {
        fn walk(dir: &Path, base: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for e in fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    walk(&p, base, out);
                } else {
                    let rel = p
                        .strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/");
                    out.insert(rel, fs::read(&p).unwrap());
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(root, root, &mut out);
        out
    }

    #[test]
    fn backup_taken_while_a_write_is_open_is_consistent() {
        let data = data_dir("while-writing");
        let _server = Db::open(data.join(DB_NAME)).unwrap();
        let busy = Connection::open(data.join(DB_NAME)).unwrap();
        busy.execute_batch(
            "BEGIN IMMEDIATE;
             INSERT INTO spaces (key, name, created_at) VALUES ('pending', 'Pending', 2);",
        )
        .unwrap();

        let dest = data.parent().unwrap().join("bk");
        let s = backup(&data, &dest).unwrap();
        busy.execute_batch("COMMIT").unwrap();

        sql::integrity_check(&dest.join(DB_NAME)).unwrap();
        let keys = dump(&dest.join(DB_NAME))["spaces"].clone();
        assert_eq!(keys.len(), 1, "only the committed space: {keys:?}");
        assert!(keys[0].contains("eng"));
        assert_eq!(s.files, 2, "the upload in flight is left out");
        assert_eq!(files_of(&dest.join(FILES_DIR)).len(), 2);
        assert!(s.db_bytes > 0);
    }

    #[test]
    fn backup_needs_a_new_or_empty_folder_and_a_database() {
        let data = data_dir("dir-rule");
        let root = data.parent().unwrap();
        let full = root.join("full");
        put_file(&full, "x.txt", b"x");
        let Err(BackupError::Refused(m)) = backup(&data, &full) else {
            panic!("a folder with files must be refused");
        };
        assert_eq!(
            m,
            format!(
                "The folder {} is not empty. Pick an empty folder.",
                full.display()
            )
        );
        let Err(BackupError::Refused(m)) = restore(&data, Path::new("nosuchdir"), "x") else {
            panic!("a folder without a database must be refused");
        };
        assert_eq!(
            m,
            "There is no tributary.db in nosuchdir. Give the folder that `trib backup` wrote."
        );
        assert!(full.join("x.txt").exists() && !full.join(DB_NAME).exists());

        let empty = root.join("empty");
        fs::create_dir_all(&empty).unwrap();
        backup(&data, &empty).unwrap();
        assert!(empty.join(DB_NAME).is_file());

        let Err(BackupError::Refused(m)) = backup(&root.join("nowhere"), &root.join("bk")) else {
            panic!("no database must be refused");
        };
        assert!(m.contains("No database"), "{m}");
        assert!(!root.join("bk").exists());
    }

    #[test]
    fn restore_refuses_while_the_server_has_the_database_open() {
        let data = data_dir("locked");
        let bk = data.parent().unwrap().join("bk");
        backup(&data, &bk).unwrap();
        let _server = Db::open(data.join(DB_NAME)).unwrap();

        let Err(BackupError::Refused(m)) = restore(&data, &bk, "20260101-000000") else {
            panic!("restore must refuse while the database is in use");
        };
        assert_eq!(
            m,
            "Stop trib serve and trib mcp first, then run restore again."
        );
        assert!(!data.join("before-restore-20260101-000000").exists());
        assert!(data.join("files/ab/cd/abcd01").exists());
    }

    #[test]
    fn restore_gives_back_the_same_rows_and_files_and_keeps_the_old_data() {
        let data = data_dir("round-trip");
        let bk = data.parent().unwrap().join("bk");
        backup(&data, &bk).unwrap();
        let (rows, files) = (dump(&data.join(DB_NAME)), files_of(&data.join(FILES_DIR)));

        // The data moves on after the backup.
        Connection::open(data.join(DB_NAME))
            .unwrap()
            .execute(
                "INSERT INTO spaces (key, name, created_at) VALUES ('later', 'Later', 9)",
                [],
            )
            .unwrap();
        fs::remove_file(data.join("files/ab/cd/abcd01")).unwrap();
        put_file(&data, "files/99/99/9999", b"new");
        let later = dump(&data.join(DB_NAME));
        assert_ne!(later, rows);

        let s = restore(&data, &bk, "20260101-120000").unwrap();
        assert_eq!(dump(&data.join(DB_NAME)), rows);
        let mut expected = files.clone();
        expected.remove("tmp/upload-1-0");
        assert_eq!(files_of(&data.join(FILES_DIR)), expected);
        assert_eq!(s.files, 2);

        let aside = s.moved_to.unwrap();
        assert!(aside.ends_with("before-restore-20260101-120000"));
        assert_eq!(dump(&aside.join(DB_NAME)), later);
        assert!(aside.join("files/99/99/9999").exists());
        sql::integrity_check(&data.join(DB_NAME)).unwrap();
    }

    #[test]
    fn restore_into_an_empty_folder_has_nothing_to_move_aside() {
        let data = data_dir("fresh-target");
        let bk = data.parent().unwrap().join("bk");
        backup(&data, &bk).unwrap();
        let target = data.parent().unwrap().join("new-data");
        let s = restore(&target, &bk, "20260101-120000").unwrap();
        assert!(s.moved_to.is_none());
        assert_eq!(dump(&target.join(DB_NAME)), dump(&data.join(DB_NAME)));
    }

    #[test]
    fn a_damaged_backup_is_refused_and_nothing_changes() {
        let data = data_dir("damaged");
        let bk = data.parent().unwrap().join("bk");
        backup(&data, &bk).unwrap();
        let mut bytes = fs::read(bk.join(DB_NAME)).unwrap();
        // Wreck the middle of the file: the header stays readable, the pages do not.
        let mid = bytes.len() / 2;
        bytes[mid..mid + 4096].fill(0xA5);
        fs::write(bk.join(DB_NAME), &bytes).unwrap();
        let (rows, files) = (dump(&data.join(DB_NAME)), files_of(&data.join(FILES_DIR)));

        let Err(BackupError::Failed(m)) = restore(&data, &bk, "20260101-120000") else {
            panic!("a damaged backup must fail the check");
        };
        assert!(
            m.contains("integrity check") && m.contains("Nothing was changed"),
            "{m}"
        );
        assert_eq!(dump(&data.join(DB_NAME)), rows);
        assert_eq!(files_of(&data.join(FILES_DIR)), files);
        assert!(!data.join("before-restore-20260101-120000").exists());
    }
}
