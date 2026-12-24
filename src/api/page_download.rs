//! Taking a page out. Thin: call `domain::pages`, build the file in `domain::export`, send it as a download.

use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};

use super::auth::AuthUser;
use super::{AppState, error_response};
use crate::domain::page_download::markdown_download;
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

pub async fn markdown(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, id)): Path<(String, String)>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    let view = match st
        .db
        .read(move |tx| pages::get_page(tx, &user, &key, PageId(id)))
        .await
    {
        Ok(v) if v.page.kind == PageKind::Page => v,
        Ok(_) => return error_response(Error::NotFound),
        Err(e) => return error_response(e),
    };
    let file = markdown_download(&view, &st.base_url);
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
