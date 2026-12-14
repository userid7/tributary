//! Spaces. Thin: parse, call `domain::spaces`, serialise.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::{AuthUser, ClientIp};
use super::{AppState, error_response, now};
use crate::domain::Error;
use crate::domain::spaces::{self, Role};
use crate::store::{Member, SpaceView};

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
        .read(move |tx| spaces::get_space(tx, &user, &key))
        .await
    {
        Ok(v) => Json(json!({ "space": space_json(&v) })).into_response(),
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
