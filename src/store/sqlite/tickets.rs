use std::collections::HashMap;

use rusqlite::types::Value;
use rusqlite::{OptionalExtension, Row, params};

use crate::domain::{Error, PageId, Result, SpaceId, UserId};
use crate::store::{
    BurnEvent, BurnTicket, CategoryFilter, EpicFilter, EpicProgress, ExternalKey, FieldKind,
    FlowTicket, LinkKind, NewTicketEvent, Priority, SavedFilter, Sprint, SprintFilter, SprintState,
    SprintTotals, StatusCategory, TicketEvent, TicketField, TicketLinkRow, TicketQuery, TicketRow,
    TicketSettings, TicketSort, TicketStatus, TicketStore, TicketSummary, TicketType,
};

use super::{SqliteTx, map_constraint, storage_err};

const TICKET_COLS: &str = "t.page_id, t.space_id, t.number, t.type, t.status_id, t.assignee_id,
    t.priority, t.due, t.points, t.sprint_id, t.epic_id, t.rank, t.resolved_at, t.external_key";

const SUMMARY_COLS: &str = "SELECT t.page_id, s.key, COALESCE(s.ticket_prefix, ''), t.number,
        p.title, p.slug, t.type, t.status_id, st.name, st.category, au.username, au.display_name,
        t.priority, t.due, t.points, t.sprint_id, t.epic_id, p.parent_id, t.rank, t.resolved_at,
        p.updated_at,
        CASE WHEN et.number IS NULL THEN NULL
             ELSE COALESCE(s.ticket_prefix, '') || '-' || et.number END";

const SUMMARY_JOINS: &str = "JOIN pages p ON p.id = t.page_id AND p.deleted_at IS NULL
    JOIN spaces s ON s.id = t.space_id AND s.deleted_at IS NULL
    LEFT JOIN users au ON au.id = t.assignee_id
    LEFT JOIN tickets et ON et.page_id = t.epic_id";

/// `by_status` starts from the statuses of one space (the caller adds `st.space_id = ?`), so a list
/// in rank order reads the columns one after the other from `tickets_board` and stops at its limit.
fn summary_select(by_status: bool) -> String {
    if by_status {
        format!(
            "{SUMMARY_COLS} FROM ticket_statuses st CROSS JOIN tickets t ON t.status_id = st.id {SUMMARY_JOINS}"
        )
    } else {
        format!(
            "{SUMMARY_COLS} FROM tickets t JOIN ticket_statuses st ON st.id = t.status_id {SUMMARY_JOINS}"
        )
    }
}

fn bad_value(col: usize) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        col,
        rusqlite::types::Type::Text,
        "unknown stored value".into(),
    )
}

fn ticket_row(r: &Row) -> rusqlite::Result<TicketRow> {
    Ok(TicketRow {
        page_id: PageId(r.get(0)?),
        space_id: SpaceId(r.get(1)?),
        number: r.get(2)?,
        kind: TicketType::parse(&r.get::<_, String>(3)?).ok_or_else(|| bad_value(3))?,
        status_id: r.get(4)?,
        assignee_id: r.get::<_, Option<i64>>(5)?.map(UserId),
        priority: Priority::parse(&r.get::<_, String>(6)?).ok_or_else(|| bad_value(6))?,
        due: r.get(7)?,
        points: r.get(8)?,
        sprint_id: r.get(9)?,
        epic_id: r.get::<_, Option<i64>>(10)?.map(PageId),
        rank: r.get(11)?,
        resolved_at: r.get(12)?,
        external_key: r.get(13)?,
    })
}

fn summary_row(r: &Row) -> rusqlite::Result<TicketSummary> {
    let username: Option<String> = r.get(10)?;
    let display: Option<String> = r.get(11)?;
    Ok(TicketSummary {
        page_id: PageId(r.get(0)?),
        space_key: r.get(1)?,
        prefix: r.get(2)?,
        number: r.get(3)?,
        title: r.get(4)?,
        slug: r.get(5)?,
        kind: TicketType::parse(&r.get::<_, String>(6)?).ok_or_else(|| bad_value(6))?,
        status_id: r.get(7)?,
        status: r.get(8)?,
        category: StatusCategory::parse(&r.get::<_, String>(9)?).ok_or_else(|| bad_value(9))?,
        assignee: username.zip(display),
        priority: Priority::parse(&r.get::<_, String>(12)?).ok_or_else(|| bad_value(12))?,
        due: r.get(13)?,
        points: r.get(14)?,
        sprint_id: r.get(15)?,
        epic_id: r.get::<_, Option<i64>>(16)?.map(PageId),
        parent_id: r.get::<_, Option<i64>>(17)?.map(PageId),
        rank: r.get(18)?,
        resolved_at: r.get(19)?,
        updated_at: r.get(20)?,
        labels: Vec::new(),
        epic_key: r.get(21)?,
        fields: Vec::new(),
        progress: None,
        blocked_by: Vec::new(),
    })
}

fn status_row(r: &Row) -> rusqlite::Result<TicketStatus> {
    Ok(TicketStatus {
        id: r.get(0)?,
        space_id: SpaceId(r.get(1)?),
        name: r.get(2)?,
        category: StatusCategory::parse(&r.get::<_, String>(3)?).ok_or_else(|| bad_value(3))?,
        position: r.get(4)?,
    })
}

fn sprint_row(r: &Row) -> rusqlite::Result<Sprint> {
    Ok(Sprint {
        id: r.get(0)?,
        space_id: SpaceId(r.get(1)?),
        name: r.get(2)?,
        goal: r.get(3)?,
        starts_on: r.get(4)?,
        ends_on: r.get(5)?,
        state: SprintState::parse(&r.get::<_, String>(6)?).ok_or_else(|| bad_value(6))?,
        closed_at: r.get(7)?,
    })
}

const SPRINT_COLS: &str = "id, space_id, name, goal, starts_on, ends_on, state, closed_at";

fn field_row(r: &Row) -> rusqlite::Result<TicketField> {
    let options: String = r.get(4)?;
    Ok(TicketField {
        id: r.get(0)?,
        space_id: SpaceId(r.get(1)?),
        name: r.get(2)?,
        kind: FieldKind::parse(&r.get::<_, String>(3)?).ok_or_else(|| bad_value(3))?,
        options: serde_json::from_str(&options).map_err(|_| bad_value(4))?,
        position: r.get(5)?,
    })
}

fn options_json(options: &[String]) -> Result<String> {
    serde_json::to_string(options).map_err(|e| Error::Storage(Box::new(e)))
}

const STATUS_TAKEN: &str = "A status with this name already exists.";
const FILTER_NAME_TAKEN: &str = "You already have a saved filter with this name.";

fn filter_row(r: &Row) -> rusqlite::Result<SavedFilter> {
    Ok(SavedFilter {
        id: r.get(0)?,
        name: r.get(1)?,
        query: r.get(2)?,
        created_at: r.get(3)?,
    })
}

fn in_list(params: &mut Vec<Value>, items: impl Iterator<Item = Value>) -> String {
    let marks: Vec<&str> = items
        .map(|v| {
            params.push(v);
            "?"
        })
        .collect();
    marks.join(", ")
}

fn like_pattern(text: &str) -> String {
    let mut out = String::from("%");
    for c in text.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('%');
    out
}

impl SqliteTx<'_> {
    fn fill_labels(&self, rows: &mut [TicketSummary]) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        let ids: Vec<i64> = rows.iter().map(|r| r.page_id.0).collect();
        let list = serde_json::to_string(&ids).map_err(|e| Error::Storage(Box::new(e)))?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT page_id, label FROM ticket_labels
                 WHERE page_id IN (SELECT value FROM json_each(?1)) ORDER BY label",
            )
            .map_err(storage_err)?;
        let mut by_page: HashMap<i64, Vec<String>> = HashMap::new();
        let found = stmt
            .query_map([list], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(storage_err)?;
        for row in found {
            let (page, label) = row.map_err(storage_err)?;
            by_page.entry(page).or_default().push(label);
        }
        for r in rows {
            r.labels = by_page.remove(&r.page_id.0).unwrap_or_default();
        }
        Ok(())
    }
}

impl SqliteTx<'_> {
    /// Custom field values and epic progress of a page of list rows: one query each, never one
    /// per row.
    fn fill_list_extras(&self, rows: &mut [TicketSummary]) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        let ids = |keep: &dyn Fn(&TicketSummary) -> bool| -> Result<String> {
            let ids: Vec<i64> = rows
                .iter()
                .filter(|r| keep(r))
                .map(|r| r.page_id.0)
                .collect();
            serde_json::to_string(&ids).map_err(|e| Error::Storage(Box::new(e)))
        };
        let all = ids(&|_| true)?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT v.page_id, v.field_id, v.value FROM ticket_field_values v
                 JOIN ticket_fields f ON f.id = v.field_id
                 WHERE v.page_id IN (SELECT value FROM json_each(?1)) ORDER BY f.position, f.id",
            )
            .map_err(storage_err)?;
        let mut values: HashMap<i64, Vec<(i64, String)>> = HashMap::new();
        for row in stmt
            .query_map([all], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(storage_err)?
        {
            let (page, field, value): (i64, i64, String) = row.map_err(storage_err)?;
            values.entry(page).or_default().push((field, value));
        }
        let epics = ids(&|r| r.kind == TicketType::Epic)?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT t.epic_id, COUNT(*), COALESCE(SUM(st.category = 'done'), 0),
                        COALESCE(SUM(t.points), 0),
                        COALESCE(SUM(CASE WHEN st.category = 'done' THEN t.points END), 0)
                 FROM tickets t
                 JOIN pages p ON p.id = t.page_id AND p.deleted_at IS NULL
                 JOIN ticket_statuses st ON st.id = t.status_id
                 WHERE t.epic_id IN (SELECT value FROM json_each(?1)) GROUP BY t.epic_id",
            )
            .map_err(storage_err)?;
        let mut progress: HashMap<i64, EpicProgress> = HashMap::new();
        for row in stmt
            .query_map([epics], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    EpicProgress {
                        total: r.get(1)?,
                        done: r.get(2)?,
                        total_points: r.get(3)?,
                        done_points: r.get(4)?,
                    },
                ))
            })
            .map_err(storage_err)?
        {
            let (epic, p) = row.map_err(storage_err)?;
            progress.insert(epic, p);
        }
        // Open tickets that block these rows (SPEC 17.9). A done row is not shown as blocked.
        let open = ids(&|r| r.category != StatusCategory::Done)?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT l.to_ticket, COALESCE(s.ticket_prefix, '') || '-' || bt.number
                 FROM ticket_links l
                 JOIN tickets bt ON bt.page_id = l.from_ticket
                 JOIN pages bp ON bp.id = bt.page_id AND bp.deleted_at IS NULL
                 JOIN ticket_statuses bst ON bst.id = bt.status_id AND bst.category != 'done'
                 JOIN spaces s ON s.id = bt.space_id
                 WHERE l.kind = 'blocks' AND l.to_ticket IN (SELECT value FROM json_each(?1))
                 ORDER BY bt.number",
            )
            .map_err(storage_err)?;
        let mut blocked: HashMap<i64, Vec<String>> = HashMap::new();
        for row in stmt
            .query_map([open], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(storage_err)?
        {
            let (page, key) = row.map_err(storage_err)?;
            blocked.entry(page).or_default().push(key);
        }
        for r in rows {
            r.blocked_by = blocked.remove(&r.page_id.0).unwrap_or_default();
            r.fields = values.remove(&r.page_id.0).unwrap_or_default();
            if r.kind == TicketType::Epic {
                r.progress = Some(progress.remove(&r.page_id.0).unwrap_or_default());
            }
        }
        Ok(())
    }
}

impl TicketStore for SqliteTx<'_> {
    fn ticket_settings(&mut self, space: SpaceId) -> Result<TicketSettings> {
        self.conn
            .query_row(
                "SELECT tickets_enabled, ticket_prefix, next_ticket FROM spaces WHERE id = ?1",
                [space.0],
                |r| {
                    Ok(TicketSettings {
                        enabled: r.get(0)?,
                        prefix: r.get(1)?,
                        next_number: r.get(2)?,
                    })
                },
            )
            .map_err(storage_err)
    }

    fn set_tickets_enabled(&mut self, space: SpaceId, enabled: bool) -> Result<()> {
        self.conn
            .execute(
                "UPDATE spaces SET tickets_enabled = ?1 WHERE id = ?2",
                params![enabled, space.0],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn set_ticket_prefix(&mut self, space: SpaceId, prefix: &str) -> Result<()> {
        self.conn
            .execute(
                "UPDATE spaces SET ticket_prefix = ?1 WHERE id = ?2",
                params![prefix, space.0],
            )
            .map_err(|e| map_constraint(e, "Another space already uses this prefix."))?;
        Ok(())
    }

    fn space_by_ticket_prefix(&mut self, prefix: &str) -> Result<Option<SpaceId>> {
        self.conn
            .query_row(
                "SELECT id FROM spaces WHERE ticket_prefix = ?1",
                [prefix],
                |r| Ok(SpaceId(r.get(0)?)),
            )
            .optional()
            .map_err(storage_err)
    }

    fn take_ticket_number(&mut self, space: SpaceId) -> Result<i64> {
        self.conn
            .query_row(
                "UPDATE spaces SET next_ticket = next_ticket + 1 WHERE id = ?1
                 RETURNING next_ticket - 1",
                [space.0],
                |r| r.get(0),
            )
            .map_err(storage_err)
    }

    fn ticket_statuses(&mut self, space: SpaceId) -> Result<Vec<TicketStatus>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, space_id, name, category, position FROM ticket_statuses
                 WHERE space_id = ?1 ORDER BY position, id",
            )
            .map_err(storage_err)?;
        let rows = stmt.query_map([space.0], status_row).map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn add_ticket_status(
        &mut self,
        space: SpaceId,
        name: &str,
        category: StatusCategory,
        position: i64,
    ) -> Result<i64> {
        self.conn
            .execute(
                "INSERT INTO ticket_statuses (space_id, name, category, position)
                 VALUES (?1, ?2, ?3, ?4)",
                params![space.0, name, category.as_str(), position],
            )
            .map_err(|e| map_constraint(e, STATUS_TAKEN))?;
        Ok(self.conn.last_insert_rowid())
    }

    fn update_ticket_status(
        &mut self,
        id: i64,
        name: &str,
        category: StatusCategory,
    ) -> Result<()> {
        self.conn
            .execute(
                "UPDATE ticket_statuses SET name = ?1, category = ?2 WHERE id = ?3",
                params![name, category.as_str(), id],
            )
            .map_err(|e| map_constraint(e, STATUS_TAKEN))?;
        Ok(())
    }

    fn set_ticket_status_order(&mut self, ids: &[i64]) -> Result<()> {
        for (position, id) in ids.iter().enumerate() {
            self.conn
                .execute(
                    "UPDATE ticket_statuses SET position = ?1 WHERE id = ?2",
                    params![position as i64, id],
                )
                .map_err(storage_err)?;
        }
        Ok(())
    }

    fn delete_ticket_status(&mut self, id: i64, fallback: i64) -> Result<()> {
        self.conn
            .execute(
                "UPDATE tickets SET status_id = ?1 WHERE status_id = ?2",
                params![fallback, id],
            )
            .map_err(storage_err)?;
        self.conn
            .execute("DELETE FROM ticket_statuses WHERE id = ?1", [id])
            .map_err(storage_err)?;
        Ok(())
    }

    fn tickets_in_status(&mut self, status: i64) -> Result<Vec<PageId>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT t.page_id FROM tickets t
                 JOIN pages p ON p.id = t.page_id AND p.deleted_at IS NULL
                 WHERE t.status_id = ?1 ORDER BY t.rank, t.page_id",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([status], |r| Ok(PageId(r.get(0)?)))
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn ticket(&mut self, page: PageId) -> Result<Option<TicketRow>> {
        self.conn
            .query_row(
                &format!(
                    "SELECT {TICKET_COLS} FROM tickets t
                     JOIN pages p ON p.id = t.page_id AND p.deleted_at IS NULL
                     WHERE t.page_id = ?1"
                ),
                [page.0],
                ticket_row,
            )
            .optional()
            .map_err(storage_err)
    }

    fn ticket_by_number(&mut self, space: SpaceId, number: i64) -> Result<Option<TicketRow>> {
        self.conn
            .query_row(
                &format!(
                    "SELECT {TICKET_COLS} FROM tickets t
                     JOIN pages p ON p.id = t.page_id AND p.deleted_at IS NULL
                     WHERE t.space_id = ?1 AND t.number = ?2"
                ),
                params![space.0, number],
                ticket_row,
            )
            .optional()
            .map_err(storage_err)
    }

    fn ticket_by_key(&mut self, prefix: &str, number: i64) -> Result<Option<TicketRow>> {
        self.conn
            .query_row(
                &format!(
                    "SELECT {TICKET_COLS} FROM tickets t
                     JOIN spaces s ON s.id = t.space_id AND s.deleted_at IS NULL
                     JOIN pages p ON p.id = t.page_id AND p.deleted_at IS NULL
                     WHERE s.ticket_prefix = ?1 AND t.number = ?2"
                ),
                params![prefix, number],
                ticket_row,
            )
            .optional()
            .map_err(storage_err)
    }

    fn ticket_external_keys(&mut self, space: SpaceId) -> Result<Vec<ExternalKey>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT t.external_key, t.number, t.type, p.deleted_at IS NULL FROM tickets t
                 JOIN pages p ON p.id = t.page_id
                 WHERE t.space_id = ?1 AND t.external_key IS NOT NULL",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([space.0], |r| {
                let kind: String = r.get(2)?;
                Ok(ExternalKey {
                    key: r.get(0)?,
                    number: r.get(1)?,
                    kind: TicketType::parse(&kind).ok_or_else(|| bad_value(2))?,
                    live: r.get(3)?,
                })
            })
            .map_err(storage_err)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(storage_err)
    }

    fn insert_ticket(&mut self, t: &TicketRow) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO tickets (page_id, space_id, number, type, status_id, assignee_id,
                    priority, due, points, sprint_id, epic_id, rank, resolved_at, external_key)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    t.page_id.0,
                    t.space_id.0,
                    t.number,
                    t.kind.as_str(),
                    t.status_id,
                    t.assignee_id.map(|u| u.0),
                    t.priority.as_str(),
                    t.due,
                    t.points,
                    t.sprint_id,
                    t.epic_id.map(|p| p.0),
                    t.rank,
                    t.resolved_at,
                    t.external_key,
                ],
            )
            .map_err(|e| map_constraint(e, "That ticket number is already used."))?;
        Ok(())
    }

    fn save_ticket(&mut self, t: &TicketRow) -> Result<()> {
        self.conn
            .execute(
                "UPDATE tickets SET type = ?1, status_id = ?2, assignee_id = ?3, priority = ?4,
                    due = ?5, points = ?6, sprint_id = ?7, epic_id = ?8, rank = ?9, resolved_at = ?10
                 WHERE page_id = ?11",
                params![
                    t.kind.as_str(),
                    t.status_id,
                    t.assignee_id.map(|u| u.0),
                    t.priority.as_str(),
                    t.due,
                    t.points,
                    t.sprint_id,
                    t.epic_id.map(|p| p.0),
                    t.rank,
                    t.resolved_at,
                    t.page_id.0,
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn bottom_rank(&mut self, space: SpaceId, status: i64) -> Result<f64> {
        self.conn
            .query_row(
                "SELECT COALESCE(MAX(rank), 0) + 1024 FROM tickets
                 WHERE space_id = ?1 AND status_id = ?2",
                params![space.0, status],
                |r| r.get(0),
            )
            .map_err(storage_err)
    }

    fn neighbour_rank(
        &mut self,
        space: SpaceId,
        status: i64,
        rank: f64,
        below: bool,
        except: PageId,
    ) -> Result<Option<f64>> {
        let sql = if below {
            "SELECT MIN(rank) FROM tickets WHERE space_id = ?1 AND status_id = ?2
               AND rank > ?3 AND page_id != ?4"
        } else {
            "SELECT MAX(rank) FROM tickets WHERE space_id = ?1 AND status_id = ?2
               AND rank < ?3 AND page_id != ?4"
        };
        self.conn
            .query_row(sql, params![space.0, status, rank, except.0], |r| r.get(0))
            .map_err(storage_err)
    }

    fn renumber_column(&mut self, space: SpaceId, status: i64) -> Result<()> {
        self.conn
            .execute(
                "WITH r AS (
                   SELECT page_id, ROW_NUMBER() OVER (ORDER BY rank, page_id) AS n
                   FROM tickets WHERE space_id = ?1 AND status_id = ?2)
                 UPDATE tickets SET rank = 1024.0 * (SELECT n FROM r WHERE r.page_id = tickets.page_id)
                 WHERE page_id IN (SELECT page_id FROM r)",
                params![space.0, status],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn ticket_labels(&mut self, page: PageId) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT label FROM ticket_labels WHERE page_id = ?1 ORDER BY label")
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([page.0], |r| r.get(0))
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn set_ticket_labels(&mut self, page: PageId, labels: &[String]) -> Result<()> {
        self.conn
            .execute("DELETE FROM ticket_labels WHERE page_id = ?1", [page.0])
            .map_err(storage_err)?;
        for l in labels {
            self.conn
                .execute(
                    "INSERT OR IGNORE INTO ticket_labels (page_id, label) VALUES (?1, ?2)",
                    params![page.0, l],
                )
                .map_err(storage_err)?;
        }
        Ok(())
    }

    fn add_ticket_event(&mut self, e: &NewTicketEvent) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO ticket_events (page_id, at, actor_id, actor_via, field, old, new)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    e.page_id.0,
                    e.at,
                    e.actor_id.map(|u| u.0),
                    e.actor_via,
                    e.field,
                    e.old,
                    e.new
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn ticket_events(&mut self, page: PageId) -> Result<Vec<TicketEvent>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT e.id, e.at, u.username, u.display_name, e.actor_via, e.field, e.old, e.new
                 FROM ticket_events e LEFT JOIN users u ON u.id = e.actor_id
                 WHERE e.page_id = ?1 ORDER BY e.at, e.id",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([page.0], |r| {
                Ok(TicketEvent {
                    id: r.get(0)?,
                    at: r.get(1)?,
                    actor_username: r.get(2)?,
                    actor_display_name: r.get(3)?,
                    actor_via: r.get(4)?,
                    field: r.get(5)?,
                    old: r.get(6)?,
                    new: r.get(7)?,
                })
            })
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn ticket_summaries(&mut self, ids: &[PageId]) -> Result<Vec<TicketSummary>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let list = serde_json::to_string(&ids.iter().map(|p| p.0).collect::<Vec<_>>())
            .map_err(|e| Error::Storage(Box::new(e)))?;
        let mut stmt = self
            .conn
            .prepare(&format!(
                "{} WHERE t.page_id IN (SELECT value FROM json_each(?1))",
                summary_select(false)
            ))
            .map_err(storage_err)?;
        let mut rows: Vec<TicketSummary> = stmt
            .query_map([list], summary_row)
            .map_err(storage_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(storage_err)?;
        self.fill_labels(&mut rows)?;
        Ok(rows)
    }

    fn list_tickets(&mut self, q: &TicketQuery) -> Result<Vec<TicketSummary>> {
        if q.space_ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut params: Vec<Value> = Vec::new();
        let by_status = q.space_ids.len() == 1 && q.sort == TicketSort::Rank;
        let mut sql = format!("{} WHERE t.space_id IN (", summary_select(by_status));
        sql.push_str(&in_list(
            &mut params,
            q.space_ids.iter().map(|s| Value::from(s.0)),
        ));
        sql.push(')');
        if by_status {
            sql.push_str(" AND st.space_id = ?");
            params.push(q.space_ids[0].0.into());
        }
        if !q.status_ids.is_empty() {
            sql.push_str(" AND t.status_id IN (");
            sql.push_str(&in_list(
                &mut params,
                q.status_ids.iter().map(|s| Value::from(*s)),
            ));
            sql.push(')');
        }
        match q.category {
            Some(CategoryFilter::Only(c)) => {
                sql.push_str(" AND st.category = ?");
                params.push(c.as_str().to_string().into());
            }
            Some(CategoryFilter::Open) => sql.push_str(" AND st.category != 'done'"),
            None => {}
        }
        match q.assignee {
            Some(None) => sql.push_str(" AND t.assignee_id IS NULL"),
            Some(Some(u)) => {
                sql.push_str(" AND t.assignee_id = ?");
                params.push(u.0.into());
            }
            None => {}
        }
        if !q.types.is_empty() {
            sql.push_str(" AND t.type IN (");
            sql.push_str(&in_list(
                &mut params,
                q.types.iter().map(|t| Value::from(t.as_str().to_string())),
            ));
            sql.push(')');
        }
        if let Some(label) = &q.label {
            sql.push_str(
                " AND EXISTS (SELECT 1 FROM ticket_labels l WHERE l.page_id = t.page_id AND l.label = ?)",
            );
            params.push(label.clone().into());
        }
        if !q.priorities.is_empty() {
            sql.push_str(" AND t.priority IN (");
            sql.push_str(&in_list(
                &mut params,
                q.priorities
                    .iter()
                    .map(|p| Value::from(p.as_str().to_string())),
            ));
            sql.push(')');
        }
        match q.sprint {
            Some(SprintFilter::Id(id)) => {
                sql.push_str(" AND t.sprint_id = ?");
                params.push(id.into());
            }
            Some(SprintFilter::Active) => {
                sql.push_str(" AND t.sprint_id IN (SELECT id FROM sprints WHERE state = 'active')")
            }
            Some(SprintFilter::Backlog) => {
                sql.push_str(" AND t.sprint_id IS NULL AND st.category != 'done'")
            }
            None => {}
        }
        for (field, value) in &q.fields {
            sql.push_str(
                " AND EXISTS (SELECT 1 FROM ticket_field_values v
                   WHERE v.page_id = t.page_id AND v.field_id = ? AND v.value = ?)",
            );
            params.push((*field).into());
            params.push(value.clone().into());
        }
        match q.epic {
            Some(EpicFilter::Id(epic)) => {
                sql.push_str(" AND t.epic_id = ?");
                params.push(epic.0.into());
            }
            Some(EpicFilter::None) => sql.push_str(" AND t.epic_id IS NULL"),
            None => {}
        }
        if let Some(parent) = q.parent {
            sql.push_str(" AND p.parent_id = ?");
            params.push(parent.0.into());
        }
        if let Some(text) = &q.text {
            sql.push_str(" AND p.title LIKE ? ESCAPE '\\'");
            params.push(like_pattern(text).into());
        }
        let dir = if q.descending { "DESC" } else { "ASC" };
        let order = match q.sort {
            // One space: its key is the same on every row, so it is left out of the order. The
            // `st.id` term (the same as `t.status_id`) is what lets SQLite read `tickets_board`
            // in rank order instead of sorting the first column; do not drop it.
            TicketSort::Rank if by_status => {
                format!("st.position {dir}, st.id {dir}, t.rank {dir}")
            }
            TicketSort::Rank => format!("s.key {dir}, st.position {dir}, t.rank {dir}"),
            TicketSort::Key => format!("s.key {dir}, t.number {dir}"),
            TicketSort::Updated => format!("p.updated_at {dir}"),
            TicketSort::Priority => format!(
                "CASE t.priority WHEN 'lowest' THEN 0 WHEN 'low' THEN 1 WHEN 'medium' THEN 2
                   WHEN 'high' THEN 3 ELSE 4 END {dir}"
            ),
            TicketSort::Due => format!("t.due IS NULL, t.due {dir}"),
            TicketSort::Points => format!("t.points IS NULL, t.points {dir}"),
        };
        sql.push_str(&format!(" ORDER BY {order}, t.page_id LIMIT ? OFFSET ?"));
        params.push(i64::from(q.limit).into());
        params.push(i64::from(q.offset).into());
        let mut stmt = self.conn.prepare(&sql).map_err(storage_err)?;
        let mut rows: Vec<TicketSummary> = stmt
            .query_map(rusqlite::params_from_iter(params), summary_row)
            .map_err(storage_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(storage_err)?;
        self.fill_labels(&mut rows)?;
        self.fill_list_extras(&mut rows)?;
        Ok(rows)
    }

    fn sprints(&mut self, space: SpaceId) -> Result<Vec<Sprint>> {
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT {SPRINT_COLS} FROM sprints WHERE space_id = ?1 ORDER BY id"
            ))
            .map_err(storage_err)?;
        let rows = stmt.query_map([space.0], sprint_row).map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn sprint(&mut self, id: i64) -> Result<Option<Sprint>> {
        self.conn
            .query_row(
                &format!("SELECT {SPRINT_COLS} FROM sprints WHERE id = ?1"),
                [id],
                sprint_row,
            )
            .optional()
            .map_err(storage_err)
    }

    fn add_sprint(
        &mut self,
        space: SpaceId,
        name: &str,
        goal: &str,
        starts_on: Option<&str>,
        ends_on: Option<&str>,
    ) -> Result<i64> {
        self.conn
            .execute(
                "INSERT INTO sprints (space_id, name, goal, starts_on, ends_on)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![space.0, name, goal, starts_on, ends_on],
            )
            .map_err(storage_err)?;
        Ok(self.conn.last_insert_rowid())
    }

    fn save_sprint(&mut self, s: &Sprint) -> Result<()> {
        self.conn
            .execute(
                "UPDATE sprints SET name = ?1, goal = ?2, starts_on = ?3, ends_on = ?4,
                    state = ?5, closed_at = ?6 WHERE id = ?7",
                params![
                    s.name,
                    s.goal,
                    s.starts_on,
                    s.ends_on,
                    s.state.as_str(),
                    s.closed_at,
                    s.id
                ],
            )
            .map_err(|e| map_constraint(e, "Close the active sprint before starting another."))?;
        Ok(())
    }

    fn sprint_totals(&mut self, space: SpaceId) -> Result<Vec<(i64, SprintTotals)>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT t.sprint_id, COUNT(*), COALESCE(SUM(st.category = 'done'), 0),
                    COALESCE(SUM(t.points), 0.0),
                    COALESCE(SUM(CASE WHEN st.category = 'done' THEN t.points END), 0.0)
                 FROM tickets t
                 JOIN pages p ON p.id = t.page_id AND p.deleted_at IS NULL
                 JOIN ticket_statuses st ON st.id = t.status_id
                 WHERE t.space_id = ?1 AND t.sprint_id IS NOT NULL
                 GROUP BY t.sprint_id",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([space.0], |r| {
                Ok((
                    r.get(0)?,
                    SprintTotals {
                        tickets: r.get(1)?,
                        done_tickets: r.get(2)?,
                        points: r.get(3)?,
                        done_points: r.get(4)?,
                    },
                ))
            })
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn sprint_ticket_ids(&mut self, sprint: i64) -> Result<Vec<PageId>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT t.page_id FROM tickets t
                 JOIN pages p ON p.id = t.page_id AND p.deleted_at IS NULL
                 WHERE t.sprint_id = ?1 ORDER BY t.number",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([sprint], |r| Ok(PageId(r.get(0)?)))
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn burndown_tickets(&mut self, space: SpaceId, sprint: &Sprint) -> Result<Vec<BurnTicket>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT t.page_id, p.created_at, t.points, st.name, sp.name
                 FROM tickets t
                 JOIN pages p ON p.id = t.page_id AND p.deleted_at IS NULL
                 JOIN ticket_statuses st ON st.id = t.status_id
                 LEFT JOIN sprints sp ON sp.id = t.sprint_id
                 WHERE t.space_id = ?1 AND (t.sprint_id = ?2 OR EXISTS (
                     SELECT 1 FROM ticket_events e WHERE e.page_id = t.page_id
                       AND e.field = 'sprint' AND (e.old = ?3 OR e.new = ?3)))
                 ORDER BY t.number",
            )
            .map_err(storage_err)?;
        let mut found: Vec<(i64, BurnTicket)> = stmt
            .query_map(params![space.0, sprint.id, sprint.name], |r| {
                Ok((
                    r.get(0)?,
                    BurnTicket {
                        created_at: r.get(1)?,
                        points: r.get(2)?,
                        status: r.get(3)?,
                        sprint: r.get(4)?,
                        events: Vec::new(),
                    },
                ))
            })
            .map_err(storage_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(storage_err)?;
        if found.is_empty() {
            return Ok(Vec::new());
        }
        let list = serde_json::to_string(&found.iter().map(|(p, _)| *p).collect::<Vec<_>>())
            .map_err(|e| Error::Storage(Box::new(e)))?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT page_id, at, field, old, new FROM ticket_events
                 WHERE field IN ('points', 'status', 'sprint')
                   AND page_id IN (SELECT value FROM json_each(?1)) ORDER BY at, id",
            )
            .map_err(storage_err)?;
        let events = stmt
            .query_map([list], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    BurnEvent {
                        at: r.get(1)?,
                        field: r.get(2)?,
                        old: r.get(3)?,
                        new: r.get(4)?,
                    },
                ))
            })
            .map_err(storage_err)?;
        for e in events {
            let (page, e) = e.map_err(storage_err)?;
            if let Some((_, t)) = found.iter_mut().find(|(p, _)| *p == page) {
                t.events.push(e);
            }
        }
        Ok(found.into_iter().map(|(_, t)| t).collect())
    }

    fn flow_tickets(&mut self, space: SpaceId) -> Result<Vec<FlowTicket>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT t.page_id, p.created_at, st.name
                 FROM tickets t
                 JOIN pages p ON p.id = t.page_id AND p.deleted_at IS NULL
                 JOIN ticket_statuses st ON st.id = t.status_id
                 WHERE t.space_id = ?1 ORDER BY t.number",
            )
            .map_err(storage_err)?;
        let mut found: Vec<(i64, FlowTicket)> = stmt
            .query_map([space.0], |r| {
                Ok((
                    r.get(0)?,
                    FlowTicket {
                        created_at: r.get(1)?,
                        status: r.get(2)?,
                        events: Vec::new(),
                    },
                ))
            })
            .map_err(storage_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(storage_err)?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT e.page_id, e.at, e.old, e.new FROM ticket_events e
                 JOIN tickets t ON t.page_id = e.page_id
                 JOIN pages p ON p.id = t.page_id AND p.deleted_at IS NULL
                 WHERE t.space_id = ?1 AND e.field = 'status' ORDER BY e.at, e.id",
            )
            .map_err(storage_err)?;
        let index: std::collections::HashMap<i64, usize> = found
            .iter()
            .enumerate()
            .map(|(i, (page, _))| (*page, i))
            .collect();
        let events = stmt
            .query_map([space.0], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    BurnEvent {
                        at: r.get(1)?,
                        field: "status".into(),
                        old: r.get(2)?,
                        new: r.get(3)?,
                    },
                ))
            })
            .map_err(storage_err)?;
        for e in events {
            let (page, e) = e.map_err(storage_err)?;
            if let Some(i) = index.get(&page) {
                found[*i].1.events.push(e);
            }
        }
        Ok(found.into_iter().map(|(_, t)| t).collect())
    }

    fn rename_ticket_event_values(
        &mut self,
        space: SpaceId,
        field: &str,
        old: &str,
        new: &str,
    ) -> Result<()> {
        self.conn
            .execute(
                "UPDATE ticket_events SET
                    old = CASE WHEN old = ?3 THEN ?4 ELSE old END,
                    new = CASE WHEN new = ?3 THEN ?4 ELSE new END
                 WHERE field = ?2 AND (old = ?3 OR new = ?3)
                   AND page_id IN (SELECT page_id FROM tickets WHERE space_id = ?1)",
                params![space.0, field, old, new],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn ticket_fields(&mut self, space: SpaceId) -> Result<Vec<TicketField>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, space_id, name, kind, options, position FROM ticket_fields
                 WHERE space_id = ?1 ORDER BY position, id",
            )
            .map_err(storage_err)?;
        let rows = stmt.query_map([space.0], field_row).map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn add_ticket_field(
        &mut self,
        space: SpaceId,
        name: &str,
        kind: FieldKind,
        options: &[String],
        position: i64,
    ) -> Result<i64> {
        self.conn
            .execute(
                "INSERT INTO ticket_fields (space_id, name, kind, options, position)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    space.0,
                    name,
                    kind.as_str(),
                    options_json(options)?,
                    position
                ],
            )
            .map_err(storage_err)?;
        Ok(self.conn.last_insert_rowid())
    }

    fn update_ticket_field(&mut self, id: i64, name: &str, options: &[String]) -> Result<()> {
        self.conn
            .execute(
                "UPDATE ticket_fields SET name = ?1, options = ?2 WHERE id = ?3",
                params![name, options_json(options)?, id],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn set_ticket_field_order(&mut self, ids: &[i64]) -> Result<()> {
        for (position, id) in ids.iter().enumerate() {
            self.conn
                .execute(
                    "UPDATE ticket_fields SET position = ?1 WHERE id = ?2",
                    params![position as i64, id],
                )
                .map_err(storage_err)?;
        }
        Ok(())
    }

    fn delete_ticket_field(&mut self, id: i64) -> Result<i64> {
        let removed = self
            .conn
            .execute("DELETE FROM ticket_field_values WHERE field_id = ?1", [id])
            .map_err(storage_err)?;
        self.conn
            .execute("DELETE FROM ticket_fields WHERE id = ?1", [id])
            .map_err(storage_err)?;
        Ok(removed as i64)
    }

    fn ticket_field_values(&mut self, page: PageId) -> Result<Vec<(i64, String)>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT v.field_id, v.value FROM ticket_field_values v
                 JOIN ticket_fields f ON f.id = v.field_id
                 WHERE v.page_id = ?1 ORDER BY f.position, f.id",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([page.0], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn set_ticket_field_value(
        &mut self,
        page: PageId,
        field: i64,
        value: Option<&str>,
    ) -> Result<()> {
        match value {
            Some(v) => self.conn.execute(
                "INSERT INTO ticket_field_values (page_id, field_id, value) VALUES (?1, ?2, ?3)
                 ON CONFLICT (page_id, field_id) DO UPDATE SET value = excluded.value",
                params![page.0, field, v],
            ),
            None => self.conn.execute(
                "DELETE FROM ticket_field_values WHERE page_id = ?1 AND field_id = ?2",
                params![page.0, field],
            ),
        }
        .map_err(storage_err)?;
        Ok(())
    }

    fn field_used_values(&mut self, field: i64) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT value FROM ticket_field_values WHERE field_id = ?1")
            .map_err(storage_err)?;
        let rows = stmt.query_map([field], |r| r.get(0)).map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn subtask_ids(&mut self, parent: PageId) -> Result<Vec<PageId>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT t.page_id FROM tickets t
                 JOIN pages p ON p.id = t.page_id AND p.deleted_at IS NULL
                 WHERE p.parent_id = ?1 ORDER BY t.number",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([parent.0], |r| Ok(PageId(r.get(0)?)))
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn ticket_has_dependents(&mut self, page: PageId) -> Result<bool> {
        self.conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM tickets t
                   JOIN pages p ON p.id = t.page_id AND p.deleted_at IS NULL
                   WHERE t.epic_id = ?1 OR p.parent_id = ?1)",
                [page.0],
                |r| r.get(0),
            )
            .map_err(storage_err)
    }

    fn set_page_parent(&mut self, page: PageId, parent: Option<PageId>) -> Result<()> {
        self.conn
            .execute(
                "UPDATE pages SET parent_id = ?1 WHERE id = ?2",
                params![parent.map(|p| p.0), page.0],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn ticket_links(&mut self, page: PageId) -> Result<Vec<TicketLinkRow>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT l.id, l.from_ticket, l.to_ticket, l.kind, l.created_at FROM ticket_links l
                 JOIN pages p ON p.deleted_at IS NULL
                   AND p.id = CASE WHEN l.from_ticket = ?1 THEN l.to_ticket ELSE l.from_ticket END
                 WHERE l.from_ticket = ?1 OR l.to_ticket = ?1 ORDER BY l.id",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([page.0], |r| {
                Ok(TicketLinkRow {
                    id: r.get(0)?,
                    from: PageId(r.get(1)?),
                    to: PageId(r.get(2)?),
                    kind: LinkKind::parse(&r.get::<_, String>(3)?).ok_or_else(|| bad_value(3))?,
                    created_at: r.get(4)?,
                })
            })
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn has_ticket_link(&mut self, from: PageId, to: PageId, kind: LinkKind) -> Result<bool> {
        self.conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM ticket_links
                   WHERE from_ticket = ?1 AND to_ticket = ?2 AND kind = ?3)",
                params![from.0, to.0, kind.as_str()],
                |r| r.get(0),
            )
            .map_err(storage_err)
    }

    fn add_ticket_link(
        &mut self,
        from: PageId,
        to: PageId,
        kind: LinkKind,
        by: UserId,
        now: i64,
    ) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO ticket_links (from_ticket, to_ticket, kind, created_by, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![from.0, to.0, kind.as_str(), by.0, now],
            )
            .map_err(|e| map_constraint(e, "These tickets are already linked this way."))?;
        Ok(())
    }

    fn remove_ticket_link(&mut self, from: PageId, to: PageId, kind: LinkKind) -> Result<bool> {
        let n = self
            .conn
            .execute(
                "DELETE FROM ticket_links WHERE from_ticket = ?1 AND to_ticket = ?2 AND kind = ?3",
                params![from.0, to.0, kind.as_str()],
            )
            .map_err(storage_err)?;
        Ok(n > 0)
    }

    fn saved_filters(&mut self, user: UserId, space: SpaceId) -> Result<Vec<SavedFilter>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, query, created_at FROM saved_filters
                 WHERE user_id = ?1 AND space_id = ?2 ORDER BY name COLLATE NOCASE, id",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(params![user.0, space.0], filter_row)
            .map_err(storage_err)?;
        rows.map(|r| r.map_err(storage_err)).collect()
    }

    fn saved_filter(
        &mut self,
        user: UserId,
        space: SpaceId,
        id: i64,
    ) -> Result<Option<SavedFilter>> {
        self.conn
            .query_row(
                "SELECT id, name, query, created_at FROM saved_filters
                 WHERE id = ?1 AND user_id = ?2 AND space_id = ?3",
                params![id, user.0, space.0],
                filter_row,
            )
            .optional()
            .map_err(storage_err)
    }

    fn add_saved_filter(
        &mut self,
        user: UserId,
        space: SpaceId,
        name: &str,
        query: &str,
        now: i64,
    ) -> Result<i64> {
        self.conn
            .execute(
                "INSERT INTO saved_filters (user_id, space_id, name, query, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![user.0, space.0, name, query, now],
            )
            .map_err(|e| map_constraint(e, FILTER_NAME_TAKEN))?;
        Ok(self.conn.last_insert_rowid())
    }

    fn rename_saved_filter(&mut self, id: i64, name: &str) -> Result<()> {
        self.conn
            .execute(
                "UPDATE saved_filters SET name = ?1 WHERE id = ?2",
                params![name, id],
            )
            .map_err(|e| map_constraint(e, FILTER_NAME_TAKEN))?;
        Ok(())
    }

    fn delete_saved_filter(&mut self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM saved_filters WHERE id = ?1", [id])
            .map_err(storage_err)?;
        Ok(())
    }
}
