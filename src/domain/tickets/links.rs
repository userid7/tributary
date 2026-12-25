//! Ticket links (SPEC section 17.6d): `blocks`, `relates` and `duplicates` between two tickets of
//! one space. Editors add and remove them; every change writes a `link` event on both tickets.
//! A link to a ticket in the trash is hidden until that ticket is restored.

use std::collections::HashMap;

use super::{Change, find_by_key, parse_key, write_events};
use crate::domain::auth::Client;
use crate::domain::spaces::{self, Role};
use crate::domain::{Error, PageId, Result};
use crate::store::{LinkKind, TicketRow, TicketSummary, Tx, User};

const OFF: &str = "Tickets are turned off in this space.";
const NO_TARGET: &str =
    "There is no such ticket in this space. A link joins two tickets of one space; check the key.";
const SELF_LINK: &str = "A ticket cannot be linked to itself.";

/// A link as one of its tickets reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub kind: LinkKind,
    /// True when this ticket is the `from` side ("this blocks that").
    pub outward: bool,
    /// The ticket on the other end.
    pub ticket: TicketSummary,
}

impl Link {
    /// "blocks", "is blocked by", "relates to", "duplicates" or "is duplicated by".
    pub fn phrase(&self) -> &'static str {
        phrase(self.kind, self.outward)
    }
}

pub fn phrase(kind: LinkKind, outward: bool) -> &'static str {
    match (kind, outward) {
        (LinkKind::Blocks, true) => "blocks",
        (LinkKind::Blocks, false) => "is blocked by",
        (LinkKind::Relates, _) => "relates to",
        (LinkKind::Duplicates, true) => "duplicates",
        (LinkKind::Duplicates, false) => "is duplicated by",
    }
}

/// The links of a ticket, oldest first. Links to tickets in the trash are left out.
pub(super) fn links_of(tx: &mut dyn Tx, page: PageId) -> Result<Vec<Link>> {
    let rows = tx.ticket_links(page)?;
    let others: Vec<PageId> = rows
        .iter()
        .map(|l| if l.from == page { l.to } else { l.from })
        .collect();
    let found: HashMap<PageId, TicketSummary> = tx
        .ticket_summaries(&others)?
        .into_iter()
        .map(|s| (s.page_id, s))
        .collect();
    Ok(rows
        .into_iter()
        .filter_map(|l| {
            let outward = l.from == page;
            let other = if outward { l.to } else { l.from };
            Some(Link {
                kind: l.kind,
                outward,
                ticket: found.get(&other)?.clone(),
            })
        })
        .collect())
}

/// Viewers and above: the links of ticket `number` of the space.
pub fn ticket_links(tx: &mut dyn Tx, actor: &User, key: &str, number: i64) -> Result<Vec<Link>> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let row = tx
        .ticket_by_number(view.space.id, number)?
        .ok_or(Error::NotFound)?;
    links_of(tx, row.page_id)
}

/// The key of ticket `number` of the space, for the routes that address a ticket by number.
pub fn ticket_key(tx: &mut dyn Tx, actor: &User, key: &str, number: i64) -> Result<String> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let row = tx
        .ticket_by_number(view.space.id, number)?
        .ok_or(Error::NotFound)?;
    let prefix = tx.ticket_settings(row.space_id)?.prefix.unwrap_or_default();
    Ok(format!("{prefix}-{number}"))
}

struct Pair {
    from: TicketRow,
    to: TicketRow,
    from_key: String,
    to_key: String,
}

/// Both tickets by key: the first anywhere the actor can see (an unseen one is `NotFound`), the
/// second in the same space. The actor needs the editor role there and tickets must be on.
fn pair(tx: &mut dyn Tx, actor: &User, from: &str, to: &str) -> Result<Pair> {
    let (view, from_row) = find_by_key(tx, actor, from)?;
    spaces::require_role(tx, actor, &view.space.key, Role::Editor)?;
    if !tx.ticket_settings(view.space.id)?.enabled {
        return Err(Error::Invalid(OFF));
    }
    let (prefix, number) = parse_key(to).ok_or(Error::Invalid(NO_TARGET))?;
    let to_row = tx
        .ticket_by_key(&prefix, number)?
        .filter(|r| r.space_id == view.space.id)
        .ok_or(Error::Invalid(NO_TARGET))?;
    if to_row.page_id == from_row.page_id {
        return Err(Error::Invalid(SELF_LINK));
    }
    let prefix = tx
        .ticket_settings(view.space.id)?
        .prefix
        .unwrap_or_default();
    Ok(Pair {
        from_key: format!("{prefix}-{}", from_row.number),
        to_key: format!("{prefix}-{}", to_row.number),
        from: from_row,
        to: to_row,
    })
}

fn event(old: Option<String>, new: Option<String>) -> Vec<Change> {
    vec![Change {
        field: "link".into(),
        old,
        new,
    }]
}

/// Editors and above. `from` `kind` `to`, both keys of tickets of one space ("ENG-1 blocks
/// ENG-2"). Refused when the pair is already linked the other way round. A pair already linked
/// that way writes nothing and answers `Some("ENG-1 already blocks ENG-2. Nothing changed.")`:
/// the web shows it as a refusal, an agent that retries sees success. Otherwise writes a `link`
/// event on each ticket ("blocks ENG-2" on `from`, "is blocked by ENG-1" on `to`) and answers `None`.
pub fn link_tickets(
    tx: &mut dyn Tx,
    actor: &User,
    from: &str,
    to: &str,
    kind: LinkKind,
    client: &Client,
    now: i64,
) -> Result<Option<String>> {
    let p = pair(tx, actor, from, to)?;
    let said = phrase(kind, true);
    if tx.has_ticket_link(p.from.page_id, p.to.page_id, kind)? {
        return Ok(Some(format!(
            "{} already {said} {}. Nothing changed.",
            p.from_key, p.to_key
        )));
    }
    if tx.has_ticket_link(p.to.page_id, p.from.page_id, kind)? {
        return Err(Error::BadRequest(
            format!(
                "{} already {said} {}. Remove that link first if you meant it the other way round.",
                p.to_key, p.from_key
            )
            .into(),
        ));
    }
    tx.add_ticket_link(p.from.page_id, p.to.page_id, kind, actor.id, now)?;
    write_events(
        tx,
        actor,
        client,
        p.from.page_id,
        now,
        event(None, Some(format!("{said} {}", p.to_key))),
    )?;
    write_events(
        tx,
        actor,
        client,
        p.to.page_id,
        now,
        event(
            None,
            Some(format!("{} {}", phrase(kind, false), p.from_key)),
        ),
    )?;
    Ok(None)
}

/// Editors and above. Removes `from` `kind` `to`; a `relates` link is found in either order.
/// Writes the `link` event on both tickets.
pub fn unlink_tickets(
    tx: &mut dyn Tx,
    actor: &User,
    from: &str,
    to: &str,
    kind: LinkKind,
    client: &Client,
    now: i64,
) -> Result<()> {
    let mut p = pair(tx, actor, from, to)?;
    if !tx.has_ticket_link(p.from.page_id, p.to.page_id, kind)?
        && kind == LinkKind::Relates
        && tx.has_ticket_link(p.to.page_id, p.from.page_id, kind)?
    {
        std::mem::swap(&mut p.from, &mut p.to);
        std::mem::swap(&mut p.from_key, &mut p.to_key);
    }
    if !tx.remove_ticket_link(p.from.page_id, p.to.page_id, kind)? {
        return Err(Error::BadRequest(
            format!(
                "There is no link \"{} {} {}\". Read the ticket to see its links.",
                p.from_key,
                phrase(kind, true),
                p.to_key
            )
            .into(),
        ));
    }
    write_events(
        tx,
        actor,
        client,
        p.from.page_id,
        now,
        event(Some(format!("{} {}", phrase(kind, true), p.to_key)), None),
    )?;
    write_events(
        tx,
        actor,
        client,
        p.to.page_id,
        now,
        event(
            Some(format!("{} {}", phrase(kind, false), p.from_key)),
            None,
        ),
    )
}
