use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::api::{ApiConfig, router};
use crate::domain::PageId;
use crate::domain::auth::{Client, create_user};
use crate::domain::pages::{create_page, delete_page, update_page};
use crate::domain::spaces::{Role, create_space, delete_space, set_member_role};
use crate::domain::tokens::create_token;
use crate::store::sqlite::Db;

const PW: &str = "correct horse battery";
const HOST: &str = "wiki.example.com";

async fn mcp(app: &Router, key: &str, body: Value) -> (StatusCode, Value) {
    let req = Request::post("/mcp")
        .header(header::HOST, HOST)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-06-18")
        .header(header::AUTHORIZATION, format!("Bearer {key}"))
        .body(Body::from(body.to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn call_tool(app: &Router, key: &str, name: &str, arguments: Value) -> (StatusCode, Value) {
    mcp(
        app,
        key,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments },
        }),
    )
    .await
}

struct World {
    app: Router,
    bob_key: String,
    guides_id: i64,
    deploy_id: i64,
    runbook_id: i64,
    deleted_id: i64,
    hr_secret_id: i64,
    old_page_id: i64,
}

async fn seed_world() -> World {
    let db = Db::open_in_memory().unwrap();
    let (bob_key, guides_id, deploy_id, runbook_id, deleted_id, hr_secret_id, old_page_id) = db
        .write(|tx| {
            let alice_id = create_user(tx, "alice", "Alice", PW, true, 1)?;
            let bob_id = create_user(tx, "bob", "Bob", PW, false, 1)?;
            let carol_id = create_user(tx, "carol", "Carol", PW, false, 1)?;
            let alice = tx.user(alice_id)?.unwrap();
            let bob = tx.user(bob_id)?.unwrap();
            let carol = tx.user(carol_id)?.unwrap();

            let web = Client::web(None);
            let cursor = Client::key(None, "Cursor".into());

            create_space(tx, &alice, "eng", "Engineering", &web, 1)?;
            create_space(tx, &alice, "hr", "Human Resources", &web, 1)?;
            create_space(tx, &alice, "old", "Old Space", &web, 1)?;

            set_member_role(tx, &alice, "eng", "bob", Role::Viewer, &web, 2)?;
            set_member_role(tx, &alice, "eng", "carol", Role::Editor, &web, 2)?;
            set_member_role(tx, &alice, "old", "bob", Role::Viewer, &web, 2)?;

            let guides = create_page(
                tx,
                &carol,
                "eng",
                None,
                "Guides",
                "Overview of engineering guides",
                "init guides",
                &web,
                100,
            )?;
            let deploy = create_page(
                tx,
                &carol,
                "eng",
                Some(guides.page.id),
                "Deploy Guide",
                "Initial deploy",
                "init deploy",
                &web,
                110,
            )?;
            let runbook = create_page(
                tx,
                &carol,
                "eng",
                Some(deploy.page.id),
                "Runbook",
                "See [[Deploy Guide]] for steps.",
                "init runbook",
                &web,
                150,
            )?;
            let deploy_v2 = update_page(
                tx,
                &carol,
                "eng",
                deploy.page.id,
                None,
                "Deploy steps with rollback and [[Guides]]",
                "Add rollback",
                1,
                &cursor,
                200,
            )?;
            let gone = create_page(
                tx,
                &carol,
                "eng",
                None,
                "Deleted Page",
                "Links to [[Deploy Guide]] before deletion.",
                "init gone",
                &web,
                210,
            )?;
            delete_page(tx, &carol, "eng", gone.page.id, &web, 220)?;

            let hr_secret = create_page(
                tx,
                &alice,
                "hr",
                None,
                "HR Secret",
                "Private payroll and [[eng:Deploy Guide]].",
                "init hr",
                &web,
                250,
            )?;

            let old_page = create_page(
                tx,
                &alice,
                "old",
                None,
                "Archived",
                "Old space content",
                "init old",
                &web,
                260,
            )?;
            delete_space(tx, &alice, "old", &web, 270)?;

            let (_tok, bob_key) = create_token(tx, &bob, "Claude Code", &web, 300)?;
            Ok((
                bob_key,
                guides.page.id.0,
                deploy_v2.page.id.0,
                runbook.page.id.0,
                gone.page.id.0,
                hr_secret.page.id.0,
                old_page.page.id.0,
            ))
        })
        .await
        .unwrap();

    let cfg = ApiConfig {
        base_url: format!("https://{HOST}"),
        trust_proxy: false,
    };
    World {
        app: router(db, cfg).unwrap(),
        bob_key,
        guides_id,
        deploy_id,
        runbook_id,
        deleted_id,
        hr_secret_id,
        old_page_id,
    }
}

#[tokio::test]
async fn tools_list_exposes_all_read_tools_with_agent_descriptions() {
    let w = seed_world().await;
    let (status, res) = mcp(
        &w.app,
        &w.bob_key,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let tools = res["result"]["tools"].as_array().unwrap();
    for name in [
        "list_spaces",
        "search",
        "page_tree",
        "read_page",
        "backlinks",
        "recent_changes",
        "page_history",
        "read_version",
    ] {
        let tool = tools
            .iter()
            .find(|t| t["name"] == name)
            .unwrap_or_else(|| panic!("missing tool {name}"));
        let desc = tool["description"].as_str().unwrap_or_default();
        assert!(desc.len() > 20, "short description on {name}: {desc}");
    }
    let search = tools.iter().find(|t| t["name"] == "search").unwrap();
    assert!(
        search["description"]
            .as_str()
            .unwrap()
            .to_lowercase()
            .contains("before")
    );
}

#[tokio::test]
async fn read_tools_happy_paths_return_expected_structured_json() {
    let w = seed_world().await;

    // search: plain text snippet (no U+E000/U+E001 markers), limit default & explicit.
    let (status, res) =
        call_tool(&w.app, &w.bob_key, "search", json!({ "query": "rollback" })).await;
    assert_eq!(status, StatusCode::OK);
    let sc = &res["result"]["structuredContent"];
    let results = sc["results"].as_array().unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["id"], w.deploy_id);
    assert_eq!(results[0]["space"], "eng");
    assert_eq!(results[0]["title"], "Deploy Guide");
    assert_eq!(results[0]["updated_at"], 200);
    let snippet = results[0]["snippet"].as_str().unwrap();
    assert!(snippet.contains("rollback"));
    assert!(!snippet.contains('\u{E000}'));
    assert!(!snippet.contains('\u{E001}'));

    let (_, limited) = call_tool(
        &w.app,
        &w.bob_key,
        "search",
        json!({ "query": "deploy", "space": "eng", "limit": 1 }),
    )
    .await;
    assert_eq!(
        limited["result"]["structuredContent"]["results"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(limited["result"]["structuredContent"]["has_more"], true);

    // page_tree: full nested tree, depth limit, and parent_id subtree.
    let (_, tree) = call_tool(&w.app, &w.bob_key, "page_tree", json!({ "space": "eng" })).await;
    let pages = tree["result"]["structuredContent"]["pages"]
        .as_array()
        .unwrap();
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0]["id"], w.guides_id);
    assert_eq!(pages[0]["title"], "Guides");
    assert_eq!(pages[0]["children"][0]["id"], w.deploy_id);
    assert_eq!(pages[0]["children"][0]["children"][0]["id"], w.runbook_id);

    let (_, shallow) = call_tool(
        &w.app,
        &w.bob_key,
        "page_tree",
        json!({ "space": "eng", "depth": 1 }),
    )
    .await;
    assert_eq!(
        shallow["result"]["structuredContent"]["pages"][0]["children"],
        json!([])
    );

    let (_, sub) = call_tool(
        &w.app,
        &w.bob_key,
        "page_tree",
        json!({ "space": "eng", "parent_id": w.guides_id, "depth": 1 }),
    )
    .await;
    let sub_pages = sub["result"]["structuredContent"]["pages"]
        .as_array()
        .unwrap();
    assert_eq!(sub_pages.len(), 1);
    assert_eq!(sub_pages[0]["id"], w.deploy_id);
    assert_eq!(sub_pages[0]["children"], json!([]));

    // read_page by page_id and by space + title.
    let expected_url = format!("https://{HOST}/s/eng/p/{}-deploy-guide", w.deploy_id);
    for args in [
        json!({ "page_id": w.deploy_id }),
        json!({ "space": "eng", "title": "Deploy Guide" }),
    ] {
        let (_, page) = call_tool(&w.app, &w.bob_key, "read_page", args).await;
        let p = &page["result"]["structuredContent"];
        assert_eq!(p["id"], w.deploy_id);
        assert_eq!(p["space"], "eng");
        assert_eq!(p["title"], "Deploy Guide");
        assert_eq!(p["version"], 2);
        assert_eq!(p["markdown"], "Deploy steps with rollback and [[Guides]]\n");
        assert_eq!(p["author"], "Carol");
        assert_eq!(p["via"], "Cursor");
        assert_eq!(p["updated_at"], 200);
        assert_eq!(p["url"], expected_url);
        let bl = p["backlinks"].as_array().unwrap();
        assert_eq!(bl.len(), 1);
        assert_eq!(bl[0]["id"], w.runbook_id);
        assert_eq!(bl[0]["space"], "eng");
        assert_eq!(bl[0]["title"], "Runbook");
    }

    // backlinks tool: only visible live linkers.
    let (_, bl_res) = call_tool(
        &w.app,
        &w.bob_key,
        "backlinks",
        json!({ "page_id": w.deploy_id }),
    )
    .await;
    let bl = bl_res["result"]["structuredContent"]["backlinks"]
        .as_array()
        .unwrap();
    assert_eq!(bl.len(), 1);
    assert_eq!(bl[0]["id"], w.runbook_id);

    // recent_changes: all visible vs filtered by space and since.
    let (_, rc_all) = call_tool(&w.app, &w.bob_key, "recent_changes", json!({})).await;
    let changes = rc_all["result"]["structuredContent"]["changes"]
        .as_array()
        .unwrap();
    assert_eq!(changes.len(), 3);
    assert_eq!(changes[0]["page"]["id"], w.deploy_id);
    assert_eq!(changes[0]["version"], 2);
    assert_eq!(changes[0]["actor"], "Carol");
    assert_eq!(changes[0]["via"], "Cursor");
    assert_eq!(changes[0]["summary"], "Add rollback");
    assert_eq!(changes[0]["time"], 200);

    let (_, rc_since) = call_tool(
        &w.app,
        &w.bob_key,
        "recent_changes",
        json!({ "space": "eng", "since": 150, "limit": 10 }),
    )
    .await;
    let since_ids: Vec<i64> = rc_since["result"]["structuredContent"]["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["page"]["id"].as_i64().unwrap())
        .collect();
    assert_eq!(since_ids, vec![w.deploy_id, w.runbook_id]);

    // page_history & read_version (old version).
    let (_, hist) = call_tool(
        &w.app,
        &w.bob_key,
        "page_history",
        json!({ "page_id": w.deploy_id }),
    )
    .await;
    let versions = hist["result"]["structuredContent"]["versions"]
        .as_array()
        .unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0]["version"], 2);
    assert_eq!(versions[0]["actor"], "Carol");
    assert_eq!(versions[0]["via"], "Cursor");
    assert_eq!(versions[0]["summary"], "Add rollback");
    assert_eq!(versions[1]["version"], 1);
    assert_eq!(versions[1]["summary"], "init deploy");

    let (_, old_v) = call_tool(
        &w.app,
        &w.bob_key,
        "read_version",
        json!({ "page_id": w.deploy_id, "version": 1 }),
    )
    .await;
    let ov = &old_v["result"]["structuredContent"];
    assert_eq!(ov["page_id"], w.deploy_id);
    assert_eq!(ov["version"], 1);
    assert_eq!(ov["markdown"], "Initial deploy\n");
}

#[tokio::test]
async fn hidden_spaces_deleted_pages_and_missing_ids_look_identical() {
    let w = seed_world().await;

    // Baseline error from a page id that never existed.
    let (_, baseline) = call_tool(
        &w.app,
        &w.bob_key,
        "read_page",
        json!({ "page_id": PageId(99999).0 }),
    )
    .await;
    let not_found_err = baseline["error"].clone();
    assert_eq!(not_found_err["code"], -32602);
    assert!(
        not_found_err["message"]
            .as_str()
            .unwrap()
            .contains("Not found")
    );

    // Every page_id tool returns the exact same not-found error for hr, deleted page, deleted space, missing id.
    for id in [w.hr_secret_id, w.deleted_id, w.old_page_id, 99999] {
        for (tool, args) in [
            ("read_page", json!({ "page_id": id })),
            ("backlinks", json!({ "page_id": id })),
            ("page_history", json!({ "page_id": id })),
            ("read_version", json!({ "page_id": id, "version": 1 })),
        ] {
            let (status, res) = call_tool(&w.app, &w.bob_key, tool, args).await;
            assert_eq!(status, StatusCode::OK, "{tool} id={id}");
            assert_eq!(res["error"], not_found_err, "{tool} id={id}");
        }
    }

    // Space-scoped tools also treat hidden/deleted spaces and deleted pages as not found.
    for (tool, args) in [
        ("read_page", json!({ "space": "hr", "title": "HR Secret" })),
        (
            "read_page",
            json!({ "space": "eng", "title": "Deleted Page" }),
        ),
        ("read_page", json!({ "space": "old", "title": "Archived" })),
        ("page_tree", json!({ "space": "hr" })),
        ("page_tree", json!({ "space": "old" })),
        (
            "page_tree",
            json!({ "space": "eng", "parent_id": w.deleted_id }),
        ),
    ] {
        let (_, res) = call_tool(&w.app, &w.bob_key, tool, args).await;
        assert_eq!(res["error"], not_found_err, "{tool}");
    }

    // search and recent_changes return nothing from hidden or deleted spaces.
    let (_, s_hr) = call_tool(&w.app, &w.bob_key, "search", json!({ "query": "payroll" })).await;
    assert_eq!(s_hr["result"]["structuredContent"]["results"], json!([]));

    // A near miss of a hidden word is neither suggested nor used; a visible typo is corrected.
    let (_, s_typo) = call_tool(&w.app, &w.bob_key, "search", json!({ "query": "payrol" })).await;
    let sc = &s_typo["result"]["structuredContent"];
    assert_eq!(sc["results"], json!([]));
    assert_eq!(sc["corrected_query"], Value::Null);
    assert_eq!(sc["partial"], false);
    let (_, s_fix) = call_tool(&w.app, &w.bob_key, "search", json!({ "query": "rolback" })).await;
    let sc = &s_fix["result"]["structuredContent"];
    assert_eq!(sc["corrected_query"], "rollback");
    assert_eq!(sc["original_query"], "rolback");
    assert_eq!(sc["results"][0]["id"], w.deploy_id);

    let (_, s_hr_filter) = call_tool(
        &w.app,
        &w.bob_key,
        "search",
        json!({ "query": "payroll", "space": "hr" }),
    )
    .await;
    assert_eq!(
        s_hr_filter["result"]["structuredContent"]["results"],
        json!([])
    );

    let (_, rc_hr) = call_tool(
        &w.app,
        &w.bob_key,
        "recent_changes",
        json!({ "space": "hr" }),
    )
    .await;
    assert_eq!(rc_hr["result"]["structuredContent"]["changes"], json!([]));
}

#[tokio::test]
async fn invalid_inputs_return_clear_error_messages() {
    let w = seed_world().await;

    for (tool, args) in [
        ("read_page", json!({})),
        ("read_page", json!({ "space": "eng" })),
        (
            "read_page",
            json!({ "page_id": w.guides_id, "space": "eng", "title": "Guides" }),
        ),
        ("page_tree", json!({ "space": "eng", "depth": 0 })),
        (
            "read_version",
            json!({ "page_id": w.deploy_id, "version": 0 }),
        ),
    ] {
        let (status, res) = call_tool(&w.app, &w.bob_key, tool, args).await;
        assert_eq!(status, StatusCode::OK, "{tool}");
        assert_eq!(res["error"]["code"], -32602, "{tool}: {res}");
        assert!(
            !res["error"]["message"]
                .as_str()
                .unwrap_or_default()
                .is_empty(),
            "{tool}: empty error message"
        );
    }
}
