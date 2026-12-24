use rusqlite::{ErrorCode, OptionalExtension, ffi, params};

use crate::domain::{Error, PageId, Result, SpaceId, UserId};
use crate::store::{
    DeletedSubtree, Page, PageKind, PageRef, PageStore, PageVersion, PageWrite, PurgedSubtree,
    RecentChange, RecentQuery, RestoredSubtree, Saved, SearchHit, SearchQuery, TemplatePage,
    TitleHit, TitleQuery, TrashEntry, TreeNode, VersionMeta,
};

use super::{SqliteTx, storage_err};

// Rank with index-only work (pages_live covers the columns that sit after the body),
// then build snippets for the shown rows only: highlight() and snippet() load page text.
// The second step scans the matches once and keeps the shown rows (`rowid + 0` stops SQLite
// from re-running the whole MATCH once per shown row, which was about half the search time).
// Order: title starts with the query words (the expression turned into a phrase), then every
// word in the title, then bm25, then newest.
const SEARCH_SQL: &str = "WITH ranked AS MATERIALIZED (
                   SELECT p.id, p.updated_at,
                          pages_fts.rowid IN (
                            SELECT rowid FROM pages_fts WHERE pages_fts MATCH '{title} : (' || ?1 || ')'
                          ) AS title_hit,
                          /*TITLE_START*/ AS title_start,
                          /*MATCHED*/ AS matched,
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
                   ORDER BY matched DESC, title_start DESC, title_hit DESC, rank, p.updated_at DESC, p.id ASC
                   LIMIT ?5 OFFSET ?6
                 )
                 SELECT p.id, p.slug, p.title, s.key, s.name,
                        snippet(pages_fts, 1, char(57344), char(57345), '…', 16) AS snip,
                        highlight(pages_fts, 0, char(57344), char(57345)) AS title_marked,
                        p.version, u.display_name, p.updated_via, p.updated_at
                 FROM pages_fts
                 CROSS JOIN ranked ON ranked.id = pages_fts.rowid + 0
                 JOIN pages p ON p.id = ranked.id
                 JOIN spaces s ON s.id = p.space_id
                 JOIN users u ON u.id = p.updated_by
                 WHERE pages_fts MATCH ?1
                 ORDER BY ranked.matched DESC, ranked.title_start DESC, ranked.title_hit DESC, ranked.rank, ranked.updated_at DESC, ranked.id ASC";

impl PageStore for SqliteTx<'_> {
    fn page(&mut self, id: PageId) -> Result<Option<Page>> {
        self.conn
            .query_row(
                "SELECT id, space_id, parent_id, position, slug, title, body, version,
                        created_by, created_at, updated_by, updated_via, updated_at, kind, template
                 FROM pages
                 WHERE id = ?1 AND deleted_at IS NULL",
                [id.0],
                |r| {
                    Ok(Page {
                        kind: if r.get::<_, String>(13)? == "ticket" {
                            PageKind::Ticket
                        } else {
                            PageKind::Page
                        },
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
                        template: r.get(14)?,
                    })
                },
            )
            .optional()
            .map_err(storage_err)
    }

    fn save_page_kind(&mut self, w: &PageWrite, kind: PageKind) -> Result<Saved> {
        let body_zstd =
            zstd::encode_all(w.body.as_bytes(), 3).map_err(|e| Error::Storage(Box::new(e)))?;

        match w.base_version {
            None => {
                self.tree_dirty |= kind == PageKind::Page;
                if w.id.is_some() {
                    return Err(Error::Invalid("id must be None when base_version is None"));
                }
                self.conn
                    .execute(
                        "INSERT INTO pages (
                            space_id, parent_id, position, slug, title, body, version,
                            created_by, created_at, updated_by, updated_via, updated_at, kind
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?8, ?7, ?9, ?8, ?10)",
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
                            kind.as_str(),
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
                        "SELECT (title = ?1 AND slug = ?2) OR kind = 'ticket' FROM pages WHERE id = ?3",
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

    fn set_template(&mut self, id: PageId, on: bool) -> Result<bool> {
        let n = self
            .conn
            .execute(
                "UPDATE pages SET template = ?1 WHERE id = ?2 AND deleted_at IS NULL AND kind = 'page'",
                params![on, id.0],
            )
            .map_err(storage_err)?;
        self.tree_dirty |= n > 0; // the tree carries the flag
        Ok(n > 0)
    }

    fn template_pages(&mut self, space: SpaceId) -> Result<Vec<TemplatePage>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, title, body FROM pages
                 WHERE space_id = ?1 AND template = 1 AND deleted_at IS NULL AND kind = 'page'
                 ORDER BY title COLLATE NOCASE, id",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([space.0], |r| {
                Ok(TemplatePage {
                    id: PageId(r.get(0)?),
                    title: r.get(1)?,
                    body: r.get(2)?,
                })
            })
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn tree(&mut self, space: SpaceId) -> Result<Vec<TreeNode>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, parent_id, position, slug, title, template
                 FROM pages
                 WHERE space_id = ?1 AND deleted_at IS NULL AND kind = 'page'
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
                    template: r.get(5)?,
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
                "SELECT id, parent_id, position, slug, title, template FROM pages
                 WHERE space_id = ?1 AND title = ?2 AND deleted_at IS NULL AND kind = 'page'",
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
                "WITH RECURSIVE up(id, parent_id, position, slug, title, template, depth) AS (
                   SELECT p.id, p.parent_id, p.position, p.slug, p.title, p.template, 0
                     FROM pages p WHERE p.id = (SELECT parent_id FROM pages WHERE id = ?1)
                       AND p.deleted_at IS NULL
                   UNION ALL
                   SELECT p.id, p.parent_id, p.position, p.slug, p.title, p.template, up.depth + 1
                     FROM pages p JOIN up ON p.id = up.parent_id WHERE p.deleted_at IS NULL
                 )
                 SELECT id, parent_id, position, slug, title, template FROM up ORDER BY depth DESC",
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

    fn mentioned_in(
        &mut self,
        page: PageId,
        title: &str,
        user_id: UserId,
        site_admin: bool,
    ) -> Result<Vec<PageRef>> {
        const TARGET_LIMIT: usize = 20;
        const BATCH_SIZE: i64 = 50;

        let Some(fts_expr) = fts_phrase_query(title) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        let mut cursor: Option<(String, i64)> = None;

        loop {
            let (sql, params) = build_mentioned_in_query(
                &fts_expr,
                page,
                user_id,
                site_admin,
                cursor.as_ref().map(|(t, id)| (t.as_str(), *id)),
                BATCH_SIZE,
            );
            let mut stmt = self.conn.prepare(&sql).map_err(storage_err)?;
            let rows = stmt
                .query_map(rusqlite::params_from_iter(params), |r| {
                    Ok((
                        PageRef {
                            id: PageId(r.get(0)?),
                            space_key: r.get(1)?,
                            title: r.get(2)?,
                            slug: r.get(3)?,
                        },
                        r.get::<_, String>(4)?,
                    ))
                })
                .map_err(storage_err)?;

            let mut count = 0i64;
            let mut last: Option<(String, i64)> = None;
            for row in rows {
                let (pref, body) = row.map_err(storage_err)?;
                count += 1;
                last = Some((pref.title.clone(), pref.id.0));
                if crate::domain::markdown::has_plain_mention(&body, title) {
                    out.push(pref);
                    if out.len() >= TARGET_LIMIT {
                        return Ok(out);
                    }
                }
            }
            if count < BATCH_SIZE {
                break;
            }
            cursor = last;
        }
        Ok(out)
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
        let partial = !q.partial_terms.is_empty();
        // Partial fallback: count how many of the words each page has (one posting-list scan per word).
        let matched = if partial {
            let parts: Vec<String> = (0..q.partial_terms.len())
                .map(|i| {
                    format!(
                        "(pages_fts.rowid IN (SELECT rowid FROM pages_fts WHERE pages_fts MATCH ?{}))",
                        7 + i
                    )
                })
                .collect();
            parts.join(" + ")
        } else {
            "0".to_string()
        };
        // The title-start phrase trick needs one AND phrase, so the OR fallback skips it.
        let title_start = if partial {
            "0"
        } else {
            "pages_fts.rowid IN (
                            SELECT rowid FROM pages_fts
                            WHERE pages_fts MATCH '{title} : ^ ' || replace(replace(?1, '\" \"', '\" + \"'), '\"* \"', '\"* + \"')
                          )"
        };
        let sql = SEARCH_SQL
            .replace("/*MATCHED*/", &matched)
            .replace("/*TITLE_START*/", title_start);
        let mut stmt = self.conn.prepare(&sql).map_err(storage_err)?;
        let rows = stmt
            .query_map(
                rusqlite::params_from_iter(
                    [
                        rusqlite::types::Value::from(q.fts_expr.clone()),
                        q.user_id.0.into(),
                        q.site_admin.into(),
                        q.space_key.clone().into(),
                        i64::from(q.limit).into(),
                        i64::from(q.offset).into(),
                    ]
                    .into_iter()
                    .chain(q.partial_terms.iter().cloned().map(Into::into)),
                ),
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

    fn vocab_has_prefix(&mut self, prefix: &str) -> Result<bool> {
        if prefix.is_empty() {
            return Ok(false);
        }
        self.conn
            .query_row(
                "SELECT 1 FROM pages_fts_vocab WHERE term >= ?1 AND term < ?1 || char(1114111) AND doc > 0 LIMIT 1",
                [prefix],
                |_| Ok(()),
            )
            .optional()
            .map(|r| r.is_some())
            .map_err(storage_err)
    }

    fn vocab_candidates(
        &mut self,
        first: char,
        min_len: usize,
        max_len: usize,
    ) -> Result<Vec<(String, u32)>> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT term, doc FROM pages_fts_vocab
                 WHERE term >= ?1 AND term < ?1 || char(1114111) AND doc > 0
                   AND length(term) BETWEEN ?2 AND ?3
                 LIMIT ?4",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(
                params![
                    first.to_string(),
                    min_len as i64,
                    max_len as i64,
                    crate::store::VOCAB_LIMIT as i64
                ],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?)),
            )
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn find_titles(&mut self, q: &TitleQuery) -> Result<Vec<TitleHit>> {
        if q.fts_expr.trim().is_empty() || q.limit == 0 {
            return Ok(Vec::new());
        }
        // Titles whose first word starts with the query rank above every other row; trying them
        // first skips ranking thousands of rows for a short prefix like "de" (9 ms down to 2 ms).
        let prefix = q.query.to_ascii_lowercase();
        let anchored = find_title_rows(self.conn, q, true)?;
        let raw_hits = if anchored.len() == q.limit as usize
            && anchored
                .iter()
                .all(|(h, _)| h.title.to_ascii_lowercase().starts_with(&prefix))
        {
            anchored
        } else {
            find_title_rows(self.conn, q, false)?
        };
        let mut hits = Vec::with_capacity(raw_hits.len());
        for (mut hit, parent_id) in raw_hits {
            if parent_id.is_some() {
                hit.parent_path = self
                    .ancestors(hit.page_id)?
                    .into_iter()
                    .map(|n| n.title)
                    .collect();
            }
            hits.push(hit);
        }
        Ok(hits)
    }

    fn recent_changes(&mut self, q: &RecentQuery) -> Result<Vec<RecentChange>> {
        self.recent_changes_filtered(q, None, None)
    }

    fn recent_changes_filtered(
        &mut self,
        q: &RecentQuery,
        space_key: Option<&str>,
        since: Option<i64>,
    ) -> Result<Vec<RecentChange>> {
        let (sql, params) = build_recent_query(q, space_key, since);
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
                           AND c.id != p.id AND c.deleted_at IS NOT NULL) AS child_count,
                        CASE WHEN t.page_id IS NOT NULL THEN s.ticket_prefix || '-' || t.number END
                 FROM pages p
                 JOIN spaces s ON s.id = p.space_id
                 LEFT JOIN tickets t ON t.page_id = p.id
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
                    key: r.get(6)?,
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
                   AND live.kind = 'page' AND trashed.kind = 'page'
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
        let is_page: bool = self
            .conn
            .query_row(
                "SELECT kind = 'page' FROM pages WHERE id = ?1",
                [id.0],
                |r| r.get(0),
            )
            .map_err(storage_err)?;
        if is_page {
            siblings.push(id);
        }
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

        self.conn
            .execute(
                &format!("UPDATE comments SET parent_id = NULL WHERE page_id IN ({placeholders})"),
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
                rusqlite::params_from_iter(double_params.iter().cloned()),
            )
            .map_err(storage_err)?;
        self.conn
            .execute(
                &format!(
                    "DELETE FROM ticket_links WHERE from_ticket IN ({placeholders}) OR to_ticket IN ({shifted})"
                ),
                rusqlite::params_from_iter(double_params.iter().cloned()),
            )
            .map_err(storage_err)?;
        // Ticket rows point at their page; the key number is not reused (spaces.next_ticket only grows).
        self.conn
            .execute(
                &format!("UPDATE tickets SET epic_id = NULL WHERE epic_id IN ({placeholders})"),
                rusqlite::params_from_iter(id_params.iter().cloned()),
            )
            .map_err(storage_err)?;
        for table in [
            "ticket_labels",
            "ticket_field_values",
            "ticket_events",
            "tickets",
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

fn fts_phrase_query(title: &str) -> Option<String> {
    let mut terms: Vec<&str> = Vec::new();
    let mut start: Option<usize> = None;
    for (idx, ch) in title.char_indices() {
        if ch.is_alphanumeric() {
            if start.is_none() {
                start = Some(idx);
            }
        } else if let Some(s) = start.take() {
            terms.push(&title[s..idx]);
        }
    }
    if let Some(s) = start {
        terms.push(&title[s..]);
    }
    if terms.is_empty() {
        return None;
    }
    let mut out = String::from("{body} : ");
    for (i, term) in terms.iter().enumerate() {
        if i > 0 {
            out.push_str(" + ");
        }
        out.push('"');
        out.push_str(term);
        out.push('"');
    }
    Some(out)
}

fn build_mentioned_in_query(
    fts_expr: &str,
    page: PageId,
    user_id: UserId,
    site_admin: bool,
    after: Option<(&str, i64)>,
    limit: i64,
) -> (String, Vec<rusqlite::types::Value>) {
    let mut params: Vec<rusqlite::types::Value> = Vec::with_capacity(7);
    params.push(fts_expr.to_string().into());
    params.push(page.0.into());
    params.push(user_id.0.into());
    params.push(site_admin.into());
    let cursor_sql = if let Some((after_title, after_id)) = after {
        params.push(after_title.to_string().into());
        params.push(after_id.into());
        " AND (p.title COLLATE NOCASE > ?5 OR (p.title COLLATE NOCASE = ?5 AND p.id > ?6))"
    } else {
        ""
    };
    let limit_idx = params.len() + 1;
    params.push(limit.into());
    let sql = format!(
        "WITH matched AS (
           SELECT p.id, p.title
           FROM pages_fts
           JOIN pages p INDEXED BY pages_live ON p.id = pages_fts.rowid
           JOIN spaces s ON s.id = p.space_id
           WHERE pages_fts MATCH ?1
             AND p.id != ?2
             AND p.deleted_at IS NULL
             AND s.deleted_at IS NULL
             AND EXISTS (
               SELECT 1 FROM users actor WHERE actor.id = ?3 AND actor.deactivated_at IS NULL
             )
             AND (?4 OR EXISTS (
               SELECT 1 FROM space_roles r
               WHERE r.space_id = s.id AND (
                 r.user_id = ?3
                 OR r.group_id IN (
                   SELECT gm.group_id FROM group_members gm
                   JOIN groups g ON g.id = gm.group_id AND g.deleted_at IS NULL
                   WHERE gm.user_id = ?3
                 )
               )
             ))
             AND NOT EXISTS (
               SELECT 1 FROM page_links l WHERE l.from_page = p.id AND l.to_page = ?2
             ){cursor_sql}
           ORDER BY p.title COLLATE NOCASE, p.id
           LIMIT ?{limit_idx}
         )
         SELECT m.id, s.key, m.title, p.slug, p.body
         FROM matched m
         JOIN pages p ON p.id = m.id
         JOIN spaces s ON s.id = p.space_id
         ORDER BY m.title COLLATE NOCASE, m.id"
    );
    (sql, params)
}

type TitleRow = (TitleHit, Option<PageId>);

fn find_title_rows(
    conn: &rusqlite::Connection,
    q: &TitleQuery,
    anchored: bool,
) -> Result<Vec<TitleRow>> {
    let (sql, params) = build_find_titles_query(q, anchored);
    let mut stmt = conn.prepare(&sql).map_err(storage_err)?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(params), |r| {
            Ok((
                TitleHit {
                    page_id: PageId(r.get(0)?),
                    space_key: r.get(1)?,
                    space_name: r.get(2)?,
                    title: r.get(3)?,
                    slug: r.get(4)?,
                    parent_path: Vec::new(),
                    ticket: None,
                },
                r.get::<_, Option<i64>>(5)?.map(PageId),
            ))
        })
        .map_err(storage_err)?;
    rows.collect::<std::result::Result<_, _>>()
        .map_err(storage_err)
}

fn build_find_titles_query(
    q: &TitleQuery,
    anchored: bool,
) -> (String, Vec<rusqlite::types::Value>) {
    let anchor = if anchored { "^ " } else { "" };
    let fts_match = format!("{{title}} : ({anchor}{})", q.fts_expr);
    let params: Vec<rusqlite::types::Value> = vec![
        fts_match.into(),
        q.user_id.0.into(),
        q.site_admin.into(),
        q.query.clone().into(),
        i64::from(q.limit).into(),
    ];
    let sql = "SELECT p.id, s.key, s.name, p.title, p.slug, p.parent_id
               FROM pages_fts
               JOIN pages p ON p.id = pages_fts.rowid
               JOIN spaces s ON s.id = p.space_id
               WHERE pages_fts MATCH ?1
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
               ORDER BY (lower(p.title) = lower(?4)) DESC,
                        (lower(substr(p.title, 1, length(?4))) = lower(?4)) DESC,
                        bm25(pages_fts, 1.0, 0.0),
                        length(p.title) ASC,
                        p.updated_at DESC,
                        p.id ASC
               LIMIT ?5"
        .to_string();
    (sql, params)
}

fn build_recent_query(
    q: &RecentQuery,
    space_key: Option<&str>,
    since: Option<i64>,
) -> (String, Vec<rusqlite::types::Value>) {
    let mut params: Vec<rusqlite::types::Value> = Vec::with_capacity(7);
    params.push(q.user_id.0.into());
    params.push(q.site_admin.into());
    let space_sql = if let Some(key) = space_key {
        let idx = params.len() + 1;
        params.push(key.to_string().into());
        format!(" AND s.key = ?{idx}")
    } else {
        String::new()
    };
    let since_sql = if let Some(ts) = since {
        let idx = params.len() + 1;
        params.push(ts.into());
        format!(" AND p.updated_at >= ?{idx}")
    } else {
        String::new()
    };
    let cursor_sql = if let Some((before_at, before_id)) = q.before {
        let at_idx = params.len() + 1;
        let id_idx = params.len() + 2;
        params.push(before_at.into());
        params.push(before_id.0.into());
        format!(" AND p.updated_at <= ?{at_idx} AND (p.updated_at < ?{at_idx} OR p.id < ?{id_idx})")
    } else {
        String::new()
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
           )){space_sql}{since_sql}{cursor_sql}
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
               AND kind = 'page'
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
        template: r.get(5)?,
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

    use super::{
        build_find_titles_query, build_mentioned_in_query, build_recent_query, fts_phrase_query,
    };
    use crate::domain::{PageId, UserId};
    use crate::store::sqlite::{Db, migrate};
    use crate::store::{NewSpace, NewUser, PageWrite, RecentQuery, TitleQuery};

    #[test]
    fn mentioned_in_query_uses_fts_index_and_avoids_full_table_scan() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
        migrate::apply(&mut conn).unwrap();

        let expr = fts_phrase_query("Deploy Guide").unwrap();
        let (sql, params) = build_mentioned_in_query(&expr, PageId(1), UserId(1), false, None, 50);
        let explain = format!("EXPLAIN QUERY PLAN {sql}");
        let mut stmt = conn.prepare(&explain).unwrap();
        let rows = stmt
            .query_map(rusqlite::params_from_iter(params), |r| {
                r.get::<_, String>(3)
            })
            .unwrap();
        let plan = rows.map(|r| r.unwrap()).collect::<Vec<_>>().join(" | ");
        assert!(plan.contains("pages_fts"), "plan: {plan}");
        assert!(plan.contains("pages_live"), "plan: {plan}");
        assert!(!plan.contains("SCAN p "), "plan: {plan}");
        assert!(!plan.contains("SCAN pages "), "plan: {plan}");
        eprintln!("mentioned_in EXPLAIN QUERY PLAN: {plan}");
    }

    #[test]
    #[ignore = "slow: seeds 10,000 pages; run with --ignored to see the timing, scripts/loadtest.py checks the budget"]
    fn mentioned_in_stays_fast_on_10000_seeded_pages() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let db = Db::open_in_memory().unwrap();
        let (user_id, target_id, common_id) = rt.block_on(async {
            db.write(|tx| {
                let user = tx.create_user(&NewUser {
                    username: "alice".into(),
                    display_name: "Alice".into(),
                    password_hash: "hash".into(),
                    is_site_admin: false,
                    must_change_password: false,
                    created_at: 1,
                })?;
                let mut space_ids = Vec::new();
                for key in ["eng", "ops", "sales", "hr"] {
                    let s = tx.create_space(&NewSpace {
                        key: key.into(),
                        name: key.into(),
                        created_at: 1,
                    })?;
                    tx.set_user_role(s, user, crate::domain::spaces::Role::Editor)?;
                    space_ids.push(s);
                }
                let filler = "deploy cluster backup incident runbook onboarding invoice policy release schema migration latency budget roadmap review ";
                let target = tx
                    .save_page(&PageWrite {
                        id: None,
                        space_id: space_ids[0],
                        parent_id: None,
                        position: 0,
                        slug: "canary-release".into(),
                        title: "Canary Release".into(),
                        body: "Target page".into(),
                        base_version: None,
                        actor_id: user,
                        via: None,
                        summary: String::new(),
                        now: 1,
                    })?
                    .id;
                let common = tx
                    .save_page(&PageWrite {
                        id: None,
                        space_id: space_ids[0],
                        parent_id: None,
                        position: 1,
                        slug: "deploy".into(),
                        title: "Deploy".into(),
                        body: "Common title".into(),
                        base_version: None,
                        actor_id: user,
                        via: None,
                        summary: String::new(),
                        now: 1,
                    })?
                    .id;
                for i in 0..10_000usize {
                    let s = space_ids[i % 4];
                    let extra = if i % 500 == 0 {
                        " See Canary Release notes."
                    } else {
                        ""
                    };
                    let body = format!("# Page {i}\n\n{}{}{}", filler.repeat(3), extra, "\n");
                    tx.save_page(&PageWrite {
                        id: None,
                        space_id: s,
                        parent_id: None,
                        position: (i + 2) as i64,
                        slug: format!("page-{i}"),
                        title: format!("Page {i}"),
                        body,
                        base_version: None,
                        actor_id: user,
                        via: None,
                        summary: String::new(),
                        now: 1,
                    })?;
                }
                Ok((user, target, common))
            })
            .await
            .unwrap()
        });

        let start = std::time::Instant::now();
        let specific = rt.block_on(async {
            db.read(move |tx| tx.mentioned_in(target_id, "Canary Release", user_id, false))
                .await
                .unwrap()
        });
        let specific_ms = start.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(specific.len(), 20);

        let start2 = std::time::Instant::now();
        let common = rt.block_on(async {
            db.read(move |tx| tx.mentioned_in(common_id, "Deploy", user_id, false))
                .await
                .unwrap()
        });
        let common_ms = start2.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(common.len(), 20);
        eprintln!(
            "10000-page mentioned_in timings: specific={specific_ms:.2} ms, common={common_ms:.2} ms"
        );
    }

    #[test]
    fn recent_query_uses_existing_indexes() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
        migrate::apply(&mut conn).unwrap();

        let plan = |q: RecentQuery, space: Option<&str>, since: Option<i64>| -> String {
            let (sql, params) = build_recent_query(&q, space, since);
            let explain = format!("EXPLAIN QUERY PLAN {sql}");
            let mut stmt = conn.prepare(&explain).unwrap();
            let rows = stmt
                .query_map(rusqlite::params_from_iter(params), |r| {
                    r.get::<_, String>(3)
                })
                .unwrap();
            rows.map(|r| r.unwrap()).collect::<Vec<_>>().join(" | ")
        };

        let first = plan(
            RecentQuery {
                user_id: UserId(1),
                site_admin: false,
                before: None,
                limit: 20,
            },
            None,
            None,
        );
        assert!(first.contains("pages_updated"), "plan: {first}");
        assert!(!first.contains("TEMP B-TREE"), "plan: {first}");

        let paged = plan(
            RecentQuery {
                user_id: UserId(1),
                site_admin: false,
                before: Some((500, PageId(10))),
                limit: 20,
            },
            None,
            Some(100),
        );
        assert!(paged.contains("pages_updated"), "plan: {paged}");
        assert!(!paged.contains("TEMP B-TREE"), "plan: {paged}");
    }

    #[test]
    fn find_titles_query_uses_fts_index_and_avoids_full_table_scan() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
        migrate::apply(&mut conn).unwrap();

        let (sql, params) = build_find_titles_query(
            &TitleQuery {
                user_id: UserId(1),
                site_admin: false,
                query: "deploy stag".into(),
                fts_expr: "\"deploy\" \"stag\"*".into(),
                limit: 8,
            },
            false,
        );
        let explain = format!("EXPLAIN QUERY PLAN {sql}");
        let mut stmt = conn.prepare(&explain).unwrap();
        let rows = stmt
            .query_map(rusqlite::params_from_iter(params), |r| {
                r.get::<_, String>(3)
            })
            .unwrap();
        let plan = rows.map(|r| r.unwrap()).collect::<Vec<_>>().join(" | ");
        assert!(plan.contains("pages_fts"), "plan: {plan}");
        assert!(!plan.contains("SCAN p "), "plan: {plan}");
        assert!(!plan.contains("SCAN pages "), "plan: {plan}");
        eprintln!("find_titles EXPLAIN QUERY PLAN: {plan}");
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
