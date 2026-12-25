//! Tickets (SPEC section 17): a ticket is a page with work fields. The page (title, text,
//! comments, history) goes through `domain::pages`; this module adds the space settings, the
//! statuses and the fields, and writes one `ticket_events` row per changed field. Sync and I/O
//! free: the caller passes `now`. Permission checks live here (`get_space` then `require_role`),
//! so the JSON API and the MCP tools share them.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use crate::domain::auth::Client;
use crate::domain::notify::{self, Event};
use crate::domain::pages::{self, PageView};
use crate::domain::spaces::{self, Role};
use crate::domain::{Error, PageId, Result, SpaceId, UserId};
use crate::store::{
    CategoryFilter, EpicFilter, NewAuditEvent, NewTicketEvent, PageKind, Priority, Space,
    SpaceView, Sprint, SprintFilter, StatusCategory, TicketEvent, TicketField, TicketQuery,
    TicketRow, TicketSettings, TicketSort, TicketStatus, TicketSummary, TicketType, Tx, User,
};

pub const STATUS_NAME_MAX_CHARS: usize = 40;
pub const LABEL_MAX_CHARS: usize = 40;
pub const LABELS_MAX: usize = 20;
pub const LIST_DEFAULT_LIMIT: u32 = 50;
pub const LIST_MAX_LIMIT: u32 = 200;
const POINTS_MAX: f64 = 100_000.0;
const CURSOR_PREFIX: &str = "t1_";
const BAD_CURSOR: &str = "Invalid cursor.";
const OFF: &str = "Tickets are turned off in this space.";

/// The statuses a space starts with (SPEC section 17.1).
pub const DEFAULT_STATUSES: [(&str, StatusCategory); 4] = [
    ("To do", StatusCategory::Todo),
    ("In progress", StatusCategory::InProgress),
    ("In review", StatusCategory::InProgress),
    ("Done", StatusCategory::Done),
];

/// `[A-Z][A-Z0-9]{1,9}`; lower case is accepted and made upper case.
pub fn normalise_prefix(raw: &str) -> Result<String> {
    let p = raw.trim().to_ascii_uppercase();
    let ok = (2..=10).contains(&p.len())
        && p.starts_with(|c: char| c.is_ascii_uppercase())
        && p.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    if ok {
        Ok(p)
    } else {
        Err(Error::Invalid(
            "The prefix is 2 to 10 capital letters and digits, starting with a letter.",
        ))
    }
}

/// The space key in capitals without dashes, kept whole when it has at most 4 characters and cut
/// to its first 3 otherwise (`eng` is `ENG`, `engineering` is `ENG`), made valid and unique (a
/// second space whose key gives `ENG` too gets `ENG2`).
fn default_prefix(tx: &mut dyn Tx, space_key: &str) -> Result<String> {
    let all: Vec<char> = space_key
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let keep = if all.len() <= 4 { all.len() } else { 3 };
    let mut base: String = all.into_iter().take(keep).collect();
    if !base.starts_with(|c: char| c.is_ascii_uppercase()) {
        base.insert(0, 'S');
        base.truncate(10);
    }
    while base.len() < 2 {
        base.push('X');
    }
    let mut candidate = base.clone();
    let mut n = 2;
    while tx.space_by_ticket_prefix(&candidate)?.is_some() {
        let suffix = n.to_string();
        candidate = format!("{}{suffix}", &base[..base.len().min(10 - suffix.len())]);
        n += 1;
    }
    Ok(candidate)
}

#[allow(clippy::too_many_arguments)]
fn audit(
    tx: &mut dyn Tx,
    actor: &User,
    client: &Client,
    now: i64,
    space: SpaceId,
    action: &str,
    target: (&str, Option<i64>),
    detail: Value,
) -> Result<()> {
    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
        space_id: Some(space),
        action: action.into(),
        target_type: Some(target.0.into()),
        target_id: target.1,
        detail: detail.to_string(),
        ip: client.ip.clone(),
    })
}

// ---- settings -------------------------------------------------------------------------------

/// Viewers and above.
pub fn settings(tx: &mut dyn Tx, actor: &User, key: &str) -> Result<TicketSettings> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    tx.ticket_settings(view.space.id)
}

/// Space admins only. Turning tickets on creates the default statuses and a prefix from the
/// space key when the space has none. The prefix can change only while the space has never had a
/// ticket. Audited as `tickets.enabled` and `tickets.prefix_set`.
pub fn set_settings(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    enabled: Option<bool>,
    prefix: Option<&str>,
    client: &Client,
    now: i64,
) -> Result<TicketSettings> {
    let view = spaces::require_role(tx, actor, key, Role::Admin)?;
    let space = view.space;
    let mut current = tx.ticket_settings(space.id)?;
    if let Some(raw) = prefix {
        let new = normalise_prefix(raw)?;
        if current.prefix.as_deref() != Some(new.as_str()) {
            if current.next_number > 1 {
                return Err(Error::Invalid(
                    "The prefix cannot change once the space has a ticket.",
                ));
            }
            tx.set_ticket_prefix(space.id, &new)?;
            audit(
                tx,
                actor,
                client,
                now,
                space.id,
                "tickets.prefix_set",
                ("space", Some(space.id.0)),
                json!({ "before": current.prefix, "after": new }),
            )?;
            current.prefix = Some(new);
        }
    }
    if let Some(on) = enabled
        && on != current.enabled
    {
        if on {
            if current.prefix.is_none() {
                let p = default_prefix(tx, &space.key)?;
                tx.set_ticket_prefix(space.id, &p)?;
                audit(
                    tx,
                    actor,
                    client,
                    now,
                    space.id,
                    "tickets.prefix_set",
                    ("space", Some(space.id.0)),
                    json!({ "before": null, "after": p }),
                )?;
            }
            if tx.ticket_statuses(space.id)?.is_empty() {
                for (position, (name, category)) in DEFAULT_STATUSES.into_iter().enumerate() {
                    tx.add_ticket_status(space.id, name, category, position as i64)?;
                }
            }
        }
        tx.set_tickets_enabled(space.id, on)?;
        audit(
            tx,
            actor,
            client,
            now,
            space.id,
            "tickets.enabled",
            ("space", Some(space.id.0)),
            json!({ "enabled": on }),
        )?;
    }
    tx.ticket_settings(space.id)
}

// ---- statuses -------------------------------------------------------------------------------

/// Viewers and above, by position.
pub fn list_statuses(tx: &mut dyn Tx, actor: &User, key: &str) -> Result<Vec<TicketStatus>> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    tx.ticket_statuses(view.space.id)
}

fn check_status_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("Enter a name for the status."));
    }
    if name.chars().count() > STATUS_NAME_MAX_CHARS {
        return Err(Error::Invalid("The name can be at most 40 characters."));
    }
    Ok(name)
}

fn status_in(statuses: &[TicketStatus], id: i64) -> Result<&TicketStatus> {
    statuses.iter().find(|s| s.id == id).ok_or(Error::NotFound)
}

/// A space keeps at least one To do and one Done status once `after` is applied.
fn check_flow(after: &[&TicketStatus]) -> Result<()> {
    for (category, message) in [
        (
            StatusCategory::Todo,
            "A space needs at least one To do status.",
        ),
        (
            StatusCategory::Done,
            "A space needs at least one Done status.",
        ),
    ] {
        if !after.iter().any(|s| s.category == category) {
            return Err(Error::Invalid(message));
        }
    }
    Ok(())
}

/// Space admins only. The new status goes last.
pub fn create_status(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    name: &str,
    category: StatusCategory,
    client: &Client,
    now: i64,
) -> Result<TicketStatus> {
    let view = spaces::require_role(tx, actor, key, Role::Admin)?;
    let name = check_status_name(name)?;
    let statuses = tx.ticket_statuses(view.space.id)?;
    let position = statuses.iter().map(|s| s.position + 1).max().unwrap_or(0);
    let id = tx.add_ticket_status(view.space.id, name, category, position)?;
    audit(
        tx,
        actor,
        client,
        now,
        view.space.id,
        "ticket_status.created",
        ("ticket_status", Some(id)),
        json!({ "name": name, "category": category.as_str() }),
    )?;
    Ok(status_in(&tx.ticket_statuses(view.space.id)?, id)?.clone())
}

/// Space admins only. Moving a status into or out of Done sets or clears `resolved_at` on the
/// tickets in it.
#[allow(clippy::too_many_arguments)]
pub fn update_status(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: i64,
    name: Option<&str>,
    category: Option<StatusCategory>,
    client: &Client,
    now: i64,
) -> Result<TicketStatus> {
    let view = spaces::require_role(tx, actor, key, Role::Admin)?;
    let statuses = tx.ticket_statuses(view.space.id)?;
    let old = status_in(&statuses, id)?.clone();
    let name = match name {
        Some(n) => check_status_name(n)?.to_string(),
        None => old.name.clone(),
    };
    let category = category.unwrap_or(old.category);
    let mut renamed = old.clone();
    renamed.category = category;
    let after: Vec<&TicketStatus> = statuses
        .iter()
        .map(|s| if s.id == id { &renamed } else { s })
        .collect();
    check_flow(&after)?;
    if name == old.name && category == old.category {
        return Ok(old);
    }
    tx.update_ticket_status(id, &name, category)?;
    if name != old.name {
        tx.rename_ticket_event_values(view.space.id, "status", &old.name, &name)?;
    }
    let was_done = old.category == StatusCategory::Done;
    let is_done = category == StatusCategory::Done;
    if was_done != is_done {
        for page in tx.tickets_in_status(id)? {
            if let Some(mut row) = tx.ticket(page)? {
                row.resolved_at = is_done.then(|| row.resolved_at.unwrap_or(now));
                tx.save_ticket(&row)?;
            }
        }
    }
    audit(
        tx,
        actor,
        client,
        now,
        view.space.id,
        "ticket_status.updated",
        ("ticket_status", Some(id)),
        json!({
            "before": { "name": old.name, "category": old.category.as_str() },
            "after": { "name": name, "category": category.as_str() },
        }),
    )?;
    Ok(status_in(&tx.ticket_statuses(view.space.id)?, id)?.clone())
}

/// Space admins only. `ids` must list every status of the space once.
pub fn reorder_statuses(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    ids: &[i64],
    client: &Client,
    now: i64,
) -> Result<Vec<TicketStatus>> {
    let view = spaces::require_role(tx, actor, key, Role::Admin)?;
    let statuses = tx.ticket_statuses(view.space.id)?;
    let have: HashSet<i64> = statuses.iter().map(|s| s.id).collect();
    let want: HashSet<i64> = ids.iter().copied().collect();
    if ids.len() != statuses.len() || have != want {
        return Err(Error::Invalid(
            "List every status of the space exactly once.",
        ));
    }
    tx.set_ticket_status_order(ids)?;
    audit(
        tx,
        actor,
        client,
        now,
        view.space.id,
        "ticket_status.updated",
        ("ticket_status", None),
        json!({ "order": ids }),
    )?;
    tx.ticket_statuses(view.space.id)
}

/// Space admins only. A status with tickets needs `move_to`, another status of the space; the
/// tickets land at the bottom of its column. The space keeps a To do and a Done status.
pub fn delete_status(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: i64,
    move_to: Option<i64>,
    client: &Client,
    now: i64,
) -> Result<()> {
    let view = spaces::require_role(tx, actor, key, Role::Admin)?;
    let statuses = tx.ticket_statuses(view.space.id)?;
    let old = status_in(&statuses, id)?.clone();
    let rest: Vec<&TicketStatus> = statuses.iter().filter(|s| s.id != id).collect();
    check_flow(&rest)?;
    let live = tx.tickets_in_status(id)?;
    let target = match move_to {
        Some(t) if t == id => return Err(Error::Invalid("Choose another status to move to.")),
        Some(t) => Some(status_in(&statuses, t)?.clone()),
        None if live.is_empty() => None,
        None => {
            return Err(Error::Invalid(
                "Choose a status to move this status's tickets to.",
            ));
        }
    };
    // Tickets in the trash move too, so nothing points at a deleted status.
    let fallback = match &target {
        Some(t) => t.clone(),
        None => (*rest
            .iter()
            .find(|s| s.category == old.category)
            .or(rest.first())
            .ok_or(Error::Invalid("A space needs at least one status."))?)
        .clone(),
    };
    for page in live {
        if let Some(mut row) = tx.ticket(page)? {
            let mut changes = Vec::new();
            set_status(tx, &mut row, &old, &fallback, now, &mut changes)?;
            tx.save_ticket(&row)?;
            write_events(tx, actor, client, row.page_id, now, changes)?;
        }
    }
    tx.delete_ticket_status(id, fallback.id)?;
    audit(
        tx,
        actor,
        client,
        now,
        view.space.id,
        "ticket_status.deleted",
        ("ticket_status", Some(id)),
        json!({ "name": old.name, "moved_to": target.map(|t| t.name) }),
    )
}

struct Change {
    field: String,
    old: Option<String>,
    new: Option<String>,
}

fn write_events(
    tx: &mut dyn Tx,
    actor: &User,
    client: &Client,
    page: PageId,
    now: i64,
    changes: Vec<Change>,
) -> Result<()> {
    for c in changes {
        tx.add_ticket_event(&NewTicketEvent {
            page_id: page,
            at: now,
            actor_id: Some(actor.id),
            actor_via: client.via.clone(),
            field: c.field,
            old: c.old,
            new: c.new,
        })?;
    }
    Ok(())
}

/// Moves the card to the bottom of `to`, keeping `resolved_at` right, and records the change.
fn set_status(
    tx: &mut dyn Tx,
    row: &mut TicketRow,
    from: &TicketStatus,
    to: &TicketStatus,
    now: i64,
    changes: &mut Vec<Change>,
) -> Result<()> {
    row.status_id = to.id;
    row.rank = tx.bottom_rank(row.space_id, to.id)?;
    match (
        from.category == StatusCategory::Done,
        to.category == StatusCategory::Done,
    ) {
        (false, true) => row.resolved_at = Some(now),
        (true, false) => row.resolved_at = None,
        _ => {}
    }
    changes.push(Change {
        field: "status".into(),
        old: Some(from.name.clone()),
        new: Some(to.name.clone()),
    });
    Ok(())
}

// ---- field rules ----------------------------------------------------------------------------

/// A field that can stay, change or be cleared in a patch.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Patch<T> {
    #[default]
    Keep,
    Set(T),
    Clear,
}

/// A status by id (the JSON API) or by name (the MCP tools).
#[derive(Debug, Clone, PartialEq)]
pub enum StatusRef {
    Id(i64),
    Name(String),
}

pub const NO_SUCH_STATUS: &str = "There is no such status in this space.";
pub const NO_SUCH_PERSON: &str = "There is no such person.";
pub const NO_SUCH_SPRINT: &str = "There is no such sprint in this space.";

fn resolve_status<'a>(statuses: &'a [TicketStatus], r: &StatusRef) -> Result<&'a TicketStatus> {
    match r {
        StatusRef::Id(id) => statuses.iter().find(|s| s.id == *id),
        StatusRef::Name(n) => statuses
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(n.trim())),
    }
    .ok_or(Error::Invalid(NO_SUCH_STATUS))
}

/// `YYYY-MM-DD` and a real calendar day.
fn check_date(s: &str, bad: &'static str) -> Result<String> {
    let s = s.trim();
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return Err(Error::Invalid(bad));
    }
    let num = |from: usize, to: usize| -> Result<u32> {
        let part = &s[from..to];
        if part.bytes().all(|c| c.is_ascii_digit()) {
            part.parse().map_err(|_| Error::Invalid(bad))
        } else {
            Err(Error::Invalid(bad))
        }
    };
    let (y, m, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err(Error::Invalid(bad)),
    };
    if y == 0 || d == 0 || d > days {
        return Err(Error::Invalid(bad));
    }
    Ok(s.to_string())
}

fn check_due(s: &str) -> Result<String> {
    check_date(s, "The due date is a date like 2026-12-31.")
}

/// A non-negative number with at most one decimal.
fn check_points(p: f64) -> Result<f64> {
    let ok = p.is_finite()
        && (0.0..=POINTS_MAX).contains(&p)
        && ((p * 10.0).round() - p * 10.0).abs() < 1e-9;
    if ok {
        Ok(p)
    } else {
        Err(Error::Invalid(
            "Points are a number from 0 with at most one decimal.",
        ))
    }
}

/// Lower case, 1 to 40 characters, no spaces; duplicates dropped; sorted.
fn normalise_labels(labels: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for raw in labels {
        let l = raw.trim().to_lowercase();
        if l.is_empty() || l.chars().count() > LABEL_MAX_CHARS || l.contains(char::is_whitespace) {
            return Err(Error::Invalid(
                "A label is 1 to 40 characters without spaces.",
            ));
        }
        if !out.contains(&l) {
            out.push(l);
        }
    }
    if out.len() > LABELS_MAX {
        return Err(Error::Invalid("A ticket can have at most 20 labels."));
    }
    out.sort();
    Ok(out)
}

fn points_text(p: f64) -> String {
    format!("{p}")
}

/// An active user who can see the space. `me` is the actor.
fn resolve_assignee(tx: &mut dyn Tx, actor: &User, space: SpaceId, name: &str) -> Result<UserId> {
    let name = name.trim().to_lowercase();
    if name == "me" {
        return Ok(actor.id);
    }
    let targets = tx.space_mention_targets(space, std::slice::from_ref(&name))?;
    match targets.iter().find(|t| t.username == name) {
        Some(t) if t.can_see => Ok(t.user_id),
        Some(_) => Err(Error::Invalid("That person cannot see this space.")),
        None => Err(Error::Invalid(NO_SUCH_PERSON)),
    }
}

/// A ticket named by key in the same space.
fn resolve_ticket(tx: &mut dyn Tx, space: &Space, key: &str) -> Result<TicketRow> {
    const MISSING: &str = "There is no such ticket in this space.";
    let (prefix, number) = parse_key(key).ok_or(Error::Invalid(MISSING))?;
    if tx.ticket_settings(space.id)?.prefix.as_deref() != Some(prefix.as_str()) {
        return Err(Error::Invalid(MISSING));
    }
    tx.ticket_by_number(space.id, number)?
        .ok_or(Error::Invalid(MISSING))
}

fn key_of(tx: &mut dyn Tx, page: Option<PageId>) -> Result<Option<String>> {
    let Some(page) = page else { return Ok(None) };
    Ok(tx
        .ticket_summaries(&[page])?
        .first()
        .map(TicketSummary::key))
}

/// A page that is a ticket, for rows outside the ticket screens (search, recent changes; review2 n7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketRef {
    /// `ENG-42`.
    pub key: String,
    pub number: i64,
    pub kind: TicketType,
}

/// The tickets among `pages`, by page id; a page that is not a ticket is absent. Callers pass
/// pages the reader can already see.
pub fn ticket_refs(tx: &mut dyn Tx, pages: &[PageId]) -> Result<HashMap<PageId, TicketRef>> {
    Ok(tx
        .ticket_summaries(pages)?
        .into_iter()
        .map(|s| {
            let key = s.key();
            let (number, kind) = (s.number, s.kind);
            (s.page_id, TicketRef { key, number, kind })
        })
        .collect())
}

/// The ticket screen of a ticket: `/s/<space>/t/<number>`.
pub fn ticket_path(space_key: &str, number: i64) -> String {
    format!("/s/{space_key}/t/{number}")
}

// ---- reading --------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRef {
    pub username: String,
    pub display_name: String,
}

fn user_ref(tx: &mut dyn Tx, id: UserId) -> Result<Option<UserRef>> {
    Ok(tx.user(id)?.map(|u| UserRef {
        username: u.username,
        display_name: u.display_name,
    }))
}

/// A ticket as a reader sees it: the page and the work fields.
#[derive(Debug, Clone)]
pub struct TicketView {
    pub page: PageView,
    pub row: TicketRow,
    /// `ENG-42`.
    pub key: String,
    pub status: TicketStatus,
    pub assignee: Option<UserRef>,
    /// Whoever created the ticket.
    pub reporter: Option<UserRef>,
    pub labels: Vec<String>,
    pub epic: Option<TicketSummary>,
    pub parent: Option<TicketSummary>,
    pub subtasks: Vec<TicketSummary>,
    pub sprint: Option<Sprint>,
    /// Every custom field of the space with this ticket's value.
    pub fields: Vec<FieldValue>,
    /// Oldest first.
    pub events: Vec<TicketEvent>,
    /// Links to other tickets of the space, oldest first (SPEC 17.9).
    pub links: Vec<Link>,
}

fn view_of(tx: &mut dyn Tx, actor: &User, space_key: &str, row: TicketRow) -> Result<TicketView> {
    let page = pages::get_page(tx, actor, space_key, row.page_id)?;
    let prefix = tx.ticket_settings(row.space_id)?.prefix.unwrap_or_default();
    let statuses = tx.ticket_statuses(row.space_id)?;
    let status = status_in(&statuses, row.status_id)?.clone();
    let assignee = match row.assignee_id {
        Some(u) => user_ref(tx, u)?,
        None => None,
    };
    let reporter = user_ref(tx, page.page.created_by)?;
    let labels = tx.ticket_labels(row.page_id)?;
    let subtask_ids = tx.subtask_ids(row.page_id)?;
    let mut related: Vec<PageId> = subtask_ids.clone();
    related.extend(row.epic_id);
    related.extend(page.page.parent_id);
    let found = tx.ticket_summaries(&related)?;
    let pick =
        |id: Option<PageId>| id.and_then(|id| found.iter().find(|s| s.page_id == id).cloned());
    let epic = pick(row.epic_id);
    let parent = pick(page.page.parent_id);
    let subtasks = subtask_ids
        .iter()
        .filter_map(|id| pick(Some(*id)))
        .collect();
    let sprint = match row.sprint_id {
        Some(id) => tx.sprint(id)?,
        None => None,
    };
    let fields = fields::values_of(tx, row.space_id, row.page_id)?;
    let events = tx.ticket_events(row.page_id)?;
    let links = links::links_of(tx, row.page_id)?;
    Ok(TicketView {
        key: format!("{prefix}-{}", row.number),
        page,
        row,
        status,
        assignee,
        reporter,
        labels,
        epic,
        parent,
        subtasks,
        sprint,
        fields,
        events,
        links,
    })
}

/// Viewers and above. A number that is not a live ticket of this space is `NotFound`.
pub fn get_ticket(tx: &mut dyn Tx, actor: &User, key: &str, number: i64) -> Result<TicketView> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let row = tx
        .ticket_by_number(view.space.id, number)?
        .ok_or(Error::NotFound)?;
    view_of(tx, actor, &view.space.key, row)
}

// ---- creating and changing ------------------------------------------------------------------

/// What `create_ticket` takes. `assignee`, `epic` and `parent` are a username (`me` for the
/// actor) or a ticket key.
#[derive(Debug, Clone, Default)]
pub struct NewTicket {
    pub title: String,
    pub markdown: String,
    pub kind: Option<TicketType>,
    pub status: Option<StatusRef>,
    pub assignee: Option<String>,
    pub priority: Option<Priority>,
    pub labels: Vec<String>,
    pub due: Option<String>,
    pub points: Option<f64>,
    pub sprint: Option<SprintRef>,
    pub epic: Option<String>,
    pub parent: Option<String>,
    /// Custom field values; `None` leaves the field empty.
    pub fields: Vec<(FieldRef, Option<String>)>,
    /// The Jira or Taiga key of an import. Only the importers set it.
    pub external_key: Option<String>,
}

/// What `update_ticket` changes. The title and the text save through `pages::update_page`.
#[derive(Debug, Clone, Default)]
pub struct TicketPatch {
    pub kind: Option<TicketType>,
    pub status: Option<StatusRef>,
    pub assignee: Patch<String>,
    pub priority: Option<Priority>,
    pub labels: Option<Vec<String>>,
    pub due: Patch<String>,
    pub points: Patch<f64>,
    pub sprint: Patch<SprintRef>,
    pub epic: Patch<String>,
    pub parent: Patch<String>,
    /// Custom field values to set; `None` clears one.
    pub fields: Vec<(FieldRef, Option<String>)>,
}

fn check_parent(parent: &TicketRow, own_page: Option<PageId>) -> Result<()> {
    if parent.kind == TicketType::Subtask || Some(parent.page_id) == own_page {
        return Err(Error::Invalid(
            "A sub-task goes under a ticket that is not itself a sub-task.",
        ));
    }
    Ok(())
}

fn check_epic(epic: &TicketRow, own_page: Option<PageId>) -> Result<()> {
    if epic.kind != TicketType::Epic || Some(epic.page_id) == own_page {
        return Err(Error::Invalid("Choose an epic of this space."));
    }
    Ok(())
}

fn notify_assigned(
    tx: &mut dyn Tx,
    actor: &User,
    client: &Client,
    page: PageId,
    assignee: UserId,
    now: i64,
) -> Result<()> {
    notify::auto_watch(tx, assignee, page)?;
    if assignee != actor.id {
        notify::notify(
            tx,
            actor,
            client,
            Event::TicketAssigned { page, assignee },
            now,
        )?;
    }
    Ok(())
}

/// Editors and above. Creates the ticket page through the normal page path (version 1, links,
/// mentions, search), takes the next key number of the space in the same transaction and puts the
/// card at the bottom of its status column.
pub fn create_ticket(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    n: NewTicket,
    client: &Client,
    now: i64,
) -> Result<TicketView> {
    let view = spaces::require_role(tx, actor, key, Role::Editor)?;
    let space = view.space;
    if !tx.ticket_settings(space.id)?.enabled {
        return Err(Error::Invalid(OFF));
    }
    let title = pages::check_title(&n.title)?.to_string();
    let kind = n.kind.unwrap_or(TicketType::Task);
    let statuses = tx.ticket_statuses(space.id)?;
    let status = match &n.status {
        Some(r) => resolve_status(&statuses, r)?,
        None => statuses
            .iter()
            .find(|s| s.category == StatusCategory::Todo)
            .or(statuses.first())
            .ok_or(Error::Invalid("A space needs at least one status."))?,
    }
    .clone();
    let parent = match (kind, n.parent.as_deref()) {
        (TicketType::Subtask, Some(p)) => {
            let row = resolve_ticket(tx, &space, p)?;
            check_parent(&row, None)?;
            Some(row)
        }
        (TicketType::Subtask, None) => {
            return Err(Error::Invalid("A sub-task needs a parent ticket."));
        }
        (_, Some(_)) => return Err(Error::Invalid("Only a sub-task has a parent ticket.")),
        (_, None) => None,
    };
    let epic = match n.epic.as_deref() {
        Some(_) if kind == TicketType::Epic => {
            return Err(Error::Invalid("An epic cannot belong to an epic."));
        }
        Some(e) => {
            let row = resolve_ticket(tx, &space, e)?;
            check_epic(&row, None)?;
            Some(row)
        }
        None => None,
    };
    let assignee = match n.assignee.as_deref().filter(|a| !a.trim().is_empty()) {
        Some(a) => Some(resolve_assignee(tx, actor, space.id, a)?),
        None => None,
    };
    let due = n.due.as_deref().map(check_due).transpose()?;
    let points = n.points.map(check_points).transpose()?;
    let labels = normalise_labels(&n.labels)?;
    let sprint = match &n.sprint {
        Some(r) => Some(sprints::resolve_sprint(tx, space.id, r)?),
        None => None,
    };

    let (page, without_access) = pages::create_in_space(
        tx,
        actor,
        &space,
        parent.as_ref().map(|p| p.page_id),
        0,
        PageKind::Ticket,
        &title,
        &n.markdown,
        "",
        client,
        now,
    )?;
    let row = TicketRow {
        page_id: page,
        space_id: space.id,
        number: tx.take_ticket_number(space.id)?,
        kind,
        status_id: status.id,
        assignee_id: assignee,
        priority: n.priority.unwrap_or(Priority::Medium),
        due,
        points,
        sprint_id: sprint.map(|s| s.id),
        epic_id: epic.map(|e| e.page_id),
        rank: tx.bottom_rank(space.id, status.id)?,
        resolved_at: (status.category == StatusCategory::Done).then_some(now),
        external_key: n
            .external_key
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty()),
    };
    tx.insert_ticket(&row)?;
    tx.set_ticket_labels(page, &labels)?;
    fields::apply_values(tx, actor, space.id, page, &n.fields, &mut Vec::new())?;
    if let Some(a) = assignee {
        notify_assigned(tx, actor, client, page, a, now)?;
    }
    let mut out = view_of(tx, actor, &space.key, row)?;
    out.page.mentions_without_access = without_access;
    Ok(out)
}

/// Editors and above. Changes the listed fields; each one that really changes writes one
/// `ticket_events` row. A change of status moves the card to the bottom of the new column and
/// sets or clears `resolved_at`. No page version is made.
pub fn update_ticket(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    number: i64,
    patch: TicketPatch,
    client: &Client,
    now: i64,
) -> Result<TicketView> {
    let view = spaces::require_role(tx, actor, key, Role::Editor)?;
    let space = view.space;
    if !tx.ticket_settings(space.id)?.enabled {
        return Err(Error::Invalid(OFF));
    }
    let mut row = tx
        .ticket_by_number(space.id, number)?
        .ok_or(Error::NotFound)?;
    let page = tx.page(row.page_id)?.ok_or(Error::NotFound)?;
    let old = row.clone();
    let mut changes: Vec<Change> = Vec::new();
    let mut notify_status = false;
    let mut new_assignee: Option<UserId> = None;

    // Type, and with it the parent and the epic.
    let kind = patch.kind.unwrap_or(row.kind);
    if kind != row.kind {
        let leaves_epic = row.kind == TicketType::Epic;
        if (leaves_epic || kind == TicketType::Subtask) && tx.ticket_has_dependents(row.page_id)? {
            return Err(Error::Invalid(
                "Move this ticket's sub-tasks and epic tickets elsewhere first.",
            ));
        }
        changes.push(Change {
            field: "type".into(),
            old: Some(row.kind.as_str().into()),
            new: Some(kind.as_str().into()),
        });
        row.kind = kind;
    }
    let old_parent = page.parent_id;
    let new_parent: Option<PageId> = if kind != TicketType::Subtask {
        if matches!(patch.parent, Patch::Set(_)) {
            return Err(Error::Invalid("Only a sub-task has a parent ticket."));
        }
        None
    } else {
        match &patch.parent {
            Patch::Set(p) => {
                let parent = resolve_ticket(tx, &space, p)?;
                check_parent(&parent, Some(row.page_id))?;
                Some(parent.page_id)
            }
            Patch::Clear => None,
            Patch::Keep => old_parent,
        }
    };
    if kind == TicketType::Subtask && new_parent.is_none() {
        return Err(Error::Invalid("A sub-task needs a parent ticket."));
    }
    if new_parent != old_parent {
        changes.push(Change {
            field: "parent".into(),
            old: key_of(tx, old_parent)?,
            new: key_of(tx, new_parent)?,
        });
    }
    let new_epic: Option<PageId> = if kind == TicketType::Epic {
        if matches!(patch.epic, Patch::Set(_)) {
            return Err(Error::Invalid("An epic cannot belong to an epic."));
        }
        None
    } else {
        match &patch.epic {
            Patch::Set(e) => {
                let epic = resolve_ticket(tx, &space, e)?;
                check_epic(&epic, Some(row.page_id))?;
                Some(epic.page_id)
            }
            Patch::Clear => None,
            Patch::Keep => row.epic_id,
        }
    };
    if new_epic != row.epic_id {
        changes.push(Change {
            field: "epic".into(),
            old: key_of(tx, row.epic_id)?,
            new: key_of(tx, new_epic)?,
        });
        row.epic_id = new_epic;
    }

    if let Some(r) = &patch.status {
        let statuses = tx.ticket_statuses(space.id)?;
        let to = resolve_status(&statuses, r)?.clone();
        if to.id != row.status_id {
            let from = status_in(&statuses, row.status_id)?.clone();
            set_status(tx, &mut row, &from, &to, now, &mut changes)?;
            notify_status = true;
        }
    }
    match &patch.assignee {
        Patch::Keep => {}
        Patch::Clear => row.assignee_id = None,
        Patch::Set(a) if a.trim().is_empty() => row.assignee_id = None,
        Patch::Set(a) => row.assignee_id = Some(resolve_assignee(tx, actor, space.id, a)?),
    }
    if row.assignee_id != old.assignee_id {
        let name = |tx: &mut dyn Tx, id: Option<UserId>| -> Result<Option<String>> {
            match id {
                Some(u) => Ok(tx.user(u)?.map(|u| u.username)),
                None => Ok(None),
            }
        };
        let (o, n) = (name(tx, old.assignee_id)?, name(tx, row.assignee_id)?);
        changes.push(Change {
            field: "assignee".into(),
            old: o,
            new: n,
        });
        new_assignee = row.assignee_id;
    }
    if let Some(p) = patch.priority
        && p != row.priority
    {
        changes.push(Change {
            field: "priority".into(),
            old: Some(row.priority.as_str().into()),
            new: Some(p.as_str().into()),
        });
        row.priority = p;
    }
    match &patch.due {
        Patch::Keep => {}
        Patch::Clear => row.due = None,
        Patch::Set(d) => row.due = Some(check_due(d)?),
    }
    if row.due != old.due {
        changes.push(Change {
            field: "due".into(),
            old: old.due.clone(),
            new: row.due.clone(),
        });
    }
    match patch.points {
        Patch::Keep => {}
        Patch::Clear => row.points = None,
        Patch::Set(p) => row.points = Some(check_points(p)?),
    }
    if row.points != old.points {
        changes.push(Change {
            field: "points".into(),
            old: old.points.map(points_text),
            new: row.points.map(points_text),
        });
    }
    match &patch.sprint {
        Patch::Keep => {}
        Patch::Clear => row.sprint_id = None,
        // Naming the sprint the ticket is already in changes nothing, even a closed one.
        Patch::Set(SprintRef::Id(i)) if Some(*i) == old.sprint_id => {}
        Patch::Set(r) => row.sprint_id = Some(sprints::resolve_sprint(tx, space.id, r)?.id),
    }
    if row.sprint_id != old.sprint_id {
        let name = |tx: &mut dyn Tx, id: Option<i64>| -> Result<Option<String>> {
            match id {
                Some(i) => Ok(tx.sprint(i)?.map(|s| s.name)),
                None => Ok(None),
            }
        };
        let (o, n) = (name(tx, old.sprint_id)?, name(tx, row.sprint_id)?);
        changes.push(Change {
            field: "sprint".into(),
            old: o,
            new: n,
        });
    }
    fields::apply_values(
        tx,
        actor,
        space.id,
        row.page_id,
        &patch.fields,
        &mut changes,
    )?;
    let old_labels = tx.ticket_labels(row.page_id)?;
    let labels = match &patch.labels {
        Some(l) => normalise_labels(l)?,
        None => old_labels.clone(),
    };
    if labels != old_labels {
        changes.push(Change {
            field: "labels".into(),
            old: Some(old_labels.join(",")).filter(|s| !s.is_empty()),
            new: Some(labels.join(",")).filter(|s| !s.is_empty()),
        });
        tx.set_ticket_labels(row.page_id, &labels)?;
    }

    if !changes.is_empty() {
        tx.save_ticket(&row)?;
        if new_parent != old_parent {
            tx.set_page_parent(row.page_id, new_parent)?;
        }
        write_events(tx, actor, client, row.page_id, now, changes)?;
        if let Some(a) = new_assignee {
            notify_assigned(tx, actor, client, row.page_id, a, now)?;
        }
        if notify_status {
            notify::notify(
                tx,
                actor,
                client,
                Event::TicketStatus { page: row.page_id },
                now,
            )?;
        }
    }
    view_of(tx, actor, &space.key, row)
}

// ---- the board ------------------------------------------------------------------------------

/// Ranks closer than this are renumbered (SPEC section 17.1).
const MIN_RANK_GAP: f64 = 1e-9;
const RANK_STEP: f64 = 1024.0;

/// The rank that puts the card between `after` (the card that ends up above it) and `before`
/// (the card that ends up below it). With one neighbour the card goes next to it and ahead of
/// the next card in the column; with none it goes to the bottom. When the gap is under
/// `MIN_RANK_GAP` the column is renumbered first.
fn rank_between(
    tx: &mut dyn Tx,
    row: &TicketRow,
    status: i64,
    before: Option<PageId>,
    after: Option<PageId>,
) -> Result<f64> {
    const BAD_ORDER: &str = "Drop the card between two neighbours, the one above first.";
    let rank_of = |tx: &mut dyn Tx, p: PageId| -> Result<f64> {
        Ok(tx.ticket(p)?.ok_or(Error::NotFound)?.rank)
    };
    for attempt in 0..2 {
        let hi = match (before, after) {
            (Some(b), _) => Some(rank_of(tx, b)?),
            (None, Some(a)) => {
                let r = rank_of(tx, a)?;
                tx.neighbour_rank(row.space_id, status, r, true, row.page_id)?
            }
            (None, None) => None,
        };
        let lo = match (after, before) {
            (Some(a), _) => Some(rank_of(tx, a)?),
            (None, Some(b)) => {
                let r = rank_of(tx, b)?;
                tx.neighbour_rank(row.space_id, status, r, false, row.page_id)?
            }
            (None, None) => None,
        };
        return match (lo, hi) {
            (Some(l), Some(h)) if h - l < MIN_RANK_GAP => {
                if attempt == 1 {
                    return Err(Error::Invalid(BAD_ORDER));
                }
                tx.renumber_column(row.space_id, status)?;
                continue;
            }
            (Some(l), Some(h)) => Ok((l + h) / 2.0),
            (Some(l), None) => Ok(l + RANK_STEP),
            (None, Some(h)) => Ok(h - RANK_STEP),
            (None, None) => tx.bottom_rank(row.space_id, status),
        };
    }
    Err(Error::Invalid(BAD_ORDER))
}

/// Editors and above. Puts the ticket in the `status` column between two cards: `after` is the
/// card that ends up directly above it and `before` the card that ends up directly below (keys
/// of tickets of this space, both in that column). With neither the card goes to the bottom. A
/// change of column writes the same event and notification as `update_ticket`; a move inside the
/// column writes none.
#[allow(clippy::too_many_arguments)]
pub fn move_ticket(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    number: i64,
    status: &StatusRef,
    before: Option<&str>,
    after: Option<&str>,
    client: &Client,
    now: i64,
) -> Result<TicketView> {
    let view = spaces::require_role(tx, actor, key, Role::Editor)?;
    let space = view.space;
    if !tx.ticket_settings(space.id)?.enabled {
        return Err(Error::Invalid(OFF));
    }
    let mut row = tx
        .ticket_by_number(space.id, number)?
        .ok_or(Error::NotFound)?;
    let statuses = tx.ticket_statuses(space.id)?;
    let to = resolve_status(&statuses, status)?.clone();
    let neighbour = |tx: &mut dyn Tx, k: Option<&str>| -> Result<Option<PageId>> {
        let Some(k) = k else { return Ok(None) };
        let n = resolve_ticket(tx, &space, k)?;
        if n.page_id == row.page_id {
            return Err(Error::Invalid("A card cannot be dropped next to itself."));
        }
        if n.status_id != to.id {
            return Err(Error::Invalid(
                "The neighbouring cards must be in the column you move to.",
            ));
        }
        Ok(Some(n.page_id))
    };
    let before = neighbour(tx, before)?;
    let after = neighbour(tx, after)?;
    let rank = rank_between(tx, &row, to.id, before, after)?;
    let mut changes = Vec::new();
    let changed_column = to.id != row.status_id;
    if changed_column {
        let from = status_in(&statuses, row.status_id)?.clone();
        set_status(tx, &mut row, &from, &to, now, &mut changes)?;
    }
    row.rank = rank;
    tx.save_ticket(&row)?;
    write_events(tx, actor, client, row.page_id, now, changes)?;
    if changed_column {
        notify::notify(
            tx,
            actor,
            client,
            Event::TicketStatus { page: row.page_id },
            now,
        )?;
    }
    view_of(tx, actor, &space.key, row)
}

// ---- listing --------------------------------------------------------------------------------

/// The filters and paging of `GET /api/spaces/{key}/tickets` and the MCP `list_tickets`, as the
/// strings they arrive in. `assignee` is a username, `me` or `none`; `sprint` an id, `active` or
/// `backlog`; `category` is `todo`, `in_progress`, `done` or `open` (not done); `epic` (also `none`) and
/// `parent` are keys; `status`, `type` and `priority` take a comma-separated list.
#[derive(Debug, Clone, Default)]
pub struct TicketFilter {
    pub status: Option<String>,
    pub category: Option<String>,
    pub assignee: Option<String>,
    pub kind: Option<String>,
    pub label: Option<String>,
    pub priority: Option<String>,
    pub sprint: Option<String>,
    pub epic: Option<String>,
    pub parent: Option<String>,
    /// Custom field filters: the field and the value it must hold.
    pub fields: Vec<(FieldRef, String)>,
    pub q: Option<String>,
    /// `rank` (default), `key`, `updated`, `priority`, `due` or `points`.
    pub sort: Option<String>,
    /// `asc` or `desc`; each sort has a natural default.
    pub order: Option<String>,
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TicketPage {
    pub items: Vec<TicketSummary>,
    /// The custom fields of the space, to name the values of the rows. Empty for `my_tickets`
    /// (rows of many spaces), whose rows are shown without their custom fields.
    pub fields: Vec<TicketField>,
    pub next_cursor: Option<String>,
}

fn list_of(s: &Option<String>) -> Vec<String> {
    s.iter()
        .flat_map(|s| s.split(','))
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

fn parse_cursor(c: Option<&str>) -> Result<u32> {
    match c.map(str::trim).filter(|c| !c.is_empty()) {
        None => Ok(0),
        Some(c) => c
            .strip_prefix(CURSOR_PREFIX)
            .and_then(|n| n.parse().ok())
            .ok_or(Error::Invalid(BAD_CURSOR)),
    }
}

fn parse_category(s: &str) -> Result<CategoryFilter> {
    match s.trim() {
        "open" => Ok(CategoryFilter::Open),
        other => StatusCategory::parse(other)
            .map(CategoryFilter::Only)
            .ok_or(Error::Invalid(
                "The category is todo, in_progress, done or open.",
            )),
    }
}

fn build_query(
    tx: &mut dyn Tx,
    actor: &User,
    space_ids: Vec<SpaceId>,
    single_space: Option<&Space>,
    f: &TicketFilter,
    default_sort: (TicketSort, bool),
) -> Result<TicketQuery> {
    let mut q = TicketQuery {
        space_ids,
        status_ids: Vec::new(),
        category: f.category.as_deref().map(parse_category).transpose()?,
        assignee: None,
        types: Vec::new(),
        label: f.label.as_deref().map(|l| l.trim().to_lowercase()),
        priorities: Vec::new(),
        sprint: None,
        epic: None,
        parent: None,
        fields: Vec::new(),
        text: f
            .q
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string),
        sort: default_sort.0,
        descending: default_sort.1,
        limit: 0,
        offset: parse_cursor(f.cursor.as_deref())?,
    };
    if let Some(space) = single_space {
        let statuses = tx.ticket_statuses(space.id)?;
        for s in list_of(&f.status) {
            let r = match s.parse::<i64>() {
                Ok(id) => StatusRef::Id(id),
                Err(_) => StatusRef::Name(s),
            };
            q.status_ids.push(resolve_status(&statuses, &r)?.id);
        }
        if let Some(e) = f.epic.as_deref() {
            q.epic = Some(if e.trim().eq_ignore_ascii_case("none") {
                EpicFilter::None
            } else {
                EpicFilter::Id(resolve_ticket(tx, space, e)?.page_id)
            });
        }
        if let Some(p) = f.parent.as_deref() {
            q.parent = Some(resolve_ticket(tx, space, p)?.page_id);
        }
        if !f.fields.is_empty() {
            let all = tx.ticket_fields(space.id)?;
            for (r, raw) in &f.fields {
                let field = fields::resolve_field(&all, r)?;
                // An empty value would mean "no value"; filter for it with nothing instead.
                let v = fields::check_value(tx, actor, space.id, field, raw, false)?
                    .ok_or(Error::Invalid("Give the value to filter the field by."))?;
                q.fields.push((field.id, v));
            }
        }
    }
    q.assignee = match f.assignee.as_deref().map(|a| a.trim().to_lowercase()) {
        None => None,
        Some(a) if a.is_empty() => None,
        Some(a) if a == "none" => Some(None),
        Some(a) if a == "me" => Some(Some(actor.id)),
        Some(a) => Some(Some(
            tx.user_by_name(&a)?
                .ok_or(Error::Invalid(NO_SUCH_PERSON))?
                .id,
        )),
    };
    for t in list_of(&f.kind) {
        q.types
            .push(TicketType::parse(&t.to_lowercase()).ok_or(Error::Invalid(
                "The type is task, story, bug, epic or subtask.",
            ))?);
    }
    for p in list_of(&f.priority) {
        q.priorities
            .push(Priority::parse(&p.to_lowercase()).ok_or(Error::Invalid(
                "The priority is lowest, low, medium, high or highest.",
            ))?);
    }
    q.sprint = match f.sprint.as_deref().map(|s| s.trim().to_lowercase()) {
        None => None,
        Some(s) if s.is_empty() => None,
        Some(s) if s == "active" => Some(SprintFilter::Active),
        Some(s) if s == "backlog" => Some(SprintFilter::Backlog),
        Some(s) => Some(SprintFilter::Id(match s.parse() {
            Ok(id) => id,
            Err(_) => {
                let space = single_space.ok_or(Error::Invalid(
                    "The sprint is an id, a name, active or backlog.",
                ))?;
                tx.sprints(space.id)?
                    .into_iter()
                    .find(|sp| sp.name.eq_ignore_ascii_case(&s))
                    .ok_or(Error::Invalid(NO_SUCH_SPRINT))?
                    .id
            }
        })),
    };
    if let Some(sort) = f.sort.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        // Each sort starts where people expect: rank and the due date from the front, the key,
        // update time, priority and points from the biggest or newest.
        (q.sort, q.descending) = match sort {
            "rank" => (TicketSort::Rank, false),
            "key" => (TicketSort::Key, true),
            "updated" => (TicketSort::Updated, true),
            "priority" => (TicketSort::Priority, true),
            "due" => (TicketSort::Due, false),
            "points" => (TicketSort::Points, true),
            _ => {
                return Err(Error::Invalid(
                    "Sort by rank, key, updated, priority, due or points.",
                ));
            }
        };
    }
    match f.order.as_deref().map(str::trim) {
        None | Some("") => {}
        Some("asc") => q.descending = false,
        Some("desc") => q.descending = true,
        Some(_) => return Err(Error::Invalid("The order is asc or desc.")),
    }
    Ok(q)
}

fn run_list(tx: &mut dyn Tx, mut q: TicketQuery, limit: Option<u32>) -> Result<TicketPage> {
    let limit = limit.unwrap_or(LIST_DEFAULT_LIMIT).clamp(1, LIST_MAX_LIMIT);
    let offset = q.offset;
    q.limit = limit + 1;
    let mut items = tx.list_tickets(&q)?;
    let next_cursor = (items.len() > limit as usize).then(|| {
        items.truncate(limit as usize);
        format!("{CURSOR_PREFIX}{}", offset + limit)
    });
    Ok(TicketPage {
        items,
        fields: Vec::new(),
        next_cursor,
    })
}

/// Viewers and above. Tickets of one space with the filters, sort and paging of `TicketFilter`.
/// The cursor is the offset of the next page, so a list that changes while you page can repeat or
/// skip a row (shortcut: keyset paging if lists ever page through live boards).
pub fn list_tickets(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    f: &TicketFilter,
) -> Result<TicketPage> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let q = build_query(
        tx,
        actor,
        vec![view.space.id],
        Some(&view.space),
        f,
        (TicketSort::Rank, false),
    )?;
    let mut page = run_list(tx, q, f.limit)?;
    page.fields = tx.ticket_fields(view.space.id)?;
    Ok(page)
}

/// Tickets assigned to the actor across the spaces they can see, newest change first. Only
/// `category`, `sort`, `order`, `limit` and `cursor` of the filter apply.
pub fn my_tickets(tx: &mut dyn Tx, actor: &User, f: &TicketFilter) -> Result<TicketPage> {
    let ids: Vec<SpaceId> = spaces::list_spaces(tx, actor)?
        .into_iter()
        .map(|v| v.space.id)
        .collect();
    let only = TicketFilter {
        category: f.category.clone(),
        sort: f.sort.clone(),
        order: f.order.clone(),
        cursor: f.cursor.clone(),
        assignee: Some("me".into()),
        ..TicketFilter::default()
    };
    let q = build_query(tx, actor, ids, None, &only, (TicketSort::Updated, true))?;
    run_list(tx, q, f.limit)
}

// ---- keys in links, search and tools ---------------------------------------------------------

/// Splits `ENG-42` into the prefix in capitals and the number.
pub fn parse_key(s: &str) -> Option<(String, i64)> {
    let (prefix, number) = s.trim().rsplit_once('-')?;
    let valid = (2..=10).contains(&prefix.len())
        && prefix.starts_with(|c: char| c.is_ascii_alphabetic())
        && prefix.chars().all(|c| c.is_ascii_alphanumeric())
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit());
    let number: i64 = number.parse().ok().filter(|n| *n > 0)?;
    valid.then(|| (prefix.to_ascii_uppercase(), number))
}

/// The space and row of ticket `ENG-42` in any space the actor can see. A key that does not
/// exist and one in a space the actor cannot see are the same `NotFound`.
pub fn find_by_key(tx: &mut dyn Tx, actor: &User, key: &str) -> Result<(SpaceView, TicketRow)> {
    let (prefix, number) = parse_key(key).ok_or(Error::NotFound)?;
    let row = tx.ticket_by_key(&prefix, number)?.ok_or(Error::NotFound)?;
    let view = spaces::list_spaces(tx, actor)?
        .into_iter()
        .find(|v| v.space.id == row.space_id)
        .ok_or(Error::NotFound)?;
    Ok((view, row))
}

/// `[[ENG-42]]` in a page: the ticket's page id and path when the text is the key of a ticket
/// the reader can see. Anything else, a ticket they cannot see included, is `None`.
pub fn link_target(tx: &mut dyn Tx, actor: &User, text: &str) -> Result<Option<(PageId, String)>> {
    if parse_key(text).is_none() {
        return Ok(None);
    }
    match find_by_key(tx, actor, text) {
        Ok((view, row)) => {
            let slug = tx.page(row.page_id)?.map(|p| p.slug).unwrap_or_default();
            Ok(Some((
                row.page_id,
                pages::page_path(&view.space.key, row.page_id, &slug),
            )))
        }
        Err(Error::NotFound) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The work fields of a page, when it is a ticket the reader can see (`None` for a plain page).
pub fn ticket_of_page(
    tx: &mut dyn Tx,
    actor: &User,
    page: &PageView,
) -> Result<Option<TicketView>> {
    if page.page.kind != PageKind::Ticket {
        return Ok(None);
    }
    match tx.ticket(page.page.id)? {
        Some(row) => view_of(tx, actor, &page.space_key, row).map(Some),
        None => Ok(None),
    }
}

/// Viewers and above, in any space the actor can see: ticket `ENG-42`.
pub fn get_ticket_by_key(tx: &mut dyn Tx, actor: &User, key: &str) -> Result<TicketView> {
    let (view, row) = find_by_key(tx, actor, key)?;
    view_of(tx, actor, &view.space.key, row)
}

mod bulk;
mod fields;
mod filters;
mod links;
mod reports;
pub(crate) mod sprints;
pub use bulk::{BulkChange, BulkSet, bulk_update};
pub use fields::{
    FieldRef, FieldValue, create_field, delete_field, list_fields, reorder_fields, update_field,
};
pub use filters::{delete_filter, list_filters, rename_filter, save_filter};
pub use links::{Link, link_tickets, ticket_key, ticket_links, unlink_tickets};
pub use reports::{flow, velocity};
pub use sprints::{
    ACTIVE_SPRINT_RUNNING, Burndown, MoveTo, SprintPatch, SprintRef, SprintView, burndown,
    close_sprint, create_sprint, default_sprint_dates, list_sprints, start_sprint, update_sprint,
};

#[cfg(test)]
mod tests;
