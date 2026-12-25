use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::domain::auth::Client;
use crate::domain::spaces::{Role, set_member_role};
use crate::domain::tickets;
use crate::mcp::tests::{Fixture, failure, fixture, mcp};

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
async fn errors_say_what_to_do_next() {
    let f = world(Role::Editor).await;
    // list_tickets with an unknown status lists the valid ones, like create_ticket.
    let bad = call(
        &f,
        "list_tickets",
        json!({ "space_key": "eng", "status": "Nope" }),
    )
    .await;
    assert!(
        failure(&bad).contains("Use one of: To do, In progress, In review, Done"),
        "{bad}"
    );
    // An unknown person points to list_people, in create, update and list.
    let bad = call(
        &f,
        "create_ticket",
        json!({ "space_key": "eng", "title": "T", "assignee": "nobody" }),
    )
    .await;
    assert!(
        failure(&bad)
            .contains("There is no such person. Call list_people to see who is in the space."),
        "{bad}"
    );
    let bad = call(
        &f,
        "list_tickets",
        json!({ "space_key": "eng", "assignee": "nobody" }),
    )
    .await;
    assert!(failure(&bad).contains("Call list_people"), "{bad}");

    // A parameter of the wrong type names the parameter and the type it needs.
    let bad = call(&f, "read_page", json!({ "page_id": "abc" })).await;
    assert_eq!(
        failure(&bad),
        "The page_id parameter must be an integer, not a string. Fix it and call read_page again."
    );
    let bad = call(
        &f,
        "list_tickets",
        json!({ "space_key": "eng", "limit": 2.5 }),
    )
    .await;
    assert!(
        failure(&bad).starts_with("The limit parameter must be an integer, not a number."),
        "{bad}"
    );
    let bad = call(&f, "search", json!({ "query": ["a"] })).await;
    assert!(
        failure(&bad).starts_with("The query parameter must be a string, not a list."),
        "{bad}"
    );
    // A null for an optional parameter is fine, and the right types still work.
    let ok = call(
        &f,
        "list_tickets",
        json!({ "space_key": "eng", "limit": null, "q": "x" }),
    )
    .await;
    assert_eq!(ok["result"]["isError"], false, "{ok}");
}

#[tokio::test]
async fn an_agent_searches_and_lists_changes_with_ticket_keys() {
    let f = world(Role::Editor).await;
    f.db.write(|tx| {
        let b = tx.user_by_name("bob")?.unwrap();
        let new = tickets::NewTicket {
            title: "Login fails".into(),
            markdown: "Users cannot sign in".into(),
            ..tickets::NewTicket::default()
        };
        tickets::create_ticket(tx, &b, "eng", new, &Client::web(None), 10)?;
        crate::domain::pages::create_page(
            tx,
            &b,
            "eng",
            None,
            "Login notes",
            "How login works",
            "",
            &Client::web(None),
            11,
        )?;
        Ok(())
    })
    .await
    .unwrap();

    let res = call(&f, "search", json!({ "query": "login" })).await;
    let hits = res["result"]["structuredContent"]["results"]
        .as_array()
        .unwrap();
    let hit = |title: &str| hits.iter().find(|h| h["title"] == title).unwrap();
    assert_eq!(hit("Login fails")["ticket_key"], "ENG-1", "{res}");
    assert_eq!(
        hit("Login fails")["url"],
        "https://wiki.example.com/s/eng/t/1"
    );
    assert_eq!(hit("Login notes")["ticket_key"], Value::Null);
    let page_url = hit("Login notes")["url"].as_str().unwrap();
    assert!(
        page_url.starts_with("https://wiki.example.com/s/eng/p/"),
        "{page_url}"
    );

    let res = call(&f, "recent_changes", json!({ "space": "eng" })).await;
    let changes = res["result"]["structuredContent"]["changes"]
        .as_array()
        .unwrap();
    let change = |title: &str| {
        changes
            .iter()
            .find(|c| c["page"]["title"] == title)
            .unwrap()
    };
    assert_eq!(change("Login fails")["ticket_key"], "ENG-1", "{res}");
    assert_eq!(
        change("Login fails")["url"],
        "https://wiki.example.com/s/eng/t/1"
    );
    assert_eq!(change("Login notes")["ticket_key"], Value::Null);
    assert!(
        change("Login notes")["url"]
            .as_str()
            .unwrap()
            .contains("/p/")
    );

    // list_tickets rows link to the ticket screen too.
    let res = call(&f, "list_tickets", json!({ "space_key": "eng" })).await;
    assert_eq!(
        res["result"]["structuredContent"]["tickets"][0]["url"],
        "https://wiki.example.com/s/eng/t/1"
    );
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
    // The ticket screen, not the page path (which only redirects there).
    assert_eq!(out["url"], "https://wiki.example.com/s/eng/t/1");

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
    assert!(failure(&bad).contains("Cannot clear"));
    let bad = call(
        &f,
        "update_ticket",
        json!({ "ticket": "ENG-1", "status": "Nope" }),
    )
    .await;
    // A wrong status name lists the valid ones.
    assert!(
        failure(&bad).contains("Use one of: To do, In progress, In review, Done"),
        "{bad}"
    );
    let bad = call(
        &f,
        "create_ticket",
        json!({ "space_key": "eng", "title": "T", "status": "Nope" }),
    )
    .await;
    assert!(failure(&bad).contains("Use one of:"), "{bad}");
    let bad = call(
        &f,
        "update_ticket",
        json!({ "ticket": "ENG-77", "priority": "low" }),
    )
    .await;
    assert!(failure(&bad).starts_with("Not found"));

    // read_page by key and by id return the same ticket block.
    let by_key = call(&f, "read_page", json!({ "ticket": "ENG-1" })).await;
    assert_eq!(by_key["result"]["structuredContent"]["id"], id);
    assert_eq!(fields(&by_key)["status"], "Done");
    // A ticket reads back the ticket screen URL and its key, like list_tickets (review3 r8).
    assert_eq!(
        by_key["result"]["structuredContent"]["url"],
        "https://wiki.example.com/s/eng/t/1"
    );
    assert_eq!(by_key["result"]["structuredContent"]["ticket_key"], "ENG-1");
    let by_id = call(&f, "read_page", json!({ "page_id": id })).await;
    assert_eq!(fields(&by_id)["key"], "ENG-1");
    assert_eq!(
        by_id["result"]["structuredContent"]["url"],
        "https://wiki.example.com/s/eng/t/1"
    );
    assert_eq!(by_id["result"]["structuredContent"]["ticket_key"], "ENG-1");
    let both = call(&f, "read_page", json!({ "ticket": "ENG-1", "page_id": id })).await;
    failure(&both);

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
    assert!(plain["result"]["structuredContent"]["ticket_key"].is_null());
    assert!(
        plain["result"]["structuredContent"]["url"]
            .as_str()
            .unwrap()
            .starts_with("https://wiki.example.com/s/eng/p/")
    );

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
    assert!(failure(&made).starts_with("Forbidden"), "{made}");
    let upd = call(
        &f,
        "update_ticket",
        json!({ "ticket": "ENG-1", "priority": "high" }),
    )
    .await;
    assert!(failure(&upd).starts_with("Forbidden"), "{upd}");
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
    assert!(failure(&ops).starts_with("Not found"));
}

#[tokio::test]
async fn an_agent_lists_sprints_and_names_sprints_and_fields() {
    let f = world(Role::Editor).await;
    f.db.write(|tx| {
        let a = tx.user_by_name("alice")?.unwrap();
        let web = Client::web(None);
        tickets::create_sprint(
            tx,
            &a,
            "eng",
            "Sprint 7",
            "Ship login",
            Some("2026-01-05"),
            Some("2026-01-09"),
        )?;
        tickets::create_field(
            tx,
            &a,
            "eng",
            "Estimate",
            crate::store::FieldKind::Number,
            &[],
            &web,
            6,
        )?;
        tickets::create_field(
            tx,
            &a,
            "eng",
            "Env",
            crate::store::FieldKind::Select,
            &["prod".into(), "staging".into()],
            &web,
            6,
        )?;
        Ok(())
    })
    .await
    .unwrap();

    let made = call(
        &f,
        "create_ticket",
        json!({ "space_key": "eng", "title": "Login", "points": 3, "sprint": "sprint 7",
                "fields": { "estimate": 2.5, "Env": "prod" } }),
    )
    .await;
    assert_eq!(fields(&made)["sprint"], "Sprint 7", "{made}");
    assert_eq!(
        fields(&made)["fields"],
        json!([
            { "name": "Estimate", "kind": "number", "value": 2.5 },
            { "name": "Env", "kind": "select", "value": "prod" },
        ])
    );

    let list = call(&f, "list_sprints", json!({ "space_key": "eng" })).await;
    let s = &list["result"]["structuredContent"]["sprints"][0];
    assert_eq!(
        (
            s["name"].clone(),
            s["state"].clone(),
            s["tickets"].clone(),
            s["points"].clone()
        ),
        (json!("Sprint 7"), json!("planned"), json!(1), json!(3.0)),
        "{list}"
    );

    // Update: change a field, clear another, move out of the sprint, filter by sprint name.
    let upd = call(
        &f,
        "update_ticket",
        json!({ "ticket": "ENG-1", "fields": { "Env": "staging", "Estimate": null }, "clear": ["sprint"] }),
    )
    .await;
    assert_eq!(fields(&upd)["sprint"], Value::Null, "{upd}");
    assert_eq!(fields(&upd)["fields"][0]["value"], Value::Null);
    assert_eq!(fields(&upd)["fields"][1]["value"], "staging");
    call(
        &f,
        "update_ticket",
        json!({ "ticket": "ENG-1", "sprint": "Sprint 7" }),
    )
    .await;
    let rows = call(
        &f,
        "list_tickets",
        json!({ "space_key": "eng", "sprint": "Sprint 7" }),
    )
    .await;
    assert_eq!(
        rows["result"]["structuredContent"]["tickets"][0]["key"],
        "ENG-1"
    );

    // Bad names are errors an agent can act on.
    for args in [
        json!({ "ticket": "ENG-1", "sprint": "Nope" }),
        json!({ "ticket": "ENG-1", "fields": { "Nope": 1 } }),
        json!({ "ticket": "ENG-1", "fields": { "Env": "dev" } }),
        json!({ "ticket": "ENG-1", "fields": { "Estimate": "many" } }),
    ] {
        let bad = call(&f, "update_ticket", args.clone()).await;
        assert!(!failure(&bad).is_empty(), "{args} {bad}");
    }

    // An unknown sprint says which tool lists them, in create_ticket and update_ticket alike.
    let words = "There is no such sprint in this space. Call list_sprints to see the sprints.";
    let bad = call(
        &f,
        "update_ticket",
        json!({ "ticket": "ENG-1", "sprint": "Nope" }),
    )
    .await;
    assert_eq!(failure(&bad), words, "{bad}");
    let bad = call(
        &f,
        "create_ticket",
        json!({ "space_key": "eng", "title": "Other", "sprint": "Nope" }),
    )
    .await;
    assert_eq!(failure(&bad), words, "{bad}");

    // A viewer key still reads sprints.
    let v = world(Role::Viewer).await;
    let list = call(&v, "list_sprints", json!({ "space_key": "eng" })).await;
    assert!(list["result"]["structuredContent"]["sprints"].is_array());
}

#[tokio::test]
async fn list_ticket_fields_and_list_people_say_what_a_space_accepts() {
    let f = world(Role::Viewer).await;
    let res = call(&f, "list_ticket_fields", json!({ "space_key": "eng" })).await;
    let setup = &res["result"]["structuredContent"];
    assert_eq!(
        setup["statuses"][0],
        json!({ "name": "To do", "category": "todo" })
    );
    assert!(
        setup["types"]
            .as_array()
            .unwrap()
            .contains(&json!("subtask"))
    );
    assert!(
        setup["priorities"]
            .as_array()
            .unwrap()
            .contains(&json!("medium"))
    );
    assert!(setup["fields"].is_array());
    failure(&call(&f, "list_ticket_fields", json!({ "space_key": "ops" })).await);

    let res = call(
        &f,
        "list_people",
        json!({ "space_key": "eng", "query": "ali" }),
    )
    .await;
    assert_eq!(
        res["result"]["structuredContent"]["people"][0]["username"],
        "alice"
    );
    failure(&call(&f, "list_people", json!({ "space_key": "ops" })).await);
}

#[tokio::test]
async fn an_agent_links_tickets_and_reads_the_links_with_read_page() {
    let f = world(Role::Editor).await;
    f.db.write(|tx| {
        let b = tx.user_by_name("bob")?.unwrap();
        for title in ["Fix login", "Ship release"] {
            let new = tickets::NewTicket {
                title: title.into(),
                ..tickets::NewTicket::default()
            };
            tickets::create_ticket(tx, &b, "eng", new, &Client::web(None), 10)?;
        }
        Ok(())
    })
    .await
    .unwrap();

    let ok = call(
        &f,
        "link_tickets",
        json!({ "from": "ENG-1", "to": "ENG-2", "kind": "blocks" }),
    )
    .await;
    assert_eq!(ok["result"]["isError"], false, "{ok}");
    let links = &ok["result"]["structuredContent"]["links"];
    assert_eq!(links[0]["relation"], "blocks", "{ok}");
    assert_eq!(links[0]["ticket"], "ENG-2");
    assert_eq!(links[0]["status"], "To do");

    // The other side reads it the other way round, in read_page.
    let read = call(&f, "read_page", json!({ "ticket": "ENG-2" })).await;
    let links = &fields(&read)["links"];
    assert_eq!(links[0]["relation"], "is blocked by", "{read}");
    assert_eq!(links[0]["ticket"], "ENG-1");
    assert_eq!(links[0]["title"], "Fix login");

    // Both tickets got an event with the key's mark.
    let events =
        f.db.read(|tx| {
            let bob = tx.user_by_name("bob")?.unwrap();
            let v = tickets::get_ticket(tx, &bob, "eng", 2)?;
            Ok(v.events
                .iter()
                .filter(|e| e.field == "link")
                .map(|e| (e.new.clone(), e.actor_via.clone()))
                .collect::<Vec<_>>())
        })
        .await
        .unwrap();
    assert_eq!(
        events,
        [(
            Some("is blocked by ENG-1".to_string()),
            Some("Claude Code".to_string())
        )]
    );

    // Linking what is already linked succeeds, says nothing changed and shows the links.
    let twice = call(
        &f,
        "link_tickets",
        json!({ "from": "ENG-1", "to": "ENG-2", "kind": "blocks" }),
    )
    .await;
    assert_eq!(twice["result"]["isError"], false, "{twice}");
    assert_eq!(
        twice["result"]["structuredContent"]["message"],
        "ENG-1 already blocks ENG-2. Nothing changed.",
        "{twice}"
    );
    assert_eq!(
        twice["result"]["structuredContent"]["links"][0]["ticket"], "ENG-2",
        "{twice}"
    );
    assert!(
        ok["result"]["structuredContent"]["message"].is_null(),
        "{ok}"
    );

    // Errors say what to do next.
    let again = call(
        &f,
        "link_tickets",
        json!({ "from": "ENG-2", "to": "ENG-1", "kind": "blocks" }),
    )
    .await;
    assert!(
        failure(&again).contains("Remove that link first"),
        "{again}"
    );
    let kind = call(
        &f,
        "link_tickets",
        json!({ "from": "ENG-1", "to": "ENG-2", "kind": "is blocked by" }),
    )
    .await;
    assert!(failure(&kind).contains("swap from and to"), "{kind}");
    let far = call(
        &f,
        "link_tickets",
        json!({ "from": "ENG-1", "to": "ENG-9", "kind": "relates" }),
    )
    .await;
    assert!(failure(&far).contains("check the key"), "{far}");
    let none = call(
        &f,
        "unlink_tickets",
        json!({ "from": "ENG-1", "to": "ENG-2", "kind": "relates" }),
    )
    .await;
    assert!(
        failure(&none).contains("Read the ticket to see its links"),
        "{none}"
    );

    let gone = call(
        &f,
        "unlink_tickets",
        json!({ "from": "ENG-1", "to": "ENG-2", "kind": "blocks" }),
    )
    .await;
    assert_eq!(
        gone["result"]["structuredContent"]["links"],
        json!([]),
        "{gone}"
    );
    let read = call(&f, "read_page", json!({ "ticket": "ENG-2" })).await;
    assert_eq!(fields(&read)["links"], json!([]));
}

#[tokio::test]
async fn a_viewer_key_cannot_link_tickets() {
    let f = world(Role::Viewer).await;
    f.db.write(|tx| {
        let a = tx.user_by_name("alice")?.unwrap();
        for title in ["One", "Two"] {
            let new = tickets::NewTicket {
                title: title.into(),
                ..tickets::NewTicket::default()
            };
            tickets::create_ticket(tx, &a, "eng", new, &Client::web(None), 10)?;
        }
        Ok(())
    })
    .await
    .unwrap();
    let res = call(
        &f,
        "link_tickets",
        json!({ "from": "ENG-1", "to": "ENG-2", "kind": "relates" }),
    )
    .await;
    assert!(
        failure(&res).starts_with("Forbidden: your role in this space is viewer"),
        "{res}"
    );
}
