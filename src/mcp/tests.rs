use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::api::{ApiConfig, router};
use crate::domain::auth::{Client, create_user};
use crate::domain::spaces::{Role, create_space, set_member_role};
use crate::domain::tokens::{create_token, revoke_token};
use crate::store::sqlite::Db;

const PW: &str = "correct horse battery";
pub(super) const HOST: &str = "wiki.example.com";

pub(super) struct Fixture {
    pub(super) app: Router,
    pub(super) db: Db,
    /// Bob's key: viewer in `eng`, no role in `ops`.
    pub(super) key: String,
    pub(super) key_id: i64,
}

pub(super) async fn fixture() -> Fixture {
    let db = Db::open_in_memory().unwrap();
    let (key_id, key) = db
        .write(|tx| {
            let alice = create_user(tx, "alice", "Alice", PW, true, 1)?;
            let bob = create_user(tx, "bob", "Bob", PW, false, 1)?;
            let (a, b) = (tx.user(alice)?.unwrap(), tx.user(bob)?.unwrap());
            let c = Client::web(None);
            create_space(tx, &a, "eng", "Engineering", &c, 1)?;
            create_space(tx, &a, "ops", "Operations", &c, 1)?;
            set_member_role(tx, &a, "eng", "bob", Role::Viewer, &c, 2)?;
            let (t, secret) = create_token(tx, &b, "Claude Code", &c, 3)?;
            Ok((t.id, secret))
        })
        .await
        .unwrap();
    let cfg = ApiConfig {
        base_url: format!("https://{HOST}"),
        trust_proxy: false,
    };
    Fixture {
        app: router(db.clone(), cfg).unwrap(),
        db,
        key,
        key_id,
    }
}

/// One MCP request. `extra` are added headers (Origin, a different Host).
pub(super) async fn mcp(
    app: &Router,
    key: Option<&str>,
    extra: &[(&str, &str)],
    body: Value,
) -> (StatusCode, Value, axum::http::HeaderMap) {
    let mut b = Request::post("/mcp")
        .header(header::HOST, HOST)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-06-18");
    if let Some(k) = key {
        b = b.header(header::AUTHORIZATION, format!("Bearer {k}"));
    }
    let mut req = b.body(Body::from(body.to_string())).unwrap();
    for (name, value) in extra {
        req.headers_mut().insert(
            axum::http::HeaderName::from_bytes(name.as_bytes()).unwrap(),
            value.parse().unwrap(),
        );
    }
    let res = app.clone().oneshot(req).await.unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        headers,
    )
}

/// The text of a tool failure: asserts the reply is an `isError` tool result, not a JSON-RPC error.
pub(super) fn failure(res: &Value) -> &str {
    assert!(
        res["error"].is_null(),
        "protocol error, not a tool result: {res}"
    );
    assert_eq!(res["result"]["isError"], true, "{res}");
    res["result"]["content"][0]["text"].as_str().unwrap()
}

fn initialize(client: &str, version: &str) -> Value {
    json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": client, "version": version },
        },
    })
}

fn ping() -> Value {
    json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" })
}

#[tokio::test]
async fn initialize_lists_and_calls_list_spaces_as_the_key_owner() {
    let f = fixture().await;
    let key = Some(f.key.as_str());

    let (status, init, _) = mcp(&f.app, key, &[], initialize("claude-code", "2.1")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(init["result"]["instructions"], crate::mcp::SKILL);
    assert_eq!(
        init["result"]["serverInfo"]["name"],
        json!("tributary"),
        "{init}"
    );
    assert_eq!(
        init["result"]["serverInfo"]["version"],
        env!("CARGO_PKG_VERSION")
    );

    let list = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" });
    let (_, tools, _) = mcp(&f.app, key, &[], list).await;
    let tools = tools["result"]["tools"].as_array().unwrap();
    let spaces = tools.iter().find(|t| t["name"] == "list_spaces").unwrap();
    // Clients such as Claude Code warn on formats they do not know (uint32 and friends).
    assert!(
        !serde_json::to_string(tools)
            .unwrap()
            .contains("\"format\":\"uint"),
        "a tool schema uses an unsigned integer format"
    );
    assert!(
        spaces["description"]
            .as_str()
            .unwrap()
            .contains("your role")
    );

    let call = json!({
        "jsonrpc": "2.0", "id": 3, "method": "tools/call",
        "params": { "name": "list_spaces", "arguments": {} },
    });
    let (status, res, _) = mcp(&f.app, key, &[], call).await;
    assert_eq!(status, StatusCode::OK);
    // Bob sees `eng` as a viewer and nothing of `ops`.
    assert_eq!(
        res["result"]["structuredContent"],
        json!({ "spaces": [{ "key": "eng", "name": "Engineering", "role": "viewer" }] })
    );
}

#[tokio::test]
async fn a_missing_unknown_revoked_or_deactivated_key_gets_401_with_a_challenge() {
    let f = fixture().await;
    let (s, _, h) = mcp(&f.app, None, &[], ping()).await;
    assert_eq!(
        (s, h[header::WWW_AUTHENTICATE].to_str().unwrap()),
        (StatusCode::UNAUTHORIZED, "Bearer")
    );
    let (s, _, _) = mcp(&f.app, Some("trib_nope"), &[], ping()).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _, _) = mcp(&f.app, Some(&f.key), &[], ping()).await;
    assert_eq!(s, StatusCode::OK);

    // A deactivated owner ends the key.
    f.db.write(|tx| {
        let bob = tx.user_by_name("bob")?.unwrap();
        tx.set_deactivated(bob.id, Some(10))
    })
    .await
    .unwrap();
    let (s, _, h) = mcp(&f.app, Some(&f.key), &[], ping()).await;
    assert_eq!(
        (s, h.contains_key(header::WWW_AUTHENTICATE)),
        (StatusCode::UNAUTHORIZED, true)
    );

    // A revoked key too.
    let g = fixture().await;
    let id = g.key_id;
    g.db.write(move |tx| {
        let bob = tx.user_by_name("bob")?.unwrap();
        revoke_token(tx, &bob, id, &Client::web(None), 20)
    })
    .await
    .unwrap();
    let (s, _, _) = mcp(&g.app, Some(&g.key), &[], ping()).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_host_and_origin_must_match_the_base_url() {
    let f = fixture().await;
    let key = Some(f.key.as_str());
    let (s, _, _) = mcp(&f.app, key, &[("host", "evil.example.net")], ping()).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _, _) = mcp(
        &f.app,
        key,
        &[("origin", "https://evil.example.net")],
        ping(),
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _, _) = mcp(
        &f.app,
        key,
        &[("origin", "https://wiki.example.com")],
        ping(),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    // Localhost stays allowed (local use and tests).
    let (s, _, _) = mcp(&f.app, key, &[("host", "localhost:8080")], ping()).await;
    assert_eq!(s, StatusCode::OK);
}

#[tokio::test]
async fn a_new_client_name_on_a_key_writes_client_seen_once() {
    let f = fixture().await;
    let key = Some(f.key.as_str());
    // Same name twice (the version changes): one event. Then a different client: a second.
    for (client, version) in [
        ("claude-code", "2.1"),
        ("claude-code", "2.2"),
        ("cursor", "0.9"),
    ] {
        let (s, _, _) = mcp(&f.app, key, &[], initialize(client, version)).await;
        assert_eq!(s, StatusCode::OK);
    }
    let id = f.key_id;
    let (events, token) =
        f.db.read(move |tx| Ok((tx.audit_events(50)?, tx.token(id)?.unwrap())))
            .await
            .unwrap();
    let seen: Vec<_> = events
        .iter()
        .filter(|e| e.event.action == "token.client_seen")
        .collect();
    assert_eq!(seen.len(), 2);
    // Newest first. The audit log keeps name and version; the key keeps the name only.
    assert_eq!(seen[0].event.actor_client.as_deref(), Some("cursor 0.9"));
    assert_eq!(
        seen[1].event.actor_client.as_deref(),
        Some("claude-code 2.1")
    );
    assert_eq!(seen[1].event.actor_via.as_deref(), Some("Claude Code"));
    assert_eq!(token.client_last_seen.as_deref(), Some("cursor"));
}

#[tokio::test]
async fn skill_md_is_public_markdown() {
    let f = fixture().await;
    let req = Request::get("/SKILL.md")
        .header(header::HOST, HOST)
        .body(Body::empty())
        .unwrap();
    let res = f.app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(
        res.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("text/markdown")
    );
    assert!(res.headers().contains_key(header::CACHE_CONTROL));
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(body, crate::mcp::SKILL.as_bytes());
    // SPEC section 12: what the guide must cover.
    for needle in [
        "Search before you create",
        "base_version",
        "edit_section",
        "upload_attachment",
        "summary",
        "@mentions",
        "not available",
    ] {
        assert!(
            crate::mcp::SKILL.contains(needle),
            "SKILL.md lacks {needle}"
        );
    }
    assert!(!crate::mcp::SKILL.contains('\u{2014}'));
}

#[tokio::test]
async fn space_has_two_spellings_and_an_unknown_argument_is_refused() {
    let f = fixture().await;
    let call = |tool: &str, args: Value| {
        let body = json!({
            "jsonrpc": "2.0", "id": 9, "method": "tools/call",
            "params": { "name": tool, "arguments": args },
        });
        async { mcp(&f.app, Some(&f.key), &[], body).await.1 }
    };
    // A page tool (`space`) and a ticket tool (`space_key`), each with both spellings.
    for tool in ["page_tree", "list_ticket_fields"] {
        for name in ["space", "space_key"] {
            let v = call(tool, json!({ name: "eng" })).await;
            assert_eq!(v["result"]["isError"], false, "{tool} {name}: {v}");
        }
        let v = call(tool, json!({ "space": "eng", "space_key": "eng" })).await;
        assert_eq!(failure(&v), "Give space or space_key, not both.");
    }
    let v = call("create_page", json!({ "space": "eng", "foo": 1 })).await;
    let text = failure(&v);
    assert!(
        text.starts_with("create_page does not take `foo`. It takes: "),
        "{text}"
    );
    for name in ["space", "title", "markdown", "parent_id"] {
        assert!(text.contains(name), "{text}");
    }
    let v = call("list_spaces", json!({ "foo": 1 })).await;
    assert_eq!(
        failure(&v),
        "list_spaces does not take `foo`. It takes no arguments."
    );
}
