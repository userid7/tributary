//! Sprints and the burndown (SPEC section 17.1). Editors manage sprints; everyone who can see the
//! space reads them. Starting and closing are audited.

use std::collections::HashSet;

use serde_json::json;

use super::{Change, OFF, Patch, check_date, write_events};
use crate::domain::auth::Client;
use crate::domain::spaces::{self, Role};
use crate::domain::{Error, Result, SpaceId};
use crate::store::{
    BurnEvent, BurnTicket, Sprint, SprintState, SprintTotals, StatusCategory, TicketStatus, Tx,
    User,
};

pub const SPRINT_NAME_MAX_CHARS: usize = 60;
pub const SPRINT_GOAL_MAX_CHARS: usize = 500;
/// The longest sprint, so a burndown stays a small list.
pub const SPRINT_MAX_DAYS: i64 = 366;
const DATE_MSG: &str = "A sprint date is a date like 2026-12-31.";
/// `start_sprint` refuses with this while another sprint of the space is active.
pub const ACTIVE_SPRINT_RUNNING: &str = "Close the active sprint before starting another.";
/// How long a sprint with no end date lasts when an agent creates it.
const DEFAULT_SPRINT_DAYS: i64 = 14;

#[derive(Debug, Clone, PartialEq)]
pub struct SprintView {
    pub sprint: Sprint,
    pub totals: SprintTotals,
}

/// A sprint by id (the JSON API) or by name (the MCP tools).
#[derive(Debug, Clone, PartialEq)]
pub enum SprintRef {
    Id(i64),
    Name(String),
}

/// Where the unfinished tickets of a closing sprint go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveTo {
    Backlog,
    Sprint(i64),
}

#[derive(Debug, Clone, Default)]
pub struct SprintPatch {
    pub name: Option<String>,
    pub goal: Option<String>,
    pub starts_on: Patch<String>,
    pub ends_on: Patch<String>,
}

/// Days since 1970-01-01 of a `YYYY-MM-DD` date that `check_date` has accepted.
pub fn days_from_date(s: &str) -> i64 {
    let n = |a: usize, b: usize| s[a..b].parse::<i64>().unwrap_or(0);
    let (y, m, d) = (n(0, 4), n(5, 7), n(8, 10));
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn date_from_days(z: i64) -> String {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The dates of a new sprint for an agent, as the web app fills them: the start is today (the
/// server's UTC day) and the end two weeks after the start. Dates that are given are checked.
pub fn default_sprint_dates(
    now: i64,
    start: Option<&str>,
    end: Option<&str>,
) -> Result<(String, String)> {
    let start = match start {
        Some(d) => check_date(d, DATE_MSG)?,
        None => date_from_days(now.div_euclid(86_400)),
    };
    let end = match end {
        Some(d) => check_date(d, DATE_MSG)?,
        None => date_from_days(days_from_date(&start) + DEFAULT_SPRINT_DAYS),
    };
    Ok((start, end))
}

fn check_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("Enter a name for the sprint."));
    }
    if name.chars().count() > SPRINT_NAME_MAX_CHARS {
        return Err(Error::Invalid("The name can be at most 60 characters."));
    }
    Ok(name.to_string())
}

fn check_goal(goal: &str) -> Result<String> {
    let goal = goal.trim();
    if goal.chars().count() > SPRINT_GOAL_MAX_CHARS {
        return Err(Error::Invalid("The goal can be at most 500 characters."));
    }
    Ok(goal.to_string())
}

/// Dates in order and no longer than a year.
fn check_span(starts_on: &Option<String>, ends_on: &Option<String>) -> Result<()> {
    if let (Some(s), Some(e)) = (starts_on, ends_on) {
        let span = days_from_date(e) - days_from_date(s);
        if span < 0 {
            return Err(Error::Invalid("The sprint cannot end before it starts."));
        }
        if span >= SPRINT_MAX_DAYS {
            return Err(Error::Invalid("A sprint can last at most 366 days."));
        }
    }
    Ok(())
}

fn name_free(all: &[Sprint], name: &str, except: Option<i64>) -> Result<()> {
    if all
        .iter()
        .any(|s| Some(s.id) != except && s.name.eq_ignore_ascii_case(name))
    {
        return Err(Error::Invalid("A sprint with this name already exists."));
    }
    Ok(())
}

fn require_on(tx: &mut dyn Tx, space: SpaceId) -> Result<()> {
    if tx.ticket_settings(space)?.enabled {
        Ok(())
    } else {
        Err(Error::Invalid(OFF))
    }
}

fn sprint_in(tx: &mut dyn Tx, space: SpaceId, id: i64) -> Result<Sprint> {
    tx.sprint(id)?
        .filter(|s| s.space_id == space)
        .ok_or(Error::NotFound)
}

/// A sprint of the space named for a ticket. A closed sprint is refused.
pub(super) fn resolve_sprint(tx: &mut dyn Tx, space: SpaceId, r: &SprintRef) -> Result<Sprint> {
    let all = tx.sprints(space)?;
    let found = match r {
        SprintRef::Id(id) => all.into_iter().find(|s| s.id == *id),
        SprintRef::Name(n) => all
            .into_iter()
            .find(|s| s.name.eq_ignore_ascii_case(n.trim())),
    }
    .ok_or(Error::Invalid("There is no such sprint in this space."))?;
    if found.state == SprintState::Closed {
        return Err(Error::Invalid("A closed sprint cannot take tickets."));
    }
    Ok(found)
}

fn view(tx: &mut dyn Tx, sprint: Sprint) -> Result<SprintView> {
    let totals = tx
        .sprint_totals(sprint.space_id)?
        .into_iter()
        .find(|(id, _)| *id == sprint.id)
        .map(|(_, t)| t)
        .unwrap_or_default();
    Ok(SprintView { sprint, totals })
}

/// Viewers and above. Every sprint of the space by id, with its totals.
pub fn list_sprints(tx: &mut dyn Tx, actor: &User, key: &str) -> Result<Vec<SprintView>> {
    let v = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let totals = tx.sprint_totals(v.space.id)?;
    Ok(tx
        .sprints(v.space.id)?
        .into_iter()
        .map(|sprint| SprintView {
            totals: totals
                .iter()
                .find(|(id, _)| *id == sprint.id)
                .map(|(_, t)| *t)
                .unwrap_or_default(),
            sprint,
        })
        .collect())
}

/// Editors and above. Dates are optional until the sprint starts.
#[allow(clippy::too_many_arguments)]
pub fn create_sprint(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    name: &str,
    goal: &str,
    starts_on: Option<&str>,
    ends_on: Option<&str>,
) -> Result<SprintView> {
    let v = spaces::require_role(tx, actor, key, Role::Editor)?;
    require_on(tx, v.space.id)?;
    let name = check_name(name)?;
    let goal = check_goal(goal)?;
    let starts_on = starts_on.map(|d| check_date(d, DATE_MSG)).transpose()?;
    let ends_on = ends_on.map(|d| check_date(d, DATE_MSG)).transpose()?;
    check_span(&starts_on, &ends_on)?;
    name_free(&tx.sprints(v.space.id)?, &name, None)?;
    let id = tx.add_sprint(
        v.space.id,
        &name,
        &goal,
        starts_on.as_deref(),
        ends_on.as_deref(),
    )?;
    let sprint = sprint_in(tx, v.space.id, id)?;
    view(tx, sprint)
}

/// Editors and above. A closed sprint cannot change; an active one keeps its dates.
pub fn update_sprint(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: i64,
    patch: SprintPatch,
) -> Result<SprintView> {
    let v = spaces::require_role(tx, actor, key, Role::Editor)?;
    require_on(tx, v.space.id)?;
    let mut s = sprint_in(tx, v.space.id, id)?;
    if s.state == SprintState::Closed {
        return Err(Error::Invalid("A closed sprint cannot be changed."));
    }
    let old_name = s.name.clone();
    if let Some(n) = &patch.name {
        s.name = check_name(n)?;
        name_free(&tx.sprints(v.space.id)?, &s.name, Some(id))?;
    }
    if let Some(g) = &patch.goal {
        s.goal = check_goal(g)?;
    }
    for (slot, p) in [
        (&mut s.starts_on, &patch.starts_on),
        (&mut s.ends_on, &patch.ends_on),
    ] {
        match p {
            Patch::Keep => {}
            Patch::Clear => *slot = None,
            Patch::Set(d) => *slot = Some(check_date(d, DATE_MSG)?),
        }
    }
    if s.state == SprintState::Active && (s.starts_on.is_none() || s.ends_on.is_none()) {
        return Err(Error::Invalid("An active sprint needs both dates."));
    }
    check_span(&s.starts_on, &s.ends_on)?;
    tx.save_sprint(&s)?;
    if s.name != old_name {
        tx.rename_ticket_event_values(v.space.id, "sprint", &old_name, &s.name)?;
    }
    view(tx, s)
}

/// Editors and above. Needs both dates and no other active sprint in the space. Audited as
/// `sprint.started`.
pub fn start_sprint(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: i64,
    client: &Client,
    now: i64,
) -> Result<SprintView> {
    let v = spaces::require_role(tx, actor, key, Role::Editor)?;
    require_on(tx, v.space.id)?;
    let mut s = sprint_in(tx, v.space.id, id)?;
    if s.state != SprintState::Planned {
        return Err(Error::Invalid("Only a planned sprint can start."));
    }
    if s.starts_on.is_none() || s.ends_on.is_none() {
        return Err(Error::Invalid(
            "Set the start and end dates before starting.",
        ));
    }
    if tx
        .sprints(v.space.id)?
        .iter()
        .any(|o| o.state == SprintState::Active)
    {
        return Err(Error::Invalid(ACTIVE_SPRINT_RUNNING));
    }
    s.state = SprintState::Active;
    tx.save_sprint(&s)?;
    super::audit(
        tx,
        actor,
        client,
        now,
        v.space.id,
        "sprint.started",
        ("sprint", Some(id)),
        json!({ "name": s.name, "starts_on": s.starts_on, "ends_on": s.ends_on }),
    )?;
    view(tx, s)
}

/// Editors and above. Only the active sprint closes. Its tickets that are not in a Done status go
/// to the backlog or to a planned sprint (one `sprint` event each); done ones stay. Audited as
/// `sprint.closed`.
pub fn close_sprint(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: i64,
    move_to: MoveTo,
    client: &Client,
    now: i64,
) -> Result<SprintView> {
    let v = spaces::require_role(tx, actor, key, Role::Editor)?;
    require_on(tx, v.space.id)?;
    let mut s = sprint_in(tx, v.space.id, id)?;
    if s.state != SprintState::Active {
        return Err(Error::Invalid("Only the active sprint can be closed."));
    }
    let target = match move_to {
        MoveTo::Backlog => None,
        MoveTo::Sprint(t) => {
            let t = sprint_in(tx, v.space.id, t)
                .map_err(|_| Error::Invalid("There is no such sprint in this space."))?;
            if t.state != SprintState::Planned {
                return Err(Error::Invalid("Move the tickets to a planned sprint."));
            }
            Some(t)
        }
    };
    let ids = tx.sprint_ticket_ids(id)?;
    let mut moved = 0;
    for t in tx.ticket_summaries(&ids)? {
        if t.category == StatusCategory::Done {
            continue;
        }
        let mut row = tx.ticket(t.page_id)?.ok_or(Error::NotFound)?;
        row.sprint_id = target.as_ref().map(|t| t.id);
        tx.save_ticket(&row)?;
        let change = Change {
            field: "sprint".into(),
            old: Some(s.name.clone()),
            new: target.as_ref().map(|t| t.name.clone()),
        };
        write_events(tx, actor, client, t.page_id, now, vec![change])?;
        moved += 1;
    }
    s.state = SprintState::Closed;
    s.closed_at = Some(now);
    tx.save_sprint(&s)?;
    super::audit(
        tx,
        actor,
        client,
        now,
        v.space.id,
        "sprint.closed",
        ("sprint", Some(id)),
        json!({
            "name": s.name,
            "moved": moved,
            "moved_to": target.map_or("backlog".to_string(), |t| t.name),
        }),
    )?;
    view(tx, s)
}

// ---- burndown -------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Burndown {
    /// `points`, or `count` when no ticket of the sprint ever had points.
    pub unit: &'static str,
    /// Remaining at the end of each day, from the start date to today (or the end date, or the
    /// day the sprint closed).
    pub days: Vec<(String, f64)>,
    /// A straight line from the starting scope to zero over every day of the sprint.
    pub ideal: Vec<(String, f64)>,
    /// The scope at the end of the start day.
    pub total: f64,
}

/// Viewers and above. Rebuilt from `ticket_events` (SPEC section 17.1); `now` decides which days
/// have happened. The sprint needs both dates. `today` (`YYYY-MM-DD`) is the asker's own calendar
/// day: the series ends on it, so a team east or west of UTC does not see yesterday. It must be
/// within one day of the server's UTC date, otherwise the request is refused (400).
pub fn burndown(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: i64,
    now: i64,
    today: Option<&str>,
) -> Result<Burndown> {
    let v = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let day = asker_day(now, today)?;
    let s = sprint_in(tx, v.space.id, id)?;
    let tickets = tx.burndown_tickets(v.space.id, &s)?;
    let statuses = tx.ticket_statuses(v.space.id)?;
    compute(&s, &tickets, &statuses, now, day)
}

/// The lowercase names of the statuses in the done category.
pub(super) fn done_names(statuses: &[TicketStatus]) -> HashSet<String> {
    statuses
        .iter()
        .filter(|st| st.category == StatusCategory::Done)
        .map(|st| st.name.to_lowercase())
        .collect()
}

/// Whether the sprint is measured in points: some ticket has points now or had them once.
pub(super) fn uses_points(tickets: &[BurnTicket]) -> bool {
    let positive = |v: &Option<String>| {
        v.as_deref()
            .and_then(|v| v.parse::<f64>().ok())
            .is_some_and(|p| p > 0.0)
    };
    tickets.iter().any(|t| {
        t.points.is_some_and(|p| p > 0.0)
            || t.events
                .iter()
                .any(|e| e.field == "points" && (positive(&e.old) || positive(&e.new)))
    })
}

/// What the ticket held in `field` at second `at`: the last change up to then, or before any
/// change the old value of the first one, or the value it has now.
pub(super) fn held(
    all: &[BurnEvent],
    field: &str,
    current: Option<String>,
    at: i64,
) -> Option<String> {
    let mut events = all.iter().filter(|e| e.field == field);
    let mut v = match events.clone().next() {
        Some(e) => e.old.clone(),
        None => current,
    };
    for e in events.by_ref().take_while(|e| e.at <= at) {
        v = e.new.clone();
    }
    v
}

/// The scope of the sprint at second `at`: tickets created by then that were in the sprint, in a
/// done status (`finished`) or not, counted by points or one each.
pub(super) fn scope(
    s: &Sprint,
    tickets: &[BurnTicket],
    done: &HashSet<String>,
    by_points: bool,
    at: i64,
    finished: bool,
) -> f64 {
    let sum: f64 = tickets
        .iter()
        .filter(|t| t.created_at <= at)
        .filter(|t| {
            held(&t.events, "sprint", t.sprint.clone(), at).as_deref() == Some(s.name.as_str())
        })
        .filter(|t| {
            let status = held(&t.events, "status", Some(t.status.clone()), at).unwrap_or_default();
            done.contains(&status.to_lowercase()) == finished
        })
        .map(|t| {
            if by_points {
                held(&t.events, "points", t.points.map(|p| p.to_string()), at)
                    .and_then(|p| p.parse::<f64>().ok())
                    .unwrap_or(0.0)
            } else {
                1.0
            }
        })
        .sum();
    round1(sum)
}

/// The asker's calendar day as days since 1970-01-01: `today` when given (it must be within one
/// day of the server's UTC date, otherwise 400), else the server's day.
pub(super) fn asker_day(now: i64, today: Option<&str>) -> Result<i64> {
    let server_day = now.div_euclid(86_400);
    let Some(raw) = today else {
        return Ok(server_day);
    };
    let date = check_date(raw, DATE_MSG)
        .map_err(|_| Error::BadRequest("today is a date like 2026-12-24.".into()))?;
    let day = days_from_date(&date);
    if (day - server_day).abs() > 1 {
        return Err(Error::BadRequest(
            format!(
                "today must be within one day of the server's date, {}.",
                date_from_days(server_day)
            )
            .into(),
        ));
    }
    Ok(day)
}

pub(super) fn round1(x: f64) -> f64 {
    // `+ 0.0` turns a negative zero (the sum of nothing) into 0.
    (x * 10.0).round() / 10.0 + 0.0
}

fn compute(
    s: &Sprint,
    tickets: &[BurnTicket],
    statuses: &[TicketStatus],
    now: i64,
    today: i64,
) -> Result<Burndown> {
    let (Some(starts), Some(ends)) = (&s.starts_on, &s.ends_on) else {
        return Err(Error::Invalid("Set the sprint dates first."));
    };
    let (first, last) = (days_from_date(starts), days_from_date(ends));
    let done = done_names(statuses);
    let by_points = uses_points(tickets);
    let remaining = |at: i64| scope(s, tickets, &done, by_points, at, false);
    // A closed sprint is read as it stood when it closed, before its open tickets moved out.
    let cap = s.closed_at.map_or(i64::MAX, |c| c - 1);
    let end_of = |day: i64| ((day + 1) * 86_400 - 1).min(cap);
    let total = remaining(end_of(first));
    let last_seen = [last, today]
        .into_iter()
        .chain(s.closed_at.map(|c| c.div_euclid(86_400)))
        .min()
        .unwrap_or(last);
    // The asker's today is read as of now, even when that day ended in UTC already (west of UTC).
    let days = (first..=last_seen)
        .map(|d| {
            let at = if d == today {
                end_of(d).max(now.min(cap))
            } else {
                end_of(d)
            };
            (date_from_days(d), remaining(at))
        })
        .collect();
    let n = (last - first) as f64;
    let ideal = (first..=last)
        .map(|d| {
            let left = (last - d) as f64 / n.max(1.0);
            (date_from_days(d), round1(total * left))
        })
        .collect();
    Ok(Burndown {
        unit: if by_points { "points" } else { "count" },
        days,
        ideal,
        total,
    })
}
