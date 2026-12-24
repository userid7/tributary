//! Saved filters (SPEC section 17.6f): a person's own named ticket-list queries, per space.
//! Personal: nobody else sees them, and another person's id answers as if it did not exist.

use crate::domain::spaces::{self, Role};
use crate::domain::{Error, Result};
use crate::store::{SavedFilter, Tx, User};

/// Saved filters one person may keep in one space.
pub const FILTERS_MAX: usize = 50;
const NAME_MAX: usize = 60;
const QUERY_MAX: usize = 1000;

fn clean_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("Give the filter a name."));
    }
    if name.chars().count() > NAME_MAX {
        return Err(Error::Invalid("A filter name is at most 60 characters."));
    }
    Ok(name.to_string())
}

fn clean_query(query: &str) -> Result<String> {
    let query = query.trim().trim_start_matches('?');
    if query.len() > QUERY_MAX {
        return Err(Error::Invalid("The filter is too long to save."));
    }
    Ok(query.to_string())
}

/// The person's filters in this space, by name.
pub fn list_filters(tx: &mut dyn Tx, actor: &User, key: &str) -> Result<Vec<SavedFilter>> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    tx.saved_filters(actor.id, view.space.id)
}

pub fn save_filter(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    name: &str,
    query: &str,
    now: i64,
) -> Result<SavedFilter> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let (name, query) = (clean_name(name)?, clean_query(query)?);
    if tx.saved_filters(actor.id, view.space.id)?.len() >= FILTERS_MAX {
        return Err(Error::Invalid(
            "You have 50 saved filters in this space. Delete one before saving another.",
        ));
    }
    let id = tx.add_saved_filter(actor.id, view.space.id, &name, &query, now)?;
    Ok(SavedFilter {
        id,
        name,
        query,
        created_at: now,
    })
}

pub fn rename_filter(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: i64,
    name: &str,
) -> Result<SavedFilter> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let mut filter = tx
        .saved_filter(actor.id, view.space.id, id)?
        .ok_or(Error::NotFound)?;
    filter.name = clean_name(name)?;
    tx.rename_saved_filter(id, &filter.name)?;
    Ok(filter)
}

pub fn delete_filter(tx: &mut dyn Tx, actor: &User, key: &str, id: i64) -> Result<()> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    tx.saved_filter(actor.id, view.space.id, id)?
        .ok_or(Error::NotFound)?;
    tx.delete_saved_filter(id)
}
