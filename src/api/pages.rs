//! Pages. Thin: parse, call `domain::pages`, serialise.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::{AuthUser, ClientIp};
use super::{AppState, error_response, now};
use crate::domain::pages::{self, PageView};
use crate::domain::{Error, PageId};

fn page_json(v: &PageView) -> Value {
    let p = &v.page;
    json!({
        "id": p.id.0,
        "space_key": v.space_key,
        "parent_id": p.parent_id.map(|i| i.0),
        "title": p.title,
        "slug": p.slug,
        "version": p.version,
        "markdown": p.body,
        "html": v.html,
        "role": v.role.as_str(),
        "breadcrumbs": v.breadcrumbs.iter()
            .map(|n| json!({ "id": n.id.0, "title": n.title, "slug": n.slug }))
            .collect::<Vec<_>>(),
        "updated_by": v.updated_by_name,
        "updated_via": p.updated_via,
        "updated_at": p.updated_at,
    })
}

#[derive(Deserialize)]
pub struct CreateBody {
    title: String,
    #[serde(default)]
    markdown: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    parent_id: Option<i64>,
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
            pages::create_page(
                tx,
                &user,
                &key,
                body.parent_id.map(PageId),
                &body.title,
                &body.markdown,
                &body.summary,
                &client,
                now(),
            )
        })
        .await;
    match made {
        Ok(v) => (StatusCode::CREATED, Json(json!({ "page": page_json(&v) }))).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn get(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, id)): Path<(String, String)>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .read(move |tx| pages::get_page(tx, &user, &key, PageId(id)))
        .await
    {
        Ok(v) => Json(json!({ "page": page_json(&v) })).into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct UpdateBody {
    #[serde(default)]
    title: Option<String>,
    markdown: String,
    #[serde(default)]
    summary: String,
    base_version: u32,
}

pub async fn update(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
    Json(body): Json<UpdateBody>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    let saved = st
        .db
        .write(move |tx| {
            pages::update_page(
                tx,
                &user,
                &key,
                PageId(id),
                body.title.as_deref(),
                &body.markdown,
                &body.summary,
                body.base_version,
                &client,
                now(),
            )
        })
        .await;
    match saved {
        Ok(v) => Json(json!({ "page": page_json(&v) })).into_response(),
        Err(e) => error_response(e),
    }
}
