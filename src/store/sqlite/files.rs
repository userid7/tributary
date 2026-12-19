use rusqlite::{OptionalExtension, Row, params};

use crate::domain::{PageId, Result, UserId};
use crate::store::{Attachment, FileStore, NewAttachment};

use super::{SqliteTx, storage_err};

const COLS: &str = "a.id, a.page_id, a.sha256, a.filename, a.mime, a.size, a.uploaded_by,
                    u.username, u.display_name, a.uploaded_via, a.created_at, a.deleted_at";

fn row(r: &Row) -> rusqlite::Result<Attachment> {
    Ok(Attachment {
        id: r.get(0)?,
        page_id: PageId(r.get(1)?),
        sha256: r.get(2)?,
        filename: r.get(3)?,
        mime: r.get(4)?,
        size: r.get(5)?,
        uploaded_by: UserId(r.get(6)?),
        uploader_username: r.get(7)?,
        uploader_display_name: r.get(8)?,
        uploaded_via: r.get(9)?,
        created_at: r.get(10)?,
        deleted_at: r.get(11)?,
    })
}

impl FileStore for SqliteTx<'_> {
    fn add_attachment(&mut self, a: &NewAttachment) -> Result<i64> {
        self.conn
            .execute(
                "INSERT INTO attachments
                   (page_id, sha256, filename, mime, size, uploaded_by, uploaded_via, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    a.page_id.0,
                    a.sha256,
                    a.filename,
                    a.mime,
                    a.size,
                    a.uploaded_by.0,
                    a.uploaded_via,
                    a.created_at
                ],
            )
            .map_err(storage_err)?;
        Ok(self.conn.last_insert_rowid())
    }

    fn attachment(&mut self, page: PageId, id: i64) -> Result<Option<Attachment>> {
        self.conn
            .query_row(
                &format!(
                    "SELECT {COLS} FROM attachments a JOIN users u ON u.id = a.uploaded_by
                     WHERE a.id = ?1 AND a.page_id = ?2"
                ),
                params![id, page.0],
                row,
            )
            .optional()
            .map_err(storage_err)
    }

    fn attachments(&mut self, page: PageId, trashed: bool) -> Result<Vec<Attachment>> {
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT {COLS} FROM attachments a JOIN users u ON u.id = a.uploaded_by
                 WHERE a.page_id = ?1 AND (a.deleted_at IS NOT NULL) = ?2
                 ORDER BY a.created_at DESC, a.id DESC"
            ))
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(params![page.0, trashed], row)
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn set_attachment_deleted(&mut self, page: PageId, id: i64, at: Option<i64>) -> Result<bool> {
        let n = self
            .conn
            .execute(
                "UPDATE attachments SET deleted_at = ?3
                 WHERE id = ?1 AND page_id = ?2 AND (deleted_at IS NULL) = (?3 IS NOT NULL)",
                params![id, page.0, at],
            )
            .map_err(storage_err)?;
        Ok(n == 1)
    }

    fn visible_attachment(
        &mut self,
        sha256: &str,
        user_id: UserId,
        site_admin: bool,
    ) -> Result<Option<Attachment>> {
        self.conn
            .query_row(
                &format!(
                    "SELECT {COLS} FROM attachments a
                     JOIN users u ON u.id = a.uploaded_by
                     JOIN pages p ON p.id = a.page_id
                     JOIN spaces s ON s.id = p.space_id
                     WHERE a.sha256 = ?1 AND a.deleted_at IS NULL
                       AND p.deleted_at IS NULL AND s.deleted_at IS NULL
                       AND EXISTS (
                         SELECT 1 FROM users actor WHERE actor.id = ?2 AND actor.deactivated_at IS NULL
                       )
                       AND (?3 OR EXISTS (
                         SELECT 1 FROM space_roles r
                         WHERE r.space_id = s.id AND (
                           r.user_id = ?2
                           OR r.group_id IN (
                             SELECT gm.group_id FROM group_members gm
                             JOIN groups g ON g.id = gm.group_id AND g.deleted_at IS NULL
                             WHERE gm.user_id = ?2
                           )
                         )
                       ))
                     ORDER BY a.id DESC LIMIT 1"
                ),
                params![sha256, user_id.0, site_admin],
                row,
            )
            .optional()
            .map_err(storage_err)
    }
}
