//! Spaces. Thin: parse, call `domain::spaces`, serialise.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::{AuthUser, ClientIp};
use super::groups::group_json;
use super::{AppState, error_response, now};
use crate::domain::spaces::{self, Role};
use crate::domain::tickets;
use crate::domain::{Error, GroupId};
use crate::store::{DeletedSpace, Member, SpaceView};

fn space_json(v: &SpaceView) -> Value {
    json!({
        "key": v.space.key,
        "name": v.space.name,
        "description": v.space.description,
        "role": v.role.as_str(),
    })
}

pub async fn list(State(st): State<AppState>, AuthUser(user): AuthUser) -> Response {
    match st.db.read(move |tx| spaces::list_spaces(tx, &user)).await {
        Ok(v) => {
            Json(json!({ "spaces": v.iter().map(space_json).collect::<Vec<_>>() })).into_response()
        }
        Err(e) => error_response(e),
    }
}

pub async fn get(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
) -> Response {
    match st
        .db
        .read(move |tx| {
            let v = spaces::get_space(tx, &user, &key)?;
            let t = tickets::settings(tx, &user, &key)?;
            Ok((v, t))
        })
        .await
    {
        // The sidebar's Tickets section reads `tickets_enabled` (SPEC 17.5).
        Ok((v, t)) => {
            let mut s = space_json(&v);
            s["tickets_enabled"] = json!(t.enabled);
            s["ticket_prefix"] = json!(t.prefix);
            Json(json!({ "space": s })).into_response()
        }
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct CreateBody {
    key: String,
    name: String,
}

pub async fn create(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Json(body): Json<CreateBody>,
) -> Response {
    let made = st
        .db
        .write(move |tx| spaces::create_space(tx, &user, &body.key, &body.name, &client, now()))
        .await;
    match made {
        Ok(v) => (
            StatusCode::CREATED,
            Json(json!({ "space": space_json(&v) })),
        )
            .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct UpdateBody {
    name: String,
    #[serde(default)]
    description: String,
}

pub async fn update(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path(key): Path<String>,
    Json(body): Json<UpdateBody>,
) -> Response {
    let done = st
        .db
        .write(move |tx| {
            spaces::update_space(
                tx,
                &user,
                &key,
                &body.name,
                &body.description,
                &client,
                now(),
            )
        })
        .await;
    match done {
        Ok(v) => Json(json!({ "space": space_json(&v) })).into_response(),
        Err(e) => error_response(e),
    }
}

fn member_json(m: &Member) -> Value {
    json!({
        "username": m.username,
        "display_name": m.display_name,
        "role": m.role.as_str(),
        "direct": m.direct.map(Role::as_str),
        "groups": m.groups.iter()
            .map(|(name, role)| json!({ "name": name, "role": role.as_str() }))
            .collect::<Vec<_>>(),
    })
}

pub async fn members(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
) -> Response {
    match st
        .db
        .read(move |tx| spaces::list_members(tx, &user, &key))
        .await
    {
        Ok(v) => Json(json!({ "members": v.iter().map(member_json).collect::<Vec<_>>() }))
            .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct PeopleQuery {
    q: Option<String>,
    limit: Option<u32>,
}

pub async fn people(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
    Query(q): Query<PeopleQuery>,
) -> Response {
    match st
        .db
        .read(move |tx| spaces::list_people(tx, &user, &key, q.q.as_deref(), q.limit))
        .await
    {
        Ok(v) => Json(json!({
            "people": v.iter().map(|p| json!({
                "username": p.username,
                "display_name": p.display_name,
                "can_see": p.can_see,
            })).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct RoleBody {
    role: String,
}

pub async fn set_member(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, username)): Path<(String, String)>,
    Json(body): Json<RoleBody>,
) -> Response {
    let Some(role) = Role::parse(&body.role) else {
        return error_response(Error::Invalid("Choose viewer, editor or admin."));
    };
    let done = st
        .db
        .write(move |tx| spaces::set_member_role(tx, &user, &key, &username, role, &client, now()))
        .await;
    match done {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn remove_member(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, username)): Path<(String, String)>,
) -> Response {
    let done = st
        .db
        .write(move |tx| spaces::remove_member(tx, &user, &key, &username, &client, now()))
        .await;
    match done {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn groups(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
) -> Response {
    match st
        .db
        .read(move |tx| spaces::list_space_groups(tx, &user, &key))
        .await
    {
        Ok(res) => Json(json!({
            "groups": res.groups.iter().map(|g| json!({
                "id": g.group_id.0,
                "name": g.name,
                "description": g.description,
                "role": g.role.as_str(),
                "member_count": g.member_count,
            })).collect::<Vec<_>>(),
            "available_groups": res.available_groups.iter().map(group_json).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn set_group(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, raw_group_id)): Path<(String, String)>,
    Json(body): Json<RoleBody>,
) -> Response {
    let Ok(group_id) = raw_group_id.parse::<i64>().map(GroupId) else {
        return error_response(Error::NotFound);
    };
    let Some(role) = Role::parse(&body.role) else {
        return error_response(Error::Invalid("Choose viewer, editor or admin."));
    };
    let done = st
        .db
        .write(move |tx| spaces::set_group_role(tx, &user, &key, group_id, role, &client, now()))
        .await;
    match done {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn remove_group(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, raw_group_id)): Path<(String, String)>,
) -> Response {
    let Ok(group_id) = raw_group_id.parse::<i64>().map(GroupId) else {
        return error_response(Error::NotFound);
    };
    let done = st
        .db
        .write(move |tx| spaces::remove_group_role(tx, &user, &key, group_id, &client, now()))
        .await;
    match done {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn delete(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path(key): Path<String>,
) -> Response {
    let done = st
        .db
        .write(move |tx| spaces::delete_space(tx, &user, &key, &client, now()))
        .await;
    match done {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => error_response(e),
    }
}

fn deleted_space_json(s: &DeletedSpace) -> Value {
    json!({
        "key": s.key,
        "name": s.name,
        "description": s.description,
        "deleted_by": s.deleted_by_name,
        "deleted_at": s.deleted_at,
        "page_count": s.page_count,
    })
}

pub async fn deleted(State(st): State<AppState>, AuthUser(user): AuthUser) -> Response {
    match st
        .db
        .read(move |tx| spaces::list_deleted_spaces(tx, &user))
        .await
    {
        Ok(spaces) => Json(json!({
            "spaces": spaces.iter().map(deleted_space_json).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn restore(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path(key): Path<String>,
) -> Response {
    let done = st
        .db
        .write(move |tx| spaces::restore_space(tx, &user, &key, &client, now()))
        .await;
    match done {
        Ok(v) => Json(json!({ "space": space_json(&v) })).into_response(),
        Err(e) => error_response(e),
    }
}
