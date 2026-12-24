//! Tickets (SPEC section 17.5). Thin: parse, call `domain::tickets`, serialise.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::auth::{AuthUser, ClientIp};
use super::pages::page_json;
use super::ticket_links::link_json;
use super::{AppState, error_response, now};
use crate::domain::Error;
use crate::domain::tickets::{
    self, Burndown, FieldRef, FieldValue, MoveTo, NewTicket, Patch, SprintPatch, SprintRef,
    SprintView, StatusRef, TicketFilter, TicketPage, TicketPatch, TicketView,
};
use crate::store::{
    FieldKind, Priority, StatusCategory, TicketEvent, TicketField, TicketSettings, TicketStatus,
    TicketSummary, TicketType,
};

fn status_json(s: &TicketStatus) -> Value {
    json!({
        "id": s.id,
        "name": s.name,
        "category": s.category.as_str(),
        "position": s.position,
    })
}

fn settings_json(s: &TicketSettings) -> Value {
    json!({ "enabled": s.enabled, "prefix": s.prefix })
}

fn assignee_json(a: &Option<(String, String)>) -> Value {
    match a {
        Some((username, display_name)) => {
            json!({ "username": username, "display_name": display_name })
        }
        None => Value::Null,
    }
}

/// One ticket as a list row. `fields` (the values that are set) and `progress` (epics only; the
/// key is absent on other rows) come from the list queries; see `page_of_tickets_json`.
pub(super) fn summary_json(s: &TicketSummary) -> Value {
    let mut row = json!({
        "id": s.page_id.0,
        "key": s.key(),
        "number": s.number,
        "space_key": s.space_key,
        "title": s.title,
        "slug": s.slug,
        "type": s.kind.as_str(),
        "status": { "id": s.status_id, "name": s.status, "category": s.category.as_str() },
        "assignee": assignee_json(&s.assignee),
        "priority": s.priority.as_str(),
        "labels": s.labels,
        "due": s.due,
        "points": s.points,
        "sprint": s.sprint_id,
        "epic_id": s.epic_id.map(|p| p.0),
        "epic_key": s.epic_key,
        "parent_id": s.parent_id.map(|p| p.0),
        "rank": s.rank,
        "resolved_at": s.resolved_at,
        "updated_at": s.updated_at,
        "fields": [],
        "blocked_by": s.blocked_by,
    });
    if let Some(p) = &s.progress {
        row["progress"] = json!({
            "done": p.done,
            "total": p.total,
            "done_points": p.done_points,
            "total_points": p.total_points,
        });
    }
    row
}

/// A ticket named from another ticket (epic, parent, sub-task, link).
pub(super) fn ref_json(s: &TicketSummary) -> Value {
    json!({
        "id": s.page_id.0,
        "key": s.key(),
        "title": s.title,
        "type": s.kind.as_str(),
        "status": { "id": s.status_id, "name": s.status, "category": s.category.as_str() },
    })
}

fn event_json(e: &TicketEvent) -> Value {
    json!({
        "id": e.id,
        "at": e.at,
        "actor": e.actor_username.as_ref().map(|u| json!({
            "username": u,
            "display_name": e.actor_display_name,
        })),
        "via": e.actor_via,
        "field": e.field,
        "old": e.old,
        "new": e.new,
    })
}

/// The work fields of a ticket (the `ticket` object of the ticket routes and of a ticket page).
pub(super) fn fields_json(v: &TicketView) -> Value {
    let user = |u: &Option<tickets::UserRef>| {
        u.as_ref()
            .map(|u| json!({ "username": u.username, "display_name": u.display_name }))
    };
    json!({
        "key": v.key,
        "number": v.row.number,
        "type": v.row.kind.as_str(),
        "status": status_json(&v.status),
        "assignee": user(&v.assignee),
        "reporter": user(&v.reporter),
        "priority": v.row.priority.as_str(),
        "labels": v.labels,
        "due": v.row.due,
        "points": v.row.points,
        "sprint": v.row.sprint_id,
        "sprint_name": v.sprint.as_ref().map(|s| s.name.clone()),
        "epic": v.epic.as_ref().map(ref_json),
        "parent": v.parent.as_ref().map(ref_json),
        "subtasks": v.subtasks.iter().map(ref_json).collect::<Vec<_>>(),
        "fields": v.fields.iter().map(|f| json!({
            "id": f.field.id,
            "name": f.field.name,
            "kind": f.field.kind.as_str(),
            "value": f.json_value(),
        })).collect::<Vec<_>>(),
        "rank": v.row.rank,
        "resolved_at": v.row.resolved_at,
        "external_key": v.row.external_key,
        "links": v.links.iter().map(link_json).collect::<Vec<_>>(),
    })
}

fn ticket_json(v: &TicketView) -> Value {
    json!({
        "page": page_json(&v.page),
        "ticket": fields_json(v),
        "events": v.events.iter().map(event_json).collect::<Vec<_>>(),
        "mentions_without_access": v.page.mentions_without_access,
    })
}

fn page_of_tickets_json(p: &TicketPage) -> Value {
    let rows = p.items.iter().map(|s| {
        let mut row = summary_json(s);
        // Same shape as the single ticket's `fields`; values of fields the page does not know
        // (the cross-space list) are left out.
        row["fields"] = s
            .fields
            .iter()
            .filter_map(|(id, value)| {
                let field = p.fields.iter().find(|f| f.id == *id)?;
                let fv = FieldValue {
                    field: field.clone(),
                    value: Some(value.clone()),
                };
                Some(json!({
                    "id": field.id,
                    "name": field.name,
                    "kind": field.kind.as_str(),
                    "value": fv.json_value(),
                }))
            })
            .collect();
        row
    });
    json!({
        "tickets": rows.collect::<Vec<_>>(),
        "next_cursor": p.next_cursor,
    })
}

pub(super) fn number(raw: &str) -> Result<i64, Response> {
    raw.parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| error_response(Error::NotFound))
}

fn bad(msg: String) -> Error {
    Error::BadRequest(msg.into())
}

fn category(raw: &str) -> Result<StatusCategory, Error> {
    StatusCategory::parse(raw.trim())
        .ok_or(Error::Invalid("The category is todo, in_progress or done."))
}

// ---- settings -------------------------------------------------------------------------------

pub async fn get_settings(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
) -> Response {
    match st
        .db
        .read(move |tx| tickets::settings(tx, &user, &key))
        .await
    {
        Ok(s) => Json(settings_json(&s)).into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsBody {
    #[serde(default)]
    enabled: Option<bool>,
    #[serde(default)]
    prefix: Option<String>,
}

pub async fn put_settings(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path(key): Path<String>,
    Json(body): Json<SettingsBody>,
) -> Response {
    match st
        .db
        .write(move |tx| {
            tickets::set_settings(
                tx,
                &user,
                &key,
                body.enabled,
                body.prefix.as_deref(),
                &client,
                now(),
            )
        })
        .await
    {
        Ok(s) => Json(settings_json(&s)).into_response(),
        Err(e) => error_response(e),
    }
}

// ---- statuses -------------------------------------------------------------------------------

pub async fn list_statuses(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
) -> Response {
    match st
        .db
        .read(move |tx| tickets::list_statuses(tx, &user, &key))
        .await
    {
        Ok(list) => Json(json!({ "statuses": list.iter().map(status_json).collect::<Vec<_>>() }))
            .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusBody {
    name: String,
    category: String,
}

pub async fn create_status(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path(key): Path<String>,
    Json(body): Json<StatusBody>,
) -> Response {
    let made = st
        .db
        .write(move |tx| {
            tickets::create_status(
                tx,
                &user,
                &key,
                &body.name,
                category(&body.category)?,
                &client,
                now(),
            )
        })
        .await;
    match made {
        Ok(s) => (
            StatusCode::CREATED,
            Json(json!({ "status": status_json(&s) })),
        )
            .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusPatchBody {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    category: Option<String>,
}

pub async fn update_status(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
    Json(body): Json<StatusPatchBody>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    let done = st
        .db
        .write(move |tx| {
            let cat = body.category.as_deref().map(category).transpose()?;
            tickets::update_status(
                tx,
                &user,
                &key,
                id,
                body.name.as_deref(),
                cat,
                &client,
                now(),
            )
        })
        .await;
    match done {
        Ok(s) => Json(json!({ "status": status_json(&s) })).into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct DeleteStatusQuery {
    #[serde(default)]
    move_to: Option<i64>,
}

pub async fn delete_status(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
    Query(q): Query<DeleteStatusQuery>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .write(move |tx| tickets::delete_status(tx, &user, &key, id, q.move_to, &client, now()))
        .await
    {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderBody {
    ids: Vec<i64>,
}

pub async fn order_statuses(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path(key): Path<String>,
    Json(body): Json<OrderBody>,
) -> Response {
    match st
        .db
        .write(move |tx| tickets::reorder_statuses(tx, &user, &key, &body.ids, &client, now()))
        .await
    {
        Ok(list) => Json(json!({ "statuses": list.iter().map(status_json).collect::<Vec<_>>() }))
            .into_response(),
        Err(e) => error_response(e),
    }
}

// ---- tickets --------------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateBody {
    title: String,
    #[serde(default)]
    markdown: String,
    #[serde(default, rename = "type")]
    kind: Option<String>,
    #[serde(default)]
    status_id: Option<i64>,
    #[serde(default)]
    assignee: Option<String>,
    #[serde(default)]
    priority: Option<String>,
    #[serde(default)]
    labels: Vec<String>,
    #[serde(default)]
    due: Option<String>,
    #[serde(default)]
    points: Option<f64>,
    #[serde(default)]
    sprint_id: Option<i64>,
    #[serde(default)]
    fields: Option<Map<String, Value>>,
    #[serde(default)]
    epic: Option<String>,
    #[serde(default)]
    parent: Option<String>,
}

/// `{"<field id>": value}`: text, a number, or null to clear.
fn field_values(m: &Map<String, Value>) -> Result<Vec<(FieldRef, Option<String>)>, Error> {
    m.iter()
        .map(|(k, v)| {
            let id = k
                .parse::<i64>()
                .map_err(|_| bad("fields is keyed by field id.".into()))?;
            let value = match v {
                Value::Null => None,
                Value::String(s) => Some(s.clone()),
                Value::Number(n) => Some(n.to_string()),
                _ => {
                    return Err(bad(format!(
                        "The value of field {k} is text, a number or null."
                    )));
                }
            };
            Ok((FieldRef::Id(id), value))
        })
        .collect()
}

fn kind_of(raw: &str) -> Result<TicketType, Error> {
    TicketType::parse(raw.trim()).ok_or(Error::Invalid(
        "The type is task, story, bug, epic or subtask.",
    ))
}

fn priority_of(raw: &str) -> Result<Priority, Error> {
    Priority::parse(raw.trim()).ok_or(Error::Invalid(
        "The priority is lowest, low, medium, high or highest.",
    ))
}

pub async fn create(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path(key): Path<String>,
    Json(body): Json<CreateBody>,
) -> Response {
    let made = st
        .db
        .write(move |tx| {
            let new = NewTicket {
                title: body.title,
                markdown: body.markdown,
                kind: body.kind.as_deref().map(kind_of).transpose()?,
                status: body.status_id.map(StatusRef::Id),
                assignee: body.assignee,
                priority: body.priority.as_deref().map(priority_of).transpose()?,
                labels: body.labels,
                due: body.due,
                points: body.points,
                sprint: body.sprint_id.map(SprintRef::Id),
                fields: body
                    .fields
                    .as_ref()
                    .map(field_values)
                    .transpose()?
                    .unwrap_or_default(),
                epic: body.epic,
                parent: body.parent,
                external_key: None,
            };
            tickets::create_ticket(tx, &user, &key, new, &client, now())
        })
        .await;
    match made {
        Ok(v) => (StatusCode::CREATED, Json(ticket_json(&v))).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn get(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, n)): Path<(String, String)>,
) -> Response {
    let n = match number(&n) {
        Ok(n) => n,
        Err(r) => return r,
    };
    match st
        .db
        .read(move |tx| tickets::get_ticket(tx, &user, &key, n))
        .await
    {
        Ok(v) => Json(ticket_json(&v)).into_response(),
        Err(e) => error_response(e),
    }
}

fn text_patch(m: &Map<String, Value>, name: &str) -> Result<Patch<String>, Error> {
    match m.get(name) {
        None => Ok(Patch::Keep),
        Some(Value::Null) => Ok(Patch::Clear),
        Some(Value::String(s)) => Ok(Patch::Set(s.clone())),
        Some(_) => Err(bad(format!("{name} must be text or null."))),
    }
}

pub(super) fn patch_from(m: &Map<String, Value>) -> Result<TicketPatch, Error> {
    const KNOWN: [&str; 12] = [
        "type",
        "status_id",
        "status",
        "assignee",
        "priority",
        "labels",
        "due",
        "points",
        "sprint_id",
        "fields",
        "epic",
        "parent",
    ];
    if let Some(k) = m.keys().find(|k| !KNOWN.contains(&k.as_str())) {
        return Err(bad(format!("Unknown field: {k}.")));
    }
    let text = |name: &str| -> Result<Option<String>, Error> {
        match m.get(name) {
            None => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(_) => Err(bad(format!("{name} must be text."))),
        }
    };
    let status = match (m.get("status_id"), text("status")?) {
        (Some(_), Some(_)) => return Err(bad("Pass status_id or status, not both.".into())),
        (Some(v), None) => Some(StatusRef::Id(
            v.as_i64()
                .ok_or_else(|| bad("status_id must be a number.".into()))?,
        )),
        (None, Some(name)) => Some(StatusRef::Name(name)),
        (None, None) => None,
    };
    let labels = match m.get("labels") {
        None => None,
        Some(Value::Array(a)) => Some(
            a.iter()
                .map(|v| v.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| bad("labels must be a list of text.".into()))?,
        ),
        Some(_) => return Err(bad("labels must be a list of text.".into())),
    };
    let points = match m.get("points") {
        None => Patch::Keep,
        Some(Value::Null) => Patch::Clear,
        Some(v) => Patch::Set(
            v.as_f64()
                .ok_or_else(|| bad("points must be a number or null.".into()))?,
        ),
    };
    let sprint = match m.get("sprint_id") {
        None => Patch::Keep,
        Some(Value::Null) => Patch::Clear,
        Some(v) => {
            Patch::Set(SprintRef::Id(v.as_i64().ok_or_else(|| {
                bad("sprint_id must be a number or null.".into())
            })?))
        }
    };
    let fields = match m.get("fields") {
        None => Vec::new(),
        Some(Value::Object(o)) => field_values(o)?,
        Some(_) => return Err(bad("fields must be an object keyed by field id.".into())),
    };
    Ok(TicketPatch {
        kind: text("type")?.as_deref().map(kind_of).transpose()?,
        status,
        assignee: text_patch(m, "assignee")?,
        priority: text("priority")?.as_deref().map(priority_of).transpose()?,
        labels,
        due: text_patch(m, "due")?,
        points,
        sprint,
        fields,
        epic: text_patch(m, "epic")?,
        parent: text_patch(m, "parent")?,
    })
}

pub async fn patch(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, n)): Path<(String, String)>,
    Json(body): Json<Map<String, Value>>,
) -> Response {
    let n = match number(&n) {
        Ok(n) => n,
        Err(r) => return r,
    };
    let patch = match patch_from(&body) {
        Ok(p) => p,
        Err(e) => return error_response(e),
    };
    match st
        .db
        .write(move |tx| tickets::update_ticket(tx, &user, &key, n, patch, &client, now()))
        .await
    {
        Ok(v) => Json(ticket_json(&v)).into_response(),
        Err(e) => error_response(e),
    }
}

// ---- custom fields --------------------------------------------------------------------------

fn field_json(f: &TicketField) -> Value {
    json!({
        "id": f.id,
        "name": f.name,
        "kind": f.kind.as_str(),
        "options": f.options,
        "position": f.position,
    })
}

pub async fn list_fields(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
) -> Response {
    match st
        .db
        .read(move |tx| tickets::list_fields(tx, &user, &key))
        .await
    {
        Ok(l) => {
            Json(json!({ "fields": l.iter().map(field_json).collect::<Vec<_>>() })).into_response()
        }
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldBody {
    name: String,
    kind: String,
    #[serde(default)]
    options: Vec<String>,
}

pub async fn create_field(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path(key): Path<String>,
    Json(b): Json<FieldBody>,
) -> Response {
    let made = st
        .db
        .write(move |tx| {
            let kind = FieldKind::parse(b.kind.trim()).ok_or(Error::Invalid(
                "The kind is text, number, date, select or user.",
            ))?;
            tickets::create_field(tx, &user, &key, &b.name, kind, &b.options, &client, now())
        })
        .await;
    match made {
        Ok(f) => (
            StatusCode::CREATED,
            Json(json!({ "field": field_json(&f) })),
        )
            .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldPatchBody {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    options: Option<Vec<String>>,
}

pub async fn update_field(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
    Json(b): Json<FieldPatchBody>,
) -> Response {
    let id = match number(&id) {
        Ok(n) => n,
        Err(r) => return r,
    };
    let done = st
        .db
        .write(move |tx| {
            tickets::update_field(
                tx,
                &user,
                &key,
                id,
                b.name.as_deref(),
                b.options.as_deref(),
                &client,
                now(),
            )
        })
        .await;
    match done {
        Ok(f) => Json(json!({ "field": field_json(&f) })).into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct DeleteFieldQuery {
    #[serde(default)]
    confirm: bool,
}

pub async fn delete_field(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
    Query(q): Query<DeleteFieldQuery>,
) -> Response {
    let id = match number(&id) {
        Ok(n) => n,
        Err(r) => return r,
    };
    match st
        .db
        .write(move |tx| tickets::delete_field(tx, &user, &key, id, q.confirm, &client, now()))
        .await
    {
        Ok(n) => Json(json!({ "ok": true, "values_removed": n })).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn order_fields(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path(key): Path<String>,
    Json(body): Json<OrderBody>,
) -> Response {
    match st
        .db
        .write(move |tx| tickets::reorder_fields(tx, &user, &key, &body.ids, &client, now()))
        .await
    {
        Ok(l) => {
            Json(json!({ "fields": l.iter().map(field_json).collect::<Vec<_>>() })).into_response()
        }
        Err(e) => error_response(e),
    }
}

// ---- sprints --------------------------------------------------------------------------------

fn sprint_json(v: &SprintView) -> Value {
    let s = &v.sprint;
    json!({
        "id": s.id,
        "name": s.name,
        "goal": s.goal,
        "starts_on": s.starts_on,
        "ends_on": s.ends_on,
        "state": s.state.as_str(),
        "closed_at": s.closed_at,
        "totals": {
            "tickets": v.totals.tickets,
            "done_tickets": v.totals.done_tickets,
            "points": v.totals.points,
            "done_points": v.totals.done_points,
        },
    })
}

fn sprint_id(raw: &str) -> Result<i64, Response> {
    number(raw)
}

pub async fn list_sprints(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
) -> Response {
    match st
        .db
        .read(move |tx| tickets::list_sprints(tx, &user, &key))
        .await
    {
        Ok(l) => Json(json!({ "sprints": l.iter().map(sprint_json).collect::<Vec<_>>() }))
            .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SprintBody {
    name: String,
    #[serde(default)]
    goal: String,
    #[serde(default)]
    starts_on: Option<String>,
    #[serde(default)]
    ends_on: Option<String>,
}

pub async fn create_sprint(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
    Json(b): Json<SprintBody>,
) -> Response {
    let made = st
        .db
        .write(move |tx| {
            tickets::create_sprint(
                tx,
                &user,
                &key,
                &b.name,
                &b.goal,
                b.starts_on.as_deref(),
                b.ends_on.as_deref(),
            )
        })
        .await;
    match made {
        Ok(v) => (
            StatusCode::CREATED,
            Json(json!({ "sprint": sprint_json(&v) })),
        )
            .into_response(),
        Err(e) => error_response(e),
    }
}

fn sprint_patch(m: &Map<String, Value>) -> Result<SprintPatch, Error> {
    const KNOWN: [&str; 4] = ["name", "goal", "starts_on", "ends_on"];
    if let Some(k) = m.keys().find(|k| !KNOWN.contains(&k.as_str())) {
        return Err(bad(format!("Unknown field: {k}.")));
    }
    let text = |name: &str| match m.get(name) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(bad(format!("{name} must be text."))),
    };
    Ok(SprintPatch {
        name: text("name")?,
        goal: text("goal")?,
        starts_on: text_patch(m, "starts_on")?,
        ends_on: text_patch(m, "ends_on")?,
    })
}

pub async fn patch_sprint(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, id)): Path<(String, String)>,
    Json(body): Json<Map<String, Value>>,
) -> Response {
    let id = match sprint_id(&id) {
        Ok(n) => n,
        Err(r) => return r,
    };
    let patch = match sprint_patch(&body) {
        Ok(p) => p,
        Err(e) => return error_response(e),
    };
    match st
        .db
        .write(move |tx| tickets::update_sprint(tx, &user, &key, id, patch))
        .await
    {
        Ok(v) => Json(json!({ "sprint": sprint_json(&v) })).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn start_sprint(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
) -> Response {
    let id = match sprint_id(&id) {
        Ok(n) => n,
        Err(r) => return r,
    };
    match st
        .db
        .write(move |tx| tickets::start_sprint(tx, &user, &key, id, &client, now()))
        .await
    {
        Ok(v) => Json(json!({ "sprint": sprint_json(&v) })).into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloseBody {
    /// `"backlog"` or the id of a planned sprint (a number or numeric text).
    move_to: Value,
}

fn move_to_of(v: &Value) -> Result<MoveTo, Error> {
    match v {
        Value::String(s) if s == "backlog" => Ok(MoveTo::Backlog),
        Value::String(s) => s
            .parse()
            .map(MoveTo::Sprint)
            .map_err(|_| bad("move_to is backlog or the id of a planned sprint.".into())),
        Value::Number(n) => n
            .as_i64()
            .map(MoveTo::Sprint)
            .ok_or_else(|| bad("move_to is backlog or the id of a planned sprint.".into())),
        _ => Err(bad(
            "move_to is backlog or the id of a planned sprint.".into()
        )),
    }
}

pub async fn close_sprint(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
    Json(body): Json<CloseBody>,
) -> Response {
    let id = match sprint_id(&id) {
        Ok(n) => n,
        Err(r) => return r,
    };
    match st
        .db
        .write(move |tx| {
            let to = move_to_of(&body.move_to)?;
            tickets::close_sprint(tx, &user, &key, id, to, &client, now())
        })
        .await
    {
        Ok(v) => Json(json!({ "sprint": sprint_json(&v) })).into_response(),
        Err(e) => error_response(e),
    }
}

fn series(points: &[(String, f64)]) -> Vec<Value> {
    points
        .iter()
        .map(|(date, remaining)| json!({ "date": date, "remaining": remaining }))
        .collect()
}

fn burndown_json(b: &Burndown) -> Value {
    json!({
        "unit": b.unit,
        "days": series(&b.days),
        "ideal": series(&b.ideal),
        "total": b.total,
    })
}

#[derive(Deserialize)]
pub struct BurndownQuery {
    /// The asker's own calendar day, `YYYY-MM-DD` (SPEC 17.1).
    today: Option<String>,
}

pub async fn sprint_burndown(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, id)): Path<(String, String)>,
    Query(q): Query<BurndownQuery>,
) -> Response {
    let id = match sprint_id(&id) {
        Ok(n) => n,
        Err(r) => return r,
    };
    match st
        .db
        .read(move |tx| tickets::burndown(tx, &user, &key, id, now(), q.today.as_deref()))
        .await
    {
        Ok(b) => Json(burndown_json(&b)).into_response(),
        Err(e) => error_response(e),
    }
}

// ---- reports (SPEC 17.9) --------------------------------------------------------------------

pub async fn velocity_report(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
) -> Response {
    match st
        .db
        .read(move |tx| tickets::velocity(tx, &user, &key))
        .await
    {
        Ok(v) => Json(json!({
            "unit": v.unit,
            "sprints": v.sprints.iter().map(|r| json!({
                "id": r.sprint.id,
                "name": r.sprint.name,
                "starts_on": r.sprint.starts_on,
                "ends_on": r.sprint.ends_on,
                "closed_at": r.sprint.closed_at,
                "committed": r.committed,
                "completed": r.completed,
            })).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct FlowQuery {
    days: Option<String>,
    /// The asker's own calendar day, `YYYY-MM-DD` (SPEC 17.9).
    today: Option<String>,
}

pub async fn flow_report(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
    Query(q): Query<FlowQuery>,
) -> Response {
    let days = match q.days.as_deref().map(str::parse::<i64>).transpose() {
        Ok(d) => d,
        Err(_) => return error_response(bad("days is 14, 30 or 90.".into())),
    };
    match st
        .db
        .read(move |tx| tickets::flow(tx, &user, &key, days, now(), q.today.as_deref()))
        .await
    {
        Ok(days) => Json(json!({
            "days": days.iter().map(|d| json!({
                "date": d.date,
                "todo": d.todo,
                "in_progress": d.in_progress,
                "done": d.done,
            })).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveBody {
    status_id: i64,
    #[serde(default)]
    before: Option<String>,
    #[serde(default)]
    after: Option<String>,
}

pub async fn move_ticket(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, n)): Path<(String, String)>,
    Json(body): Json<MoveBody>,
) -> Response {
    let n = match number(&n) {
        Ok(n) => n,
        Err(r) => return r,
    };
    match st
        .db
        .write(move |tx| {
            tickets::move_ticket(
                tx,
                &user,
                &key,
                n,
                &StatusRef::Id(body.status_id),
                body.before.as_deref(),
                body.after.as_deref(),
                &client,
                now(),
            )
        })
        .await
    {
        Ok(v) => Json(ticket_json(&v)).into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct ListQuery {
    status: Option<String>,
    category: Option<String>,
    assignee: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    label: Option<String>,
    priority: Option<String>,
    sprint: Option<String>,
    epic: Option<String>,
    parent: Option<String>,
    q: Option<String>,
    sort: Option<String>,
    order: Option<String>,
    limit: Option<u32>,
    cursor: Option<String>,
}

impl From<ListQuery> for TicketFilter {
    fn from(q: ListQuery) -> Self {
        TicketFilter {
            status: q.status,
            category: q.category,
            assignee: q.assignee,
            kind: q.kind,
            label: q.label,
            priority: q.priority,
            sprint: q.sprint,
            epic: q.epic,
            parent: q.parent,
            fields: Vec::new(),
            q: q.q,
            sort: q.sort,
            order: q.order,
            limit: q.limit,
            cursor: q.cursor,
        }
    }
}

pub async fn list(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
    Query(q): Query<ListQuery>,
    Query(pairs): Query<Vec<(String, String)>>,
) -> Response {
    let mut filter = TicketFilter::from(q);
    // `field:<id>=value` keys are open-ended, so they are read from the raw pairs.
    filter.fields = pairs
        .iter()
        .filter_map(|(k, v)| {
            let id = k.strip_prefix("field:")?.parse().ok()?;
            Some((FieldRef::Id(id), v.clone()))
        })
        .collect();
    match st
        .db
        .read(move |tx| tickets::list_tickets(tx, &user, &key, &filter))
        .await
    {
        Ok(p) => Json(page_of_tickets_json(&p)).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn mine(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Query(q): Query<ListQuery>,
) -> Response {
    let filter = TicketFilter::from(q);
    match st
        .db
        .read(move |tx| tickets::my_tickets(tx, &user, &filter))
        .await
    {
        Ok(p) => Json(page_of_tickets_json(&p)).into_response(),
        Err(e) => error_response(e),
    }
}

#[cfg(test)]
mod tests;
