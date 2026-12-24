//! Site admin user management. Thin: parse, call `domain::users`, serialise.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::{AuthUser, ClientIp};
use super::{AppState, error_response, now};
use crate::domain::users;
use crate::domain::welcome::{self, SignInLink};
use crate::store::UserSummary;

fn user_summary_json(u: &UserSummary) -> Value {
    json!({
        "id": u.id.0,
        "username": u.username,
        "display_name": u.display_name,
        "email": u.email,
        "is_site_admin": u.is_site_admin,
        "must_change_password": u.must_change_password,
        "status": if u.deactivated_at.is_some() { "deactivated" } else { "active" },
        "created_at": u.created_at,
        "deactivated_at": u.deactivated_at,
        "last_login_at": u.last_login_at,
    })
}

#[derive(Deserialize)]
pub struct ListQuery {
    q: Option<String>,
    status: Option<String>,
    cursor: Option<String>,
    limit: Option<u32>,
}

pub async fn list(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    Query(q): Query<ListQuery>,
) -> Response {
    match st
        .db
        .read(move |tx| {
            users::list_users(
                tx,
                &actor,
                q.q.as_deref(),
                q.status.as_deref(),
                q.cursor.as_deref(),
                q.limit,
            )
        })
        .await
    {
        Ok(page) => Json(json!({
            "users": page.users.iter().map(user_summary_json).collect::<Vec<_>>(),
            "next_cursor": page.next_cursor,
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct PeopleQuery {
    q: Option<String>,
    limit: Option<u32>,
}

/// The people picker's search. Any signed-in user.
pub async fn people(
    State(st): State<AppState>,
    AuthUser(_): AuthUser,
    Query(q): Query<PeopleQuery>,
) -> Response {
    match st
        .db
        .read(move |tx| users::search_people(tx, q.q.as_deref(), q.limit))
        .await
    {
        Ok(v) => Json(json!({
            "people": v.iter().map(|p| json!({
                "username": p.username,
                "display_name": p.display_name,
            })).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct CreateBody {
    username: String,
    display_name: String,
    #[serde(default)]
    is_site_admin: bool,
    /// Make a sign-in link instead of a temporary password.
    #[serde(default)]
    sign_in_link: bool,
}

fn link_json(base_url: &str, l: &SignInLink) -> Value {
    json!({ "url": welcome::link_url(base_url, &l.token), "expires_at": l.expires_at })
}

pub async fn create(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    ClientIp(client): ClientIp,
    Json(body): Json<CreateBody>,
) -> Response {
    let _one_hash_at_a_time = st.hash_gate.acquire().await;
    if body.sign_in_link {
        let made = st
            .db
            .write(move |tx| {
                welcome::create_user_with_link(
                    tx,
                    &actor,
                    &body.username,
                    &body.display_name,
                    body.is_site_admin,
                    &client,
                    now(),
                )
            })
            .await;
        return match made {
            Ok((user, link)) => (
                StatusCode::CREATED,
                Json(json!({
                    "user": user_summary_json(&user),
                    "link": link_json(&st.base_url, &link),
                })),
            )
                .into_response(),
            Err(e) => error_response(e),
        };
    }
    let made = st
        .db
        .write(move |tx| {
            users::create_user_as_admin(
                tx,
                &actor,
                &body.username,
                &body.display_name,
                body.is_site_admin,
                &client,
                now(),
            )
        })
        .await;
    match made {
        Ok(created) => (
            StatusCode::CREATED,
            Json(json!({
                "user": user_summary_json(&created.user),
                "temporary_password": created.temporary_password,
            })),
        )
            .into_response(),
        Err(e) => error_response(e),
    }
}

/// A new sign-in link for someone who forgot their password. Older links stop working.
pub async fn sign_in_link(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    ClientIp(client): ClientIp,
    Path(username): Path<String>,
) -> Response {
    let res = st
        .db
        .write(move |tx| {
            welcome::make_link(tx, users::Actor::User(&actor), &username, &client, now())
        })
        .await;
    match res {
        Ok((user, link)) => Json(json!({
            "user": user_summary_json(&user),
            "link": link_json(&st.base_url, &link),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn detail(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    Path(username): Path<String>,
) -> Response {
    match st
        .db
        .read(move |tx| users::user_detail(tx, &actor, &username))
        .await
    {
        Ok(d) => Json(json!({
            "user": user_summary_json(&d.user),
            "spaces": d.spaces.iter().map(|s| json!({
                "key": s.space.key,
                "name": s.space.name,
                "role": s.role.as_str(),
            })).collect::<Vec<_>>(),
            "groups": d.groups.iter().map(|g| json!({
                "id": g.id,
                "name": g.name,
            })).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn reset_password(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    ClientIp(client): ClientIp,
    Path(username): Path<String>,
) -> Response {
    let _one_hash_at_a_time = st.hash_gate.acquire().await;
    let res = st
        .db
        .write(move |tx| {
            users::reset_password(tx, users::Actor::User(&actor), &username, &client, now())
        })
        .await;
    match res {
        Ok(r) => Json(json!({
            "user": user_summary_json(&r.user),
            "temporary_password": r.temporary_password,
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn deactivate(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    ClientIp(client): ClientIp,
    Path(username): Path<String>,
) -> Response {
    let res = st
        .db
        .write(move |tx| {
            users::deactivate(tx, users::Actor::User(&actor), &username, &client, now())
        })
        .await;
    match res {
        Ok(u) => Json(json!({ "user": user_summary_json(&u) })).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn reactivate(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    ClientIp(client): ClientIp,
    Path(username): Path<String>,
) -> Response {
    let res = st
        .db
        .write(move |tx| {
            users::reactivate(tx, users::Actor::User(&actor), &username, &client, now())
        })
        .await;
    match res {
        Ok(u) => Json(json!({ "user": user_summary_json(&u) })).into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct SiteAdminBody {
    site_admin: bool,
}

pub async fn set_site_admin(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    ClientIp(client): ClientIp,
    Path(username): Path<String>,
    Json(body): Json<SiteAdminBody>,
) -> Response {
    let res = st
        .db
        .write(move |tx| {
            users::set_site_admin(
                tx,
                users::Actor::User(&actor),
                &username,
                body.site_admin,
                &client,
                now(),
            )
        })
        .await;
    match res {
        Ok(u) => Json(json!({ "user": user_summary_json(&u) })).into_response(),
        Err(e) => error_response(e),
    }
}
