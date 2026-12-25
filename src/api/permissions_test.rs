//! SPEC section 8 as one table. Every row is an action, every column an actor. To add an
//! action when a ticket builds it, add one `Row` (or flip a `pending` row to a live one by
//! giving it a request and the statuses). Nothing else in this file changes.

use axum::Router;
use axum::body::Body;
use axum::http::{Request, header};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::*;

const PW: &str = "correct horse battery";
const PEER: &str = "198.51.100.7:5555";

/// Columns of every row's `expect` array, in this order.
const ACTORS: [&str; 9] = [
    "none",         // no role in the space
    "viewer",       // direct viewer
    "editor",       // direct editor
    "admin",        // direct admin
    "site-admin",   // site admin flag, no role row
    "deactivated",  // was a direct admin, then deactivated
    "group-editor", // editor only through group Platform
    "group-admin",  // admin only through group Platform
    "group-viewer", // viewer only through group Platform
];

struct Row {
    action: &'static str,
    /// SPEC section 8 wording of who may do it.
    min: &'static str,
    /// None while the action does not exist yet: the row documents it and is not run.
    request: Option<(&'static str, &'static str, Option<Value>)>,
    /// Status per actor, in `ACTORS` order.
    expect: [u16; 9],
}

fn live(
    action: &'static str,
    min: &'static str,
    method: &'static str,
    path: &'static str,
    body: Option<Value>,
    expect: [u16; 9],
) -> Row {
    Row {
        action,
        min,
        request: Some((method, path, body)),
        expect,
    }
}

#[allow(dead_code)] // every row is live today; kept for the next action that is specified before it is built
fn pending(action: &'static str, min: &'static str) -> Row {
    Row {
        action,
        min,
        request: None,
        expect: [0; 9],
    }
}

fn table() -> Vec<Row> {
    // none viewer editor admin site_admin deactivated group_editor group_admin group_viewer
    let see = [404, 200, 200, 200, 200, 401, 200, 200, 200];
    let admin_only = [404, 403, 403, 200, 200, 401, 403, 200, 403];
    vec![
        // ---- live today ----
        live(
            "see the space",
            "viewer",
            "GET",
            "/api/spaces/eng",
            None,
            see,
        ),
        live(
            "list people for @mention picker",
            "viewer",
            "GET",
            "/api/spaces/eng/people?q=a",
            None,
            see,
        ),
        live(
            "search people for a picker",
            "any user",
            "GET",
            "/api/people?q=a",
            None,
            [200, 200, 200, 200, 200, 401, 200, 200, 200],
        ),
        live(
            "list my spaces",
            "any user",
            "GET",
            "/api/spaces",
            None,
            [200, 200, 200, 200, 200, 401, 200, 200, 200],
        ),
        live(
            "list recent changes",
            "any user",
            "GET",
            "/api/recent",
            None,
            [200, 200, 200, 200, 200, 401, 200, 200, 200],
        ),
        live(
            "rename space",
            "admin",
            "PATCH",
            "/api/spaces/eng",
            Some(json!({ "name": "Renamed", "description": "d" })),
            admin_only,
        ),
        live(
            "export the space as a zip",
            "admin",
            "GET",
            "/api/spaces/eng/export.zip",
            None,
            admin_only,
        ),
        live(
            "list members",
            "admin",
            "GET",
            "/api/spaces/eng/members",
            None,
            admin_only,
        ),
        live(
            "add or change a member role",
            "admin",
            "PUT",
            "/api/spaces/eng/members/carol",
            Some(json!({ "role": "editor" })),
            admin_only,
        ),
        live(
            "remove a member",
            "admin",
            "DELETE",
            "/api/spaces/eng/members/carol",
            None,
            admin_only,
        ),
        live(
            "view space audit log",
            "admin",
            "GET",
            "/api/spaces/eng/audit",
            None,
            admin_only,
        ),
        live(
            "view site audit log",
            "site admin",
            "GET",
            "/api/admin/audit",
            None,
            [404, 404, 404, 404, 200, 401, 404, 404, 404],
        ),
        // Site admins only; everyone else gets the same 404 as an unknown route.
        live(
            "create a space",
            "site admin",
            "POST",
            "/api/spaces",
            Some(json!({ "key": "new", "name": "New" })),
            [404, 404, 404, 404, 201, 401, 404, 404, 404],
        ),
        live(
            "list space groups",
            "admin",
            "GET",
            "/api/spaces/eng/groups",
            None,
            admin_only,
        ),
        live(
            "add or change a group role",
            "admin",
            "PUT",
            "/api/spaces/eng/groups/1",
            Some(json!({ "role": "admin" })),
            admin_only,
        ),
        live(
            "remove a group role",
            "admin",
            "DELETE",
            "/api/spaces/eng/groups/1",
            None,
            admin_only,
        ),
        live(
            "list groups",
            "site admin",
            "GET",
            "/api/admin/groups",
            None,
            [404, 404, 404, 404, 200, 401, 404, 404, 404],
        ),
        live(
            "create a group",
            "site admin",
            "POST",
            "/api/admin/groups",
            Some(json!({ "name": "Ops" })),
            [404, 404, 404, 404, 201, 401, 404, 404, 404],
        ),
        live(
            "view a group",
            "site admin",
            "GET",
            "/api/admin/groups/1",
            None,
            [404, 404, 404, 404, 200, 401, 404, 404, 404],
        ),
        live(
            "rename a group",
            "site admin",
            "PATCH",
            "/api/admin/groups/1",
            Some(json!({ "name": "Core" })),
            [404, 404, 404, 404, 200, 401, 404, 404, 404],
        ),
        live(
            "delete a group",
            "site admin",
            "DELETE",
            "/api/admin/groups/1",
            None,
            [404, 404, 404, 404, 200, 401, 404, 404, 404],
        ),
        live(
            "add a group member",
            "site admin",
            "PUT",
            "/api/admin/groups/1/members",
            Some(json!({ "username": "carol" })),
            [404, 404, 404, 404, 200, 401, 404, 404, 404],
        ),
        live(
            "remove a group member",
            "site admin",
            "DELETE",
            "/api/admin/groups/1/members/group-editor",
            None,
            [404, 404, 404, 404, 200, 401, 404, 404, 404],
        ),
        // ---- pending: the action does not exist yet. Replace `pending(..)` with `live(..)` ----
        live(
            "read a page",
            "viewer",
            "GET",
            "/api/spaces/eng/pages/1",
            None,
            see,
        ),
        live(
            "download Markdown",
            "viewer",
            "GET",
            "/api/spaces/eng/pages/1/markdown",
            None,
            see,
        ),
        live(
            "list templates",
            "viewer",
            "GET",
            "/api/spaces/eng/templates",
            None,
            see,
        ),
        live(
            "read the page tree",
            "viewer",
            "GET",
            "/api/spaces/eng/tree",
            None,
            see,
        ),
        live(
            "read page history",
            "viewer",
            "GET",
            "/api/spaces/eng/pages/1/versions",
            None,
            see,
        ),
        live(
            "read page diff",
            "viewer",
            "GET",
            "/api/spaces/eng/pages/1/diff?from=1&to=1",
            None,
            see,
        ),
        live(
            "attachments",
            "viewer",
            "GET",
            "/api/spaces/eng/pages/1/attachments",
            None,
            see,
        ),
        live(
            "search (visible spaces only)",
            "viewer",
            "GET",
            "/api/search?q=seed",
            None,
            [200, 200, 200, 200, 200, 401, 200, 200, 200],
        ),
        live(
            "quick switcher (visible spaces only)",
            "viewer",
            "GET",
            "/api/switch?q=seed",
            None,
            [200, 200, 200, 200, 200, 401, 200, 200, 200],
        ),
        live(
            "comment and reply",
            "viewer",
            "POST",
            "/api/spaces/eng/pages/1/comments",
            Some(json!({ "markdown": "hi" })),
            [404, 201, 201, 201, 201, 401, 201, 201, 201],
        ),
        live(
            "read comments",
            "viewer",
            "GET",
            "/api/spaces/eng/pages/1/comments",
            None,
            see,
        ),
        live(
            "watch",
            "viewer",
            "PUT",
            "/api/spaces/eng/pages/1/watch",
            None,
            see,
        ),
        live(
            "unwatch",
            "viewer",
            "DELETE",
            "/api/spaces/eng/pages/1/watch",
            None,
            see,
        ),
        live(
            "list my watched pages",
            "any user",
            "GET",
            "/api/me/watches",
            None,
            [200, 200, 200, 200, 200, 401, 200, 200, 200],
        ),
        live(
            "list my notifications",
            "any user",
            "GET",
            "/api/me/notifications",
            None,
            [200, 200, 200, 200, 200, 401, 200, 200, 200],
        ),
        live(
            "count my unread notifications",
            "any user",
            "GET",
            "/api/me/notifications/count",
            None,
            [200, 200, 200, 200, 200, 401, 200, 200, 200],
        ),
        live(
            "mark my notifications read",
            "any user",
            "POST",
            "/api/me/notifications/read",
            Some(json!({ "all": true })),
            [200, 200, 200, 200, 200, 401, 200, 200, 200],
        ),
        live(
            "create a page",
            "editor",
            "POST",
            "/api/spaces/eng/pages",
            Some(json!({ "title": "New page", "markdown": "hi" })),
            [404, 403, 201, 201, 201, 401, 201, 201, 403],
        ),
        live(
            "edit a page",
            "editor",
            "PUT",
            "/api/spaces/eng/pages/1",
            Some(json!({ "markdown": "edited", "base_version": 1 })),
            [404, 403, 200, 200, 200, 401, 200, 200, 403],
        ),
        live(
            "move a page",
            "editor",
            "POST",
            "/api/spaces/eng/pages/1/move",
            Some(json!({ "parent_id": null, "position": 0 })),
            [404, 403, 200, 200, 200, 401, 200, 200, 403],
        ),
        live(
            "mark a page as a template",
            "editor",
            "PUT",
            "/api/spaces/eng/pages/1/template",
            Some(json!({ "template": true })),
            [404, 403, 200, 200, 200, 401, 200, 200, 403],
        ),
        live(
            "link an unlinked mention",
            "editor",
            "POST",
            "/api/spaces/eng/pages/1/link-mention",
            Some(json!({ "target_id": 3, "base_version": 1 })),
            [404, 403, 200, 200, 200, 401, 200, 200, 403],
        ),
        live(
            "restore an old version",
            "editor",
            "POST",
            "/api/spaces/eng/pages/1/versions/1/restore",
            None,
            [404, 403, 200, 200, 200, 401, 200, 200, 403],
        ),
        live(
            "upload attachments",
            "editor",
            "POST",
            "/api/spaces/eng/pages/1/attachments?filename=a.txt",
            Some(json!({ "file": "bytes" })),
            [404, 403, 201, 201, 201, 401, 201, 201, 403],
        ),
        live(
            "delete a page (to trash)",
            "editor",
            "DELETE",
            "/api/spaces/eng/pages/1",
            None,
            [404, 403, 200, 200, 200, 401, 200, 200, 403],
        ),
        live(
            "delete attachments (to trash)",
            "editor",
            "DELETE",
            "/api/spaces/eng/pages/1/attachments/1",
            None,
            [404, 403, 200, 200, 200, 401, 200, 200, 403],
        ),
        // The seed comment is not on selected text, so those who may resolve get a 422 and viewers a 403.
        live(
            "resolve a comment on selected text",
            "editor, or the comment's author",
            "PUT",
            "/api/spaces/eng/pages/1/comments/1/resolved",
            Some(json!({ "resolved": true })),
            [404, 403, 422, 422, 422, 401, 422, 422, 403],
        ),
        live(
            "delete any comment",
            "admin",
            "DELETE",
            "/api/spaces/eng/pages/1/comments/1",
            None,
            admin_only,
        ),
        live(
            "list space trash",
            "admin",
            "GET",
            "/api/spaces/eng/trash",
            None,
            admin_only,
        ),
        live(
            "restore from trash",
            "admin",
            "POST",
            "/api/spaces/eng/trash/2/restore",
            None,
            admin_only,
        ),
        live(
            "purge from trash",
            "admin",
            "DELETE",
            "/api/spaces/eng/trash/2",
            None,
            admin_only,
        ),
        live(
            "delete space",
            "admin",
            "DELETE",
            "/api/spaces/eng",
            None,
            admin_only,
        ),
        live(
            "list deleted spaces",
            "site admin",
            "GET",
            "/api/admin/spaces/deleted",
            None,
            [404, 404, 404, 404, 200, 401, 404, 404, 404],
        ),
        live(
            "restore deleted space",
            "site admin",
            "POST",
            "/api/admin/spaces/old/restore",
            None,
            [404, 404, 404, 404, 200, 401, 404, 404, 404],
        ),
        live(
            "list my API keys",
            "any user",
            "GET",
            "/api/me/tokens",
            None,
            [200, 200, 200, 200, 200, 401, 200, 200, 200],
        ),
        live(
            "create an API key",
            "any user",
            "POST",
            "/api/me/tokens",
            Some(json!({ "name": "Claude Code" })),
            [201, 201, 201, 201, 201, 401, 201, 201, 201],
        ),
        // Someone else's key and a missing key look the same.
        live(
            "revoke an API key that is not mine",
            "owner of the key",
            "DELETE",
            "/api/me/tokens/999",
            None,
            [404, 404, 404, 404, 404, 401, 404, 404, 404],
        ),
        // ---- tickets (SPEC section 17.3) ----
        live(
            "read ticket settings",
            "viewer",
            "GET",
            "/api/spaces/eng/tickets/settings",
            None,
            see,
        ),
        live(
            "change ticket settings",
            "admin",
            "PUT",
            "/api/spaces/eng/tickets/settings",
            Some(json!({ "enabled": true })),
            admin_only,
        ),
        live(
            "list ticket statuses",
            "viewer",
            "GET",
            "/api/spaces/eng/ticket-statuses",
            None,
            see,
        ),
        live(
            "create a ticket status",
            "admin",
            "POST",
            "/api/spaces/eng/ticket-statuses",
            Some(json!({ "name": "Blocked", "category": "in_progress" })),
            [404, 403, 403, 201, 201, 401, 403, 201, 403],
        ),
        live(
            "rename a ticket status",
            "admin",
            "PATCH",
            "/api/spaces/eng/ticket-statuses/1",
            Some(json!({ "name": "Backlog" })),
            admin_only,
        ),
        live(
            "reorder ticket statuses",
            "admin",
            "POST",
            "/api/spaces/eng/ticket-statuses/order",
            Some(json!({ "ids": [4, 3, 2, 1] })),
            admin_only,
        ),
        live(
            "delete a ticket status",
            "admin",
            "DELETE",
            "/api/spaces/eng/ticket-statuses/2?move_to=1",
            None,
            admin_only,
        ),
        live(
            "list tickets",
            "viewer",
            "GET",
            "/api/spaces/eng/tickets",
            None,
            see,
        ),
        live(
            "read a ticket",
            "viewer",
            "GET",
            "/api/spaces/eng/tickets/1",
            None,
            see,
        ),
        live(
            "create a ticket",
            "editor",
            "POST",
            "/api/spaces/eng/tickets",
            Some(json!({ "title": "New ticket" })),
            [404, 403, 201, 201, 201, 401, 201, 201, 403],
        ),
        live(
            "download a ticket as Markdown",
            "viewer",
            "GET",
            "/api/spaces/eng/tickets/1/markdown",
            None,
            see,
        ),
        live(
            "edit a ticket",
            "editor",
            "PATCH",
            "/api/spaces/eng/tickets/1",
            Some(json!({ "priority": "high" })),
            [404, 403, 200, 200, 200, 401, 200, 200, 403],
        ),
        live(
            "move a ticket on the board",
            "editor",
            "POST",
            "/api/spaces/eng/tickets/1/move",
            Some(json!({ "status_id": 2 })),
            [404, 403, 200, 200, 200, 401, 200, 200, 403],
        ),
        live(
            "link two tickets",
            "editor",
            "POST",
            "/api/spaces/eng/tickets/1/links",
            Some(json!({ "kind": "relates", "to": "ENG-2" })),
            [404, 403, 201, 201, 201, 401, 201, 201, 403],
        ),
        live(
            "unlink two tickets",
            "editor",
            "DELETE",
            "/api/spaces/eng/tickets/1/links?kind=blocks&to=ENG-2",
            None,
            [404, 403, 200, 200, 200, 401, 200, 200, 403],
        ),
        live(
            "bulk edit tickets",
            "editor",
            "POST",
            "/api/spaces/eng/tickets/bulk",
            Some(json!({ "numbers": [1, 2], "set": { "priority": "high" } })),
            [404, 403, 200, 200, 200, 401, 200, 200, 403],
        ),
        live(
            "list saved filters",
            "viewer",
            "GET",
            "/api/spaces/eng/filters",
            None,
            see,
        ),
        live(
            "save a filter",
            "viewer",
            "POST",
            "/api/spaces/eng/filters",
            Some(json!({ "name": "Mine", "query": "assignee=me" })),
            [404, 201, 201, 201, 201, 401, 201, 201, 201],
        ),
        live(
            "list sprints",
            "viewer",
            "GET",
            "/api/spaces/eng/sprints",
            None,
            see,
        ),
        live(
            "read a sprint burndown",
            "viewer",
            "GET",
            "/api/spaces/eng/sprints/1/burndown",
            None,
            see,
        ),
        live(
            "read the velocity report",
            "viewer",
            "GET",
            "/api/spaces/eng/reports/velocity",
            None,
            see,
        ),
        live(
            "read the cumulative flow report",
            "viewer",
            "GET",
            "/api/spaces/eng/reports/flow?days=14",
            None,
            see,
        ),
        live(
            "create a sprint",
            "editor",
            "POST",
            "/api/spaces/eng/sprints",
            Some(json!({ "name": "Sprint 3" })),
            [404, 403, 201, 201, 201, 401, 201, 201, 403],
        ),
        live(
            "edit a sprint",
            "editor",
            "PATCH",
            "/api/spaces/eng/sprints/2",
            Some(json!({ "goal": "Ship it" })),
            [404, 403, 200, 200, 200, 401, 200, 200, 403],
        ),
        // Sprint 1 is already active, so a permitted start is refused by the one-active rule
        // (422); the 403s and 404s still show who is stopped at the door.
        live(
            "start a sprint",
            "editor",
            "POST",
            "/api/spaces/eng/sprints/2/start",
            None,
            [404, 403, 422, 422, 422, 401, 422, 422, 403],
        ),
        live(
            "close a sprint",
            "editor",
            "POST",
            "/api/spaces/eng/sprints/1/close",
            Some(json!({ "move_to": "backlog" })),
            [404, 403, 200, 200, 200, 401, 200, 200, 403],
        ),
        live(
            "list ticket fields",
            "viewer",
            "GET",
            "/api/spaces/eng/ticket-fields",
            None,
            see,
        ),
        live(
            "create a ticket field",
            "admin",
            "POST",
            "/api/spaces/eng/ticket-fields",
            Some(json!({ "name": "Env", "kind": "text" })),
            [404, 403, 403, 201, 201, 401, 403, 201, 403],
        ),
        live(
            "rename a ticket field",
            "admin",
            "PATCH",
            "/api/spaces/eng/ticket-fields/1",
            Some(json!({ "name": "Squad" })),
            admin_only,
        ),
        live(
            "reorder ticket fields",
            "admin",
            "POST",
            "/api/spaces/eng/ticket-fields/order",
            Some(json!({ "ids": [1] })),
            admin_only,
        ),
        live(
            "delete a ticket field",
            "admin",
            "DELETE",
            "/api/spaces/eng/ticket-fields/1?confirm=true",
            None,
            admin_only,
        ),
        live(
            "list my tickets",
            "any user",
            "GET",
            "/api/tickets/mine",
            None,
            [200, 200, 200, 200, 200, 401, 200, 200, 200],
        ),
    ]
}

async fn call(app: &Router, method: &str, path: &str, cookie: &str, body: Option<Value>) -> u16 {
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "wiki.example.com")
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .header("sec-fetch-site", "same-origin")
        .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
        .unwrap();
    req.extensions_mut().insert(axum::extract::ConnectInfo(
        PEER.parse::<std::net::SocketAddr>().unwrap(),
    ));
    app.clone().oneshot(req).await.unwrap().status().as_u16()
}

async fn login(app: &Router, user: &str) -> String {
    let mut req = Request::post("/api/login")
        .header(header::HOST, "wiki.example.com")
        .header(header::CONTENT_TYPE, "application/json")
        .header("sec-fetch-site", "same-origin")
        .body(Body::from(
            json!({ "username": user, "password": PW }).to_string(),
        ))
        .unwrap();
    req.extensions_mut().insert(axum::extract::ConnectInfo(
        PEER.parse::<std::net::SocketAddr>().unwrap(),
    ));
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), 200, "login {user}");
    let v = res
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap();
    v.split(';').next().unwrap().to_string()
}

/// A fresh site for every cell, so one cell's change never leaks into the next.
async fn world() -> (Router, Db) {
    use crate::domain::spaces::Role;
    use crate::store::{NewGroup, NewSpace};

    let db = Db::open_in_memory().unwrap();
    db.write(|tx| {
        for (name, admin) in [
            ("owner", true),
            ("none", false),
            ("viewer", false),
            ("editor", false),
            ("admin", false),
            ("site-admin", true),
            ("deactivated", false),
            ("group-editor", false),
            ("group-admin", false),
            ("group-viewer", false),
            ("carol", false),
        ] {
            crate::domain::auth::create_user(tx, name, name, PW, admin, 1)?;
        }
        let eng = tx.create_space(&NewSpace {
            key: "eng".into(),
            name: "Engineering".into(),
            created_at: 1,
        })?;
        for (uname, role) in [
            ("owner", Role::Admin),
            ("viewer", Role::Viewer),
            ("editor", Role::Editor),
            ("admin", Role::Admin),
            ("deactivated", Role::Admin),
            ("carol", Role::Viewer),
        ] {
            let uid = tx.user_by_name(uname)?.unwrap().id;
            tx.set_user_role(eng, uid, role)?;
        }
        let platform = tx.create_group(&NewGroup {
            name: "Platform".into(),
            description: String::new(),
            created_at: 1,
        })?;
        let readers = tx.create_group(&NewGroup {
            name: "Readers".into(),
            description: String::new(),
            created_at: 1,
        })?;
        let leads = tx.create_group(&NewGroup {
            name: "Leads".into(),
            description: String::new(),
            created_at: 1,
        })?;
        let uid = tx.user_by_name("group-editor")?.unwrap().id;
        tx.add_group_member(platform, uid)?;
        let uid = tx.user_by_name("group-viewer")?.unwrap().id;
        tx.add_group_member(readers, uid)?;
        let uid = tx.user_by_name("group-admin")?.unwrap().id;
        tx.add_group_member(leads, uid)?;
        tx.set_group_role(eng, platform, Role::Editor)?;
        tx.set_group_role(eng, readers, Role::Viewer)?;
        tx.set_group_role(eng, leads, Role::Admin)?;
        let old = tx.create_space(&NewSpace {
            key: "old".into(),
            name: "Old Space".into(),
            created_at: 1,
        })?;
        let owner_id = tx.user_by_name("owner")?.unwrap().id;
        tx.soft_delete_space(old, owner_id, 2)?;
        Ok(())
    })
    .await
    .unwrap();
    db.write(|tx| {
        let owner = tx.user_by_name("owner")?.unwrap().id;
        let eng = tx.space_id_by_key("eng")?.unwrap();
        tx.save_page(&crate::store::PageWrite {
            id: None,
            space_id: eng,
            parent_id: None,
            position: 0,
            slug: "seed".into(),
            title: "Seed".into(),
            body: "seed Target".into(),
            base_version: None,
            actor_id: owner,
            via: None,
            summary: String::new(),
            now: 1,
        })?;
        let trashed = tx.save_page(&crate::store::PageWrite {
            id: None,
            space_id: eng,
            parent_id: None,
            position: 1,
            slug: "trashed".into(),
            title: "Trashed".into(),
            body: "trashed".into(),
            base_version: None,
            actor_id: owner,
            via: None,
            summary: String::new(),
            now: 1,
        })?;
        tx.delete_subtree(eng, trashed.id, owner, 2)?;
        tx.save_page(&crate::store::PageWrite {
            id: None,
            space_id: eng,
            parent_id: None,
            position: 1,
            slug: "target".into(),
            title: "Target".into(),
            body: "target".into(),
            base_version: None,
            actor_id: owner,
            via: None,
            summary: String::new(),
            now: 1,
        })?;
        tx.add_comment(&crate::store::NewComment {
            page_id: crate::domain::PageId(1),
            parent_id: None,
            author_id: owner,
            via: None,
            body: "Seed comment".into(),
            anchor: None,
            now: 1,
        })?;
        // Attachment 1 on the seed page, for the delete row.
        tx.add_attachment(&crate::store::NewAttachment {
            page_id: crate::domain::PageId(1),
            sha256: "a".repeat(64),
            filename: "seed.txt".into(),
            mime: "text/plain".into(),
            size: 4,
            uploaded_by: owner,
            uploaded_via: None,
            created_at: 1,
        })?;
        // Ticket 1 (ENG-1) in `eng`, for the ticket rows.
        let owner_user = tx.user(owner)?.unwrap();
        crate::domain::tickets::set_settings(
            tx,
            &owner_user,
            "eng",
            Some(true),
            None,
            &crate::domain::auth::Client::web(None),
            1,
        )?;
        crate::domain::tickets::create_ticket(
            tx,
            &owner_user,
            "eng",
            crate::domain::tickets::NewTicket {
                title: "Seed ticket".into(),
                ..Default::default()
            },
            &crate::domain::auth::Client::web(None),
            1,
        )?;
        // ENG-2, and "ENG-1 blocks ENG-2", for the link rows.
        crate::domain::tickets::create_ticket(
            tx,
            &owner_user,
            "eng",
            crate::domain::tickets::NewTicket {
                title: "Second ticket".into(),
                ..Default::default()
            },
            &crate::domain::auth::Client::web(None),
            1,
        )?;
        crate::domain::tickets::link_tickets(
            tx,
            &owner_user,
            "ENG-1",
            "ENG-2",
            crate::store::LinkKind::Blocks,
            &crate::domain::auth::Client::web(None),
            1,
        )?;
        // Sprint 1 active, sprint 2 planned, and custom field 1, for the sprint and field rows.
        let web = crate::domain::auth::Client::web(None);
        let (from, to) = (Some("2026-01-05"), Some("2026-01-09"));
        crate::domain::tickets::create_sprint(tx, &owner_user, "eng", "Sprint 1", "", from, to)?;
        crate::domain::tickets::create_sprint(tx, &owner_user, "eng", "Sprint 2", "", from, to)?;
        crate::domain::tickets::start_sprint(tx, &owner_user, "eng", 1, &web, 1)?;
        crate::domain::tickets::create_field(
            tx,
            &owner_user,
            "eng",
            "Team",
            crate::store::FieldKind::Text,
            &[],
            &web,
            1,
        )?;
        Ok(())
    })
    .await
    .unwrap();
    let cfg = ApiConfig {
        base_url: "https://wiki.example.com".into(),
        trust_proxy: false,
    };
    let files = FilesConfig {
        dir: std::env::temp_dir().join(format!("trib-perm-{}", std::process::id())),
        max_upload_bytes: 1024,
    };
    (router_with_files(db.clone(), cfg, files).unwrap(), db)
}

#[tokio::test]
async fn spec_section_8_permission_table() {
    let mut ran = 0;
    for row in table() {
        let Some((method, path, body)) = row.request else {
            continue;
        };
        for (i, actor) in ACTORS.iter().enumerate() {
            let (app, db) = world().await;
            let cookie = login(&app, actor).await;
            if *actor == "deactivated" {
                // Deactivated after login: the open session must stop working at once.
                db.write(|tx| {
                    let id = tx.user_by_name("deactivated")?.unwrap().id;
                    tx.set_deactivated(id, Some(5))
                })
                .await
                .unwrap();
            }
            let got = call(&app, method, path, &cookie, body.clone()).await;
            assert_eq!(
                got, row.expect[i],
                "{} ({}): {actor} {method} {path}",
                row.action, row.min
            );
            ran += 1;
        }
    }
    assert_eq!(ran, 91 * ACTORS.len());
}

#[tokio::test]
async fn a_space_you_have_no_role_in_looks_the_same_as_one_that_does_not_exist() {
    let (app, _) = world().await;
    let cookie = login(&app, "none").await;
    let mut seen = Vec::new();
    for key in ["eng", "ghost"] {
        for (m, suffix, body) in [
            ("GET", "", None),
            ("PATCH", "", Some(json!({ "name": "x" }))),
            ("DELETE", "", None),
            ("GET", "/members", None),
            ("GET", "/people", None),
            ("GET", "/audit", None),
            ("PUT", "/members/carol", Some(json!({ "role": "admin" }))),
            ("DELETE", "/members/carol", None),
            ("GET", "/groups", None),
            ("PUT", "/groups/1", Some(json!({ "role": "admin" }))),
            ("DELETE", "/groups/1", None),
            ("GET", "/tree", None),
            ("GET", "/templates", None),
            (
                "PUT",
                "/pages/1/template",
                Some(json!({ "template": true })),
            ),
            ("GET", "/pages/1", None),
            ("GET", "/pages/1/versions", None),
            ("GET", "/pages/1/diff?from=1&to=1", None),
            ("POST", "/pages", Some(json!({ "title": "T" }))),
            (
                "PUT",
                "/pages/1",
                Some(json!({ "markdown": "x", "base_version": 1 })),
            ),
            (
                "POST",
                "/pages/1/move",
                Some(json!({ "parent_id": null, "position": 0 })),
            ),
            (
                "POST",
                "/pages/1/link-mention",
                Some(json!({ "target_id": 3, "base_version": 1 })),
            ),
            ("DELETE", "/pages/1", None),
            ("GET", "/trash", None),
            ("POST", "/trash/2/restore", None),
            ("DELETE", "/trash/2", None),
            ("POST", "/pages/1/versions/1/restore", None),
            ("GET", "/pages/1/comments", None),
            (
                "POST",
                "/pages/1/comments",
                Some(json!({ "markdown": "hi" })),
            ),
            (
                "PATCH",
                "/pages/1/comments/1",
                Some(json!({ "markdown": "hi" })),
            ),
            ("DELETE", "/pages/1/comments/1", None),
            ("GET", "/pages/1/markdown", None),
            (
                "PUT",
                "/pages/1/comments/1/resolved",
                Some(json!({ "resolved": true })),
            ),
            ("PUT", "/pages/1/watch", None),
            ("DELETE", "/pages/1/watch", None),
        ] {
            let req = Request::builder()
                .method(m)
                .uri(format!("/api/spaces/{key}{suffix}"))
                .header(header::HOST, "wiki.example.com")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .header("sec-fetch-site", "same-origin")
                .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
                .unwrap();
            let res = app.clone().oneshot(req).await.unwrap();
            let status = res.status().as_u16();
            let bytes = http_body_util::BodyExt::collect(res.into_body())
                .await
                .unwrap()
                .to_bytes();
            seen.push((status, bytes));
        }
    }
    assert!(seen.iter().all(|(s, b)| *s == 404 && *b == seen[0].1));
}

#[tokio::test]
async fn a_removed_role_stops_working_on_the_next_request_with_the_same_session() {
    let (app, db) = world().await;
    let cookie = login(&app, "editor").await;
    assert_eq!(
        call(&app, "GET", "/api/spaces/eng", &cookie, None).await,
        200
    );
    db.write(|tx| {
        let eng = tx
            .space_for(crate::domain::UserId(1), true, "eng")?
            .unwrap()
            .space
            .id;
        let editor = tx.user_by_name("editor")?.unwrap().id;
        tx.remove_user_role(eng, editor)?;
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(
        call(&app, "GET", "/api/spaces/eng", &cookie, None).await,
        404
    );
}

#[tokio::test]
async fn a_deleted_group_and_removed_membership_stop_working_on_the_next_request() {
    let (app, _) = world().await;
    let admin = login(&app, "site-admin").await;
    let group_editor = login(&app, "group-editor").await;
    let group_viewer = login(&app, "group-viewer").await;

    assert_eq!(
        call(&app, "GET", "/api/spaces/eng", &group_editor, None).await,
        200
    );
    assert_eq!(
        call(&app, "GET", "/api/spaces/eng", &group_viewer, None).await,
        200
    );

    // Removing group-editor from Platform (group 1) takes effect on the next request.
    assert_eq!(
        call(
            &app,
            "DELETE",
            "/api/admin/groups/1/members/group-editor",
            &admin,
            None
        )
        .await,
        200
    );
    assert_eq!(
        call(&app, "GET", "/api/spaces/eng", &group_editor, None).await,
        404
    );

    // Soft-deleting Readers (group 2) takes effect on the next request.
    assert_eq!(
        call(&app, "DELETE", "/api/admin/groups/2", &admin, None).await,
        200
    );
    assert_eq!(
        call(&app, "GET", "/api/spaces/eng", &group_viewer, None).await,
        404
    );
}

/// A key acts with exactly its owner's permissions, read on every request: the same rows,
/// the same answers as the owner's session, and a deactivated owner's key is 401.
#[tokio::test]
async fn an_api_key_gets_exactly_its_owners_permissions() {
    let rows = table();
    for action in [
        "see the space",
        "rename space",
        "list members",
        "view site audit log",
    ] {
        let row = rows.iter().find(|r| r.action == action).unwrap();
        let (method, path, body) = row.request.clone().unwrap();
        for (i, actor) in ACTORS.iter().enumerate() {
            let (app, db) = world().await;
            let secret = db
                .write({
                    let actor = actor.to_string();
                    move |tx| {
                        let user = tx.user_by_name(&actor)?.unwrap();
                        crate::domain::tokens::create_token(
                            tx,
                            &user,
                            "Claude Code",
                            &crate::domain::auth::Client::web(None),
                            2,
                        )
                        .map(|(_, secret)| secret)
                    }
                })
                .await
                .unwrap();
            if *actor == "deactivated" {
                db.write(|tx| {
                    let id = tx.user_by_name("deactivated")?.unwrap().id;
                    tx.set_deactivated(id, Some(5))
                })
                .await
                .unwrap();
            }
            let mut req = Request::builder()
                .method(method)
                .uri(path)
                .header(header::HOST, "wiki.example.com")
                .header(header::AUTHORIZATION, format!("Bearer {secret}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(
                    body.clone()
                        .map_or_else(Body::empty, |b| Body::from(b.to_string())),
                )
                .unwrap();
            req.extensions_mut().insert(axum::extract::ConnectInfo(
                PEER.parse::<std::net::SocketAddr>().unwrap(),
            ));
            let got = app.oneshot(req).await.unwrap().status().as_u16();
            assert_eq!(got, row.expect[i], "key of {actor}: {method} {path}");
        }
    }
}

/// MCP `create_page`, `update_page` and `move_page` give each actor the answer of the matching
/// API row: success where the API says 2xx, "Forbidden" for 403, "Not found" for 404 (the same
/// text for no role, a missing page and a page in a deleted space) and HTTP 401 for 401.
#[tokio::test]
async fn mcp_write_tools_match_the_api_rows() {
    let rows = table();
    let cases = [
        (
            "create a page",
            "create_page",
            json!({ "space": "eng", "title": "New page", "markdown": "hi" }),
        ),
        (
            "edit a page",
            "update_page",
            json!({ "page_id": 1, "base_version": 1, "markdown": "edited" }),
        ),
        ("move a page", "move_page", json!({ "page_id": 1 })),
        (
            "create a ticket",
            "create_ticket",
            json!({ "space_key": "eng", "title": "New ticket" }),
        ),
        (
            "edit a ticket",
            "update_ticket",
            json!({ "ticket": "ENG-1", "priority": "high" }),
        ),
        (
            "link two tickets",
            "link_tickets",
            json!({ "from": "ENG-1", "to": "ENG-2", "kind": "relates" }),
        ),
        (
            "unlink two tickets",
            "unlink_tickets",
            json!({ "from": "ENG-1", "to": "ENG-2", "kind": "blocks" }),
        ),
        (
            "comment and reply",
            "add_comment",
            json!({ "page_id": 1, "markdown": "hi" }),
        ),
        ("watch", "watch_page", json!({ "page_id": 1 })),
        ("unwatch", "unwatch_page", json!({ "page_id": 1 })),
    ];
    for (action, tool, args) in cases {
        let row = rows.iter().find(|r| r.action == action).unwrap();
        for (i, actor) in ACTORS.iter().enumerate() {
            let (app, db) = world().await;
            let secret = db
                .write({
                    let actor = actor.to_string();
                    move |tx| {
                        let user = tx.user_by_name(&actor)?.unwrap();
                        crate::domain::tokens::create_token(
                            tx,
                            &user,
                            "Claude Code",
                            &crate::domain::auth::Client::web(None),
                            2,
                        )
                        .map(|(_, secret)| secret)
                    }
                })
                .await
                .unwrap();
            if *actor == "deactivated" {
                db.write(|tx| {
                    let id = tx.user_by_name("deactivated")?.unwrap().id;
                    tx.set_deactivated(id, Some(5))
                })
                .await
                .unwrap();
            }
            let body = json!({
                "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": { "name": tool, "arguments": args },
            });
            let mut req = Request::post("/mcp")
                .header(header::HOST, "wiki.example.com")
                .header(header::AUTHORIZATION, format!("Bearer {secret}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json, text/event-stream")
                .header("mcp-protocol-version", "2025-06-18")
                .body(Body::from(body.to_string()))
                .unwrap();
            req.extensions_mut().insert(axum::extract::ConnectInfo(
                PEER.parse::<std::net::SocketAddr>().unwrap(),
            ));
            let res = app.oneshot(req).await.unwrap();
            let status = res.status().as_u16();
            let bytes = http_body_util::BodyExt::collect(res.into_body())
                .await
                .unwrap()
                .to_bytes();
            let v: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            let msg = v["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or_default();
            let got = match status {
                200 if v["result"]["isError"] != json!(true) && v["error"].is_null() => 200,
                200 if msg.starts_with("Forbidden") => 403,
                200 if msg.starts_with("Not found") => 404,
                200 => 500,
                s => s,
            };
            let want = match row.expect[i] {
                201 => 200,
                s => s,
            };
            assert_eq!(got, want, "mcp {tool}: {actor} ({msg})");
        }
    }
}

fn mcp_read_calls(action: &str) -> Vec<(&'static str, Value)> {
    match action {
        "list my spaces" => vec![("list_spaces", json!({}))],
        "list recent changes" => vec![("recent_changes", json!({}))],
        "read a page" => vec![
            ("read_page", json!({ "page_id": 1 })),
            ("read_page", json!({ "space": "eng", "title": "Seed" })),
            ("backlinks", json!({ "page_id": 1 })),
        ],
        "read the page tree" => vec![("page_tree", json!({ "space": "eng" }))],
        "read page history" => vec![("page_history", json!({ "page_id": 1 }))],
        "read page diff" => vec![("read_version", json!({ "page_id": 1, "version": 1 }))],
        "read comments" => vec![("list_comments", json!({ "page_id": 1 }))],
        "search (visible spaces only)" => vec![("search", json!({ "query": "seed" }))],
        "attachments" => vec![("list_attachments", json!({ "page_id": 1 }))],
        "read a ticket" => vec![
            ("read_page", json!({ "ticket": "ENG-1" })),
            ("list_tickets", json!({ "space_key": "eng" })),
        ],
        "list my tickets" => vec![("list_tickets", json!({}))],
        "list sprints" => vec![("list_sprints", json!({ "space_key": "eng" }))],
        "list ticket fields" => vec![("list_ticket_fields", json!({ "space_key": "eng" }))],
        "list people for @mention picker" => vec![("list_people", json!({ "space_key": "eng" }))],
        _ => Vec::new(),
    }
}

async fn call_mcp(app: &Router, secret: &str, tool: &str, args: Value) -> (u16, Value) {
    let mut req = Request::post("/mcp")
        .header(header::HOST, "wiki.example.com")
        .header(header::AUTHORIZATION, format!("Bearer {secret}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-06-18")
        .body(Body::from(
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": { "name": tool, "arguments": args },
            })
            .to_string(),
        ))
        .unwrap();
    req.extensions_mut().insert(axum::extract::ConnectInfo(
        PEER.parse::<std::net::SocketAddr>().unwrap(),
    ));
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status().as_u16();
    let bytes = http_body_util::BodyExt::collect(res.into_body())
        .await
        .unwrap()
        .to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn mcp_read_tools_match_spec_section_8_permission_table() {
    let mut ran = 0;
    for row in table() {
        for (tool, args) in mcp_read_calls(row.action) {
            for (i, actor) in ACTORS.iter().enumerate() {
                let (app, db) = world().await;
                let secret = db
                    .write({
                        let actor = actor.to_string();
                        move |tx| {
                            let user = tx.user_by_name(&actor)?.unwrap();
                            crate::domain::tokens::create_token(
                                tx,
                                &user,
                                "Claude Code",
                                &crate::domain::auth::Client::web(None),
                                2,
                            )
                            .map(|(_, secret)| secret)
                        }
                    })
                    .await
                    .unwrap();
                if *actor == "deactivated" {
                    db.write(|tx| {
                        let id = tx.user_by_name("deactivated")?.unwrap().id;
                        tx.set_deactivated(id, Some(5))
                    })
                    .await
                    .unwrap();
                }
                let (status, body) = call_mcp(&app, &secret, tool, args.clone()).await;
                match row.expect[i] {
                    401 => assert_eq!(status, 401, "{} ({}): {actor} {tool}", row.action, row.min),
                    404 => {
                        assert_eq!(status, 200, "{} ({}): {actor} {tool}", row.action, row.min);
                        assert_eq!(
                            body["result"]["isError"], true,
                            "{} ({}): {actor} {tool}: {body}",
                            row.action, row.min
                        );
                        assert!(
                            body["result"]["content"][0]["text"]
                                .as_str()
                                .unwrap_or_default()
                                .contains("Not found"),
                            "{} ({}): {actor} {tool}: {body}",
                            row.action,
                            row.min
                        );
                    }
                    200 => {
                        assert_eq!(status, 200, "{} ({}): {actor} {tool}", row.action, row.min);
                        assert!(
                            body["error"].is_null() && body["result"]["isError"] != true,
                            "{} ({}): {actor} {tool}: {body}",
                            row.action,
                            row.min
                        );
                        let sc = &body["result"]["structuredContent"];
                        assert!(sc.is_object(), "{tool}: {body}");
                        if *actor == "none" {
                            let list = match tool {
                                "list_spaces" => &sc["spaces"],
                                "search" => &sc["results"],
                                "recent_changes" => &sc["changes"],
                                "list_tickets" => &sc["tickets"],
                                _ => unreachable!("unexpected 200 for none on {tool}"),
                            };
                            assert_eq!(list, &json!([]), "{tool} leaked to none: {body}");
                        }
                    }
                    other => panic!("unexpected expect code {other} for {tool}"),
                }
                ran += 1;
            }
        }
    }
    assert_eq!(ran, 17 * ACTORS.len());
}
