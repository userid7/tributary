//! Writing extras over HTTP (SPEC "Writing extras"): templates, comments on selected text and
//! taking a page out. Roles: alice site admin, ed editor, vw viewer, nobody none.

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use super::*;
use crate::domain::spaces::Role;
use crate::store::sqlite::Db;

const PW: &str = "correct horse battery";

async fn world() -> (Router, Db) {
    let db = Db::open_in_memory().unwrap();
    db.write(|tx| {
        for (name, admin) in [
            ("alice", true),
            ("ed", false),
            ("vw", false),
            ("nobody", false),
        ] {
            crate::domain::auth::create_user(tx, name, name, PW, admin, 1)?;
        }
        let eng = tx.create_space(&crate::store::NewSpace {
            key: "eng".into(),
            name: "Engineering".into(),
            created_at: 1,
        })?;
        for (name, role) in [("ed", Role::Editor), ("vw", Role::Viewer)] {
            let uid = tx.user_by_name(name)?.unwrap().id;
            tx.set_user_role(eng, uid, role)?;
        }
        Ok(())
    })
    .await
    .unwrap();
    let app = router(
        db.clone(),
        ApiConfig {
            base_url: "https://wiki.example.com".into(),
            trust_proxy: false,
        },
    )
    .unwrap();
    (app, db)
}

async fn login(app: &Router, user: &str) -> String {
    let req = Request::post("/api/login")
        .header(header::HOST, "wiki.example.com")
        .header(header::CONTENT_TYPE, "application/json")
        .header("sec-fetch-site", "same-origin")
        .body(Body::from(
            json!({ "username": user, "password": PW }).to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    res.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

/// One request as `cookie`: status, headers and body bytes.
async fn send(
    app: &Router,
    method: &str,
    path: &str,
    cookie: &str,
    body: Option<Value>,
) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "wiki.example.com")
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .header("sec-fetch-site", "same-origin")
        .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    (
        status,
        headers,
        res.into_body().collect().await.unwrap().to_bytes().to_vec(),
    )
}

async fn call(
    app: &Router,
    method: &str,
    path: &str,
    cookie: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let (s, _, bytes) = send(app, method, path, cookie, body).await;
    (s, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn templates_route_lists_built_ins_and_space_templates_and_viewers_can_read_it() {
    let (app, _) = world().await;
    let (ed, vw, nobody) = (
        login(&app, "ed").await,
        login(&app, "vw").await,
        login(&app, "nobody").await,
    );

    let (s, made) = call(
        &app,
        "POST",
        "/api/spaces/eng/pages",
        &ed,
        Some(json!({ "title": "Retro", "markdown": "## Retro {{date}}" })),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    let id = made["page"]["id"].as_i64().unwrap();
    assert_eq!(made["page"]["template"], false);

    // Before it is marked, only the three built-ins are offered.
    let (s, list) = call(&app, "GET", "/api/spaces/eng/templates", &vw, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(list["templates"].as_array().unwrap().len(), 3);

    // A viewer cannot mark; an editor can; the tree and the page carry the flag.
    let path = format!("/api/spaces/eng/pages/{id}/template");
    assert_eq!(
        call(&app, "PUT", &path, &vw, Some(json!({ "template": true })))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            &path,
            &nobody,
            Some(json!({ "template": true }))
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    let (s, put) = call(&app, "PUT", &path, &ed, Some(json!({ "template": true }))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(put["page"]["template"], true);
    assert_eq!(put["page"]["version"], 1);
    let (_, tree) = call(&app, "GET", "/api/spaces/eng/tree", &vw, None).await;
    assert_eq!(tree["pages"][0]["template"], true);

    let (_, list) = call(&app, "GET", "/api/spaces/eng/templates", &vw, None).await;
    let names: Vec<_> = list["templates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["name"].as_str().unwrap(), t["builtin"].as_bool().unwrap()))
        .collect();
    assert_eq!(
        names,
        [
            ("Retro", false),
            ("Meeting notes", true),
            ("Decision record", true),
            ("How-to guide", true)
        ]
    );
    assert_eq!(list["templates"][0]["id"], id);
    assert_eq!(list["templates"][0]["markdown"], "## Retro {{date}}\n");
    assert_eq!(list["templates"][1]["id"], Value::Null);
    assert_eq!(
        call(&app, "GET", "/api/spaces/eng/templates", &nobody, None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn creating_with_a_template_date_fills_the_placeholders_and_a_plain_page_keeps_them() {
    let (app, _) = world().await;
    let ed = login(&app, "ed").await;
    let body = "Date {{date}} by {{author}}: {{title}} {{other}}";

    let (s, v) = call(
        &app,
        "POST",
        "/api/spaces/eng/pages",
        &ed,
        Some(json!({ "title": "Standup", "markdown": body, "template_date": "2026-12-25" })),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    assert_eq!(
        v["page"]["markdown"],
        "Date 2026-12-25 by ed: Standup {{other}}\n"
    );

    let (s, v) = call(
        &app,
        "POST",
        "/api/spaces/eng/pages",
        &ed,
        Some(json!({ "title": "Plain", "markdown": body })),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    assert_eq!(v["page"]["markdown"], format!("{body}\n"));

    for bad in ["25-12-2026", "2026-13-01", ""] {
        let (s, v) = call(
            &app,
            "POST",
            "/api/spaces/eng/pages",
            &ed,
            Some(json!({ "title": format!("Bad {bad}"), "markdown": "x", "template_date": bad })),
        )
        .await;
        assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "{v}");
    }
}

#[tokio::test]
async fn comments_on_selected_text_store_an_anchor_and_resolve_by_role() {
    let (app, _) = world().await;
    let (ed, vw, nobody) = (
        login(&app, "ed").await,
        login(&app, "vw").await,
        login(&app, "nobody").await,
    );
    let (_, made) = call(
        &app,
        "POST",
        "/api/spaces/eng/pages",
        &ed,
        Some(json!({ "title": "Plan", "markdown": "Restart the worker." })),
    )
    .await;
    let id = made["page"]["id"].as_i64().unwrap();
    let comments = format!("/api/spaces/eng/pages/{id}/comments");

    // A viewer comments on selected text; the anchor comes back, and the limits are 422s.
    let anchor = json!({ "quote": "the worker", "prefix": "Restart ", "suffix": "." });
    let (s, c) = call(
        &app,
        "POST",
        &comments,
        &vw,
        Some(json!({ "markdown": "Why?", "anchor": anchor })),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    assert_eq!(c["comment"]["anchor"], anchor);
    assert_eq!(c["comment"]["resolved_at"], Value::Null);
    let cid = c["comment"]["id"].as_i64().unwrap();
    for bad in [
        json!({ "quote": "" }),
        json!({ "quote": "x", "prefix": "p".repeat(33) }),
    ] {
        let (s, _) = call(
            &app,
            "POST",
            &comments,
            &vw,
            Some(json!({ "markdown": "no", "anchor": bad })),
        )
        .await;
        assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let (s, _) = call(
        &app,
        "POST",
        &comments,
        &vw,
        Some(json!({ "markdown": "no", "parent_id": cid, "anchor": anchor })),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (_, plain) = call(
        &app,
        "POST",
        &comments,
        &vw,
        Some(json!({ "markdown": "Plain" })),
    )
    .await;
    assert_eq!(plain["comment"]["anchor"], Value::Null);

    // Resolve: the author and an editor may; someone with no role cannot see it; a plain comment refuses.
    let path = format!("{comments}/{cid}/resolved");
    let (s, r) = call(&app, "PUT", &path, &ed, Some(json!({ "resolved": true }))).await;
    assert_eq!(s, StatusCode::OK);
    assert!(r["comment"]["resolved_at"].as_i64().is_some());
    assert_eq!(
        call(
            &app,
            "PUT",
            &path,
            &nobody,
            Some(json!({ "resolved": false }))
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    let (s, r) = call(&app, "PUT", &path, &vw, Some(json!({ "resolved": false }))).await;
    assert_eq!(
        (s, &r["comment"]["resolved_at"]),
        (StatusCode::OK, &Value::Null)
    );
    let plain_path = format!("{comments}/{}/resolved", plain["comment"]["id"]);
    assert_eq!(
        call(
            &app,
            "PUT",
            &plain_path,
            &ed,
            Some(json!({ "resolved": true }))
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // An editor's comment cannot be resolved by a viewer who is not its author.
    let (_, theirs) = call(
        &app,
        "POST",
        &comments,
        &ed,
        Some(json!({ "markdown": "Mine", "anchor": anchor })),
    )
    .await;
    let theirs = format!("{comments}/{}/resolved", theirs["comment"]["id"]);
    assert_eq!(
        call(&app, "PUT", &theirs, &vw, Some(json!({ "resolved": true })))
            .await
            .0,
        StatusCode::FORBIDDEN
    );

    // The list carries both fields.
    let (_, list) = call(&app, "GET", &comments, &vw, None).await;
    assert_eq!(list["comments"][0]["anchor"], anchor);
}

#[tokio::test]
async fn markdown_download_has_headers_front_matter_and_the_stored_text() {
    let (app, _) = world().await;
    let (ed, vw, nobody) = (
        login(&app, "ed").await,
        login(&app, "vw").await,
        login(&app, "nobody").await,
    );
    let (_, made) = call(
        &app,
        "POST",
        "/api/spaces/eng/pages",
        &ed,
        Some(json!({ "title": "Deploy guide", "markdown": "# Steps\n\n- one\n" })),
    )
    .await;
    let id = made["page"]["id"].as_i64().unwrap();
    let path = format!("/api/spaces/eng/pages/{id}/markdown");

    let (s, h, body) = send(&app, "GET", &path, &vw, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h[header::CONTENT_TYPE], "text/markdown; charset=utf-8");
    assert_eq!(
        h[header::CONTENT_DISPOSITION],
        "attachment; filename=\"Deploy guide.md\""
    );
    let text = String::from_utf8(body).unwrap();
    let (front, rest) = text
        .strip_prefix("---\n")
        .unwrap()
        .split_once("\n---\n\n")
        .unwrap();
    assert_eq!(rest, "# Steps\n\n- one\n");
    let lines: Vec<_> = front.lines().collect();
    assert_eq!(lines[0], "title: \"Deploy guide\"");
    assert_eq!(lines[1], "space: eng");
    assert_eq!(lines[2], "version: 1");
    assert!(
        lines[3].starts_with("updated: 20") && lines[3].ends_with('Z'),
        "{}",
        lines[3]
    );
    assert_eq!(
        lines[4],
        format!("url: https://wiki.example.com/s/eng/p/{id}-deploy-guide")
    );

    // A title with other characters gets a safe ASCII name and the UTF-8 form; unsafe characters become dashes.
    let (_, odd) = call(
        &app,
        "POST",
        "/api/spaces/eng/pages",
        &ed,
        Some(json!({ "title": "Café: a/b", "markdown": "x" })),
    )
    .await;
    let odd = odd["page"]["id"].as_i64().unwrap();
    let (_, h, _) = send(
        &app,
        "GET",
        &format!("/api/spaces/eng/pages/{odd}/markdown"),
        &ed,
        None,
    )
    .await;
    assert_eq!(
        h[header::CONTENT_DISPOSITION],
        "attachment; filename=\"Caf_- a-b.md\"; filename*=UTF-8''Caf%C3%A9-%20a-b.md"
    );

    // A page with its own front matter keeps one block; no role and a missing page look the same.
    let (_, fm) = call(
        &app,
        "POST",
        "/api/spaces/eng/pages",
        &ed,
        Some(json!({ "title": "Notes", "markdown": "---\ntags: a\n---\n\nHello\n" })),
    )
    .await;
    let fm = fm["page"]["id"].as_i64().unwrap();
    let (_, _, body) = send(
        &app,
        "GET",
        &format!("/api/spaces/eng/pages/{fm}/markdown"),
        &vw,
        None,
    )
    .await;
    let text = String::from_utf8(body).unwrap();
    assert_eq!(text.matches("\n---").count(), 1, "{text}");
    assert!(text.contains("tags: a\n---\n\nHello"), "{text}");
    assert_eq!(
        send(&app, "GET", &path, &nobody, None).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send(
            &app,
            "GET",
            "/api/spaces/eng/pages/9999/markdown",
            &vw,
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn ticket_markdown_is_the_exports_note_and_the_page_route_points_to_it() {
    use crate::domain::export::{Content, export_space};
    use crate::domain::tickets::{NewTicket, create_ticket, set_settings};
    use crate::domain::users::Actor;

    let (app, db) = world().await;
    let (ed, vw, nobody) = (
        login(&app, "ed").await,
        login(&app, "vw").await,
        login(&app, "nobody").await,
    );
    let web = crate::domain::auth::Client::web(None);
    let page_id = db
        .write(move |tx| {
            let alice = tx.user_by_name("alice")?.unwrap();
            set_settings(tx, &alice, "eng", Some(true), None, &web, 2)?;
            let n = NewTicket {
                title: "Fix: the <login>".into(),
                markdown: "Steps.".into(),
                ..Default::default()
            };
            Ok(create_ticket(tx, &alice, "eng", n, &web, 3)?.page.page.id)
        })
        .await
        .unwrap();
    let path = "/api/spaces/eng/tickets/1/markdown";

    let (s, h, body) = send(&app, "GET", path, &vw, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h[header::CONTENT_TYPE], "text/markdown; charset=utf-8");
    assert_eq!(
        h[header::CONTENT_DISPOSITION],
        "attachment; filename=\"ENG-1 Fix the login.md\""
    );
    let export = db
        .write(|tx| export_space(tx, Actor::Cli, "eng", &Default::default(), 9))
        .await
        .unwrap();
    let note = export
        .entries
        .iter()
        .find(|e| e.path == "tickets/ENG-1 Fix the login.md")
        .unwrap();
    let Content::Text(note) = &note.content else {
        panic!("a ticket note is text")
    };
    assert_eq!(&String::from_utf8(body).unwrap(), note);
    assert!(note.contains("\nkey: \"ENG-1\"\n") && note.ends_with("Steps.\n"));

    assert_eq!(send(&app, "GET", path, &ed, None).await.0, StatusCode::OK);
    assert_eq!(
        send(&app, "GET", path, &nobody, None).await.0,
        StatusCode::NOT_FOUND
    );
    let (status, v) = call(&app, "GET", "/api/spaces/eng/tickets/9/markdown", &vw, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(v["message"], "There is no ticket 9 in this space.");

    // The page route for a ticket's page id says where to go.
    let (s, v) = call(
        &app,
        "GET",
        &format!("/api/spaces/eng/pages/{}/markdown", page_id.0),
        &vw,
        None,
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    assert_eq!(
        v["message"],
        "This is a ticket. Use /api/spaces/eng/tickets/1/markdown."
    );
}
