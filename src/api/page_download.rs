//! Taking a page out. Thin: call `domain::pages`, build the file in `domain::export`, send it as a download.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::json;

use super::auth::AuthUser;
use super::{AppState, error_response};
use crate::domain::export::ticket_download;
use crate::domain::page_download::{Download, markdown_download};
use crate::domain::{Error, PageId, pages};
use crate::store::PageKind;

/// `filename="..."` with an ASCII fallback, plus `filename*` when the name has other characters.
fn disposition(name: &str) -> String {
    let ascii: String = name
        .chars()
        .map(|c| if c.is_ascii() { c } else { '_' })
        .collect();
    if ascii == name {
        return format!("attachment; filename=\"{name}\"");
    }
    let mut encoded = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            encoded.push(b as char);
        } else {
            encoded.push_str(&format!("%{b:02X}"));
        }
    }
    format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}

/// The file as a download: Markdown, saved under its name.
fn attachment(file: Download) -> Response {
    let mut res = (StatusCode::OK, file.body).into_response();
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/markdown; charset=utf-8"),
    );
    if let Ok(v) = HeaderValue::from_str(&disposition(&file.filename)) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    res
}

pub async fn markdown(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, id)): Path<(String, String)>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    let space = key.clone();
    let found = st
        .db
        .read(move |tx| {
            let view = pages::get_page(tx, &user, &key, PageId(id))?;
            let ticket = match view.page.kind {
                PageKind::Page => None,
                PageKind::Ticket => tx.ticket(PageId(id))?.map(|t| t.number),
            };
            Ok((view, ticket))
        })
        .await;
    match found {
        Ok((view, None)) => attachment(markdown_download(&view, &st.base_url)),
        Ok((_, Some(n))) => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "code": "not_found",
                "message": format!("This is a ticket. Use /api/spaces/{space}/tickets/{n}/markdown."),
            })),
        )
            .into_response(),
        Err(e) => error_response(e),
    }
}

/// A ticket's note, the same text the space export writes for it.
pub async fn ticket_markdown(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, number)): Path<(String, String)>,
) -> Response {
    let number = match super::tickets::number(&number) {
        Ok(n) => n,
        Err(res) => return res,
    };
    match st
        .db
        .read(move |tx| ticket_download(tx, &user, &key, number))
        .await
    {
        Ok(file) => attachment(file),
        Err(Error::NotFound) => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "code": "not_found",
                "message": format!("There is no ticket {number} in this space."),
            })),
        )
            .into_response(),
        Err(e) => error_response(e),
    }
}
