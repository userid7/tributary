use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::domain::PageId;
use crate::domain::auth::Client;
use crate::domain::pages;
use crate::domain::spaces::{Role, set_member_role};
use crate::mcp::tests::{Fixture, fixture, mcp};

/// Bob is an editor in `eng` (and has a page there); the key is named "Claude Code".
async fn editor() -> (Fixture, PageId) {
    let f = fixture().await;
    let id =
        f.db.write(|tx| {
            let a = tx.user_by_name("alice")?.unwrap();
            let b = tx.user_by_name("bob")?.unwrap();
            set_member_role(tx, &a, "eng", "bob", Role::Editor, &Client::web(None), 4)?;
            let v = pages::create_page(
                tx,
                &b,
                "eng",
                None,
                "Root",
                "hello",
                "",
                &Client::web(None),
                5,
            )?;
            Ok(v.page.id)
        })
        .await
        .unwrap();
    (f, id)
}

async fn call(f: &Fixture, tool: &str, args: Value) -> (StatusCode, Value) {
    let body = json!({
        "jsonrpc": "2.0", "id": 9, "method": "tools/call",
        "params": { "name": tool, "arguments": args },
    });
    let (s, v, _) = mcp(&f.app, Some(&f.key), &[], body).await;
    (s, v)
}

#[tokio::test]
async fn create_then_read_back_with_url_and_normalised_markdown() {
    let (f, _) = editor().await;
    let (_, res) = call(
        &f,
        "create_page",
        json!({ "space": "eng", "title": "Deploy Guide", "markdown": "a  \r\nb\r\n\r\n\r\n\r\nc" }),
    )
    .await;
    let out = &res["result"]["structuredContent"];
    let id = out["page_id"].as_i64().unwrap();
    assert_eq!(out["version"], 1);
    assert_eq!(
        out["url"],
        format!("https://wiki.example.com/s/eng/p/{id}-deploy-guide")
    );
    let body =
        f.db.read(move |tx| Ok(tx.page(PageId(id))?.unwrap().body))
            .await
            .unwrap();
    assert_eq!(
        body,
        crate::domain::markdown::normalise("a  \r\nb\r\n\r\n\r\n\r\nc")
    );
}

#[tokio::test]
async fn update_makes_version_two_via_the_key_name_and_audits_the_client() {
    let (f, id) = editor().await;
    mcp_init(&f).await;
    let (_, res) = call(
        &f,
        "update_page",
        json!({ "page_id": id.0, "base_version": 1, "markdown": "new", "summary": "why" }),
    )
    .await;
    assert_eq!(res["result"]["structuredContent"]["version"], 2);
    let (page, events) =
        f.db.read(move |tx| Ok((tx.page(id)?.unwrap(), tx.audit_events(10)?)))
            .await
            .unwrap();
    assert_eq!(
        (page.version, page.updated_via.as_deref().unwrap_or("")),
        (2, "Claude Code")
    );
    let e = events
        .iter()
        .find(|e| e.event.action == "page.updated")
        .unwrap();
    assert_eq!(e.event.actor_via.as_deref(), Some("Claude Code"));
    assert_eq!(e.event.actor_client.as_deref(), Some("claude-code"));
}

async fn mcp_init(f: &Fixture) {
    let init = json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": { "name": "claude-code", "version": "2.1" } },
    });
    mcp(&f.app, Some(&f.key), &[], init).await;
}

#[tokio::test]
async fn a_stale_base_version_is_a_conflict_with_current() {
    let (f, id) = editor().await;
    call(
        &f,
        "update_page",
        json!({ "page_id": id.0, "base_version": 1, "markdown": "one" }),
    )
    .await;
    let (_, res) = call(
        &f,
        "update_page",
        json!({ "page_id": id.0, "base_version": 1, "markdown": "two" }),
    )
    .await;
    assert_eq!(res["error"]["data"], json!({ "current": 2 }));
    assert!(
        res["error"]["message"]
            .as_str()
            .unwrap()
            .contains("version 2")
    );
    let v =
        f.db.read(move |tx| Ok(tx.page(id)?.unwrap()))
            .await
            .unwrap();
    assert_eq!((v.version, v.body.as_str()), (2, "one\n"));
}

#[tokio::test]
async fn a_viewer_is_forbidden_and_no_role_or_a_missing_page_is_not_found() {
    let f = fixture().await;
    // Bob is a viewer in eng; page 1 in eng, page 2 in ops (no role).
    f.db.write(|tx| {
        let a = tx.user_by_name("alice")?.unwrap();
        let c = Client::web(None);
        pages::create_page(tx, &a, "eng", None, "E", "x", "", &c, 5)?;
        pages::create_page(tx, &a, "ops", None, "O", "x", "", &c, 5)?;
        Ok(())
    })
    .await
    .unwrap();
    let (_, viewer) = call(
        &f,
        "update_page",
        json!({ "page_id": 1, "base_version": 1, "markdown": "y" }),
    )
    .await;
    assert!(
        viewer["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("Forbidden: your role in this space is viewer")
    );
    let (_, none) = call(&f, "move_page", json!({ "page_id": 2 })).await;
    let (_, missing) = call(&f, "move_page", json!({ "page_id": 99 })).await;
    assert!(
        none["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("Not found")
    );
    assert_eq!(none["error"], missing["error"]);
    let (_, create) = call(
        &f,
        "create_page",
        json!({ "space": "eng", "title": "T", "markdown": "m" }),
    )
    .await;
    assert!(
        create["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("Forbidden")
    );
}

#[tokio::test]
async fn move_under_a_page_and_to_the_top_but_not_under_its_own_child() {
    let (f, root) = editor().await;
    let child =
        f.db.write(move |tx| {
            let b = tx.user_by_name("bob")?.unwrap();
            let v = pages::create_page(
                tx,
                &b,
                "eng",
                Some(root),
                "Child",
                "c",
                "",
                &Client::web(None),
                6,
            )?;
            Ok(v.page.id)
        })
        .await
        .unwrap();
    let parent_of = |id: PageId| {
        let db = f.db.clone();
        async move {
            db.read(move |tx| Ok(tx.page(id)?.unwrap().parent_id))
                .await
                .unwrap()
        }
    };
    let (_, res) = call(&f, "move_page", json!({ "page_id": child.0 })).await;
    assert_eq!(res["result"]["structuredContent"], json!({ "ok": true }));
    assert_eq!(parent_of(child).await, None);
    call(
        &f,
        "move_page",
        json!({ "page_id": child.0, "new_parent_id": root.0, "position": 0 }),
    )
    .await;
    assert_eq!(parent_of(child).await, Some(root));
    let (_, bad) = call(
        &f,
        "move_page",
        json!({ "page_id": root.0, "new_parent_id": child.0 }),
    )
    .await;
    assert!(
        bad["error"]["message"]
            .as_str()
            .unwrap()
            .contains("own child")
    );
}

#[tokio::test]
async fn nothing_can_be_deleted_through_mcp() {
    let f = fixture().await;
    let list = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" });
    let (_, tools, _) = mcp(&f.app, Some(&f.key), &[], list).await;
    for t in tools["result"]["tools"].as_array().unwrap() {
        let name = t["name"].as_str().unwrap();
        for banned in ["delete", "purge", "trash", "restore"] {
            assert!(!name.contains(banned), "{name}");
        }
    }
    assert!(
        tools["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "create_page")
    );
}

#[tokio::test]
async fn mcp_create_and_update_page_mentions_notify_and_return_without_access() {
    let (f, id) = editor().await;
    // carol has no access to eng; alice is site admin (has access); bob is actor.
    let alice_id =
        f.db.write(|tx| {
            crate::domain::auth::create_user(
                tx,
                "carol",
                "Carol",
                "correct horse battery",
                false,
                1,
            )?;
            Ok(tx.user_by_name("alice")?.unwrap().id)
        })
        .await
        .unwrap();

    let (s, created) = call(
        &f,
        "create_page",
        json!({ "space": "eng", "title": "Plan", "markdown": "Ping @alice and @carol" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        created["result"]["structuredContent"]["mentions_without_access"],
        json!(["carol"])
    );

    let (s, updated) = call(
        &f,
        "update_page",
        json!({
            "page_id": id.0,
            "base_version": 1,
            "markdown": "Ask @Alice @carol @bob",
            "summary": "mention"
        }),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        updated["result"]["structuredContent"]["mentions_without_access"],
        json!(["carol"])
    );

    let notices =
        f.db.read(move |tx| {
            tx.notifications(&crate::store::InboxQuery {
                user: alice_id,
                site_admin: true,
                unread_only: false,
                before: None,
                limit: 20,
            })
        })
        .await
        .unwrap();
    assert_eq!(notices.len(), 2);
    assert_eq!(notices[0].kind, crate::store::NoticeKind::Mention);
    assert_eq!(notices[0].via.as_deref(), Some("Claude Code"));
    assert_eq!(notices[1].kind, crate::store::NoticeKind::Mention);
}
