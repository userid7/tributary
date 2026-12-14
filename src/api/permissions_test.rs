//! SPEC section 8 as one table. Every row is an action, every column an actor. To add an
//! action when a ticket builds it, add one `Row` (or flip a `pending` row to a live one by
//! giving it a request and the statuses). Nothing else in this file changes.

use axum::Router;
use axum::body::Body;
use axum::http::{Request, header};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::*;

const PW: &str = "correct horse battery";
const PEER: &str = "198.51.100.7:5555";

/// Columns of every row's `expect` array, in this order.
const ACTORS: [&str; 9] = [
    "none",         // no role in the space
    "viewer",       // direct viewer
    "editor",       // direct editor
    "admin",        // direct admin
    "site-admin",   // site admin flag, no role row
    "deactivated",  // was a direct admin, then deactivated
    "group-editor", // editor only through group Platform
    "group-admin",  // admin only through group Platform
    "group-viewer", // viewer only through group Platform
];

struct Row {
    action: &'static str,
    /// SPEC section 8 wording of who may do it.
    min: &'static str,
    /// None while the action does not exist yet: the row documents it and is not run.
    request: Option<(&'static str, &'static str, Option<Value>)>,
    /// Status per actor, in `ACTORS` order.
    expect: [u16; 9],
}

fn live(
    action: &'static str,
    min: &'static str,
    method: &'static str,
    path: &'static str,
    body: Option<Value>,
    expect: [u16; 9],
) -> Row {
    Row {
        action,
        min,
        request: Some((method, path, body)),
        expect,
    }
}

fn pending(action: &'static str, min: &'static str) -> Row {
    Row {
        action,
        min,
        request: None,
        expect: [0; 9],
    }
}

fn table() -> Vec<Row> {
    // none viewer editor admin site_admin deactivated group_editor group_admin group_viewer
    let see = [404, 200, 200, 200, 200, 401, 200, 200, 200];
    let admin_only = [404, 403, 403, 200, 200, 401, 403, 200, 403];
    vec![
        // ---- live today ----
        live(
            "see the space",
            "viewer",
            "GET",
            "/api/spaces/eng",
            None,
            see,
        ),
        live(
            "list my spaces",
            "any user",
            "GET",
            "/api/spaces",
            None,
            [200, 200, 200, 200, 200, 401, 200, 200, 200],
        ),
        live(
            "rename space",
            "admin",
            "PATCH",
            "/api/spaces/eng",
            Some(json!({ "name": "Renamed", "description": "d" })),
            admin_only,
        ),
        live(
            "list members",
            "admin",
            "GET",
            "/api/spaces/eng/members",
            None,
            admin_only,
        ),
        live(
            "add or change a member role",
            "admin",
            "PUT",
            "/api/spaces/eng/members/carol",
            Some(json!({ "role": "editor" })),
            admin_only,
        ),
        live(
            "remove a member",
            "admin",
            "DELETE",
            "/api/spaces/eng/members/carol",
            None,
            admin_only,
        ),
        // Site admins only; everyone else gets the same 404 as an unknown route.
        live(
            "create a space",
            "site admin",
            "POST",
            "/api/spaces",
            Some(json!({ "key": "new", "name": "New" })),
            [404, 404, 404, 404, 201, 401, 404, 404, 404],
        ),
        // ---- pending: the action does not exist yet. Replace `pending(..)` with `live(..)` ----
        live(
            "read a page",
            "viewer",
            "GET",
            "/api/spaces/eng/pages/1",
            None,
            see,
        ),
        pending("history, attachments", "viewer"),
        pending("search (visible spaces only)", "viewer"),
        pending("comment, reply, watch", "viewer"),
        live(
            "create a page",
            "editor",
            "POST",
            "/api/spaces/eng/pages",
            Some(json!({ "title": "New page", "markdown": "hi" })),
            [404, 403, 201, 201, 201, 401, 201, 201, 403],
        ),
        pending("edit, move a page, restore an old version", "editor"),
        pending("upload attachments", "editor"),
        pending("delete pages and attachments (to trash)", "editor"),
        pending("delete any comment", "admin"),
        pending("restore from trash", "admin"),
        pending("delete space", "admin"),
    ]
}

async fn call(app: &Router, method: &str, path: &str, cookie: &str, body: Option<Value>) -> u16 {
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "wiki.example.com")
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .header("sec-fetch-site", "same-origin")
        .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
        .unwrap();
    req.extensions_mut().insert(axum::extract::ConnectInfo(
        PEER.parse::<std::net::SocketAddr>().unwrap(),
    ));
    app.clone().oneshot(req).await.unwrap().status().as_u16()
}

async fn login(app: &Router, user: &str) -> String {
    let mut req = Request::post("/api/login")
        .header(header::HOST, "wiki.example.com")
        .header(header::CONTENT_TYPE, "application/json")
        .header("sec-fetch-site", "same-origin")
        .body(Body::from(
            json!({ "username": user, "password": PW }).to_string(),
        ))
        .unwrap();
    req.extensions_mut().insert(axum::extract::ConnectInfo(
        PEER.parse::<std::net::SocketAddr>().unwrap(),
    ));
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), 200, "login {user}");
    let v = res
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap();
    v.split(';').next().unwrap().to_string()
}

/// A fresh site for every cell, so one cell's change never leaks into the next.
async fn world() -> (Router, Db) {
    let db = Db::open_in_memory().unwrap();
    db.write(|tx| {
        for (name, admin) in [
            ("owner", true),
            ("none", false),
            ("viewer", false),
            ("editor", false),
            ("admin", false),
            ("site-admin", true),
            ("deactivated", false),
            ("group-editor", false),
            ("group-admin", false),
            ("group-viewer", false),
            ("carol", false),
        ] {
            crate::domain::auth::create_user(tx, name, name, PW, admin, 1)?;
        }
        Ok(())
    })
    .await
    .unwrap();
    db.exec_raw(
        "INSERT INTO spaces (id, key, name, created_at) VALUES (1,'eng','Engineering',1);
         INSERT INTO space_roles (space_id, user_id, role)
           SELECT 1, id, CASE username WHEN 'owner' THEN 'admin' WHEN 'viewer' THEN 'viewer'
             WHEN 'editor' THEN 'editor' WHEN 'carol' THEN 'viewer' ELSE 'admin' END
           FROM users WHERE username IN ('owner','viewer','editor','admin','deactivated','carol');
         INSERT INTO pages (id, space_id, slug, title, body, version, created_by, created_at, updated_by, updated_at)
           VALUES (1, 1, 'seed', 'Seed', 'seed', 1, 1, 1, 1, 1);
         INSERT INTO groups (id, name, created_at) VALUES (1,'Platform',1),(2,'Readers',1),(3,'Leads',1);
         INSERT INTO group_members SELECT 1, id FROM users WHERE username = 'group-editor';
         INSERT INTO group_members SELECT 3, id FROM users WHERE username = 'group-admin';
         INSERT INTO group_members SELECT 2, id FROM users WHERE username = 'group-viewer';
         INSERT INTO space_roles (space_id, group_id, role) VALUES (1,1,'editor'),(1,2,'viewer'),(1,3,'admin');",
    );
    let cfg = ApiConfig {
        base_url: "https://wiki.example.com".into(),
        trust_proxy: false,
    };
    (router(db.clone(), cfg).unwrap(), db)
}

#[tokio::test]
async fn spec_section_8_permission_table() {
    let mut ran = 0;
    for row in table() {
        let Some((method, path, body)) = row.request else {
            continue;
        };
        for (i, actor) in ACTORS.iter().enumerate() {
            let (app, db) = world().await;
            let cookie = login(&app, actor).await;
            if *actor == "deactivated" {
                // Deactivated after login: the open session must stop working at once.
                db.write(|tx| {
                    let id = tx.user_by_name("deactivated")?.unwrap().id;
                    tx.set_deactivated(id, Some(5))
                })
                .await
                .unwrap();
            }
            let got = call(&app, method, path, &cookie, body.clone()).await;
            assert_eq!(
                got, row.expect[i],
                "{} ({}): {actor} {method} {path}",
                row.action, row.min
            );
            ran += 1;
        }
    }
    assert_eq!(ran, 9 * ACTORS.len());
}

#[tokio::test]
async fn a_space_you_have_no_role_in_looks_the_same_as_one_that_does_not_exist() {
    let (app, _) = world().await;
    let cookie = login(&app, "none").await;
    let mut seen = Vec::new();
    for key in ["eng", "ghost"] {
        for (m, suffix, body) in [
            ("GET", "", None),
            ("PATCH", "", Some(json!({ "name": "x" }))),
            ("GET", "/members", None),
            ("PUT", "/members/carol", Some(json!({ "role": "admin" }))),
            ("DELETE", "/members/carol", None),
            ("GET", "/pages/1", None),
            ("POST", "/pages", Some(json!({ "title": "T" }))),
        ] {
            let req = Request::builder()
                .method(m)
                .uri(format!("/api/spaces/{key}{suffix}"))
                .header(header::HOST, "wiki.example.com")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .header("sec-fetch-site", "same-origin")
                .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
                .unwrap();
            let res = app.clone().oneshot(req).await.unwrap();
            let status = res.status().as_u16();
            let bytes = http_body_util::BodyExt::collect(res.into_body())
                .await
                .unwrap()
                .to_bytes();
            seen.push((status, bytes));
        }
    }
    assert!(seen.iter().all(|(s, b)| *s == 404 && *b == seen[0].1));
}

#[tokio::test]
async fn a_removed_role_stops_working_on_the_next_request_with_the_same_session() {
    let (app, db) = world().await;
    let cookie = login(&app, "editor").await;
    assert_eq!(
        call(&app, "GET", "/api/spaces/eng", &cookie, None).await,
        200
    );
    db.exec_raw(
        "DELETE FROM space_roles WHERE user_id = (SELECT id FROM users WHERE username = 'editor')",
    );
    assert_eq!(
        call(&app, "GET", "/api/spaces/eng", &cookie, None).await,
        404
    );
}
