//! Bulk edit (SPEC section 17.6e): the same change to up to 100 tickets of one space, or all of
//! them to the trash. Every ticket goes through the function a single edit uses (`update_ticket`,
//! `pages::delete_page`), so events, notifications, audit and permissions are exactly those of a
//! single change. The caller runs it in one transaction, and the first ticket that is refused
//! stops it with an error that names the ticket, so nothing is applied.

use std::collections::{HashMap, HashSet};

use super::{Patch, SprintRef, StatusRef, TicketPatch, update_ticket};
use crate::domain::auth::Client;
use crate::domain::spaces::{self, Role};
use crate::domain::{Error, PageId, Result, pages};
use crate::store::{Priority, Tx, User};

pub const BULK_MAX: usize = 100;

/// What a bulk edit may set. Fields left at their default stay as they are.
#[derive(Debug, Clone, Default)]
pub struct BulkSet {
    pub status: Option<StatusRef>,
    pub assignee: Patch<String>,
    pub sprint: Patch<SprintRef>,
    pub priority: Option<Priority>,
    /// By ticket number: where a status change puts the card instead of the bottom (Undo).
    pub ranks: HashMap<i64, f64>,
}

impl BulkSet {
    fn is_empty(&self) -> bool {
        self.status.is_none()
            && self.priority.is_none()
            && matches!(self.assignee, Patch::Keep)
            && matches!(self.sprint, Patch::Keep)
    }
}

#[derive(Debug, Clone)]
pub enum BulkChange {
    Set(BulkSet),
    /// Move the tickets to the trash (their sub-tasks go with them).
    Trash,
}

/// A refusal that names the ticket and says nothing was changed.
fn refuse(key: &str, e: Error) -> Error {
    match e {
        Error::NotFound => Error::BadRequest(
            format!("{key} was not found in this space. Nothing was changed.").into(),
        ),
        Error::Invalid(m) => Error::BadRequest(format!("{key}: {m} Nothing was changed.").into()),
        Error::BadRequest(m) => {
            Error::BadRequest(format!("{key}: {m} Nothing was changed.").into())
        }
        e => e,
    }
}

/// Editors and above. `numbers` are ticket numbers of the space (1 to `BULK_MAX`, repeats are
/// ignored). Returns the numbers it changed, in the order given. Any refusal is an error and the
/// caller's transaction rolls every change back.
pub fn bulk_update(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    numbers: &[i64],
    change: BulkChange,
    client: &Client,
    now: i64,
) -> Result<Vec<i64>> {
    let view = spaces::require_role(tx, actor, key, Role::Editor)?;
    let space = view.space;
    if numbers.is_empty() {
        return Err(Error::Invalid("Select at least one ticket."));
    }
    if numbers.len() > BULK_MAX {
        return Err(Error::Invalid("Select at most 100 tickets at a time."));
    }
    if let BulkChange::Set(s) = &change
        && s.is_empty()
    {
        return Err(Error::Invalid(
            "Choose what to change: status, assignee, sprint or priority.",
        ));
    }
    if let BulkChange::Set(s) = &change
        && !s.ranks.is_empty()
        && (s.status.is_none()
            || s.priority.is_some()
            || !matches!(s.assignee, Patch::Keep)
            || !matches!(s.sprint, Patch::Keep))
    {
        return Err(Error::Invalid(
            "Ranks can only be sent with a status change.",
        ));
    }
    let prefix = tx.ticket_settings(space.id)?.prefix.unwrap_or_default();
    let mut seen = HashSet::new();
    let numbers: Vec<i64> = numbers
        .iter()
        .copied()
        .filter(|n| seen.insert(*n))
        .collect();
    // Every ticket is looked up before any change, so a trash of a ticket and its sub-task works.
    let mut targets: Vec<(i64, PageId)> = Vec::new();
    for n in &numbers {
        let row = tx
            .ticket_by_number(space.id, *n)?
            .ok_or_else(|| refuse(&format!("{prefix}-{n}"), Error::NotFound))?;
        targets.push((*n, row.page_id));
    }
    for (n, page) in targets {
        let name = format!("{prefix}-{n}");
        match &change {
            BulkChange::Set(s) => {
                let patch = TicketPatch {
                    status: s.status.clone(),
                    assignee: s.assignee.clone(),
                    sprint: s.sprint.clone(),
                    priority: s.priority,
                    ..TicketPatch::default()
                };
                let was = tx.ticket(page)?.map(|r| r.status_id);
                update_ticket(tx, actor, key, n, patch, client, now)
                    .map_err(|e| refuse(&name, e))?;
                // Only a card that changed column: one already there keeps its place.
                if let Some(rank) = s.ranks.get(&n)
                    && let Some(mut row) = tx.ticket(page)?
                    && Some(row.status_id) != was
                {
                    row.rank = *rank;
                    tx.save_ticket(&row)?;
                }
            }
            BulkChange::Trash => {
                // A sub-task whose parent went to the trash a moment ago is already gone.
                if tx.ticket(page)?.is_some() {
                    pages::delete_page(tx, actor, key, page, client, now)
                        .map_err(|e| refuse(&name, e))?;
                }
            }
        }
    }
    Ok(numbers)
}
