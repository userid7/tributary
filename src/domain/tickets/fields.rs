//! Custom fields (SPEC section 17.1): per space, at most 20, of kind text, number, date, select or
//! user. Space admins manage the fields; editors set values with a ticket. A value is stored as
//! text in its canonical form (a number as `3.5`, a date as `YYYY-MM-DD`, a select as its option,
//! a user as the username) and every change writes one `field:<id>` event.

use serde_json::{Value, json};

use super::{Change, check_date, resolve_assignee};
use crate::domain::auth::Client;
use crate::domain::spaces::{self, Role};
use crate::domain::{Error, PageId, Result, SpaceId};
use crate::store::{FieldKind, TicketField, Tx, User};

pub const FIELDS_MAX: usize = 20;
pub const FIELD_NAME_MAX_CHARS: usize = 40;
pub const OPTIONS_MAX: usize = 50;
pub const OPTION_MAX_CHARS: usize = 60;
pub const TEXT_VALUE_MAX_CHARS: usize = 500;
const NUMBER_MAX: f64 = 1e12;

/// A field by id (the JSON API) or by name (the MCP tools).
#[derive(Debug, Clone, PartialEq)]
pub enum FieldRef {
    Id(i64),
    Name(String),
}

/// A field with the value one ticket holds in it.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldValue {
    pub field: TicketField,
    pub value: Option<String>,
}

impl FieldValue {
    /// A number as a JSON number, anything else as text, none as null.
    pub fn json_value(&self) -> Value {
        match (&self.value, self.field.kind) {
            (None, _) => Value::Null,
            (Some(v), FieldKind::Number) => v
                .parse::<f64>()
                .ok()
                .and_then(serde_json::Number::from_f64)
                .map_or(Value::Null, Value::Number),
            (Some(v), _) => json!(v),
        }
    }
}

fn field_in(fields: &[TicketField], id: i64) -> Result<&TicketField> {
    fields.iter().find(|f| f.id == id).ok_or(Error::NotFound)
}

pub(super) fn resolve_field<'a>(
    fields: &'a [TicketField],
    r: &FieldRef,
) -> Result<&'a TicketField> {
    match r {
        FieldRef::Id(id) => fields.iter().find(|f| f.id == *id),
        FieldRef::Name(n) => fields
            .iter()
            .find(|f| f.name.eq_ignore_ascii_case(n.trim())),
    }
    .ok_or(Error::Invalid(
        "There is no such custom field in this space.",
    ))
}

fn check_name(name: &str, others: &[TicketField], except: Option<i64>) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("Enter a name for the field."));
    }
    if name.chars().count() > FIELD_NAME_MAX_CHARS {
        return Err(Error::Invalid("The name can be at most 40 characters."));
    }
    if others
        .iter()
        .any(|f| Some(f.id) != except && f.name.eq_ignore_ascii_case(name))
    {
        return Err(Error::Invalid("A field with this name already exists."));
    }
    Ok(name.to_string())
}

/// 1 to 50 distinct choices of 1 to 60 characters.
fn check_options(options: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for o in options {
        let o = o.trim();
        if o.is_empty() || o.chars().count() > OPTION_MAX_CHARS {
            return Err(Error::Invalid("An option is 1 to 60 characters."));
        }
        if out.iter().any(|x| x.eq_ignore_ascii_case(o)) {
            return Err(Error::Invalid("The options must all differ."));
        }
        out.push(o.to_string());
    }
    if out.is_empty() || out.len() > OPTIONS_MAX {
        return Err(Error::Invalid("A select field has 1 to 50 options."));
    }
    Ok(out)
}

/// Viewers and above, by position.
pub fn list_fields(tx: &mut dyn Tx, actor: &User, key: &str) -> Result<Vec<TicketField>> {
    let v = spaces::require_role(tx, actor, key, Role::Viewer)?;
    tx.ticket_fields(v.space.id)
}

/// Space admins only. Audited as `ticket_field.created`. `options` is for `select` fields only.
#[allow(clippy::too_many_arguments)]
pub fn create_field(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    name: &str,
    kind: FieldKind,
    options: &[String],
    client: &Client,
    now: i64,
) -> Result<TicketField> {
    let v = spaces::require_role(tx, actor, key, Role::Admin)?;
    let fields = tx.ticket_fields(v.space.id)?;
    if fields.len() >= FIELDS_MAX {
        return Err(Error::Invalid("A space can have at most 20 custom fields."));
    }
    let name = check_name(name, &fields, None)?;
    let options = match kind {
        FieldKind::Select => check_options(options)?,
        _ if options.is_empty() => Vec::new(),
        _ => return Err(Error::Invalid("Only a select field has options.")),
    };
    let position = fields.iter().map(|f| f.position + 1).max().unwrap_or(0);
    let id = tx.add_ticket_field(v.space.id, &name, kind, &options, position)?;
    super::audit(
        tx,
        actor,
        client,
        now,
        v.space.id,
        "ticket_field.created",
        ("ticket_field", Some(id)),
        json!({ "name": name, "kind": kind.as_str(), "options": options }),
    )?;
    Ok(field_in(&tx.ticket_fields(v.space.id)?, id)?.clone())
}

/// Space admins only. The kind never changes. New `options` must keep every option a ticket
/// still uses. Audited as `ticket_field.updated`.
#[allow(clippy::too_many_arguments)]
pub fn update_field(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: i64,
    name: Option<&str>,
    options: Option<&[String]>,
    client: &Client,
    now: i64,
) -> Result<TicketField> {
    let v = spaces::require_role(tx, actor, key, Role::Admin)?;
    let fields = tx.ticket_fields(v.space.id)?;
    let old = field_in(&fields, id)?.clone();
    let new_name = match name {
        Some(n) => check_name(n, &fields, Some(id))?,
        None => old.name.clone(),
    };
    let new_options = match options {
        None => old.options.clone(),
        Some(_) if old.kind != FieldKind::Select => {
            return Err(Error::Invalid("Only a select field has options."));
        }
        Some(o) => check_options(o)?,
    };
    if let Some(used) = tx
        .field_used_values(id)?
        .into_iter()
        .find(|u| !new_options.contains(u) && old.kind == FieldKind::Select)
    {
        return Err(Error::BadRequest(
            format!("Tickets still use the option \"{used}\"; change them first.").into(),
        ));
    }
    if new_name == old.name && new_options == old.options {
        return Ok(old);
    }
    tx.update_ticket_field(id, &new_name, &new_options)?;
    super::audit(
        tx,
        actor,
        client,
        now,
        v.space.id,
        "ticket_field.updated",
        ("ticket_field", Some(id)),
        json!({
            "before": { "name": old.name, "options": old.options },
            "after": { "name": new_name, "options": new_options },
        }),
    )?;
    Ok(field_in(&tx.ticket_fields(v.space.id)?, id)?.clone())
}

/// Space admins only. `ids` must list every field of the space once. Audited as
/// `ticket_field.updated`.
pub fn reorder_fields(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    ids: &[i64],
    client: &Client,
    now: i64,
) -> Result<Vec<TicketField>> {
    let v = spaces::require_role(tx, actor, key, Role::Admin)?;
    let fields = tx.ticket_fields(v.space.id)?;
    let mut have: Vec<i64> = fields.iter().map(|f| f.id).collect();
    let mut want = ids.to_vec();
    have.sort_unstable();
    want.sort_unstable();
    if have != want {
        return Err(Error::Invalid(
            "List every field of the space exactly once.",
        ));
    }
    tx.set_ticket_field_order(ids)?;
    super::audit(
        tx,
        actor,
        client,
        now,
        v.space.id,
        "ticket_field.updated",
        ("ticket_field", None),
        json!({ "order": ids }),
    )?;
    tx.ticket_fields(v.space.id)
}

/// Space admins only. Deletes the field and its value on every ticket, and only with `confirm`;
/// returns how many values went. Audited as `ticket_field.deleted`.
pub fn delete_field(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: i64,
    confirm: bool,
    client: &Client,
    now: i64,
) -> Result<i64> {
    let v = spaces::require_role(tx, actor, key, Role::Admin)?;
    let old = field_in(&tx.ticket_fields(v.space.id)?, id)?.clone();
    if !confirm {
        return Err(Error::Invalid(
            "Deleting a field also deletes its value on every ticket. Confirm to go on.",
        ));
    }
    let removed = tx.delete_ticket_field(id)?;
    super::audit(
        tx,
        actor,
        client,
        now,
        v.space.id,
        "ticket_field.deleted",
        ("ticket_field", Some(id)),
        json!({ "name": old.name, "kind": old.kind.as_str(), "values_removed": removed }),
    )?;
    Ok(removed)
}

// ---- values ---------------------------------------------------------------------------------

/// The canonical stored form of `raw` for the field, or `None` when it is empty (a clear). With
/// `strict` a user must be an active person who can see the space; a filter only lower-cases.
pub(super) fn check_value(
    tx: &mut dyn Tx,
    actor: &User,
    space: SpaceId,
    f: &TicketField,
    raw: &str,
    strict: bool,
) -> Result<Option<String>> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let bad = |msg: &'static str| Error::Invalid(msg);
    Ok(Some(match f.kind {
        FieldKind::Text => {
            if raw.chars().count() > TEXT_VALUE_MAX_CHARS {
                return Err(bad("A text value can be at most 500 characters."));
            }
            raw.to_string()
        }
        FieldKind::Number => match raw.parse::<f64>() {
            Ok(n) if n.is_finite() && n.abs() <= NUMBER_MAX => format!("{n}"),
            _ => return Err(bad("The value is not a number.")),
        },
        FieldKind::Date => check_date(raw, "The value is a date like 2026-12-31.")?,
        FieldKind::Select => f
            .options
            .iter()
            .find(|o| o.eq_ignore_ascii_case(raw))
            .cloned()
            .ok_or(bad("The value is not one of the field's options."))?,
        FieldKind::User if !strict => raw.to_lowercase(),
        FieldKind::User => {
            let id = resolve_assignee(tx, actor, space, raw)?;
            tx.user(id)?
                .ok_or(bad("There is no such person."))?
                .username
        }
    }))
}

/// Sets the listed values of a ticket (`None` clears one), writing a `field:<id>` change for each
/// that really differs.
pub(super) fn apply_values(
    tx: &mut dyn Tx,
    actor: &User,
    space: SpaceId,
    page: PageId,
    values: &[(FieldRef, Option<String>)],
    changes: &mut Vec<Change>,
) -> Result<()> {
    if values.is_empty() {
        return Ok(());
    }
    let fields = tx.ticket_fields(space)?;
    let mut held = tx.ticket_field_values(page)?;
    for (r, raw) in values {
        let f = resolve_field(&fields, r)?;
        let new = match raw {
            Some(raw) => check_value(tx, actor, space, f, raw, true)?,
            None => None,
        };
        let old = held
            .iter()
            .find(|(id, _)| *id == f.id)
            .map(|(_, v)| v.clone());
        if new == old {
            continue;
        }
        tx.set_ticket_field_value(page, f.id, new.as_deref())?;
        held.retain(|(id, _)| *id != f.id);
        held.extend(new.clone().map(|v| (f.id, v)));
        changes.push(Change {
            field: format!("field:{}", f.id),
            old,
            new,
        });
    }
    Ok(())
}

/// Every field of the space with the ticket's value, by field position.
pub(super) fn values_of(tx: &mut dyn Tx, space: SpaceId, page: PageId) -> Result<Vec<FieldValue>> {
    let held = tx.ticket_field_values(page)?;
    Ok(tx
        .ticket_fields(space)?
        .into_iter()
        .map(|field| FieldValue {
            value: held
                .iter()
                .find(|(id, _)| *id == field.id)
                .map(|(_, v)| v.clone()),
            field,
        })
        .collect())
}
