//! `trib mcp` (SPEC section 13, TRIB-94) over in-memory pipes, beside a server on the same file.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tower::ServiceExt;

use super::Wiki;
use crate::api::{ApiConfig, FilesConfig, ServeMode, router_with_mode};
use crate::domain::auth::Client;
use crate::domain::{spaces, users};
use crate::store::blobs::FsBlobs;
use crate::store::sqlite::Db;

async fn get(app: &axum::Router, path: &str) -> (u16, String) {
    let req = Request::get(path)
        .header(header::HOST, "127.0.0.1:8080")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status().as_u16();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[tokio::test]
async fn a_stdio_session_creates_a_page_the_running_server_sees() {
    let dir = std::env::temp_dir().join(format!("pm-modes-stdio-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("tributary.db");
    // Two `Db`s on one file, as two processes have.
    let server_db = Db::open(&file).unwrap();
    server_db.migrate().unwrap();
    let owner = server_db
        .write(|tx| {
            users::create_owner_if_empty(tx, 1)?;
            let owner = users::owner(tx)?;
            spaces::create_space(tx, &owner, "eng", "Engineering", &Client::web(None), 1)?;
            Ok(owner.id)
        })
        .await
        .unwrap();
    let mode = ServeMode {
        no_login: true,
        headless: true,
        ..Default::default()
    };
    let files = FilesConfig {
        dir: dir.join("files"),
        ..Default::default()
    };
    let app = router_with_mode(server_db, ApiConfig::default(), files, mode).unwrap();

    // Headless: no web app and no guide page, but /api, /health, /files and /mcp answer.
    let (status, text) = get(&app, "/").await;
    assert_eq!(status, 404);
    assert_eq!(
        text,
        "This Tributary runs without a web app. Agents connect at http://127.0.0.1:8080/mcp."
    );
    assert_eq!(get(&app, "/SKILL.md").await.0, 404);
    assert_eq!(get(&app, "/health").await.0, 200);
    assert_eq!(get(&app, "/api/health").await.0, 200);
    let missing_file = get(&app, "/files/aa/x.png").await;
    assert_eq!(missing_file.0, 404);
    assert!(missing_file.1.contains("not_found"), "{}", missing_file.1);
    assert_ne!(get(&app, "/mcp").await.0, 404);
    // The tree is now cached in the server.
    let before = get(&app, "/api/spaces/eng/tree").await.1;
    assert!(!before.contains("From stdio"), "{before}");

    let wiki = Wiki::stdio(
        Db::open(&file).unwrap(),
        None,
        Arc::new(FsBlobs::new(dir.join("files"))),
        1024 * 1024,
        owner,
    );
    let (client, server) = tokio::io::duplex(64 * 1024);
    let session = async move {
        let (read, mut write) = tokio::io::split(client);
        let mut lines = BufReader::new(read).lines();
        let init = json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "claude-code", "version": "2.1" },
            },
        });
        let initialized = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        let list = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" });
        let create = json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": {
                "name": "create_page",
                "arguments": { "space": "eng", "title": "From stdio", "markdown": "Hi" },
            },
        });
        let mut answers = Vec::new();
        for message in [init, initialized, list, create] {
            write
                .write_all(format!("{message}\n").as_bytes())
                .await
                .unwrap();
            if message.get("id").is_some() {
                let line = lines.next_line().await.unwrap().unwrap();
                answers.push(serde_json::from_str::<Value>(&line).unwrap());
            }
        }
        answers
    };
    let (served, answers) = tokio::join!(wiki.serve_session(tokio::io::split(server)), session);
    served.unwrap();
    assert!(
        answers[1]["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "create_page")
    );
    let made = &answers[2]["result"]["structuredContent"];
    assert_eq!(made["url"], Value::Null, "{made}");
    assert!(made.as_object().unwrap().contains_key("url"));

    let after = get(&app, "/api/spaces/eng/tree").await.1;
    assert!(after.contains("From stdio"), "{after}");
    let id = made["page_id"].as_i64().unwrap();
    let history = get(&app, &format!("/api/spaces/eng/pages/{id}/versions"))
        .await
        .1;
    assert!(history.contains(r#""via":"claude-code""#), "{history}");

    // Headless over HTTP answers no web address either.
    let call = json!({
        "jsonrpc": "2.0", "id": 4, "method": "tools/call",
        "params": { "name": "read_page", "arguments": { "page_id": id } },
    });
    let req = Request::post("/mcp")
        .header(header::HOST, "127.0.0.1:8080")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .body(Body::from(call.to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let read: Value = serde_json::from_slice(&bytes).unwrap();
    let page = &read["result"]["structuredContent"];
    assert_eq!(page["title"], "From stdio", "{read}");
    assert_eq!(page["url"], Value::Null);

    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
}
