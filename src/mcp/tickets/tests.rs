use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::domain::auth::Client;
use crate::domain::spaces::{Role, set_member_role};
use crate::domain::tickets;
use crate::mcp::tests::{Fixture, fixture, mcp};

/// Bob (the key's owner) is a viewer in `eng` until `editor` raises him; tickets are on in `eng`.
async fn world(role: Role) -> Fixture {
    let f = fixture().await;
    f.db.write(move |tx| {
        let a = tx.user_by_name("alice")?.unwrap();
        set_member_role(tx, &a, "eng", "bob", role, &Client::web(None), 4)?;
        tickets::set_settings(tx, &a, "eng", Some(true), None, &Client::web(None), 5)?;
        Ok(())
    })
    .await
    .unwrap();
    f
}

async fn call(f: &Fixture, tool: &str, args: Value) -> Value {
    let body = json!({
        "jsonrpc": "2.0", "id": 9, "method": "tools/call",
        "params": { "name": tool, "arguments": args },
    });
    let (s, v, _) = mcp(&f.app, Some(&f.key), &[], body).await;
    assert_eq!(s, StatusCode::OK);
    v
}

fn fields(v: &Value) -> &Value {
    &v["result"]["structuredContent"]["ticket"]
}

#[tokio::test]
async fn an_agent_creates_updates_reads_and_lists_tickets_by_name() {
    let f = world(Role::Editor).await;

    let made = call(
        &f,
        "create_ticket",
        json!({ "space_key": "eng", "title": "Login fails", "markdown": "Steps", "type": "bug",
                "status": "In progress", "assignee": "me", "priority": "high",
                "labels": ["Auth"], "points": 2.5, "due": "2026-12-01" }),
    )
    .await;
    let out = &made["result"]["structuredContent"];
    assert_eq!(fields(&made)["key"], "ENG-1", "{made}");
    assert_eq!(fields(&made)["assignee"], "bob");
    assert_eq!(fields(&made)["status"], "In progress");
    assert_eq!(fields(&made)["labels"], json!(["auth"]));
    let id = out["page_id"].as_i64().unwrap();
    assert_eq!(
        out["url"],
        format!("https://wiki.example.com/s/eng/p/{id}-login-fails")
    );

    // Update by key: status by name, clear a field, and the key mark lands in the history.
    let upd = call(
        &f,
        "update_ticket",
        json!({ "ticket": "eng-1", "status": "Done", "clear": ["due"], "points": 3 }),
    )
    .await;
    assert_eq!(fields(&upd)["category"], "done", "{upd}");
    assert_eq!(fields(&upd)["due"], Value::Null);
    assert_eq!(fields(&upd)["points"], 3.0);
    assert!(fields(&upd)["resolved_at"].is_i64());
    let events =
        f.db.read(move |tx| tx.ticket_events(crate::domain::PageId(id)))
            .await
            .unwrap();
    assert!(
        events
            .iter()
            .filter(|e| e.field == "status")
            .all(|e| e.actor_via.as_deref() == Some("Claude Code"))
    );

    // Bad input is an error the agent can act on.
    let bad = call(
        &f,
        "update_ticket",
        json!({ "ticket": "ENG-1", "clear": ["title"] }),
    )
    .await;
    assert!(
        bad["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Cannot clear")
    );
    let bad = call(
        &f,
        "update_ticket",
        json!({ "ticket": "ENG-1", "status": "Nope" }),
    )
    .await;
    assert!(bad["error"]["message"].is_string());
    let bad = call(
        &f,
        "update_ticket",
        json!({ "ticket": "ENG-77", "priority": "low" }),
    )
    .await;
    assert!(
        bad["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("Not found")
    );

    // read_page by key and by id return the same ticket block.
    let by_key = call(&f, "read_page", json!({ "ticket": "ENG-1" })).await;
    assert_eq!(by_key["result"]["structuredContent"]["id"], id);
    assert_eq!(fields(&by_key)["status"], "Done");
    let by_id = call(&f, "read_page", json!({ "page_id": id })).await;
    assert_eq!(fields(&by_id)["key"], "ENG-1");
    let both = call(&f, "read_page", json!({ "ticket": "ENG-1", "page_id": id })).await;
    assert!(both["error"].is_object());

    // A plain page has no ticket block.
    let page = call(
        &f,
        "create_page",
        json!({ "space": "eng", "title": "Plain", "markdown": "x" }),
    )
    .await;
    let pid = page["result"]["structuredContent"]["page_id"]
        .as_i64()
        .unwrap();
    let plain = call(&f, "read_page", json!({ "page_id": pid })).await;
    assert_eq!(fields(&plain), &Value::Null);

    // Lists: by space, by filters, and "mine" across spaces.
    call(
        &f,
        "create_ticket",
        json!({ "space_key": "eng", "title": "Second", "labels": ["web"] }),
    )
    .await;
    let all = call(
        &f,
        "list_tickets",
        json!({ "space_key": "eng", "sort": "key", "order": "asc" }),
    )
    .await;
    let rows = all["result"]["structuredContent"]["tickets"]
        .as_array()
        .unwrap();
    assert_eq!(
        rows.iter()
            .map(|r| r["key"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["ENG-1", "ENG-2"]
    );
    let open = call(
        &f,
        "list_tickets",
        json!({ "space_key": "eng", "category": "open" }),
    )
    .await;
    assert_eq!(
        open["result"]["structuredContent"]["tickets"][0]["key"],
        "ENG-2"
    );
    let none = call(
        &f,
        "list_tickets",
        json!({ "space_key": "eng", "assignee": "none" }),
    )
    .await;
    assert_eq!(
        none["result"]["structuredContent"]["tickets"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let mine = call(&f, "list_tickets", json!({})).await;
    let rows = mine["result"]["structuredContent"]["tickets"]
        .as_array()
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["key"], "ENG-1");
    let page = call(
        &f,
        "list_tickets",
        json!({ "space_key": "eng", "limit": 1 }),
    )
    .await;
    assert!(page["result"]["structuredContent"]["next_cursor"].is_string());
}

#[tokio::test]
async fn a_viewer_key_reads_but_cannot_write_tickets() {
    let f = world(Role::Viewer).await;
    f.db.write(|tx| {
        let a = tx.user_by_name("alice")?.unwrap();
        let new = tickets::NewTicket {
            title: "Seed".into(),
            ..tickets::NewTicket::default()
        };
        tickets::create_ticket(tx, &a, "eng", new, &Client::web(None), 6)?;
        Ok(())
    })
    .await
    .unwrap();

    let made = call(
        &f,
        "create_ticket",
        json!({ "space_key": "eng", "title": "No" }),
    )
    .await;
    assert!(
        made["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("Forbidden"),
        "{made}"
    );
    let upd = call(
        &f,
        "update_ticket",
        json!({ "ticket": "ENG-1", "priority": "high" }),
    )
    .await;
    assert!(
        upd["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("Forbidden"),
        "{upd}"
    );
    let read = call(&f, "read_page", json!({ "ticket": "ENG-1" })).await;
    assert_eq!(fields(&read)["key"], "ENG-1");
    let list = call(&f, "list_tickets", json!({ "space_key": "eng" })).await;
    assert_eq!(
        list["result"]["structuredContent"]["tickets"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // No role in `ops`: the same answer as a space that does not exist.
    let ops = call(&f, "list_tickets", json!({ "space_key": "ops" })).await;
    assert!(
        ops["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("Not found")
    );
}
