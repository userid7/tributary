use rusqlite::{ErrorCode, OptionalExtension, ffi, params};

use crate::domain::{Error, PageId, Result, SpaceId, UserId};
use crate::store::{
    DeletedSubtree, Page, PageRef, PageStore, PageVersion, PageWrite, PurgedSubtree, RecentChange,
    RecentQuery, RestoredSubtree, Saved, SearchHit, SearchQuery, TrashEntry, TreeNode, VersionMeta,
};

use super::{SqliteTx, storage_err};

impl PageStore for SqliteTx<'_> {
    fn page(&mut self, id: PageId) -> Result<Option<Page>> {
        self.conn
            .query_row(
                "SELECT id, space_id, parent_id, position, slug, title, body, version,
                        created_by, created_at, updated_by, updated_via, updated_at
                 FROM pages
                 WHERE id = ?1 AND deleted_at IS NULL",
                [id.0],
                |r| {
                    Ok(Page {
                        id: PageId(r.get(0)?),
                        space_id: SpaceId(r.get(1)?),
                        parent_id: r.get::<_, Option<i64>>(2)?.map(PageId),
                        position: r.get(3)?,
                        slug: r.get(4)?,
                        title: r.get(5)?,
                        body: r.get(6)?,
                        version: r.get(7)?,
                        created_by: UserId(r.get(8)?),
                        created_at: r.get(9)?,
                        updated_by: UserId(r.get(10)?),
                        updated_via: r.get(11)?,
                        updated_at: r.get(12)?,
                    })
                },
            )
            .optional()
            .map_err(storage_err)
    }

    fn save_page(&mut self, w: &PageWrite) -> Result<Saved> {
        let body_zstd =
            zstd::encode_all(w.body.as_bytes(), 3).map_err(|e| Error::Storage(Box::new(e)))?;

        match w.base_version {
            None => {
                self.tree_dirty = true;
                if w.id.is_some() {
                    return Err(Error::Invalid("id must be None when base_version is None"));
                }
                self.conn
                    .execute(
                        "INSERT INTO pages (
                            space_id, parent_id, position, slug, title, body, version,
                            created_by, created_at, updated_by, updated_via, updated_at
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?8, ?7, ?9, ?8)",
                        params![
                            w.space_id.0,
                            w.parent_id.map(|p| p.0),
                            w.position,
                            w.slug,
                            w.title,
                            w.body,
                            w.actor_id.0,
                            w.now,
                            w.via,
                        ],
                    )
                    .map_err(map_page_write_err)?;

                let page_id = PageId(self.conn.last_insert_rowid());
                insert_version(self.conn, page_id, 1, w, &body_zstd)?;
                Ok(Saved {
                    id: page_id,
                    version: 1,
                })
            }
            Some(base) => {
                let Some(page_id) = w.id else {
                    return Err(Error::Invalid("id required for update"));
                };
                let new_version = base
                    .checked_add(1)
                    .ok_or(Error::Invalid("version overflow"))?;

                // A save changes the tree only when the title (and so the slug) changed.
                let same_title: Option<bool> = self
                    .conn
                    .query_row(
                        "SELECT title = ?1 AND slug = ?2 FROM pages WHERE id = ?3",
                        params![w.title, w.slug, page_id.0],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(storage_err)?;
                self.tree_dirty |= same_title != Some(true);

                let updated = self
                    .conn
                    .execute(
                        "UPDATE pages
                         SET slug = ?1, title = ?2, body = ?3, version = version + 1,
                             updated_by = ?4, updated_via = ?5, updated_at = ?6
                         WHERE id = ?7 AND version = ?8 AND deleted_at IS NULL",
                        params![
                            w.slug,
                            w.title,
                            w.body,
                            w.actor_id.0,
                            w.via,
                            w.now,
                            page_id.0,
                            base,
                        ],
                    )
                    .map_err(map_page_write_err)?;

                if updated == 0 {
                    let current: Option<u32> = self
                        .conn
                        .query_row(
                            "SELECT version FROM pages WHERE id = ?1 AND deleted_at IS NULL",
                            [page_id.0],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(storage_err)?;
                    return Err(match current {
                        Some(current) => Error::Conflict { current },
                        None => Error::NotFound,
                    });
                }

                insert_version(self.conn, page_id, new_version, w, &body_zstd)?;
                Ok(Saved {
                    id: page_id,
                    version: new_version,
                })
            }
        }
    }

    fn page_version(&mut self, id: PageId, version: u32) -> Result<Option<PageVersion>> {
        let row = self
            .conn
            .query_row(
                "SELECT pv.title, pv.body_zstd, pv.author_id, u.display_name, pv.via, pv.summary, pv.created_at
                 FROM page_versions pv
                 JOIN users u ON u.id = pv.author_id
                 WHERE pv.page_id = ?1 AND pv.version = ?2",
                params![id.0, version],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Vec<u8>>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, i64>(6)?,
                    ))
                },
            )
            .optional()
            .map_err(storage_err)?;
        let Some((title, zstd_body, author, author_name, via, summary, created_at)) = row else {
            return Ok(None);
        };
        let body = zstd::decode_all(zstd_body.as_slice())
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .ok_or(Error::Invalid("stored version is unreadable"))?;
        Ok(Some(PageVersion {
            version,
            title,
            body,
            author_id: UserId(author),
            author_name,
            via,
            summary,
            created_at,
        }))
    }

    fn list_versions(
        &mut self,
        id: PageId,
        before_version: Option<u32>,
        limit: u32,
    ) -> Result<Vec<VersionMeta>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT pv.version, pv.title, pv.author_id, u.display_name, pv.via, pv.summary, pv.created_at
                 FROM page_versions pv
                 JOIN users u ON u.id = pv.author_id
                 WHERE pv.page_id = ?1 AND (?2 IS NULL OR pv.version < ?2)
                 ORDER BY pv.version DESC
                 LIMIT ?3",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(
                params![id.0, before_version.map(i64::from), limit as i64],
                |r| {
                    Ok(VersionMeta {
                        version: r.get(0)?,
                        title: r.get(1)?,
                        author_id: UserId(r.get(2)?),
                        author_name: r.get(3)?,
                        via: r.get(4)?,
                        summary: r.get(5)?,
                        created_at: r.get(6)?,
                    })
                },
            )
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn set_deleted(&mut self, id: PageId, by: Option<UserId>, at: i64) -> Result<()> {
        self.tree_dirty = true;
        let updated = self
            .conn
            .execute(
                "UPDATE pages SET deleted_at = ?1, deleted_by = ?2, trash_root_id = id
                 WHERE id = ?3 AND deleted_at IS NULL",
                params![at, by.map(|u| u.0), id.0],
            )
            .map_err(storage_err)?;
        if updated == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    fn tree(&mut self, space: SpaceId) -> Result<Vec<TreeNode>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, parent_id, position, slug, title
                 FROM pages
                 WHERE space_id = ?1 AND deleted_at IS NULL
                 ORDER BY parent_id NULLS FIRST, position, id",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([space.0], |r| {
                Ok(TreeNode {
                    id: PageId(r.get(0)?),
                    parent_id: r.get::<_, Option<i64>>(1)?.map(PageId),
                    position: r.get(2)?,
                    slug: r.get(3)?,
                    title: r.get(4)?,
                })
            })
            .map_err(storage_err)?;

        let mut nodes = Vec::new();
        for row in rows {
            nodes.push(row.map_err(storage_err)?);
        }
        Ok(nodes)
    }

    fn page_by_title(&mut self, space: SpaceId, title: &str) -> Result<Option<TreeNode>> {
        self.conn
            .query_row(
                "SELECT id, parent_id, position, slug, title FROM pages
                 WHERE space_id = ?1 AND title = ?2 AND deleted_at IS NULL",
                params![space.0, title],
                node,
            )
            .optional()
            .map_err(storage_err)
    }

    fn ancestors(&mut self, id: PageId) -> Result<Vec<TreeNode>> {
        let mut stmt = self
            .conn
            .prepare(
                "WITH RECURSIVE up(id, parent_id, position, slug, title, depth) AS (
                   SELECT p.id, p.parent_id, p.position, p.slug, p.title, 0
                     FROM pages p WHERE p.id = (SELECT parent_id FROM pages WHERE id = ?1)
                       AND p.deleted_at IS NULL
                   UNION ALL
                   SELECT p.id, p.parent_id, p.position, p.slug, p.title, up.depth + 1
                     FROM pages p JOIN up ON p.id = up.parent_id WHERE p.deleted_at IS NULL
                 )
                 SELECT id, parent_id, position, slug, title FROM up ORDER BY depth DESC",
            )
            .map_err(storage_err)?;
        let rows = stmt.query_map([id.0], node).map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn set_links(&mut self, from: PageId, to: &[PageId]) -> Result<()> {
        self.conn
            .execute("DELETE FROM page_links WHERE from_page = ?1", [from.0])
            .map_err(storage_err)?;
        for t in to {
            self.conn
                .execute(
                    "INSERT OR IGNORE INTO page_links (from_page, to_page) VALUES (?1, ?2)",
                    [from.0, t.0],
                )
                .map_err(storage_err)?;
        }
        Ok(())
    }

    fn linked_from(&mut self, to: PageId) -> Result<Vec<PageId>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT l.from_page FROM page_links l JOIN pages p ON p.id = l.from_page
                 WHERE l.to_page = ?1 AND p.deleted_at IS NULL ORDER BY l.from_page",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([to.0], |r| Ok(PageId(r.get(0)?)))
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn backlinks(&mut self, to: PageId, user_id: UserId, site_admin: bool) -> Result<Vec<PageRef>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT p.id, s.key, p.title, p.slug
                 FROM page_links l
                 JOIN pages p ON p.id = l.from_page
                 JOIN spaces s ON s.id = p.space_id
                 WHERE l.to_page = ?1
                   AND p.deleted_at IS NULL
                   AND s.deleted_at IS NULL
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
                 ORDER BY p.title COLLATE NOCASE, p.id",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(params![to.0, user_id.0, site_admin], |r| {
                Ok(PageRef {
                    id: PageId(r.get(0)?),
                    space_key: r.get(1)?,
                    title: r.get(2)?,
                    slug: r.get(3)?,
                })
            })
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn sync_search_index(&mut self, _id: PageId) -> Result<()> {
        // SQLite triggers (pages_ai, pages_ad, pages_au in 0002_fts.sql) keep pages_fts
        // synchronized inside the same transaction on every save and soft-delete.
        Ok(())
    }

    fn search(&mut self, q: &SearchQuery) -> Result<Vec<SearchHit>> {
        if q.fts_expr.trim().is_empty() || q.limit == 0 {
            return Ok(Vec::new());
        }
        let mut stmt = self
            .conn
            .prepare(
                // Rank with index-only work (pages_live covers the columns that sit after the body),
                // then build snippets for the shown rows only: highlight() and snippet() load page text.
                // CROSS JOIN keeps SQLite starting from those rows instead of every match.
                "WITH ranked AS (
                   SELECT p.id, p.updated_at,
                          pages_fts.rowid IN (
                            SELECT rowid FROM pages_fts WHERE pages_fts MATCH '{title} : (' || ?1 || ')'
                          ) AS title_hit,
                          bm25(pages_fts, 10.0, 1.0) AS rank
                   FROM pages_fts
                   JOIN pages p INDEXED BY pages_live ON p.id = pages_fts.rowid
                   JOIN spaces s ON s.id = p.space_id
                   WHERE pages_fts MATCH ?1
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
                   ORDER BY title_hit DESC, rank, p.updated_at DESC, p.id ASC
                   LIMIT ?5 OFFSET ?6
                 )
                 SELECT p.id, p.slug, p.title, s.key, s.name,
                        snippet(pages_fts, 1, char(57344), char(57345), '…', 16) AS snip,
                        highlight(pages_fts, 0, char(57344), char(57345)) AS title_marked,
                        p.version, u.display_name, p.updated_via, p.updated_at
                 FROM ranked
                 CROSS JOIN pages_fts ON pages_fts.rowid = ranked.id
                 JOIN pages p ON p.id = ranked.id
                 JOIN spaces s ON s.id = p.space_id
                 JOIN users u ON u.id = p.updated_by
                 WHERE pages_fts MATCH ?1
                 ORDER BY ranked.title_hit DESC, ranked.rank, ranked.updated_at DESC, ranked.id ASC",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(
                params![
                    q.fts_expr,
                    q.user_id.0,
                    q.site_admin,
                    q.space_key.as_deref(),
                    i64::from(q.limit),
                    i64::from(q.offset),
                ],
                |r| {
                    Ok(SearchHit {
                        page_id: PageId(r.get(0)?),
                        slug: r.get(1)?,
                        title: r.get(2)?,
                        space_key: r.get(3)?,
                        space_name: r.get(4)?,
                        snippet: r.get(5)?,
                        title_marked: r.get(6)?,
                        version: r.get(7)?,
                        updated_by_name: r.get(8)?,
                        updated_via: r.get(9)?,
                        updated_at: r.get(10)?,
                    })
                },
            )
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn recent_changes(&mut self, q: &RecentQuery) -> Result<Vec<RecentChange>> {
        let (sql, params) = build_recent_query(q);
        let mut stmt = self.conn.prepare(&sql).map_err(storage_err)?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(params), |r| {
                Ok(RecentChange {
                    page_id: PageId(r.get(0)?),
                    slug: r.get(1)?,
                    title: r.get(2)?,
                    space_key: r.get(3)?,
                    space_name: r.get(4)?,
                    version: r.get(5)?,
                    actor_display_name: r.get(6)?,
                    via: r.get(7)?,
                    at: r.get(8)?,
                    summary: r.get(9)?,
                })
            })
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn move_page(&mut self, id: PageId, parent: Option<PageId>, position: i64) -> Result<()> {
        self.tree_dirty = true;
        if position < 0 {
            return Err(Error::Invalid("Position must be zero or greater."));
        }
        let Some((space_id, old_parent)) = self
            .conn
            .query_row(
                "SELECT space_id, parent_id FROM pages WHERE id = ?1 AND deleted_at IS NULL",
                [id.0],
                |r| Ok((SpaceId(r.get(0)?), r.get::<_, Option<i64>>(1)?.map(PageId))),
            )
            .optional()
            .map_err(storage_err)?
        else {
            return Err(Error::NotFound);
        };

        if parent == Some(id) {
            return Err(Error::Invalid("A page cannot be moved under itself."));
        }

        if let Some(new_parent) = parent {
            let parent_row: Option<(SpaceId, Option<PageId>)> = self
                .conn
                .query_row(
                    "SELECT space_id, parent_id FROM pages WHERE id = ?1 AND deleted_at IS NULL",
                    [new_parent.0],
                    |r| Ok((SpaceId(r.get(0)?), r.get::<_, Option<i64>>(1)?.map(PageId))),
                )
                .optional()
                .map_err(storage_err)?;
            let Some((_, mut cur)) = parent_row.filter(|(s, _)| *s == space_id) else {
                return Err(Error::Invalid("Choose a parent page in this space."));
            };
            let mut seen = std::collections::HashSet::new();
            seen.insert(new_parent);
            while let Some(anc) = cur {
                if anc == id {
                    return Err(Error::Invalid(
                        "A page cannot be moved under one of its own child pages.",
                    ));
                }
                if !seen.insert(anc) {
                    break;
                }
                cur = self
                    .conn
                    .query_row(
                        "SELECT parent_id FROM pages WHERE id = ?1 AND deleted_at IS NULL",
                        [anc.0],
                        |r| r.get::<_, Option<i64>>(0),
                    )
                    .optional()
                    .map_err(storage_err)?
                    .flatten()
                    .map(PageId);
            }
        }

        if old_parent != parent {
            let old_siblings = live_siblings_excluding(self.conn, space_id, old_parent, id)?;
            renumber_siblings(self.conn, &old_siblings)?;
        }

        let mut new_siblings = live_siblings_excluding(self.conn, space_id, parent, id)?;
        let insert_at = usize::try_from(position)
            .unwrap_or(usize::MAX)
            .min(new_siblings.len());
        new_siblings.insert(insert_at, id);

        self.conn
            .execute(
                "UPDATE pages SET parent_id = ?1 WHERE id = ?2",
                params![parent.map(|p| p.0), id.0],
            )
            .map_err(storage_err)?;
        renumber_siblings(self.conn, &new_siblings)?;
        Ok(())
    }

    fn delete_subtree(
        &mut self,
        space: SpaceId,
        id: PageId,
        by: UserId,
        at: i64,
    ) -> Result<DeletedSubtree> {
        self.tree_dirty = true;
        let Some((title, old_parent)) = self
            .conn
            .query_row(
                "SELECT title, parent_id FROM pages WHERE id = ?1 AND space_id = ?2 AND deleted_at IS NULL",
                params![id.0, space.0],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?.map(PageId))),
            )
            .optional()
            .map_err(storage_err)?
        else {
            return Err(Error::NotFound);
        };

        let mut stmt = self
            .conn
            .prepare(
                "WITH RECURSIVE sub(id) AS (
                   SELECT id FROM pages WHERE id = ?1 AND space_id = ?2 AND deleted_at IS NULL
                   UNION ALL
                   SELECT p.id FROM pages p JOIN sub ON p.parent_id = sub.id
                    WHERE p.space_id = ?2 AND p.deleted_at IS NULL
                 )
                 SELECT id FROM sub ORDER BY id",
            )
            .map_err(storage_err)?;
        let deleted_ids: Vec<PageId> = stmt
            .query_map(params![id.0, space.0], |r| Ok(PageId(r.get(0)?)))
            .map_err(storage_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(storage_err)?;

        let id_params: Vec<rusqlite::types::Value> =
            deleted_ids.iter().map(|i| i.0.into()).collect();
        let mut update_params: Vec<rusqlite::types::Value> =
            Vec::with_capacity(3 + id_params.len());
        update_params.push(at.into());
        update_params.push(by.0.into());
        update_params.push(id.0.into());
        update_params.extend(id_params);
        let sql = format!(
            "UPDATE pages SET deleted_at = ?1, deleted_by = ?2, trash_root_id = ?3
             WHERE id IN ({})",
            shifted_placeholders(3, deleted_ids.len())
        );
        self.conn
            .execute(&sql, rusqlite::params_from_iter(update_params))
            .map_err(storage_err)?;

        let siblings = live_siblings_excluding(self.conn, space, old_parent, id)?;
        renumber_siblings(self.conn, &siblings)?;

        Ok(DeletedSubtree {
            id,
            title,
            deleted_ids,
        })
    }

    fn list_trash(&mut self, space: SpaceId) -> Result<Vec<TrashEntry>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT p.id, p.title, p.deleted_by, u.display_name, p.deleted_at,
                        (SELECT COUNT(*) FROM pages c
                         WHERE c.space_id = p.space_id AND c.trash_root_id = p.id
                           AND c.id != p.id AND c.deleted_at IS NOT NULL) AS child_count
                 FROM pages p
                 LEFT JOIN users u ON u.id = p.deleted_by
                 WHERE p.space_id = ?1
                   AND p.deleted_at IS NOT NULL
                   AND (p.trash_root_id = p.id OR p.trash_root_id IS NULL)
                 ORDER BY p.deleted_at DESC, p.id DESC",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([space.0], |r| {
                Ok(TrashEntry {
                    id: PageId(r.get(0)?),
                    title: r.get(1)?,
                    deleted_by: r.get::<_, Option<i64>>(2)?.map(UserId),
                    deleted_by_name: r.get(3)?,
                    deleted_at: r.get(4)?,
                    child_count: r.get::<_, u32>(5)?,
                })
            })
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn restore_subtree(&mut self, space: SpaceId, id: PageId) -> Result<RestoredSubtree> {
        self.tree_dirty = true;
        let Some((title, old_parent)) = self
            .conn
            .query_row(
                "SELECT title, parent_id FROM pages
                 WHERE id = ?1 AND space_id = ?2 AND deleted_at IS NOT NULL
                   AND (trash_root_id = id OR trash_root_id IS NULL)",
                params![id.0, space.0],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<i64>>(1)?.map(PageId),
                    ))
                },
            )
            .optional()
            .map_err(storage_err)?
        else {
            return Err(Error::NotFound);
        };

        let mut stmt = self
            .conn
            .prepare(
                "SELECT id FROM pages
                 WHERE space_id = ?1 AND deleted_at IS NOT NULL
                   AND (trash_root_id = ?2 OR id = ?2)
                 ORDER BY id",
            )
            .map_err(storage_err)?;
        let restored_ids: Vec<PageId> = stmt
            .query_map(params![space.0, id.0], |r| Ok(PageId(r.get(0)?)))
            .map_err(storage_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(storage_err)?;

        let collision: Option<i64> = self
            .conn
            .query_row(
                "SELECT 1 FROM pages live
                 JOIN pages trashed ON trashed.space_id = live.space_id AND trashed.title = live.title
                 WHERE live.space_id = ?1 AND live.deleted_at IS NULL
                   AND trashed.deleted_at IS NOT NULL AND (trashed.trash_root_id = ?2 OR trashed.id = ?2)
                 LIMIT 1",
                params![space.0, id.0],
                |r| r.get(0),
            )
            .optional()
            .map_err(storage_err)?;
        if collision.is_some() {
            return Err(Error::Invalid(crate::domain::pages::TITLE_TAKEN));
        }

        let (target_parent, restored_to_top_level) = match old_parent {
            Some(pid) => {
                let parent_live: Option<i64> = self
                    .conn
                    .query_row(
                        "SELECT 1 FROM pages WHERE id = ?1 AND space_id = ?2 AND deleted_at IS NULL",
                        params![pid.0, space.0],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(storage_err)?;
                if parent_live.is_some() {
                    (Some(pid), false)
                } else {
                    (None, true)
                }
            }
            None => (None, false),
        };

        let (placeholders, id_params) = in_list(&restored_ids);
        let sql = format!(
            "UPDATE pages SET deleted_at = NULL, deleted_by = NULL, trash_root_id = NULL
             WHERE id IN ({placeholders})"
        );
        self.conn
            .execute(&sql, rusqlite::params_from_iter(id_params))
            .map_err(|err| {
                if let rusqlite::Error::SqliteFailure(ref sqlite_err, _) = err
                    && sqlite_err.extended_code.get() == ffi::SQLITE_CONSTRAINT_UNIQUE
                {
                    return Error::Invalid(crate::domain::pages::TITLE_TAKEN);
                }
                storage_err(err)
            })?;

        let mut siblings = live_siblings_excluding(self.conn, space, target_parent, id)?;
        siblings.push(id);
        self.conn
            .execute(
                "UPDATE pages SET parent_id = ?1 WHERE id = ?2",
                params![target_parent.map(|p| p.0), id.0],
            )
            .map_err(storage_err)?;
        renumber_siblings(self.conn, &siblings)?;

        Ok(RestoredSubtree {
            id,
            title,
            parent_id: target_parent,
            restored_to_top_level,
            restored_ids,
        })
    }

    fn purge_subtree(&mut self, space: SpaceId, id: PageId) -> Result<PurgedSubtree> {
        self.tree_dirty = true;
        let Some(title) = self
            .conn
            .query_row(
                "SELECT title FROM pages
                 WHERE id = ?1 AND space_id = ?2 AND deleted_at IS NOT NULL
                   AND (trash_root_id = id OR trash_root_id IS NULL)",
                params![id.0, space.0],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(storage_err)?
        else {
            return Err(Error::NotFound);
        };

        let mut stmt = self
            .conn
            .prepare(
                "SELECT id FROM pages
                 WHERE space_id = ?1 AND deleted_at IS NOT NULL
                   AND (trash_root_id = ?2 OR id = ?2)
                 ORDER BY id",
            )
            .map_err(storage_err)?;
        let purge_ids: Vec<PageId> = stmt
            .query_map(params![space.0, id.0], |r| Ok(PageId(r.get(0)?)))
            .map_err(storage_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(storage_err)?;
        let child_count = purge_ids.len().saturating_sub(1) as u32;

        let (placeholders, id_params) = in_list(&purge_ids);
        let shifted = shifted_placeholders(purge_ids.len(), purge_ids.len());
        let mut double_params = Vec::with_capacity(id_params.len() * 2);
        double_params.extend(id_params.iter().cloned());
        double_params.extend(id_params.iter().cloned());

        self.conn
            .execute(
                &format!("UPDATE pages SET parent_id = NULL WHERE parent_id IN ({placeholders})"),
                rusqlite::params_from_iter(id_params.iter().cloned()),
            )
            .map_err(storage_err)?;
        self.conn
            .execute(
                &format!(
                    "UPDATE pages SET trash_root_id = id
                     WHERE trash_root_id IN ({placeholders}) AND id NOT IN ({shifted})"
                ),
                rusqlite::params_from_iter(double_params.iter().cloned()),
            )
            .map_err(storage_err)?;
        self.conn
            .execute(
                &format!("UPDATE pages SET trash_root_id = NULL WHERE id IN ({placeholders})"),
                rusqlite::params_from_iter(id_params.iter().cloned()),
            )
            .map_err(storage_err)?;

        for table in [
            "page_versions",
            "attachments",
            "comments",
            "watches",
            "notifications",
        ] {
            self.conn
                .execute(
                    &format!("DELETE FROM {table} WHERE page_id IN ({placeholders})"),
                    rusqlite::params_from_iter(id_params.iter().cloned()),
                )
                .map_err(storage_err)?;
        }
        self.conn
            .execute(
                &format!(
                    "DELETE FROM page_links WHERE from_page IN ({placeholders}) OR to_page IN ({shifted})"
                ),
                rusqlite::params_from_iter(double_params),
            )
            .map_err(storage_err)?;
        self.conn
            .execute(
                &format!("DELETE FROM pages WHERE id IN ({placeholders})"),
                rusqlite::params_from_iter(id_params),
            )
            .map_err(storage_err)?;

        Ok(PurgedSubtree {
            id,
            title,
            child_count,
        })
    }
}

fn build_recent_query(q: &RecentQuery) -> (String, Vec<rusqlite::types::Value>) {
    let mut params: Vec<rusqlite::types::Value> = Vec::with_capacity(5);
    params.push(q.user_id.0.into());
    params.push(q.site_admin.into());
    let cursor_sql = if let Some((before_at, before_id)) = q.before {
        params.push(before_at.into());
        params.push(before_id.0.into());
        " AND p.updated_at <= ?3 AND (p.updated_at < ?3 OR p.id < ?4)"
    } else {
        ""
    };
    let limit_idx = params.len() + 1;
    params.push((q.limit as i64).into());
    let sql = format!(
        "SELECT p.id, p.slug, p.title, s.key, s.name, p.version,
                u.display_name, pv.via, p.updated_at, pv.summary
         FROM pages p
         JOIN spaces s ON s.id = p.space_id AND s.deleted_at IS NULL
         JOIN page_versions pv ON pv.page_id = p.id AND pv.version = p.version
         JOIN users u ON u.id = p.updated_by
         WHERE p.deleted_at IS NULL
           AND EXISTS (
             SELECT 1 FROM users actor
             WHERE actor.id = ?1 AND actor.deactivated_at IS NULL
           )
           AND (?2 OR EXISTS (
             SELECT 1 FROM space_roles r
             WHERE r.space_id = s.id
               AND (
                 r.user_id = ?1
                 OR r.group_id IN (
                   SELECT gm.group_id FROM group_members gm
                   JOIN groups g ON g.id = gm.group_id AND g.deleted_at IS NULL
                   WHERE gm.user_id = ?1
                 )
               )
           )){cursor_sql}
         ORDER BY p.updated_at DESC, p.id DESC
         LIMIT ?{limit_idx}"
    );
    (sql, params)
}

fn in_list(ids: &[PageId]) -> (String, Vec<rusqlite::types::Value>) {
    let placeholders = shifted_placeholders(0, ids.len());
    let params = ids.iter().map(|id| id.0.into()).collect();
    (placeholders, params)
}

fn shifted_placeholders(offset: usize, count: usize) -> String {
    (1..=count)
        .map(|i| format!("?{}", offset + i))
        .collect::<Vec<_>>()
        .join(", ")
}

fn live_siblings_excluding(
    conn: &rusqlite::Connection,
    space_id: SpaceId,
    parent: Option<PageId>,
    exclude: PageId,
) -> Result<Vec<PageId>> {
    let mut stmt = conn
        .prepare(
            "SELECT id FROM pages
             WHERE space_id = ?1 AND deleted_at IS NULL AND parent_id IS ?2 AND id != ?3
             ORDER BY position, id",
        )
        .map_err(storage_err)?;
    let rows = stmt
        .query_map(params![space_id.0, parent.map(|p| p.0), exclude.0], |r| {
            Ok(PageId(r.get(0)?))
        })
        .map_err(storage_err)?;
    rows.map(|r| r.map_err(storage_err)).collect()
}

fn renumber_siblings(conn: &rusqlite::Connection, siblings: &[PageId]) -> Result<()> {
    for (idx, sib) in siblings.iter().enumerate() {
        conn.execute(
            "UPDATE pages SET position = ?1 WHERE id = ?2",
            params![idx as i64, sib.0],
        )
        .map_err(storage_err)?;
    }
    Ok(())
}

fn node(r: &rusqlite::Row<'_>) -> rusqlite::Result<TreeNode> {
    Ok(TreeNode {
        id: PageId(r.get(0)?),
        parent_id: r.get::<_, Option<i64>>(1)?.map(PageId),
        position: r.get(2)?,
        slug: r.get(3)?,
        title: r.get(4)?,
    })
}

fn insert_version(
    conn: &rusqlite::Connection,
    page_id: PageId,
    version: u32,
    w: &PageWrite,
    body_zstd: &[u8],
) -> Result<()> {
    conn.execute(
        "INSERT INTO page_versions (page_id, version, title, body_zstd, author_id, via, summary, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            page_id.0,
            version,
            w.title,
            body_zstd,
            w.actor_id.0,
            w.via,
            w.summary,
            w.now,
        ],
    )
    .map_err(storage_err)?;
    Ok(())
}

fn map_page_write_err(err: rusqlite::Error) -> Error {
    if let rusqlite::Error::SqliteFailure(ref sqlite_err, _) = err
        && sqlite_err.code == ErrorCode::ConstraintViolation
    {
        if sqlite_err.extended_code.get() == ffi::SQLITE_CONSTRAINT_UNIQUE {
            return Error::Invalid("title taken");
        }
        return Error::Invalid("invalid reference");
    }
    storage_err(err)
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::build_recent_query;
    use crate::domain::{PageId, UserId};
    use crate::store::sqlite::{Db, migrate};
    use crate::store::{NewSpace, NewUser, PageWrite, RecentQuery};

    #[test]
    fn recent_query_uses_existing_indexes() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
        migrate::apply(&mut conn).unwrap();

        let plan = |q: RecentQuery| -> String {
            let (sql, params) = build_recent_query(&q);
            let explain = format!("EXPLAIN QUERY PLAN {sql}");
            let mut stmt = conn.prepare(&explain).unwrap();
            let rows = stmt
                .query_map(rusqlite::params_from_iter(params), |r| {
                    r.get::<_, String>(3)
                })
                .unwrap();
            rows.map(|r| r.unwrap()).collect::<Vec<_>>().join(" | ")
        };

        let first = plan(RecentQuery {
            user_id: UserId(1),
            site_admin: false,
            before: None,
            limit: 20,
        });
        assert!(first.contains("pages_updated"), "plan: {first}");
        assert!(!first.contains("TEMP B-TREE"), "plan: {first}");

        let paged = plan(RecentQuery {
            user_id: UserId(1),
            site_admin: false,
            before: Some((500, PageId(10))),
            limit: 20,
        });
        assert!(paged.contains("pages_updated"), "plan: {paged}");
        assert!(!paged.contains("TEMP B-TREE"), "plan: {paged}");
    }

    #[test]
    fn save_page_stores_zstd_compressed_version_body() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let db = Db::open_in_memory().unwrap();
        let body = "# Heading\n\nBody text repeated repeated repeated.";

        let saved = rt.block_on(async {
            db.write(move |tx| {
                let user = tx.create_user(&NewUser {
                    username: "alice".into(),
                    display_name: "Alice".into(),
                    password_hash: "hash".into(),
                    is_site_admin: false,
                    must_change_password: false,
                    created_at: 1,
                })?;
                let space = tx.create_space(&NewSpace {
                    key: "eng".into(),
                    name: "Eng".into(),
                    created_at: 1,
                })?;
                tx.save_page(&PageWrite {
                    id: None,
                    space_id: space,
                    parent_id: None,
                    position: 0,
                    slug: "heading".into(),
                    title: "Heading".into(),
                    body: body.into(),
                    base_version: None,
                    actor_id: user,
                    via: None,
                    summary: "init".into(),
                    now: 1,
                })
            })
            .await
            .unwrap()
        });

        let raw: Vec<u8> = db.0.readers[0]
            .lock()
            .unwrap()
            .query_row(
                "SELECT body_zstd FROM page_versions WHERE page_id = ?1 AND version = 1",
                [saved.id.0],
                |r| r.get(0),
            )
            .unwrap();
        let decoded = zstd::decode_all(&raw[..]).unwrap();
        assert_eq!(String::from_utf8(decoded).unwrap(), body);
    }
}
