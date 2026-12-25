//! No-login mode (SPEC section 13, TRIB-93) through the router.

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use super::{ApiConfig, FilesConfig, ServeMode, router_with_mode};
use crate::store::sqlite::Db;

const HOST: &str = "127.0.0.1:8080";

async fn app() -> (Router, Db) {
    let db = Db::open_in_memory().unwrap();
    db.write(|tx| crate::domain::users::create_owner_if_empty(tx, 1))
        .await
        .unwrap();
    let mode = ServeMode {
        no_login: true,
        ..Default::default()
    };
    let cfg = ApiConfig::default();
    let app = router_with_mode(db.clone(), cfg, FilesConfig::default(), mode).unwrap();
    (app, db)
}

/// A request with no cookie and no key. `headers` replace the defaults.
async fn call(
    app: &Router,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, HOST)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
        .unwrap();
    for (name, value) in headers {
        req.headers_mut().insert(
            axum::http::HeaderName::from_bytes(name.as_bytes()).unwrap(),
            value.parse().unwrap(),
        );
    }
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn tool(app: &Router, name: &str, arguments: Value) -> Value {
    let body = json!({
        "jsonrpc": "2.0", "id": 3, "method": "tools/call",
        "params": { "name": name, "arguments": arguments },
    });
    let (status, res) = call(app, "POST", "/mcp", &[], Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{res}");
    assert_eq!(res["result"]["isError"], false, "{res}");
    res["result"]["structuredContent"].clone()
}

#[tokio::test]
async fn web_and_mcp_act_as_the_owner_and_an_agent_shows_its_own_name() {
    let (app, _db) = app().await;
    let (s, me) = call(&app, "GET", "/api/me", &[], None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(me["user"]["username"], "owner");
    assert_eq!(me["no_login"], true);
    // A stale cookie is no session either.
    let stale = [("cookie", "trib_session=gone")];
    let (s, _) = call(&app, "GET", "/api/me", &stale, None).await;
    assert_eq!(s, StatusCode::OK);
    let space = json!({ "key": "eng", "name": "Engineering" });
    let (s, made) = call(&app, "POST", "/api/spaces", &[], Some(space)).await;
    assert!(s.is_success(), "{s} {made}");

    let history = |id: i64| format!("/api/spaces/eng/pages/{id}/versions");
    let page = |title: &str| json!({ "space": "eng", "title": title, "markdown": "Hi" });

    // Before any client has named itself.
    let first = tool(&app, "create_page", page("First")).await["page_id"].clone();
    let (_, list) = call(&app, "GET", &history(first.as_i64().unwrap()), &[], None).await;
    assert_eq!(list["versions"][0]["via"], "MCP client", "{list}");

    let init = json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "claude-code", "version": "2.1" },
        },
    });
    let (s, _) = call(&app, "POST", "/mcp", &[], Some(init)).await;
    assert_eq!(s, StatusCode::OK);
    let second = tool(&app, "create_page", page("Second")).await["page_id"].clone();
    let (_, list) = call(&app, "GET", &history(second.as_i64().unwrap()), &[], None).await;
    assert_eq!(list["versions"][0]["via"], "claude-code", "{list}");

    let (_, audit) = call(&app, "GET", "/api/admin/audit", &[], None).await;
    assert!(!audit.to_string().contains("token.client_seen"), "{audit}");

    // A bad key is refused, not turned into the owner.
    let bad = [("authorization", "Bearer trib_nope")];
    for (method, path) in [("GET", "/api/me"), ("POST", "/mcp")] {
        let (s, _) = call(&app, method, path, &bad, None).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED, "{path}");
    }
}

#[tokio::test]
async fn a_foreign_host_is_refused_on_every_route() {
    let (app, _db) = app().await;
    for path in [
        "/api/me",
        "/api/health",
        "/files/x/y",
        "/mcp",
        "/",
        "/SKILL.md",
    ] {
        for host in [
            "evil.example",
            "evil.example:8080",
            "127.0.0.1.evil.example",
        ] {
            let (s, _) = call(&app, "GET", path, &[("host", host)], None).await;
            assert_eq!(s, StatusCode::FORBIDDEN, "{host} {path}");
        }
        let req = Request::get(path).body(Body::empty()).unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN, "no Host {path}");
    }
    for host in [
        "localhost",
        "localhost:8080",
        "127.0.0.1",
        "[::1]:8080",
        "LocalHost:1",
    ] {
        let (s, _) = call(&app, "GET", "/api/me", &[("host", host)], None).await;
        assert_eq!(s, StatusCode::OK, "{host}");
    }
    let (s, _) = call(&app, "GET", "/", &[], None).await;
    assert_eq!(s, StatusCode::OK);
}

#[tokio::test]
async fn keys_cannot_be_made_and_cross_site_writes_are_still_refused() {
    let (app, _db) = app().await;
    for (method, path) in [
        ("GET", "/api/me/tokens"),
        ("POST", "/api/me/tokens"),
        ("DELETE", "/api/me/tokens/1"),
    ] {
        let body = Some(json!({ "name": "x" }));
        let (s, res) = call(&app, method, path, &[], body).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{method} {path}");
        assert_eq!(res["code"], "session_required");
    }
    let space = json!({ "key": "eng", "name": "Engineering" });
    for headers in [
        &[
            ("origin", "https://evil.example"),
            ("sec-fetch-site", "cross-site"),
        ][..],
        &[("origin", "https://evil.example")][..],
    ] {
        let (s, _) = call(&app, "POST", "/api/spaces", headers, Some(space.clone())).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{headers:?}");
    }
    // /mcp has no CSRF layer; its Origin check holds the same line.
    let ping = json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" });
    for origin in ["https://evil.example", "null"] {
        let (s, _) = call(
            &app,
            "POST",
            "/mcp",
            &[("origin", origin)],
            Some(ping.clone()),
        )
        .await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{origin}");
    }
}

#[tokio::test]
async fn accounts_and_sign_in_links_need_a_real_session_or_key() {
    let (app, db) = app().await;
    const PW: &str = "correct horse battery";
    db.write(|tx| {
        crate::domain::auth::create_user(tx, "alice", "Alice", PW, true, 2)?;
        crate::domain::auth::create_user(tx, "bob", "Bob", PW, false, 2).map(|_| ())
    })
    .await
    .unwrap();
    let new = json!({ "username": "carol", "display_name": "Carol", "site_admin": true });
    let routes = [
        ("GET", "/api/admin/users", None),
        ("POST", "/api/admin/users", Some(new)),
        ("GET", "/api/admin/users/bob", None),
        ("POST", "/api/admin/users/bob/reset-password", None),
        ("POST", "/api/admin/users/bob/sign-in-link", None),
        ("POST", "/api/admin/users/bob/deactivate", None),
        ("POST", "/api/admin/users/bob/reactivate", None),
        (
            "PUT",
            "/api/admin/users/bob/site-admin",
            Some(json!({ "site_admin": true })),
        ),
    ];
    for (method, path, body) in &routes {
        let (s, res) = call(&app, method, path, &[], body.clone()).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{method} {path}");
        assert_eq!(res["code"], "session_required", "{method} {path}");
    }

    let req = Request::post("/api/login")
        .header(header::HOST, HOST)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "username": "alice", "password": PW }).to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let cookie = res.headers()[header::SET_COOKIE].to_str().unwrap();
    let cookie = cookie.split(';').next().unwrap().to_string();
    let key = db
        .write(|tx| crate::domain::tokens::create_token_for(tx, "alice", "script", 3))
        .await
        .unwrap()
        .1;
    let bearer = format!("Bearer {key}");
    for auth in [
        ("cookie", cookie.as_str()),
        ("authorization", bearer.as_str()),
    ] {
        let (s, _) = call(&app, "GET", "/api/admin/users", &[auth], None).await;
        assert_eq!(s, StatusCode::OK, "{auth:?}");
    }
    let session = [("cookie", cookie.as_str())];
    for (method, path, body) in &routes {
        let (s, res) = call(&app, method, path, &session, body.clone()).await;
        assert!(s.is_success(), "{method} {path}: {s} {res}");
    }
}
