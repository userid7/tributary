//! Reports for a team lead (SPEC section 17.9): velocity and cumulative flow, both rebuilt from
//! `ticket_events` and the ticket rows on every request. Viewers and above read them.

use std::collections::HashMap;

use super::sprints::{
    asker_day, date_from_days, days_from_date, done_names, held, round1, scope, uses_points,
};
use crate::domain::spaces::{self, Role};
use crate::domain::{Error, Result};
use crate::store::{Sprint, SprintState, StatusCategory, Tx, User};

/// How many closed sprints the velocity report shows.
pub const VELOCITY_SPRINTS: usize = 7;
/// The time ranges of the flow report, in days. The first is the default.
pub const FLOW_DAYS: [i64; 3] = [30, 14, 90];

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityRow {
    pub sprint: Sprint,
    /// The scope at the end of the start day.
    pub committed: f64,
    /// The scope in a done status when the sprint closed.
    pub completed: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Velocity {
    /// `points`, or `count` when no ticket of these sprints ever had points.
    pub unit: &'static str,
    /// Oldest first.
    pub sprints: Vec<VelocityRow>,
}

/// Viewers and above. The last closed sprints, committed against completed.
pub fn velocity(tx: &mut dyn Tx, actor: &User, key: &str) -> Result<Velocity> {
    let v = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let mut closed: Vec<Sprint> = tx
        .sprints(v.space.id)?
        .into_iter()
        .filter(|s| s.state == SprintState::Closed && s.starts_on.is_some())
        .collect();
    closed.sort_by_key(|s| (s.closed_at, s.id));
    let closed = closed.split_off(closed.len().saturating_sub(VELOCITY_SPRINTS));
    let done = done_names(&tx.ticket_statuses(v.space.id)?);
    let mut loaded = Vec::new();
    let mut by_points = false;
    for s in closed {
        let tickets = tx.burndown_tickets(v.space.id, &s)?;
        by_points |= uses_points(&tickets);
        loaded.push((s, tickets));
    }
    let sprints = loaded
        .into_iter()
        .map(|(s, tickets)| {
            // A closed sprint is read as it stood a second before it closed, as the burndown does.
            let cap = s.closed_at.map_or(i64::MAX, |c| c - 1);
            let first = days_from_date(s.starts_on.as_deref().unwrap_or_default());
            let start = ((first + 1) * 86_400 - 1).min(cap);
            let both = |at, finished| scope(&s, &tickets, &done, by_points, at, finished);
            VelocityRow {
                committed: round1(both(start, false) + both(start, true)),
                completed: both(cap, true),
                sprint: s,
            }
        })
        .collect();
    Ok(Velocity {
        unit: if by_points { "points" } else { "count" },
        sprints,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlowDay {
    pub date: String,
    pub todo: i64,
    pub in_progress: i64,
    pub done: i64,
}

/// Viewers and above. Live tickets per status category at the end of each of the last `days` days
/// (14, 30 or 90; 30 when `None`). `today` is the asker's own day, as for the burndown.
pub fn flow(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    days: Option<i64>,
    now: i64,
    today: Option<&str>,
) -> Result<Vec<FlowDay>> {
    let v = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let days = days.unwrap_or(FLOW_DAYS[0]);
    if !FLOW_DAYS.contains(&days) {
        return Err(Error::BadRequest("days is 14, 30 or 90.".into()));
    }
    let last = asker_day(now, today)?;
    let category: HashMap<String, StatusCategory> = tx
        .ticket_statuses(v.space.id)?
        .into_iter()
        .map(|s| (s.name.to_lowercase(), s.category))
        .collect();
    let tickets = tx.flow_tickets(v.space.id)?;
    let end_of = |day: i64| (day + 1) * 86_400 - 1;
    Ok(((last - days + 1)..=last)
        .map(|d| {
            // The asker's today is read as of now, even when that day ended in UTC already.
            let at = if d == last {
                end_of(d).max(now)
            } else {
                end_of(d)
            };
            let mut day = FlowDay {
                date: date_from_days(d),
                todo: 0,
                in_progress: 0,
                done: 0,
            };
            for t in tickets.iter().filter(|t| t.created_at <= at) {
                let status =
                    held(&t.events, "status", Some(t.status.clone()), at).unwrap_or_default();
                match category.get(&status.to_lowercase()) {
                    Some(StatusCategory::Done) => day.done += 1,
                    Some(StatusCategory::InProgress) => day.in_progress += 1,
                    _ => day.todo += 1,
                }
            }
            day
        })
        .collect())
}
