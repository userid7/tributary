//! Page templates. Thin: parse, call `domain::templates`, serialise.

use axum::Json;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;

use super::auth::{AuthUser, ClientIp};
use super::{AppState, error_response, now};
use crate::domain::templates;
use crate::domain::{Error, PageId};

pub async fn list(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
) -> Response {
    match st
        .db
        .read(move |tx| templates::list_templates(tx, &user, &key))
        .await
    {
        Ok(all) => Json(json!({
            "templates": all.iter().map(|t| json!({
                "name": t.name,
                "builtin": t.builtin,
                "id": t.id.map(|i| i.0),
                "markdown": t.markdown,
            })).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct TemplateBody {
    template: bool,
}

pub async fn set(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
    Json(body): Json<TemplateBody>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .write(move |tx| {
            templates::set_template(tx, &user, &key, PageId(id), body.template, &client, now())
        })
        .await
    {
        Ok(v) => Json(json!({ "page": super::pages::page_json(&v) })).into_response(),
        Err(e) => error_response(e),
    }
}
