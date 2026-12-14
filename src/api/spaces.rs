//! Spaces. Thin: parse, call `domain::spaces`, serialise.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::{AuthUser, ClientIp};
use super::{AppState, error_response, now};
use crate::domain::spaces;
use crate::store::SpaceView;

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
