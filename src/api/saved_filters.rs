//! Saved ticket-list filters (SPEC section 17.6f). Thin: parse, call `domain::tickets`, serialise.
//! They are personal: the routes only ever see the signed-in person's own.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::AuthUser;
use super::tickets::number;
use super::{AppState, error_response, now};
use crate::domain::tickets;
use crate::store::SavedFilter;

fn filter_json(f: &SavedFilter) -> Value {
    json!({ "id": f.id, "name": f.name, "query": f.query, "created_at": f.created_at })
}

pub async fn list(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
) -> Response {
    match st
        .db
        .read(move |tx| tickets::list_filters(tx, &user, &key))
        .await
    {
        Ok(f) => Json(json!({ "filters": f.iter().map(filter_json).collect::<Vec<_>>() }))
            .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveBody {
    name: String,
    #[serde(default)]
    query: String,
}

pub async fn create(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
    Json(b): Json<SaveBody>,
) -> Response {
    match st
        .db
        .write(move |tx| tickets::save_filter(tx, &user, &key, &b.name, &b.query, now()))
        .await
    {
        Ok(f) => (
            StatusCode::CREATED,
            Json(json!({ "filter": filter_json(&f) })),
        )
            .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenameBody {
    name: String,
}

pub async fn rename(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, id)): Path<(String, String)>,
    Json(b): Json<RenameBody>,
) -> Response {
    let id = match number(&id) {
        Ok(n) => n,
        Err(r) => return r,
    };
    match st
        .db
        .write(move |tx| tickets::rename_filter(tx, &user, &key, id, &b.name))
        .await
    {
        Ok(f) => Json(json!({ "filter": filter_json(&f) })).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn remove(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, id)): Path<(String, String)>,
) -> Response {
    let id = match number(&id) {
        Ok(n) => n,
        Err(r) => return r,
    };
    match st
        .db
        .write(move |tx| tickets::delete_filter(tx, &user, &key, id))
        .await
    {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => error_response(e),
    }
}
