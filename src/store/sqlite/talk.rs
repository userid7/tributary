use rusqlite::{OptionalExtension, Row, params};

use crate::domain::{CommentId, PageId, Result, UserId};
use crate::store::{Comment, CommentSearchHit, CommentSearchQuery, NewComment, TalkStore};

use super::{SqliteTx, map_constraint, storage_err};

const COMMENT_SELECT: &str =
    "SELECT c.id, c.page_id, c.parent_id, c.author_id, u.username, u.display_name,
        c.via, c.body, c.created_at, c.edited_at, c.deleted_at, c.anchor, c.resolved_at, c.resolved_by
 FROM comments c
 JOIN users u ON u.id = c.author_id";

const COMMENT_SEARCH_SQL: &str = "SELECT c.id, c.page_id, s.key, p.title, p.slug,
       snippet(comments_fts, 0, char(57344), char(57345), '…', 16) AS snip
FROM comments_fts
JOIN comments c ON c.id = comments_fts.rowid
JOIN pages p ON p.id = c.page_id
JOIN spaces s ON s.id = p.space_id
WHERE comments_fts MATCH ?1
  AND c.deleted_at IS NULL
  AND p.deleted_at IS NULL
  AND s.deleted_at IS NULL
  AND EXISTS (
    SELECT 1 FROM users actor WHERE actor.id = ?2 AND actor.deactivated_at IS NULL
  )
  AND (?4 IS NULL OR s.key = ?4)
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
ORDER BY bm25(comments_fts), c.created_at DESC, c.id ASC
LIMIT ?5";

fn read_comment(r: &Row<'_>) -> rusqlite::Result<Comment> {
    Ok(Comment {
        id: CommentId(r.get(0)?),
        page_id: PageId(r.get(1)?),
        parent_id: r.get::<_, Option<i64>>(2)?.map(CommentId),
        author_id: UserId(r.get(3)?),
        author_username: r.get(4)?,
        author_display_name: r.get(5)?,
        via: r.get(6)?,
        body: r.get(7)?,
        created_at: r.get(8)?,
        edited_at: r.get(9)?,
        deleted_at: r.get(10)?,
        anchor: r.get(11)?,
        resolved_at: r.get(12)?,
        resolved_by: r.get::<_, Option<i64>>(13)?.map(UserId),
    })
}

impl TalkStore for SqliteTx<'_> {
    fn comments(&mut self, page: PageId) -> Result<Vec<Comment>> {
        let mut stmt = self
            .conn
            .prepare(&format!(
                "{COMMENT_SELECT} WHERE c.page_id = ?1 ORDER BY c.created_at ASC, c.id ASC"
            ))
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([page.0], read_comment)
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn comment(&mut self, id: CommentId) -> Result<Option<Comment>> {
        self.conn
            .query_row(
                &format!("{COMMENT_SELECT} WHERE c.id = ?1 AND c.deleted_at IS NULL"),
                [id.0],
                read_comment,
            )
            .optional()
            .map_err(storage_err)
    }

    fn add_comment(&mut self, c: &NewComment) -> Result<CommentId> {
        self.conn
            .execute(
                "INSERT INTO comments (page_id, parent_id, author_id, via, body, created_at, anchor)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    c.page_id.0,
                    c.parent_id.map(|p| p.0),
                    c.author_id.0,
                    c.via,
                    c.body,
                    c.now,
                    c.anchor,
                ],
            )
            .map_err(|e| map_constraint(e, "invalid comment reference"))?;
        Ok(CommentId(self.conn.last_insert_rowid()))
    }

    fn set_comment_resolved(
        &mut self,
        id: CommentId,
        resolved: Option<(UserId, i64)>,
    ) -> Result<bool> {
        let (by, at) = resolved.map_or((None, None), |(u, t)| (Some(u.0), Some(t)));
        let n = self
            .conn
            .execute(
                "UPDATE comments SET resolved_by = ?1, resolved_at = ?2 WHERE id = ?3 AND deleted_at IS NULL",
                params![by, at, id.0],
            )
            .map_err(storage_err)?;
        Ok(n > 0)
    }

    fn update_comment(&mut self, id: CommentId, body: &str, edited_at: i64) -> Result<bool> {
        let n = self
            .conn
            .execute(
                "UPDATE comments SET body = ?1, edited_at = ?2 WHERE id = ?3 AND deleted_at IS NULL",
                params![body, edited_at, id.0],
            )
            .map_err(storage_err)?;
        Ok(n > 0)
    }

    fn delete_comment(&mut self, id: CommentId, deleted_at: i64) -> Result<bool> {
        let n = self
            .conn
            .execute(
                "UPDATE comments SET deleted_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
                params![deleted_at, id.0],
            )
            .map_err(storage_err)?;
        Ok(n > 0)
    }

    fn search_comments(&mut self, q: &CommentSearchQuery) -> Result<Vec<CommentSearchHit>> {
        if q.fts_expr.trim().is_empty() || q.limit == 0 {
            return Ok(Vec::new());
        }
        let mut stmt = self
            .conn
            .prepare_cached(COMMENT_SEARCH_SQL)
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(
                params![
                    q.fts_expr,
                    q.user_id.0,
                    q.site_admin,
                    q.space_key,
                    i64::from(q.limit),
                ],
                |r| {
                    Ok(CommentSearchHit {
                        comment_id: CommentId(r.get(0)?),
                        page_id: PageId(r.get(1)?),
                        space_key: r.get(2)?,
                        page_title: r.get(3)?,
                        slug: r.get(4)?,
                        snippet: r.get(5)?,
                    })
                },
            )
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::COMMENT_SEARCH_SQL;
    use crate::store::sqlite::migrate;

    #[test]
    fn comment_search_query_uses_fts_index_and_avoids_full_table_scan() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
        migrate::apply(&mut conn).unwrap();

        let explain = format!("EXPLAIN QUERY PLAN {COMMENT_SEARCH_SQL}");
        let mut stmt = conn.prepare(&explain).unwrap();
        let rows = stmt
            .query_map(
                rusqlite::params!["\"deploy\"*", 1i64, false, Option::<String>::None, 20i64],
                |r| r.get::<_, String>(3),
            )
            .unwrap();
        let plan = rows.map(|r| r.unwrap()).collect::<Vec<_>>().join(" | ");
        assert!(plan.contains("comments_fts"), "plan: {plan}");
        assert!(!plan.contains("SCAN c "), "plan: {plan}");
        assert!(!plan.contains("SCAN p "), "plan: {plan}");
    }
}
