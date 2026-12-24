use rusqlite::{Connection, TransactionBehavior};

use crate::domain::{Error, Result};

const MIGRATIONS: &[(u32, &str)] = &[
    (1, include_str!("../../../migrations/0001_initial.sql")),
    (2, include_str!("../../../migrations/0002_fts.sql")),
    (3, include_str!("../../../migrations/0003_trash_root.sql")),
    (
        4,
        include_str!("../../../migrations/0004_space_deleted_by.sql"),
    ),
    (
        5,
        include_str!("../../../migrations/0005_covering_indexes.sql"),
    ),
    (
        6,
        include_str!("../../../migrations/0006_api_token_client.sql"),
    ),
    (7, include_str!("../../../migrations/0007_fts_vocab.sql")),
    // Migration 0008 is reserved for ticket 02 (attachments).
    (8, include_str!("../../../migrations/0008_comments_fts.sql")),
    (9, include_str!("../../../migrations/0009_watch_notify.sql")),
    (10, include_str!("../../../migrations/0010_edit_count.sql")),
    (11, include_str!("../../../migrations/0011_tickets.sql")),
    (
        12,
        include_str!("../../../migrations/0012_ticket_status_position.sql"),
    ),
    (
        13,
        include_str!("../../../migrations/0013_welcome_links.sql"),
    ),
    (
        14,
        include_str!("../../../migrations/0014_ticket_links_filters.sql"),
    ),
    (
        15,
        include_str!("../../../migrations/0015_templates_inline_comments.sql"),
    ),
];

pub fn apply(conn: &mut Connection) -> Result<()> {
    let current: u32 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(storage_err)?;

    for &(version, sql) in MIGRATIONS {
        if current < version {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(storage_err)?;
            tx.execute_batch(sql).map_err(storage_err)?;
            tx.pragma_update(None, "user_version", version)
                .map_err(storage_err)?;
            tx.commit().map_err(storage_err)?;
        }
    }

    Ok(())
}

fn storage_err(err: rusqlite::Error) -> Error {
    Error::Storage(Box::new(err))
}
