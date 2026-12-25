use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::domain::PageId;
use crate::domain::auth::Client;
use crate::domain::spaces::{Role, set_member_role};
use crate::domain::tickets;
use crate::mcp::tests::{Fixture, failure, fixture, mcp};

/// Bob (the key's owner) has `role` in `eng`; tickets are on there.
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

fn sprint(v: &Value) -> &Value {
    &v["result"]["structuredContent"]["sprint"]
}

async fn sprint_states(f: &Fixture) -> Vec<(String, String)> {
    let v = call(f, "list_sprints", json!({ "space_key": "eng" })).await;
    v["result"]["structuredContent"]["sprints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["name"].as_str().unwrap().to_string(),
                s["state"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[tokio::test]
async fn create_sprint_defaults_the_dates_like_the_web_app_and_checks_the_ones_given() {
    let f = world(Role::Editor).await;
    let made = call(
        &f,
        "create_sprint",
        json!({ "space_key": "eng", "name": "Sprint 1" }),
    )
    .await;
    let s = sprint(&made);
    assert_eq!(
        (s["name"].as_str(), s["state"].as_str()),
        (Some("Sprint 1"), Some("planned")),
        "{made}"
    );
    // Today (the server's day) to two weeks later.
    let days = |d: &Value| tickets::sprints::days_from_date(d.as_str().unwrap());
    assert_eq!(days(&s["ends_on"]) - days(&s["starts_on"]), 14);
    let today = crate::api::now().div_euclid(86_400);
    assert!((days(&s["starts_on"]) - today).abs() <= 1);

    let given = call(
        &f,
        "create_sprint",
        json!({ "space_key": "eng", "name": "Sprint 2", "start": "2026-03-02", "end": "2026-03-13" }),
    )
    .await;
    assert_eq!(sprint(&given)["starts_on"], "2026-03-02");
    assert_eq!(sprint(&given)["ends_on"], "2026-03-13");
    // Only an end: the start is still today, so an end in the past is refused.
    let bad = call(
        &f,
        "create_sprint",
        json!({ "space_key": "eng", "name": "Sprint 3", "end": "2020-01-01" }),
    )
    .await;
    assert!(
        failure(&bad).contains("cannot end before it starts"),
        "{bad}"
    );
    let bad = call(
        &f,
        "create_sprint",
        json!({ "space_key": "eng", "name": "Sprint 4", "start": "soon" }),
    )
    .await;
    assert!(failure(&bad).contains("a date like 2026-12-31"), "{bad}");
    let dup = call(
        &f,
        "create_sprint",
        json!({ "space_key": "eng", "name": "sprint 1" }),
    )
    .await;
    assert!(failure(&dup).contains("already exists"), "{dup}");
}

#[tokio::test]
async fn start_sprint_by_name_or_id_refuses_a_second_active_sprint_and_names_it() {
    let f = world(Role::Editor).await;
    for name in ["Alpha", "Beta"] {
        call(
            &f,
            "create_sprint",
            json!({ "space_key": "eng", "name": name }),
        )
        .await;
    }
    let started = call(
        &f,
        "start_sprint",
        json!({ "space_key": "eng", "sprint": "alpha" }),
    )
    .await;
    assert_eq!(sprint(&started)["state"], "active", "{started}");

    // Beta by id is refused while Alpha runs, and the reply says which and what to do.
    let id = call(&f, "list_sprints", json!({ "space_key": "eng" })).await["result"]["structuredContent"]
        ["sprints"][1]["id"]
        .to_string();
    let refused = call(
        &f,
        "start_sprint",
        json!({ "space_key": "eng", "sprint": id }),
    )
    .await;
    let msg = failure(&refused);
    assert_eq!(
        msg, "Alpha is already running. Complete it before starting another.",
        "{msg}"
    );

    // An unknown name lists the sprints that exist; an active one cannot start again.
    let unknown = call(
        &f,
        "start_sprint",
        json!({ "space_key": "eng", "sprint": "Gamma" }),
    )
    .await;
    assert!(
        failure(&unknown).contains(
            "There is no such sprint in this space. Call list_sprints to see the sprints. Sprints: Alpha (active), Beta (planned)."
        ),
        "{unknown}"
    );
    let again = call(
        &f,
        "start_sprint",
        json!({ "space_key": "eng", "sprint": "Alpha" }),
    )
    .await;
    assert!(
        failure(&again).contains("Alpha is active, and only a planned sprint can start"),
        "{again}"
    );
}

#[tokio::test]
async fn complete_sprint_moves_open_tickets_to_the_backlog_or_a_named_planned_sprint() {
    let f = world(Role::Editor).await;
    for name in ["Alpha", "Beta"] {
        call(
            &f,
            "create_sprint",
            json!({ "space_key": "eng", "name": name }),
        )
        .await;
    }
    call(
        &f,
        "start_sprint",
        json!({ "space_key": "eng", "sprint": "Alpha" }),
    )
    .await;
    for (title, status, points) in [("Open", "To do", 5), ("Finished", "Done", 3)] {
        call(
            &f,
            "create_ticket",
            json!({ "space_key": "eng", "title": title, "status": status, "sprint": "Alpha", "points": points }),
        )
        .await;
    }

    // A wrong target lists the planned sprints; the sprint stays active.
    let bad = call(
        &f,
        "complete_sprint",
        json!({ "space_key": "eng", "sprint": "Alpha", "move_open_to": "Gamma" }),
    )
    .await;
    assert!(
        failure(&bad).contains("no planned sprint called Gamma. Planned: Beta (planned)."),
        "{bad}"
    );
    let bad = call(
        &f,
        "complete_sprint",
        json!({ "space_key": "eng", "sprint": "Beta", "move_open_to": "backlog" }),
    )
    .await;
    assert!(
        failure(&bad).contains(
            "Beta is planned, and only the active sprint can be completed. Active: Alpha (active)."
        ),
        "{bad}"
    );

    // The report reads a closed sprint as it stood a second before it closed.
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let done = call(
        &f,
        "complete_sprint",
        json!({ "space_key": "eng", "sprint": "Alpha", "move_open_to": "Beta" }),
    )
    .await;
    assert_eq!(sprint(&done)["state"], "closed", "{done}");
    let report =
        f.db.write(|tx| {
            let a = tx.user_by_name("alice")?.unwrap();
            tickets::velocity(tx, &a, "eng")
        })
        .await
        .unwrap();
    let answer = &done["result"]["structuredContent"];
    assert_eq!(answer["committed"], 8.0, "{done}");
    assert_eq!(report.sprints[0].committed, 8.0);
    assert_eq!(answer["completed"], 3.0, "{done}");
    assert_eq!(answer["unit"], "points", "{done}");
    let rows = call(
        &f,
        "list_tickets",
        json!({ "space_key": "eng", "sprint": "Beta" }),
    )
    .await;
    let keys: Vec<_> = rows["result"]["structuredContent"]["tickets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["title"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(keys, ["Open"], "the open ticket moved, the done one stayed");
    assert_eq!(
        sprint_states(&f).await,
        [
            ("Alpha".to_string(), "closed".to_string()),
            ("Beta".to_string(), "planned".to_string())
        ]
    );

    // And to the backlog, by the word.
    call(
        &f,
        "start_sprint",
        json!({ "space_key": "eng", "sprint": "Beta" }),
    )
    .await;
    let done = call(
        &f,
        "complete_sprint",
        json!({ "space_key": "eng", "sprint": "Beta", "move_open_to": "Backlog" }),
    )
    .await;
    assert_eq!(sprint(&done)["state"], "closed", "{done}");
    let rows = call(
        &f,
        "list_tickets",
        json!({ "space_key": "eng", "sprint": "backlog" }),
    )
    .await;
    assert_eq!(
        rows["result"]["structuredContent"]["tickets"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn a_viewer_is_refused_every_sprint_tool_and_restore_version() {
    let f = world(Role::Viewer).await;
    // Alice makes a sprint and a page for the viewer to fail on.
    let page =
        f.db.write(|tx| {
            let a = tx.user_by_name("alice")?.unwrap();
            tickets::create_sprint(
                tx,
                &a,
                "eng",
                "Alpha",
                "",
                Some("2026-03-02"),
                Some("2026-03-13"),
            )?;
            Ok(crate::domain::pages::create_page(
                tx,
                &a,
                "eng",
                None,
                "Notes",
                "one",
                "",
                &Client::web(None),
                6,
            )?
            .page
            .id)
        })
        .await
        .unwrap();
    for (tool, args) in [
        (
            "create_sprint",
            json!({ "space_key": "eng", "name": "Beta" }),
        ),
        (
            "start_sprint",
            json!({ "space_key": "eng", "sprint": "Alpha" }),
        ),
        (
            "complete_sprint",
            json!({ "space_key": "eng", "sprint": "Alpha", "move_open_to": "backlog" }),
        ),
        (
            "restore_version",
            json!({ "page_id": page.0, "version": 1 }),
        ),
    ] {
        let res = call(&f, tool, args).await;
        assert!(
            failure(&res).starts_with("Forbidden: your role in this space is viewer"),
            "{tool}: {res}"
        );
    }
    // Nothing changed: Alpha is still planned and Beta does not exist.
    assert_eq!(
        sprint_states(&f).await,
        [("Alpha".to_string(), "planned".to_string())]
    );
}

#[tokio::test]
async fn restore_version_saves_the_old_text_as_a_new_version_with_the_key_mark() {
    let f = world(Role::Editor).await;
    let (page, ticket_page) =
        f.db.write(|tx| {
            let b = tx.user_by_name("bob")?.unwrap();
            let web = Client::web(None);
            let p = crate::domain::pages::create_page(
                tx,
                &b,
                "eng",
                None,
                "Notes",
                "first text",
                "",
                &web,
                6,
            )?;
            crate::domain::pages::update_page(
                tx,
                &b,
                "eng",
                p.page.id,
                None,
                "second text",
                "",
                1,
                &web,
                7,
            )?;
            let t = tickets::create_ticket(
                tx,
                &b,
                "eng",
                tickets::NewTicket {
                    title: "Login fails".into(),
                    markdown: "steps v1".into(),
                    ..Default::default()
                },
                &web,
                8,
            )?;
            crate::domain::pages::update_page(
                tx,
                &b,
                "eng",
                t.page.page.id,
                None,
                "steps v2",
                "",
                1,
                &web,
                9,
            )?;
            Ok((p.page.id, t.page.page.id))
        })
        .await
        .unwrap();

    let res = call(
        &f,
        "restore_version",
        json!({ "page_id": page.0, "version": 1 }),
    )
    .await;
    let out = &res["result"]["structuredContent"];
    assert_eq!(
        (out["page_id"].as_i64(), out["version"].as_i64()),
        (Some(page.0), Some(3)),
        "{res}"
    );
    let (body, via) = read(&f, page).await;
    assert_eq!(
        (body.as_str(), via.as_deref()),
        ("first text\n", Some("Claude Code"))
    );
    // History keeps all three, the new one saying where it came from.
    let history = call(&f, "page_history", json!({ "page_id": page.0 })).await;
    let versions = history["result"]["structuredContent"]["versions"]
        .as_array()
        .unwrap();
    assert_eq!(versions.len(), 3, "{history}");
    assert!(
        versions
            .iter()
            .any(|v| v["summary"] == "Restored from version 1"),
        "{history}"
    );

    // A ticket is restored by its key.
    let res = call(
        &f,
        "restore_version",
        json!({ "ticket": "ENG-1", "version": 1 }),
    )
    .await;
    assert_eq!(res["result"]["structuredContent"]["version"], 3, "{res}");
    assert_eq!(read(&f, ticket_page).await.0, "steps v1\n");
    // A ticket answers with its ticket screen, like every other ticket tool.
    assert_eq!(
        res["result"]["structuredContent"]["url"], "https://wiki.example.com/s/eng/t/1",
        "{res}"
    );
    // The page keeps its own address.
    assert!(out["url"].as_str().unwrap().contains("/s/eng/p/"), "{res}");

    // Restoring the version that is already current saves nothing and is not an error.
    let same = call(
        &f,
        "restore_version",
        json!({ "ticket": "ENG-1", "version": 3 }),
    )
    .await;
    assert_eq!(
        same["result"]["structuredContent"]["message"],
        "Version 3 is already the current text. Nothing to do.",
        "{same}"
    );
    assert_eq!(same["result"]["structuredContent"]["version"], 3, "{same}");
    assert!(same["result"]["isError"] != true, "{same}");
    // Version 1 has the text that version 3 has now: also nothing to do, and history stays at 3.
    let same = call(
        &f,
        "restore_version",
        json!({ "ticket": "ENG-1", "version": 1 }),
    )
    .await;
    assert!(
        same["result"]["structuredContent"]["message"]
            .as_str()
            .unwrap()
            .ends_with("Nothing to do."),
        "{same}"
    );
    let history = call(&f, "page_history", json!({ "page_id": ticket_page.0 })).await;
    assert_eq!(
        history["result"]["structuredContent"]["versions"]
            .as_array()
            .unwrap()
            .len(),
        3,
        "{history}"
    );

    // A missing parameter is named in the house style, not as raw serde text.
    let lost = call(&f, "restore_version", json!({ "page_id": page.0 })).await;
    assert_eq!(
        failure(&lost),
        "The version parameter is missing. The version to bring back, from `page_history`. Add it and call restore_version again.",
        "{lost}"
    );

    // What to do next, when the version, the page or the arguments are wrong.
    let gone = call(
        &f,
        "restore_version",
        json!({ "page_id": page.0, "version": 9 }),
    )
    .await;
    assert!(
        failure(&gone).contains("There is no version 9 of this page. Call page_history"),
        "{gone}"
    );
    let both = call(
        &f,
        "restore_version",
        json!({ "page_id": page.0, "ticket": "ENG-1", "version": 1 }),
    )
    .await;
    assert!(failure(&both).contains("page_id or ticket"), "{both}");
    let none = call(&f, "restore_version", json!({ "version": 1 })).await;
    assert!(failure(&none).contains("page_id or ticket"), "{none}");
    let nobody = call(
        &f,
        "restore_version",
        json!({ "ticket": "ENG-99", "version": 1 }),
    )
    .await;
    assert!(failure(&nobody).starts_with("Not found"), "{nobody}");
}

async fn read(f: &Fixture, id: PageId) -> (String, Option<String>) {
    f.db.read(move |tx| {
        let p = tx.page(id)?.unwrap();
        Ok((p.body, p.updated_via))
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn a_key_with_an_unknown_prefix_names_the_prefixes() {
    let f = world(Role::Editor).await;
    call(
        &f,
        "create_ticket",
        json!({ "space_key": "eng", "title": "One" }),
    )
    .await;
    for (tool, args) in [
        ("update_ticket", json!({ "ticket": "ENGINEERING-1" })),
        ("read_page", json!({ "ticket": "ENGINEERING-1" })),
        (
            "restore_version",
            json!({ "ticket": "ENGINEERING-1", "version": 1 }),
        ),
        (
            "link_tickets",
            json!({ "from": "ENGINEERING-1", "to": "ENG-1", "kind": "blocks" }),
        ),
    ] {
        let v = call(&f, tool, args).await;
        assert!(
            failure(&v).contains("No ticket ENGINEERING-1. Ticket keys here start with ENG."),
            "{tool}: {v}"
        );
    }
    let v = call(&f, "read_page", json!({ "ticket": "ENG-99" })).await;
    assert!(failure(&v).starts_with("Not found."), "{v}");
}
