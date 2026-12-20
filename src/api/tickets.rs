//! Tickets (SPEC section 17.5). Thin: parse, call `domain::tickets`, serialise.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::auth::{AuthUser, ClientIp};
use super::pages::page_json;
use super::{AppState, error_response, now};
use crate::domain::Error;
use crate::domain::tickets::{
    self, NewTicket, Patch, StatusRef, TicketFilter, TicketPage, TicketPatch, TicketView,
};
use crate::store::{
    Priority, StatusCategory, TicketEvent, TicketSettings, TicketStatus, TicketSummary, TicketType,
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

/// One ticket as a list row.
pub(super) fn summary_json(s: &TicketSummary) -> Value {
    json!({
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
        "parent_id": s.parent_id.map(|p| p.0),
        "rank": s.rank,
        "resolved_at": s.resolved_at,
        "updated_at": s.updated_at,
    })
}

/// A ticket named from another ticket (epic, parent, sub-task).
fn ref_json(s: &TicketSummary) -> Value {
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

fn ticket_json(v: &TicketView) -> Value {
    let user = |u: &Option<tickets::UserRef>| {
        u.as_ref()
            .map(|u| json!({ "username": u.username, "display_name": u.display_name }))
    };
    json!({
        "page": page_json(&v.page),
        "ticket": {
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
            "epic": v.epic.as_ref().map(ref_json),
            "parent": v.parent.as_ref().map(ref_json),
            "subtasks": v.subtasks.iter().map(ref_json).collect::<Vec<_>>(),
            "fields": [],
            "rank": v.row.rank,
            "resolved_at": v.row.resolved_at,
            "external_key": v.row.external_key,
        },
        "events": v.events.iter().map(event_json).collect::<Vec<_>>(),
        "mentions_without_access": v.page.mentions_without_access,
    })
}

fn page_of_tickets_json(p: &TicketPage) -> Value {
    json!({
        "tickets": p.items.iter().map(summary_json).collect::<Vec<_>>(),
        "next_cursor": p.next_cursor,
    })
}

fn number(raw: &str) -> Result<i64, Response> {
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
    epic: Option<String>,
    #[serde(default)]
    parent: Option<String>,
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
                epic: body.epic,
                parent: body.parent,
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

fn patch_from(m: &Map<String, Value>) -> Result<TicketPatch, Error> {
    const KNOWN: [&str; 10] = [
        "type",
        "status_id",
        "status",
        "assignee",
        "priority",
        "labels",
        "due",
        "points",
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
    Ok(TicketPatch {
        kind: text("type")?.as_deref().map(kind_of).transpose()?,
        status,
        assignee: text_patch(m, "assignee")?,
        priority: text("priority")?.as_deref().map(priority_of).transpose()?,
        labels,
        due: text_patch(m, "due")?,
        points,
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
) -> Response {
    let filter = TicketFilter::from(q);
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
