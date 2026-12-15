//! Audit log query endpoints (SPEC sections 8, 13 and 15).
//! Read-only and thin: parse query params, call `domain::audit::list_audit`, serialise.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::AuthUser;
use super::{AppState, error_response};
use crate::domain::audit::{self, AuditFilters, AuditPage, AuditScope};
use crate::store::AuditEntry;

#[derive(Deserialize)]
pub struct AuditQueryParams {
    action: Option<String>,
    actor: Option<String>,
    space: Option<String>,
    from: Option<String>,
    to: Option<String>,
    cursor: Option<String>,
    limit: Option<u32>,
}

fn audit_entry_json(e: &AuditEntry) -> Value {
    let ev = &e.event.event;
    let detail: Value = serde_json::from_str(&ev.detail).unwrap_or_else(|_| json!({}));
    let via = ev.actor_via.as_deref();
    let actor = if ev.actor_id.is_some() {
        json!({
            "username": e.actor_username,
            "display_name": e.actor_display_name,
            "via": via,
        })
    } else if via == Some("cli") {
        json!({
            "username": null,
            "display_name": "Command line",
            "via": "cli",
        })
    } else {
        json!({
            "username": null,
            "display_name": null,
            "via": via,
        })
    };
    let mut actor = actor;
    // The MCP client name and version the agent announced; self-reported, site admins only see it here.
    actor["client"] = json!(ev.actor_client);
    let space = e.space_key.as_deref().map(|key| {
        json!({
            "key": key,
            "name": e.space_name,
        })
    });
    let target_label = e.target_label.clone().or_else(|| {
        detail
            .get("username")
            .and_then(Value::as_str)
            .or_else(|| detail.get("key").and_then(Value::as_str))
            .or_else(|| detail.get("title").and_then(Value::as_str))
            .map(String::from)
    });
    let target = ev.target_type.as_deref().map(|ty| {
        json!({
            "type": ty,
            "id": ev.target_id,
            "label": target_label,
        })
    });
    let ip = if via == Some("cli") && ev.ip.is_none() {
        Some("Local")
    } else {
        ev.ip.as_deref()
    };
    json!({
        "id": e.event.id,
        "at": ev.at,
        "action": ev.action,
        "actor": actor,
        "space": space,
        "target": target,
        "detail": detail,
        "ip": ip,
    })
}

fn page_json(page: &AuditPage) -> Value {
    json!({
        "events": page.events.iter().map(audit_entry_json).collect::<Vec<_>>(),
        "next_cursor": page.next_cursor,
    })
}

async fn run_list(
    st: &AppState,
    actor: crate::store::User,
    space_key: Option<String>,
    q: AuditQueryParams,
) -> Response {
    let from = match audit::parse_time(q.from.as_deref()) {
        Ok(v) => v,
        Err(e) => return error_response(e),
    };
    let to = match audit::parse_time(q.to.as_deref()) {
        Ok(v) => v,
        Err(e) => return error_response(e),
    };
    let filters = AuditFilters {
        action: q.action,
        actor: q.actor,
        space: q.space,
        from,
        to,
        limit: q.limit,
    };
    let cursor = q.cursor;
    let res = st
        .db
        .read(move |tx| {
            let scope = match space_key.as_deref() {
                Some(k) => AuditScope::Space(k),
                None => AuditScope::All,
            };
            audit::list_audit(tx, &actor, scope, &filters, cursor.as_deref())
        })
        .await;
    match res {
        Ok(page) => Json(page_json(&page)).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn admin_list(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    Query(q): Query<AuditQueryParams>,
) -> Response {
    run_list(&st, actor, None, q).await
}

pub async fn space_list(
    State(st): State<AppState>,
    AuthUser(actor): AuthUser,
    Path(key): Path<String>,
    Query(q): Query<AuditQueryParams>,
) -> Response {
    run_list(&st, actor, Some(key), q).await
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use crate::api::{ApiConfig, router};
    use crate::domain::Error;
    use crate::domain::auth::{Client, create_user};
    use crate::domain::spaces::{LAST_ADMIN, Role, set_member_role};
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";
    const PEER: &str = "198.51.100.7:5555";

    async fn json_body(res: axum::response::Response) -> Value {
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }

    async fn text_body(res: axum::response::Response) -> String {
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    fn req_with_peer(
        method: &str,
        path: &str,
        cookie: Option<&str>,
        body: Option<Value>,
    ) -> Request<Body> {
        let mut b = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, "wiki.example.com")
            .header(header::CONTENT_TYPE, "application/json")
            .header("sec-fetch-site", "same-origin");
        if let Some(c) = cookie {
            b = b.header(header::COOKIE, c);
        }
        let mut req = b
            .body(body.map_or_else(Body::empty, |v| Body::from(v.to_string())))
            .unwrap();
        req.extensions_mut().insert(axum::extract::ConnectInfo(
            PEER.parse::<std::net::SocketAddr>().unwrap(),
        ));
        req
    }

    async fn login_cookie(app: &Router, user: &str, pw: &str) -> (String, String) {
        let res = app
            .clone()
            .oneshot(req_with_peer(
                "POST",
                "/api/login",
                None,
                Some(json!({ "username": user, "password": pw })),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK, "login {user}");
        let set_cookie = res
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap();
        let pair = set_cookie.split(';').next().unwrap().to_string();
        let raw_token = pair.split_once('=').unwrap().1.to_string();
        (pair, raw_token)
    }

    async fn setup() -> (Router, Db) {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            create_user(tx, "alice", "Alice Admin", PW, true, 100)?;
            create_user(tx, "bob", "Bob Member", PW, false, 101)?;
            create_user(tx, "cy", "Cy Viewer", PW, false, 102)?;
            Ok(())
        })
        .await
        .unwrap();
        let cfg = ApiConfig {
            base_url: "https://wiki.example.com".into(),
            trust_proxy: false,
        };
        (router(db.clone(), cfg).unwrap(), db)
    }

    #[tokio::test]
    async fn admin_and_space_audit_endpoints_filter_paginate_and_enforce_permissions() {
        let (app, _db) = setup().await;
        let (alice, _) = login_cookie(&app, "alice", PW).await;
        let (bob, _) = login_cookie(&app, "bob", PW).await;
        let (cy, _) = login_cookie(&app, "cy", PW).await;

        // Unauthenticated gets 401.
        for path in ["/api/admin/audit", "/api/spaces/eng/audit"] {
            let res = app
                .clone()
                .oneshot(req_with_peer("GET", path, None, None))
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        }

        // Alice creates eng and ops, makes bob admin of eng and cy viewer of eng.
        app.clone()
            .oneshot(req_with_peer(
                "POST",
                "/api/spaces",
                Some(&alice),
                Some(json!({ "key": "eng", "name": "Engineering" })),
            ))
            .await
            .unwrap();
        app.clone()
            .oneshot(req_with_peer(
                "POST",
                "/api/spaces",
                Some(&alice),
                Some(json!({ "key": "ops", "name": "Operations" })),
            ))
            .await
            .unwrap();
        app.clone()
            .oneshot(req_with_peer(
                "PUT",
                "/api/spaces/eng/members/bob",
                Some(&alice),
                Some(json!({ "role": "admin" })),
            ))
            .await
            .unwrap();
        app.clone()
            .oneshot(req_with_peer(
                "PUT",
                "/api/spaces/eng/members/cy",
                Some(&alice),
                Some(json!({ "role": "viewer" })),
            ))
            .await
            .unwrap();
        app.clone()
            .oneshot(req_with_peer(
                "PATCH",
                "/api/spaces/eng",
                Some(&bob),
                Some(json!({ "name": "Platform", "description": "Core" })),
            ))
            .await
            .unwrap();

        // Bob (space admin of eng, not site admin) gets 404 on /api/admin/audit and /api/spaces/ops/audit.
        for path in ["/api/admin/audit", "/api/spaces/ops/audit"] {
            let res = app
                .clone()
                .oneshot(req_with_peer("GET", path, Some(&bob), None))
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::NOT_FOUND, "{path}");
        }
        // Cy (viewer in eng) gets 403 on /api/spaces/eng/audit and 404 on /api/spaces/ops/audit.
        let res = app
            .clone()
            .oneshot(req_with_peer(
                "GET",
                "/api/spaces/eng/audit",
                Some(&cy),
                None,
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        let res = app
            .clone()
            .oneshot(req_with_peer(
                "GET",
                "/api/spaces/ops/audit",
                Some(&cy),
                None,
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);

        // Bob reads /api/spaces/eng/audit: sees only eng events with actor, space, target, detail, ip.
        let res = app
            .clone()
            .oneshot(req_with_peer(
                "GET",
                "/api/spaces/eng/audit",
                Some(&bob),
                None,
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = json_body(res).await;
        let events = body["events"].as_array().unwrap();
        assert_eq!(events.len(), 4);
        assert!(events.iter().all(|e| e["space"]["key"] == "eng"));
        assert_eq!(events[0]["action"], "space.updated");
        assert_eq!(events[0]["actor"]["display_name"], "Bob Member");
        assert_eq!(events[0]["actor"]["via"], "web");
        assert_eq!(events[0]["actor"]["client"], Value::Null);
        assert_eq!(events[0]["ip"], "198.51.100.7");
        assert_eq!(events[0]["detail"]["before"]["name"], "Engineering");
        assert_eq!(events[0]["detail"]["after"]["name"], "Platform");

        // Site admin filters CLI events -> ip is "Local", actor is "Command line".
        let res = app
            .clone()
            .oneshot(req_with_peer(
                "GET",
                "/api/admin/audit?actor=cli&action=user.created",
                Some(&alice),
                None,
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let cli_body = json_body(res).await;
        let cli_events = cli_body["events"].as_array().unwrap();
        assert_eq!(cli_events.len(), 3);
        assert_eq!(cli_events[0]["actor"]["display_name"], "Command line");
        assert_eq!(cli_events[0]["actor"]["via"], "cli");
        assert_eq!(cli_events[0]["ip"], "Local");

        // Pagination via cursor and combined filters.
        let p1 = json_body(
            app.clone()
                .oneshot(req_with_peer(
                    "GET",
                    "/api/admin/audit?space=eng&limit=2",
                    Some(&alice),
                    None,
                ))
                .await
                .unwrap(),
        )
        .await;
        let cursor = p1["next_cursor"].as_str().unwrap().to_string();
        assert_eq!(p1["events"].as_array().unwrap().len(), 2);

        let p2 = json_body(
            app.clone()
                .oneshot(req_with_peer(
                    "GET",
                    &format!("/api/admin/audit?space=eng&limit=2&cursor={cursor}"),
                    Some(&alice),
                    None,
                ))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(p2["events"].as_array().unwrap().len(), 2);
        assert!(p2["next_cursor"].is_null());

        // Invalid time or cursor returns 422.
        for bad in [
            "/api/admin/audit?cursor=bad",
            "/api/admin/audit?from=not-a-number",
            "/api/spaces/eng/audit?to=nope",
        ] {
            let res = app
                .clone()
                .oneshot(req_with_peer("GET", bad, Some(&alice), None))
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
        }
    }

    #[tokio::test]
    async fn no_endpoint_edits_or_deletes_an_audit_event() {
        let (app, db) = setup().await;
        let (alice, _) = login_cookie(&app, "alice", PW).await;
        app.clone()
            .oneshot(req_with_peer(
                "POST",
                "/api/spaces",
                Some(&alice),
                Some(json!({ "key": "eng", "name": "Engineering" })),
            ))
            .await
            .unwrap();

        let before = db.read(|tx| tx.audit_events(100)).await.unwrap();
        let target_id = before[0].id;

        for method in ["POST", "PUT", "PATCH", "DELETE"] {
            for path in [
                "/api/admin/audit".to_string(),
                format!("/api/admin/audit/{target_id}"),
                "/api/spaces/eng/audit".to_string(),
                format!("/api/spaces/eng/audit/{target_id}"),
            ] {
                let res = app
                    .clone()
                    .oneshot(req_with_peer(
                        method,
                        &path,
                        Some(&alice),
                        Some(json!({ "action": "tampered", "detail": {} })),
                    ))
                    .await
                    .unwrap();
                assert!(
                    res.status() == StatusCode::NOT_FOUND
                        || res.status() == StatusCode::METHOD_NOT_ALLOWED,
                    "{method} {path} returned {}",
                    res.status()
                );
            }
        }

        let after = db.read(|tx| tx.audit_events(100)).await.unwrap();
        assert_eq!(before, after);
    }

    #[tokio::test]
    async fn audit_event_exists_only_when_committed_and_rolled_back_change_leaves_none() {
        let (app, db) = setup().await;
        let (alice, _) = login_cookie(&app, "alice", PW).await;
        app.clone()
            .oneshot(req_with_peer(
                "POST",
                "/api/spaces",
                Some(&alice),
                Some(json!({ "key": "eng", "name": "Engineering" })),
            ))
            .await
            .unwrap();

        let count_api = || async {
            let res = app
                .clone()
                .oneshot(req_with_peer(
                    "GET",
                    "/api/spaces/eng/audit",
                    Some(&alice),
                    None,
                ))
                .await
                .unwrap();
            json_body(res).await["events"].as_array().unwrap().len()
        };
        let baseline = count_api().await;

        // Refused last-admin removal leaves no audit event.
        let refused = app
            .clone()
            .oneshot(req_with_peer(
                "DELETE",
                "/api/spaces/eng/members/alice",
                Some(&alice),
                None,
            ))
            .await
            .unwrap();
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(json_body(refused).await["message"], LAST_ADMIN);
        assert_eq!(count_api().await, baseline);

        // Domain write that writes an audit event and then fails rolls back with zero events left.
        let alice_user = db
            .read(|tx| tx.user_by_name("alice"))
            .await
            .unwrap()
            .unwrap();
        let rollback_res = db
            .write(move |tx| {
                set_member_role(
                    tx,
                    &alice_user,
                    "eng",
                    "bob",
                    Role::Editor,
                    &Client::web(None),
                    500,
                )?;
                Err::<(), _>(Error::Invalid("aborted"))
            })
            .await;
        assert!(rollback_res.is_err());
        assert_eq!(count_api().await, baseline);

        // Successful change writes exactly one event.
        let ok = app
            .clone()
            .oneshot(req_with_peer(
                "PUT",
                "/api/spaces/eng/members/bob",
                Some(&alice),
                Some(json!({ "role": "editor" })),
            ))
            .await
            .unwrap();
        assert_eq!(ok.status(), StatusCode::OK);
        assert_eq!(count_api().await, baseline + 1);
    }

    #[tokio::test]
    async fn real_flows_scan_finds_no_passwords_temp_passwords_tokens_or_hashes_in_audit() {
        let (app, db) = setup().await;
        let wrong_pw = "wrong-secret-login-attempt-999";
        let wrong_current = "wrong-current-password-secret-888";
        let bob_new_pw_1 = "bobs-first-chosen-passphrase-111";
        let bob_new_pw_2 = "bobs-second-chosen-passphrase-222";

        let mut secrets = vec![
            PW.to_string(),
            wrong_pw.to_string(),
            wrong_current.to_string(),
            bob_new_pw_1.to_string(),
            bob_new_pw_2.to_string(),
            "$argon2".to_string(),
        ];

        // 1. Admin login + failed logins.
        let (alice_cookie, alice_tok) = login_cookie(&app, "alice", PW).await;
        secrets.push(alice_tok);
        let bad = app
            .clone()
            .oneshot(req_with_peer(
                "POST",
                "/api/login",
                None,
                Some(json!({ "username": "alice", "password": wrong_pw })),
            ))
            .await
            .unwrap();
        assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);

        // 2. Admin creates user Dana -> captures temporary password.
        let create_res = app
            .clone()
            .oneshot(req_with_peer(
                "POST",
                "/api/admin/users",
                Some(&alice_cookie),
                Some(json!({ "username": "dana", "display_name": "Dana", "is_site_admin": false })),
            ))
            .await
            .unwrap();
        assert_eq!(create_res.status(), StatusCode::CREATED);
        let dana_temp_pw = json_body(create_res).await["temporary_password"]
            .as_str()
            .unwrap()
            .to_string();
        secrets.push(dana_temp_pw.clone());

        // 3. Dana logs in with temp pw and completes forced password change.
        let (dana_cookie, dana_tok) = login_cookie(&app, "dana", &dana_temp_pw).await;
        secrets.push(dana_tok);
        let forced_res = app
            .clone()
            .oneshot(req_with_peer(
                "POST",
                "/api/me/password",
                Some(&dana_cookie),
                Some(json!({ "new_password": bob_new_pw_1 })),
            ))
            .await
            .unwrap();
        assert_eq!(forced_res.status(), StatusCode::OK);

        // 4. Profile update + wrong current password + normal password change.
        app.clone()
            .oneshot(req_with_peer(
                "PATCH",
                "/api/me",
                Some(&dana_cookie),
                Some(json!({ "display_name": "Dana Updated", "email": "dana@example.com" })),
            ))
            .await
            .unwrap();
        app.clone()
            .oneshot(req_with_peer(
                "POST",
                "/api/me/password",
                Some(&dana_cookie),
                Some(json!({ "current_password": wrong_current, "new_password": bob_new_pw_2 })),
            ))
            .await
            .unwrap();
        app.clone()
            .oneshot(req_with_peer(
                "POST",
                "/api/me/password",
                Some(&dana_cookie),
                Some(json!({ "current_password": bob_new_pw_1, "new_password": bob_new_pw_2 })),
            ))
            .await
            .unwrap();

        // 5. Reset password, deactivate, reactivate, grant & revoke site admin.
        let reset_res = app
            .clone()
            .oneshot(req_with_peer(
                "POST",
                "/api/admin/users/dana/reset-password",
                Some(&alice_cookie),
                None,
            ))
            .await
            .unwrap();
        assert_eq!(reset_res.status(), StatusCode::OK);
        let reset_temp = json_body(reset_res).await["temporary_password"]
            .as_str()
            .unwrap()
            .to_string();
        secrets.push(reset_temp);

        app.clone()
            .oneshot(req_with_peer(
                "POST",
                "/api/admin/users/bob/deactivate",
                Some(&alice_cookie),
                None,
            ))
            .await
            .unwrap();
        app.clone()
            .oneshot(req_with_peer(
                "POST",
                "/api/admin/users/bob/reactivate",
                Some(&alice_cookie),
                None,
            ))
            .await
            .unwrap();
        app.clone()
            .oneshot(req_with_peer(
                "PUT",
                "/api/admin/users/bob/site-admin",
                Some(&alice_cookie),
                Some(json!({ "site_admin": true })),
            ))
            .await
            .unwrap();
        app.clone()
            .oneshot(req_with_peer(
                "PUT",
                "/api/admin/users/bob/site-admin",
                Some(&alice_cookie),
                Some(json!({ "site_admin": false })),
            ))
            .await
            .unwrap();

        // 6. Create space, update space, grant/change/revoke role, logout.
        app.clone()
            .oneshot(req_with_peer(
                "POST",
                "/api/spaces",
                Some(&alice_cookie),
                Some(json!({ "key": "eng", "name": "Engineering" })),
            ))
            .await
            .unwrap();
        app.clone()
            .oneshot(req_with_peer(
                "PATCH",
                "/api/spaces/eng",
                Some(&alice_cookie),
                Some(json!({ "name": "Platform", "description": "Docs" })),
            ))
            .await
            .unwrap();
        app.clone()
            .oneshot(req_with_peer(
                "PUT",
                "/api/spaces/eng/members/bob",
                Some(&alice_cookie),
                Some(json!({ "role": "viewer" })),
            ))
            .await
            .unwrap();
        app.clone()
            .oneshot(req_with_peer(
                "PUT",
                "/api/spaces/eng/members/bob",
                Some(&alice_cookie),
                Some(json!({ "role": "editor" })),
            ))
            .await
            .unwrap();
        app.clone()
            .oneshot(req_with_peer(
                "DELETE",
                "/api/spaces/eng/members/bob",
                Some(&alice_cookie),
                None,
            ))
            .await
            .unwrap();
        let (bob_cookie, bob_tok) = login_cookie(&app, "bob", PW).await;
        secrets.push(bob_tok);
        let logout_res = app
            .clone()
            .oneshot(req_with_peer(
                "POST",
                "/api/logout",
                Some(&bob_cookie),
                None,
            ))
            .await
            .unwrap();
        assert_eq!(logout_res.status(), StatusCode::OK);

        // Collect all user password hashes from DB to ensure none leaked into audit_events.
        let hashes: Vec<String> = db
            .read(|tx| {
                let mut out = Vec::new();
                for name in ["alice", "bob", "cy", "dana"] {
                    if let Some(u) = tx.user_by_name(name)? {
                        out.push(u.password_hash);
                    }
                }
                Ok(out)
            })
            .await
            .unwrap();
        secrets.extend(hashes);

        // Scan every column of every raw audit_event in the database.
        let raw_events = db.read(|tx| tx.audit_events(500)).await.unwrap();
        assert!(raw_events.len() >= 15);
        for ev in &raw_events {
            let e = &ev.event;
            let cols = [
                e.actor_via.as_deref().unwrap_or(""),
                e.action.as_str(),
                e.target_type.as_deref().unwrap_or(""),
                e.detail.as_str(),
                e.ip.as_deref().unwrap_or(""),
            ];
            for col in cols {
                for secret in &secrets {
                    assert!(
                        !col.contains(secret),
                        "secret leaked in action={} col={col}",
                        e.action
                    );
                }
            }
        }

        // Also scan full API responses from both endpoints.
        let admin_res = app
            .clone()
            .oneshot(req_with_peer(
                "GET",
                "/api/admin/audit?limit=100",
                Some(&alice_cookie),
                None,
            ))
            .await
            .unwrap();
        assert_eq!(admin_res.status(), StatusCode::OK);
        let admin_text = text_body(admin_res).await;
        for secret in &secrets {
            assert!(
                !admin_text.contains(secret),
                "secret leaked in /api/admin/audit"
            );
        }
        for expected in [
            "user.created",
            "auth.login",
            "auth.login_failed",
            "auth.password_changed",
            "user.updated",
            "user.password_reset",
            "user.deactivated",
            "user.reactivated",
            "user.site_admin_granted",
            "user.site_admin_revoked",
            "space.created",
            "space.updated",
            "space.role_granted",
            "space.role_changed",
            "space.role_revoked",
            "auth.logout",
        ] {
            assert!(
                admin_text.contains(expected),
                "expected {expected} in /api/admin/audit"
            );
        }

        let space_res = app
            .clone()
            .oneshot(req_with_peer(
                "GET",
                "/api/spaces/eng/audit?limit=100",
                Some(&alice_cookie),
                None,
            ))
            .await
            .unwrap();
        assert_eq!(space_res.status(), StatusCode::OK);
        let space_text = text_body(space_res).await;
        for secret in &secrets {
            assert!(
                !space_text.contains(secret),
                "secret leaked in /api/spaces/eng/audit"
            );
        }
    }
}
