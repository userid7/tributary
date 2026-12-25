use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::domain::PageId;
use crate::domain::auth::Client;
use crate::domain::pages;
use crate::domain::spaces::{Role, set_member_role};
use crate::domain::tickets;
use crate::mcp::tests::{Fixture, failure, fixture, mcp};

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
    assert_eq!(res["result"]["structuredContent"], json!({ "current": 2 }));
    assert!(failure(&res).contains("version 2"));
    let v =
        f.db.read(move |tx| Ok(tx.page(id)?.unwrap()))
            .await
            .unwrap();
    assert_eq!((v.version, v.body.as_str()), (2, "one\n"));
}

#[tokio::test]
async fn a_conflict_with_no_overlap_says_the_changes_can_be_combined() {
    let (f, _) = editor().await;
    let (_, made) = call(
        &f,
        "create_page",
        json!({ "space": "eng", "title": "Plan", "markdown": "top\n\nmiddle\n\nend\n" }),
    )
    .await;
    let id = made["result"]["structuredContent"]["page_id"]
        .as_i64()
        .unwrap();
    call(
        &f,
        "update_page",
        json!({ "page_id": id, "base_version": 1, "markdown": "top\n\nmiddle\n\nend\n\nmore\n" }),
    )
    .await;
    let (_, res) = call(
        &f,
        "update_page",
        json!({ "page_id": id, "base_version": 1, "markdown": "TOP\n\nmiddle\n\nend\n" }),
    )
    .await;
    assert_eq!(res["result"]["structuredContent"], json!({ "current": 2 }));
    assert!(failure(&res).starts_with("Your change and the newer version touch different lines"));
    assert!(failure(&res).contains("base_version 2"));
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
    assert!(failure(&viewer).starts_with("Forbidden: your role in this space is viewer"));
    let (_, none) = call(&f, "move_page", json!({ "page_id": 2 })).await;
    let (_, missing) = call(&f, "move_page", json!({ "page_id": 99 })).await;
    assert!(failure(&none).starts_with("Not found"));
    assert_eq!(none["result"], missing["result"]);
    let (_, create) = call(
        &f,
        "create_page",
        json!({ "space": "eng", "title": "T", "markdown": "m" }),
    )
    .await;
    assert!(failure(&create).starts_with("Forbidden"));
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
    assert!(failure(&bad).contains("own child"));
}

#[tokio::test]
async fn nothing_can_be_deleted_through_mcp() {
    let f = fixture().await;
    let list = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" });
    let (_, tools, _) = mcp(&f.app, Some(&f.key), &[], list).await;
    for t in tools["result"]["tools"].as_array().unwrap() {
        let name = t["name"].as_str().unwrap();
        // `restore_version` puts old text back as a new version (history is kept); restoring
        // something from the trash is still not exposed.
        for banned in ["delete", "purge", "trash", "restore"] {
            assert!(
                !name.contains(banned) || name == "restore_version",
                "{name}"
            );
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

#[tokio::test]
async fn edit_section_replace_append_conflict_and_read_page_sections() {
    let (f, _) = editor().await;

    // Create a multi-section page.
    let (s, created) = call(
        &f,
        "create_page",
        json!({
            "space": "eng",
            "title": "Runbook",
            "markdown": "# Intro\n\nOverview.\n\n## Setup\n\nFirst setup.\n\n## Setup\n\nSecond setup.\n"
        }),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let page_id = created["result"]["structuredContent"]["page_id"]
        .as_i64()
        .unwrap();

    // read_page returns headings in page order; passing `section` returns only that section.
    let (s, full) = call(&f, "read_page", json!({ "page_id": page_id })).await;
    assert_eq!(s, StatusCode::OK);
    let expected_headings = json!([
        { "level": 1, "text": "Intro", "anchor": "intro" },
        { "level": 2, "text": "Setup", "anchor": "setup" },
        { "level": 2, "text": "Setup", "anchor": "setup-1" }
    ]);
    assert_eq!(
        full["result"]["structuredContent"]["headings"],
        expected_headings
    );

    let (s, sec_read) = call(
        &f,
        "read_page",
        json!({ "page_id": page_id, "section": "setup-1" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        sec_read["result"]["structuredContent"]["markdown"],
        "## Setup\n\nSecond setup.\n"
    );
    assert_eq!(
        sec_read["result"]["structuredContent"]["headings"],
        expected_headings
    );
    assert_eq!(sec_read["result"]["structuredContent"]["version"], 1);

    // Unknown anchor in read_page returns an error listing the page's anchors.
    let (s, bad_read) = call(
        &f,
        "read_page",
        json!({ "page_id": page_id, "section": "nope" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        failure(&bad_read),
        "No section 'nope'. Sections: intro, setup, setup-1"
    );

    // edit_section replace on `setup` at version 1 -> version 2.
    let (s, rep) = call(
        &f,
        "edit_section",
        json!({
            "page_id": page_id,
            "op": "replace",
            "section": "setup",
            "base_version": 1,
            "markdown": "Updated first setup."
        }),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(rep["result"]["structuredContent"]["version"], 2);

    // edit_section replace on `setup-1` with stale base_version = 1 succeeds because `setup-1` did not change.
    let (s, rep2) = call(
        &f,
        "edit_section",
        json!({
            "page_id": page_id,
            "op": "replace",
            "section": "setup-1",
            "base_version": 1,
            "markdown": "Updated second setup.",
            "summary": "refresh second setup"
        }),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(rep2["result"]["structuredContent"]["version"], 3);

    // edit_section replace on `setup` with stale base_version = 1 conflicts (current = 3).
    let (s, conflict) = call(
        &f,
        "edit_section",
        json!({
            "page_id": page_id,
            "op": "replace",
            "section": "setup",
            "base_version": 1,
            "markdown": "Conflicting edit."
        }),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        conflict["result"]["structuredContent"],
        json!({ "current": 3 })
    );
    assert!(failure(&conflict).contains("version 3"));

    // edit_section append with a section and without a section (stale base_version ignored).
    let (s, app_sec) = call(
        &f,
        "edit_section",
        json!({
            "page_id": page_id,
            "op": "append",
            "section": "setup",
            "base_version": 1,
            "markdown": "Extra setup."
        }),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(app_sec["result"]["structuredContent"]["version"], 4);

    let (s, app_end) = call(
        &f,
        "edit_section",
        json!({
            "page_id": page_id,
            "op": "append",
            "markdown": "## Tail\n\nAppended at end."
        }),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(app_end["result"]["structuredContent"]["version"], 5);

    let (_, after) = call(&f, "read_page", json!({ "page_id": page_id })).await;
    assert_eq!(
        after["result"]["structuredContent"]["markdown"],
        "# Intro\n\nOverview.\n\n## Setup\n\nUpdated first setup.\n\nExtra setup.\n\n## Setup\n\nUpdated second setup.\n\n## Tail\n\nAppended at end.\n"
    );

    // Unknown anchor on edit_section reaches the agent with the anchor list.
    let (_, bad_edit) = call(
        &f,
        "edit_section",
        json!({
            "page_id": page_id,
            "op": "append",
            "section": "ghost",
            "markdown": "x"
        }),
    )
    .await;
    assert_eq!(
        failure(&bad_edit),
        "No section 'ghost'. Sections: intro, setup, setup-1, tail"
    );
}

#[tokio::test]
async fn a_taken_title_names_the_page_that_has_it() {
    let (f, id) = editor().await;
    let (_, res) = call(
        &f,
        "create_page",
        json!({ "space": "eng", "title": "Root", "markdown": "m" }),
    )
    .await;
    assert!(
        failure(&res).contains(&format!("It is page {}", id.0)),
        "{res}"
    );
}

#[tokio::test]
async fn create_page_from_a_built_in_or_a_template_page_fills_the_placeholders() {
    let (f, _) = editor().await;
    let today = crate::domain::templates::date_of(crate::api::now());
    let body_of = |id: i64| {
        let db = f.db.clone();
        async move {
            db.read(move |tx| Ok(tx.page(PageId(id))?.unwrap().body))
                .await
                .unwrap()
        }
    };

    // A built-in, matched ignoring case: title, author's display name and today's date go in.
    let (_, res) = call(
        &f,
        "create_page",
        json!({ "space": "eng", "title": "Sprint 12 sync", "template": "meeting NOTES" }),
    )
    .await;
    let id = res["result"]["structuredContent"]["page_id"]
        .as_i64()
        .unwrap();
    let body = body_of(id).await;
    assert!(body.contains("Meeting: Sprint 12 sync"), "{body}");
    assert!(
        body.contains(&format!("Date: {today}. Notes by Bob.")),
        "{body}"
    );
    assert!(!body.contains("{{"), "{body}");

    // A template page in the space wins, and `markdown` is added after its text.
    let template =
        f.db.write(|tx| {
            let b = tx.user_by_name("bob")?.unwrap();
            let v = pages::create_page(
                tx,
                &b,
                "eng",
                None,
                "Weekly",
                "Hi {{author}}, {{title}}",
                "",
                &Client::web(None),
                6,
            )?;
            crate::domain::templates::set_template(
                tx,
                &b,
                "eng",
                v.page.id,
                true,
                &Client::web(None),
                7,
            )?;
            Ok(())
        })
        .await;
    template.unwrap();
    let (_, res) = call(
        &f,
        "create_page",
        json!({ "space": "eng", "title": "Week 3", "template": "weekly", "markdown": "Extra line" }),
    )
    .await;
    let id = res["result"]["structuredContent"]["page_id"]
        .as_i64()
        .unwrap();
    assert_eq!(body_of(id).await, "Hi Bob, Week 3\n\nExtra line\n");

    // Unknown names list the choices; no markdown and no template is an error.
    let (_, res) = call(
        &f,
        "create_page",
        json!({ "space": "eng", "title": "X", "template": "nope" }),
    )
    .await;
    let msg = failure(&res);
    assert!(
        msg.contains("no template called \"nope\"")
            && msg.contains("Weekly")
            && msg.contains("How-to guide"),
        "{msg}"
    );
    let (_, res) = call(&f, "create_page", json!({ "space": "eng", "title": "Y" })).await;
    assert_eq!(failure(&res), "Give markdown, a template, or both.");
}

#[tokio::test]
async fn both_page_tools_answer_the_ticket_url_for_a_ticket() {
    let (f, _) = editor().await;
    let id =
        f.db.write(|tx| {
            let a = tx.user_by_name("alice")?.unwrap();
            tickets::set_settings(
                tx,
                &a,
                "eng",
                Some(true),
                Some("ENG"),
                &Client::web(None),
                6,
            )?;
            let t = tickets::create_ticket(
                tx,
                &a,
                "eng",
                tickets::NewTicket {
                    title: "A ticket".into(),
                    ..Default::default()
                },
                &Client::web(None),
                7,
            )?;
            Ok(t.page.page.id.0)
        })
        .await
        .unwrap();
    for (tool, args) in [
        (
            "update_page",
            json!({ "page_id": id, "base_version": 1, "markdown": "one" }),
        ),
        (
            "edit_section",
            json!({ "page_id": id, "op": "append", "markdown": "two" }),
        ),
    ] {
        let (_, v) = call(&f, tool, args).await;
        let url = v["result"]["structuredContent"]["url"].as_str().unwrap();
        assert!(url.ends_with("/s/eng/t/1"), "{tool}: {v}");
    }
}
