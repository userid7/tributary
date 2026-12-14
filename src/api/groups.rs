//! Site admin group management. Thin: parse, call `domain::groups`, serialise.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::{AuthUser, ClientIp};
use super::{AppState, error_response, now};
use crate::domain::{Error, GroupId, groups};
use crate::store::GroupSummary;

pub(super) fn group_json(g: &GroupSummary) -> Value {
    json!({
        "id": g.group.id.0,
        "name": g.group.name,
        "description": g.group.description,
        "created_at": g.group.created_at,
        "member_count": g.member_count,
    })
}

fn parse_group_id(raw: &str) -> Result<GroupId, Response> {
    raw.parse::<i64>()
        .map(GroupId)
        .map_err(|_| error_response(Error::NotFound))
}

pub async fn list(State(st): State<AppState>, AuthUser(actor): AuthUser) -> Response {
    match st.db.read(move |tx| groups::list_groups(tx, &actor)).await {
        Ok(list) => Json(json!({
            "groups": list.iter().map(group_json).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct CreateBody {
    name: String,
    #[serde(default)]
    description: String,
}

pub async fn create(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    ClientIp(client): ClientIp,
    Json(body): Json<CreateBody>,
) -> Response {
    let made = st
        .db
        .write(move |tx| {
            groups::create_group(tx, &actor, &body.name, &body.description, &client, now())
        })
        .await;
    match made {
        Ok(g) => (
            StatusCode::CREATED,
            Json(json!({ "group": group_json(&g) })),
        )
            .into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn detail(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    Path(raw_id): Path<String>,
) -> Response {
    let id = match parse_group_id(&raw_id) {
        Ok(id) => id,
        Err(res) => return res,
    };
    match st
        .db
        .read(move |tx| groups::group_detail(tx, &actor, id))
        .await
    {
        Ok(d) => Json(json!({
            "group": group_json(&d.group),
            "members": d.members.iter().map(|m| json!({
                "id": m.user_id.0,
                "username": m.username,
                "display_name": m.display_name,
                "status": if m.deactivated_at.is_some() { "deactivated" } else { "active" },
            })).collect::<Vec<_>>(),
            "spaces": d.spaces.iter().map(|s| json!({
                "key": s.space.key,
                "name": s.space.name,
                "role": s.role.as_str(),
            })).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct RenameBody {
    name: String,
}

pub async fn rename(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    ClientIp(client): ClientIp,
    Path(raw_id): Path<String>,
    Json(body): Json<RenameBody>,
) -> Response {
    let id = match parse_group_id(&raw_id) {
        Ok(id) => id,
        Err(res) => return res,
    };
    let done = st
        .db
        .write(move |tx| groups::rename_group(tx, &actor, id, &body.name, &client, now()))
        .await;
    match done {
        Ok(g) => Json(json!({ "group": group_json(&g) })).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn delete(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    ClientIp(client): ClientIp,
    Path(raw_id): Path<String>,
) -> Response {
    let id = match parse_group_id(&raw_id) {
        Ok(id) => id,
        Err(res) => return res,
    };
    let done = st
        .db
        .write(move |tx| groups::delete_group(tx, &actor, id, &client, now()))
        .await;
    match done {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct MemberBody {
    username: String,
}

pub async fn add_member(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    ClientIp(client): ClientIp,
    Path(raw_id): Path<String>,
    Json(body): Json<MemberBody>,
) -> Response {
    let id = match parse_group_id(&raw_id) {
        Ok(id) => id,
        Err(res) => return res,
    };
    let done = st
        .db
        .write(move |tx| groups::add_member(tx, &actor, id, &body.username, &client, now()))
        .await;
    match done {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn remove_member(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    ClientIp(client): ClientIp,
    Path((raw_id, username)): Path<(String, String)>,
) -> Response {
    let id = match parse_group_id(&raw_id) {
        Ok(id) => id,
        Err(res) => return res,
    };
    let done = st
        .db
        .write(move |tx| groups::remove_member(tx, &actor, id, &username, &client, now()))
        .await;
    match done {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => error_response(e),
    }
}
