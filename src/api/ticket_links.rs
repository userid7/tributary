//! Ticket links (SPEC section 17.6d). Thin: parse, call `domain::tickets`, serialise. The links of a
//! ticket come with the ticket JSON (`links`); these two routes add and remove one.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::{AuthUser, ClientIp};
use super::tickets::{number, ref_json};
use super::{AppState, error_response, now};
use crate::domain::Error;
use crate::domain::tickets::{self, Link};
use crate::store::LinkKind;

/// `{kind, direction, phrase, ticket}`: `direction` is `out` when this ticket is the `from`
/// side ("blocks"), `in` otherwise ("is blocked by").
pub(super) fn link_json(l: &Link) -> Value {
    json!({
        "kind": l.kind.as_str(),
        "direction": if l.outward { "out" } else { "in" },
        "phrase": l.phrase(),
        "ticket": ref_json(&l.ticket),
    })
}

/// The ticket the route names and the other one, as `(from, to)` keys: the body or query gives
/// `to` (this ticket links to it) or `from` (it links to this ticket), one of the two.
fn ends(
    this: String,
    kind: &str,
    to: Option<String>,
    from: Option<String>,
) -> Result<(String, String, LinkKind), Error> {
    let kind = LinkKind::parse(kind.trim())
        .ok_or(Error::Invalid("The kind is blocks, relates or duplicates."))?;
    match (from, to) {
        (None, Some(to)) => Ok((this, to, kind)),
        (Some(from), None) => Ok((from, this, kind)),
        _ => Err(Error::Invalid(
            "Give the other ticket as `to` (this one links to it) or `from` (it links to this one), not both.",
        )),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddBody {
    kind: String,
    #[serde(default)]
    to: Option<String>,
    #[serde(default)]
    from: Option<String>,
}

pub async fn add(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, n)): Path<(String, String)>,
    Json(b): Json<AddBody>,
) -> Response {
    let n = match number(&n) {
        Ok(n) => n,
        Err(r) => return r,
    };
    let done = st
        .db
        .write(move |tx| {
            let this = tickets::ticket_key(tx, &user, &key, n)?;
            let (from, to, kind) = ends(this, &b.kind, b.to, b.from)?;
            if let Some(said) = tickets::link_tickets(tx, &user, &from, &to, kind, &client, now())?
            {
                return Err(Error::BadRequest(said.into()));
            }
            tickets::ticket_links(tx, &user, &key, n)
        })
        .await;
    match done {
        Ok(l) => (
            StatusCode::CREATED,
            Json(json!({ "links": l.iter().map(link_json).collect::<Vec<_>>() })),
        )
            .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct RemoveQuery {
    kind: String,
    #[serde(default)]
    to: Option<String>,
    #[serde(default)]
    from: Option<String>,
}

pub async fn remove(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, n)): Path<(String, String)>,
    Query(q): Query<RemoveQuery>,
) -> Response {
    let n = match number(&n) {
        Ok(n) => n,
        Err(r) => return r,
    };
    let done = st
        .db
        .write(move |tx| {
            let this = tickets::ticket_key(tx, &user, &key, n)?;
            let (from, to, kind) = ends(this, &q.kind, q.to, q.from)?;
            tickets::unlink_tickets(tx, &user, &from, &to, kind, &client, now())?;
            tickets::ticket_links(tx, &user, &key, n)
        })
        .await;
    match done {
        Ok(l) => {
            Json(json!({ "links": l.iter().map(link_json).collect::<Vec<_>>() })).into_response()
        }
        Err(e) => error_response(e),
    }
}
