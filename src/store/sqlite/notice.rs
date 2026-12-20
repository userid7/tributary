use std::collections::BTreeMap;

use rusqlite::params;

use crate::domain::{CommentId, Error, PageId, Result, UserId};
use crate::store::{FanOut, InboxQuery, Notice, NoticeKind, NoticeStore, WatchState, WatchedPage};

use super::{SqliteTx, storage_err};

fn storage_err_any(e: impl std::error::Error + Send + Sync + 'static) -> Error {
    Error::Storage(Box::new(e))
}

fn comment_snippet(body: &str) -> String {
    let single_line = body.trim().replace("\r\n", " ");
    single_line
        .chars()
        .map(|ch| if ch == '\n' || ch == '\r' { ' ' } else { ch })
        .take(140)
        .collect()
}

/// Shared role check for user `u` on space `s`: site admin, direct role, or live group role.
const HAS_SPACE_ROLE: &str = "(u.is_site_admin = 1 OR EXISTS (
  SELECT 1 FROM space_roles r
  WHERE r.space_id = s.id AND (
    r.user_id = u.id
    OR r.group_id IN (
      SELECT gm.group_id FROM group_members gm
      JOIN groups g ON g.id = gm.group_id AND g.deleted_at IS NULL
      WHERE gm.user_id = u.id
    )
  )
))";

/// Who a watcher-based event about `:page` reaches: active watchers other than `:actor` who
/// still have a role in the live space of the live page (a site admin has one everywhere),
/// excluding any user in `:skip` (who is receiving a greater `NoticeKind` via `direct`).
fn watchers_clause() -> String {
    format!(
        "FROM watches w
  JOIN users u ON u.id = w.user_id AND u.deactivated_at IS NULL
  JOIN pages p ON p.id = w.page_id AND p.deleted_at IS NULL
  JOIN spaces s ON s.id = p.space_id AND s.deleted_at IS NULL
  WHERE w.page_id = :page AND w.user_id != :actor
    AND {HAS_SPACE_ROLE}
    AND NOT EXISTS (SELECT 1 FROM json_each(:skip) j WHERE j.value = w.user_id)"
    )
}

/// The visibility filter of SPEC section 8 for page `p` in space `s` and the user in `:uid`
/// (`:admin` is their site admin flag): live page, live space, active user, and a role through
/// a direct row or a live group unless site admin. The same shape as search and attachments.
const VISIBLE: &str = "p.deleted_at IS NULL AND s.deleted_at IS NULL
  AND EXISTS (SELECT 1 FROM users actor WHERE actor.id = :uid AND actor.deactivated_at IS NULL)
  AND (:admin OR EXISTS (
    SELECT 1 FROM space_roles r
    WHERE r.space_id = s.id AND (
      r.user_id = :uid
      OR r.group_id IN (
        SELECT gm.group_id FROM group_members gm
        JOIN groups g ON g.id = gm.group_id AND g.deleted_at IS NULL
        WHERE gm.user_id = :uid
      )
    )
  ))";

impl NoticeStore for SqliteTx<'_> {
    fn watch(&mut self, user: UserId, page: PageId) -> Result<()> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO watches (user_id, page_id) VALUES (?1, ?2)",
                params![user.0, page.0],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn unwatch(&mut self, user: UserId, page: PageId) -> Result<()> {
        self.conn
            .execute(
                "DELETE FROM watches WHERE user_id = ?1 AND page_id = ?2",
                params![user.0, page.0],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn watch_state(&mut self, page: PageId, user: UserId) -> Result<WatchState> {
        self.conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(w.user_id = ?2), 0)
                 FROM watches w
                 JOIN users u ON u.id = w.user_id AND u.deactivated_at IS NULL
                 WHERE w.page_id = ?1",
                params![page.0, user.0],
                |r| {
                    Ok(WatchState {
                        count: r.get(0)?,
                        you: r.get::<_, i64>(1)? > 0,
                    })
                },
            )
            .map_err(storage_err)
    }

    fn watched_pages(&mut self, user: UserId, site_admin: bool) -> Result<Vec<WatchedPage>> {
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT p.id, s.key, p.title, p.slug
                 FROM watches w
                 JOIN pages p ON p.id = w.page_id
                 JOIN spaces s ON s.id = p.space_id
                 WHERE w.user_id = :uid AND {VISIBLE}
                 ORDER BY p.title COLLATE NOCASE, p.id"
            ))
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(
                rusqlite::named_params! { ":uid": user.0, ":admin": site_admin },
                |r| {
                    Ok(WatchedPage {
                        id: PageId(r.get(0)?),
                        space_key: r.get(1)?,
                        title: r.get(2)?,
                        slug: r.get(3)?,
                    })
                },
            )
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn fan_out(&mut self, f: &FanOut) -> Result<u32> {
        let mut changed = 0;
        let version = f.version;
        let comment = f.comment.map(|c| c.0);

        // Deduplicate `direct` by user keeping the greatest kind, and never notify the actor.
        let mut direct_map: BTreeMap<i64, NoticeKind> = BTreeMap::new();
        for &(uid, kind) in &f.direct {
            if uid == f.actor {
                continue;
            }
            direct_map
                .entry(uid.0)
                .and_modify(|k| *k = (*k).max(kind))
                .or_insert(kind);
        }
        let skip_ids: Vec<i64> = direct_map
            .iter()
            .filter(|(_, k)| **k > f.kind)
            .map(|(uid, _)| *uid)
            .collect();
        let skip_json = serde_json::to_string(&skip_ids).map_err(storage_err_any)?;
        let watchers = watchers_clause();

        // Edits and status changes collapse into the unread row of the same kind on the page.
        let collapses = matches!(f.kind, NoticeKind::Edit | NoticeKind::Status);
        if collapses {
            // Collapse first: recipients with an unread edit on this page get that row moved
            // forward (unless overridden by a greater kind in `direct`). The partial index
            // `notifications_unread_edit` makes it one probe each.
            changed += self
                .conn
                .execute(
                    &format!(
                        "UPDATE notifications
                         SET version = :version, comment_id = :comment, actor_id = :actor,
                             actor_via = :via, created_at = :now, edit_count = edit_count + 1,
                             from_version = COALESCE(from_version, version)
                         WHERE kind = :kind AND page_id = :page AND read_at IS NULL
                           AND user_id IN (SELECT w.user_id {watchers})"
                    ),
                    rusqlite::named_params! {
                        ":kind": f.kind.as_str(), ":version": version, ":comment": comment, ":actor": f.actor.0,
                        ":via": f.via, ":now": f.now, ":page": f.page.0, ":skip": skip_json,
                    },
                )
                .map_err(storage_err)?;
        }
        let skip_collapsed = if collapses {
            "AND NOT EXISTS (SELECT 1 FROM notifications n
                             WHERE n.user_id = w.user_id AND n.page_id = :page
                               AND n.kind = :kind AND n.read_at IS NULL)"
        } else {
            ""
        };
        // `assigned` goes to the assignee in `direct` only, not to everyone watching the ticket.
        if f.kind != NoticeKind::Assigned {
            changed += self
                .conn
                .execute(
                    &format!(
                        "INSERT INTO notifications
                           (user_id, kind, page_id, comment_id, version, actor_id, actor_via, created_at)
                         SELECT w.user_id, :kind, :page, :comment, :version, :actor, :via, :now
                         {watchers} {skip_collapsed}"
                    ),
                    rusqlite::named_params! {
                        ":kind": f.kind.as_str(), ":page": f.page.0, ":comment": comment,
                        ":version": version, ":actor": f.actor.0, ":via": f.via, ":now": f.now,
                        ":skip": skip_json,
                    },
                )
                .map_err(storage_err)?;
        }

        if !direct_map.is_empty() {
            let mut stmt = self
                .conn
                .prepare(&format!(
                    "INSERT INTO notifications
                       (user_id, kind, page_id, comment_id, version, actor_id, actor_via, created_at)
                     SELECT u.id, :kind, :page, :comment, :version, :actor, :via, :now
                     FROM users u
                     JOIN pages p ON p.id = :page AND p.deleted_at IS NULL
                     JOIN spaces s ON s.id = p.space_id AND s.deleted_at IS NULL
                     WHERE u.id = :uid AND u.id != :actor AND u.deactivated_at IS NULL
                       AND {HAS_SPACE_ROLE}
                       AND (:override_watcher OR NOT EXISTS (
                         SELECT 1 FROM watches w WHERE w.user_id = u.id AND w.page_id = :page
                       ))"
                ))
                .map_err(storage_err)?;
            for (uid, d_kind) in direct_map {
                changed += stmt
                    .execute(rusqlite::named_params! {
                        ":uid": uid,
                        ":kind": d_kind.as_str(),
                        ":page": f.page.0,
                        ":comment": comment,
                        ":version": version,
                        ":actor": f.actor.0,
                        ":via": f.via,
                        ":now": f.now,
                        ":override_watcher": d_kind > f.kind || f.kind == NoticeKind::Assigned,
                    })
                    .map_err(storage_err)?;
            }
        }
        Ok(changed as u32)
    }

    fn notifications(&mut self, q: &InboxQuery) -> Result<Vec<Notice>> {
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT n.id, n.kind, n.page_id, s.key, p.title, p.slug, n.version, n.comment_id,
                        au.username, au.display_name, n.actor_via, n.created_at, n.read_at,
                        n.edit_count, COALESCE(n.from_version, n.version),
                        CASE WHEN n.kind = 'edit' AND n.version IS NOT NULL THEN (
                          SELECT COUNT(DISTINCT pv.author_id)
                          FROM page_versions pv
                          WHERE pv.page_id = n.page_id
                            AND pv.version BETWEEN COALESCE(n.from_version, n.version) AND n.version
                            AND pv.author_id != n.actor_id
                        ) ELSE 0 END,
                        c.body
                 FROM notifications n
                 JOIN pages p ON p.id = n.page_id
                 JOIN spaces s ON s.id = p.space_id
                 JOIN users au ON au.id = n.actor_id
                 LEFT JOIN comments c ON c.id = n.comment_id AND c.deleted_at IS NULL
                 WHERE n.user_id = :uid
                   AND (NOT :unread OR n.read_at IS NULL)
                   AND (:before_at IS NULL OR (n.created_at, n.id) < (:before_at, :before_id))
                   AND {VISIBLE}
                 ORDER BY n.created_at DESC, n.id DESC
                 LIMIT :limit"
            ))
            .map_err(storage_err)?;
        let (before_at, before_id) = q.before.unzip();
        let rows = stmt
            .query_map(
                rusqlite::named_params! {
                    ":uid": q.user.0, ":admin": q.site_admin, ":unread": q.unread_only,
                    ":before_at": before_at, ":before_id": before_id, ":limit": q.limit,
                },
                |r| {
                    let kind_raw: String = r.get(1)?;
                    let kind = NoticeKind::parse(&kind_raw).unwrap_or(NoticeKind::Edit);
                    let body: Option<String> = r.get(16)?;
                    let snippet = if kind == NoticeKind::Edit {
                        None
                    } else {
                        body.as_deref().map(comment_snippet)
                    };
                    Ok(Notice {
                        id: r.get(0)?,
                        kind,
                        page: PageId(r.get(2)?),
                        space_key: r.get(3)?,
                        title: r.get(4)?,
                        slug: r.get(5)?,
                        version: r.get(6)?,
                        comment: r.get::<_, Option<i64>>(7)?.map(CommentId),
                        actor_username: r.get(8)?,
                        actor_display_name: r.get(9)?,
                        via: r.get(10)?,
                        created_at: r.get(11)?,
                        read_at: r.get(12)?,
                        edit_count: r.get(13)?,
                        from_version: r.get(14)?,
                        others_count: r.get(15)?,
                        snippet,
                    })
                },
            )
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn unread_count(&mut self, user: UserId, site_admin: bool) -> Result<u32> {
        self.conn
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM notifications n
                     JOIN pages p ON p.id = n.page_id
                     JOIN spaces s ON s.id = p.space_id
                     WHERE n.user_id = :uid AND n.read_at IS NULL AND {VISIBLE}"
                ),
                rusqlite::named_params! { ":uid": user.0, ":admin": site_admin },
                |r| r.get(0),
            )
            .map_err(storage_err)
    }

    fn mark_read(&mut self, user: UserId, ids: Option<&[i64]>, now: i64) -> Result<u32> {
        let list = serde_json::to_string(ids.unwrap_or_default()).map_err(storage_err_any)?;
        let n = self
            .conn
            .execute(
                "UPDATE notifications SET read_at = :now
                 WHERE user_id = :uid AND read_at IS NULL
                   AND (:all OR id IN (SELECT value FROM json_each(:ids)))",
                rusqlite::named_params! {
                    ":now": now, ":uid": user.0, ":all": ids.is_none(), ":ids": list,
                },
            )
            .map_err(storage_err)?;
        Ok(n as u32)
    }
}
