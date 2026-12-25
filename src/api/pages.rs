//! Pages. Thin: parse, call `domain::pages`, serialise.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;

use super::attachments::attachment_json;
use super::auth::{AuthUser, ClientIp};
use super::{AppState, error_response, now};
use crate::domain::pages::{self, ConflictView, PageView};
use crate::domain::templates;
use crate::domain::tickets::TicketRef;
use crate::domain::{Error, PageId};
use crate::store::{RecentChange, TrashEntry, VersionMeta};

/// Tree nodes are serialised straight from the rows: a big space has thousands, and building a
/// `serde_json::Value` per node cost more than the query did.
#[derive(Serialize)]
struct TreeNodeJson<'a> {
    id: i64,
    parent_id: Option<i64>,
    title: &'a str,
    slug: &'a str,
    position: i64,
    template: bool,
}

#[derive(Serialize)]
struct TreeJson<'a> {
    pages: Vec<TreeNodeJson<'a>>,
}

fn version_meta_json(v: &VersionMeta) -> Value {
    json!({
        "version": v.version,
        "title": v.title,
        "author": v.author_name,
        "via": v.via,
        "summary": v.summary,
        "created_at": v.created_at,
    })
}

pub(super) fn page_json(v: &PageView) -> Value {
    let p = &v.page;
    json!({
        "id": p.id.0,
        "kind": p.kind.as_str(),
        "space_key": v.space_key,
        "parent_id": p.parent_id.map(|i| i.0),
        "title": p.title,
        "slug": p.slug,
        "template": p.template,
        "version": p.version,
        "markdown": p.body,
        "html": v.html,
        "role": v.role.as_str(),
        "breadcrumbs": v.breadcrumbs.iter()
            .map(|n| json!({ "id": n.id.0, "title": n.title, "slug": n.slug }))
            .collect::<Vec<_>>(),
        "headings": v.headings.iter()
            .map(|h| json!({ "level": h.level, "text": h.text, "id": h.anchor }))
            .collect::<Vec<_>>(),
        "linked_from": v.linked_from.iter()
            .map(|p| json!({ "id": p.id.0, "space_key": p.space_key, "title": p.title, "slug": p.slug }))
            .collect::<Vec<_>>(),
        "mentioned_in": v.mentioned_in.iter()
            .map(|p| json!({ "id": p.id.0, "space_key": p.space_key, "title": p.title, "slug": p.slug }))
            .collect::<Vec<_>>(),
        "attachments": v.attachments.iter().map(attachment_json).collect::<Vec<_>>(),
        "watching": v.watch.you,
        "watchers": { "count": v.watch.count, "you": v.watch.you },
        "updated_by": v.updated_by_name,
        "updated_via": p.updated_via,
        "updated_at": p.updated_at,
    })
}

fn saved_page_json(v: &PageView) -> Value {
    json!({
        "page": page_json(v),
        "mentions_without_access": v.mentions_without_access,
    })
}

/// 409 body: `current` stays the bare version number (the contract of ticket 20); the rest is
/// what the conflict screen renders. Diffs are data, the client draws them as text.
fn conflict_response(c: &ConflictView) -> Response {
    (
        StatusCode::CONFLICT,
        Json(json!({
            "code": "conflict",
            "message": "conflict",
            "current": c.current.page.version,
            "page": page_json(&c.current),
            "theirs": c.theirs,
            "yours": c.yours,
            "merged": c.merged,
        })),
    )
        .into_response()
}

#[derive(Deserialize)]
pub struct CreateBody {
    title: String,
    #[serde(default)]
    markdown: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    parent_id: Option<i64>,
    /// The web app's local date (`YYYY-MM-DD`) when the text came from a template: the server then
    /// fills `{{date}}`, `{{title}}` and `{{author}}`.
    #[serde(default)]
    template_date: Option<String>,
}

pub async fn create(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path(key): Path<String>,
    Json(mut body): Json<CreateBody>,
) -> Response {
    if let Some(date) = body.template_date.take() {
        if let Err(e) = templates::check_date(&date) {
            return error_response(e);
        }
        body.markdown =
            templates::fill(&body.markdown, body.title.trim(), &user.display_name, &date);
    }
    let made = st
        .db
        .write(move |tx| {
            pages::create_page(
                tx,
                &user,
                &key,
                body.parent_id.map(PageId),
                &body.title,
                &body.markdown,
                &body.summary,
                &client,
                now(),
            )
        })
        .await;
    match made {
        Ok(v) => (StatusCode::CREATED, Json(saved_page_json(&v))).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn get(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, id)): Path<(String, String)>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .read(move |tx| {
            let v = pages::get_page(tx, &user, &key, PageId(id))?;
            let ticket = crate::domain::tickets::ticket_of_page(tx, &user, &v)?;
            Ok((v, ticket))
        })
        .await
    {
        Ok((v, ticket)) => {
            let mut body = json!({ "page": page_json(&v) });
            // A ticket page also carries its fields, so the page view can open the ticket screen.
            if let Some(t) = ticket {
                body["ticket"] = super::tickets::fields_json(&t);
            }
            Json(body).into_response()
        }
        Err(e) => error_response(e),
    }
}

pub async fn tree(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
) -> Response {
    // Read the generation before the snapshot: a tree built after this read is at least this fresh.
    let generation = match st.db.tree_gen().await {
        Ok(g) => g,
        Err(e) => return error_response(e),
    };
    let (u, k) = (user.clone(), key.clone());
    let space = match st.db.read(move |tx| pages::tree_space(tx, &u, &k)).await {
        Ok(id) => id.0,
        Err(e) => return error_response(e),
    };
    let hit = st.tree_cache.lock().ok().and_then(|c| {
        c.get(&space)
            .filter(|e| e.0 == generation)
            .map(|e| e.1.clone())
    });
    let body = match hit {
        Some(b) => b,
        None => match st.db.read(move |tx| pages::get_tree(tx, &user, &key)).await {
            Ok(nodes) => {
                let json = TreeJson {
                    pages: nodes
                        .iter()
                        .map(|n| TreeNodeJson {
                            id: n.id.0,
                            parent_id: n.parent_id.map(|i| i.0),
                            title: &n.title,
                            slug: &n.slug,
                            position: n.position,
                            template: n.template,
                        })
                        .collect(),
                };
                let b = Arc::new(serde_json::to_vec(&json).unwrap_or_default());
                if let Ok(mut c) = st.tree_cache.lock() {
                    if c.len() >= 64 {
                        c.clear(); // shortcut: crude bound for many spaces, use an LRU if it ever thrashes
                    }
                    c.insert(space, (generation, b.clone()));
                }
                b
            }
            Err(e) => return error_response(e),
        },
    };
    (
        [(header::CONTENT_TYPE, "application/json")],
        body.as_ref().clone(),
    )
        .into_response()
}

#[derive(Deserialize)]
pub struct UpdateBody {
    #[serde(default)]
    title: Option<String>,
    markdown: String,
    #[serde(default)]
    summary: String,
    base_version: u32,
}

pub async fn update(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
    Json(body): Json<UpdateBody>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    let (uid, ukey) = (user.clone(), key.clone());
    let (markdown, base) = (body.markdown.clone(), body.base_version);
    let saved = st
        .db
        .write(move |tx| {
            pages::update_page(
                tx,
                &user,
                &key,
                PageId(id),
                body.title.as_deref(),
                &body.markdown,
                &body.summary,
                body.base_version,
                &client,
                now(),
            )
        })
        .await;
    match saved {
        Ok(v) => Json(saved_page_json(&v)).into_response(),
        Err(Error::Conflict { current }) => {
            let view = st
                .db
                .read(move |tx| pages::conflict_view(tx, &uid, &ukey, PageId(id), base, &markdown))
                .await;
            match view {
                Ok(c) => conflict_response(&c),
                Err(Error::NotFound) => error_response(Error::Conflict { current }),
                Err(e) => error_response(e),
            }
        }
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct MoveBody {
    #[serde(default)]
    parent_id: Option<i64>,
    #[serde(default)]
    position: Option<i64>,
}

pub async fn move_page(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
    Json(body): Json<MoveBody>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    let moved = st
        .db
        .write(move |tx| {
            pages::move_page(
                tx,
                &user,
                &key,
                PageId(id),
                body.parent_id.map(PageId),
                body.position.unwrap_or(i64::MAX),
                &client,
                now(),
            )
        })
        .await;
    match moved {
        Ok(v) => Json(json!({ "page": page_json(&v) })).into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct LinkMentionBody {
    target_id: i64,
    base_version: u32,
}

pub async fn link_mention(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
    Json(body): Json<LinkMentionBody>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .write(move |tx| {
            pages::link_mention(
                tx,
                &user,
                &key,
                PageId(id),
                PageId(body.target_id),
                body.base_version,
                &client,
                now(),
            )
        })
        .await
    {
        Ok(v) => Json(saved_page_json(&v)).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn delete(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .write(move |tx| pages::delete_page(tx, &user, &key, PageId(id), &client, now()))
        .await
    {
        Ok(d) => Json(json!({
            "ok": true,
            "id": d.id.0,
            "title": d.title,
            "child_count": d.child_count,
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

fn trash_entry_json(t: &TrashEntry) -> Value {
    json!({
        "id": t.id.0,
        "title": t.title,
        "deleted_by": t.deleted_by_name,
        "deleted_at": t.deleted_at,
        "child_count": t.child_count,
        "key": t.key,
    })
}

pub async fn trash(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
) -> Response {
    match st
        .db
        .read(move |tx| pages::list_trash(tx, &user, &key))
        .await
    {
        Ok(entries) => Json(json!({
            "pages": entries.iter().map(trash_entry_json).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn restore(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .write(move |tx| pages::restore_page(tx, &user, &key, PageId(id), &client, now()))
        .await
    {
        Ok(r) => Json(json!({
            "page": page_json(&r.page),
            "restored_to_top_level": r.restored_to_top_level,
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn purge(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .write(move |tx| pages::purge_page(tx, &user, &key, PageId(id), &client, now()))
        .await
    {
        Ok(p) => Json(json!({
            "ok": true,
            "id": p.id.0,
            "title": p.title,
            "child_count": p.child_count,
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct RecentParams {
    space: Option<String>,
    limit: Option<u32>,
    cursor: Option<String>,
}

fn recent_change_json(c: &RecentChange, ticket: Option<&TicketRef>) -> Value {
    json!({
        "page_id": c.page_id.0,
        "slug": c.slug,
        "title": c.title,
        "space_key": c.space_key,
        "space_name": c.space_name,
        "version": c.version,
        "actor": c.actor_display_name,
        "via": c.via,
        "at": c.at,
        "summary": c.summary,
        "ticket": super::search::ticket_json(ticket),
    })
}

pub async fn recent(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Query(q): Query<RecentParams>,
) -> Response {
    match st
        .db
        .read(move |tx| {
            pages::recent_changes_filtered(
                tx,
                &user,
                q.space.as_deref(),
                None,
                q.limit,
                q.cursor.as_deref(),
            )
        })
        .await
    {
        Ok(page) => Json(json!({
            "changes": page.changes.iter().map(|c| recent_change_json(c, page.tickets.get(&c.page_id))).collect::<Vec<_>>(),
            "next_cursor": page.next_cursor,
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct VersionsQuery {
    cursor: Option<String>,
    limit: Option<u32>,
}

pub async fn versions(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, id)): Path<(String, String)>,
    Query(q): Query<VersionsQuery>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .read(move |tx| {
            pages::list_versions(tx, &user, &key, PageId(id), q.cursor.as_deref(), q.limit)
        })
        .await
    {
        Ok(list) => Json(json!({
            "versions": list.versions.iter().map(version_meta_json).collect::<Vec<_>>(),
            "next_cursor": list.next_cursor,
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn restore_version(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id, version)): Path<(String, String, String)>,
) -> Response {
    let (Ok(id), Ok(version)) = (id.parse::<i64>(), version.parse::<u32>()) else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .write(move |tx| {
            pages::restore_version(tx, &user, &key, PageId(id), version, &client, now())
        })
        .await
    {
        Ok((v, saved)) => {
            let mut body = saved_page_json(&v);
            if !saved {
                body["unchanged"] = json!(true);
            }
            Json(body).into_response()
        }
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct DiffQuery {
    from: Option<String>,
    to: Option<String>,
}

fn parse_version_param(raw: Option<&str>) -> Result<Option<u32>, Error> {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let v = s
        .parse::<u32>()
        .map_err(|_| Error::Invalid("Invalid version number."))?;
    if v == 0 {
        return Err(Error::Invalid("Invalid version number."));
    }
    Ok(Some(v))
}

pub async fn diff(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, id)): Path<(String, String)>,
    Query(q): Query<DiffQuery>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    let from_raw = q.from;
    let to_raw = q.to;
    match st
        .db
        .read(move |tx| {
            // Check space visibility before query parsing so hidden spaces always return 404.
            crate::domain::spaces::get_space(tx, &user, &key)?;
            let from = parse_version_param(from_raw.as_deref())?;
            let to = parse_version_param(to_raw.as_deref())?;
            pages::version_diff(tx, &user, &key, PageId(id), from, to)
        })
        .await
    {
        Ok(v) => Json(json!({
            "from": v.from.as_ref().map(version_meta_json),
            "to": version_meta_json(&v.to),
            "diff": v.diff,
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use crate::api::{ApiConfig, router};
    use crate::domain::spaces::Role;
    use crate::store::NewSpace;
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";

    async fn json_body(res: axum::response::Response) -> Value {
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }

    async fn login(app: &axum::Router, user: &str) -> String {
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
        res.headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string()
    }

    #[tokio::test]
    async fn tree_endpoint_returns_flat_nodes_enforces_visibility_and_requires_auth() {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            let ed = crate::domain::auth::create_user(tx, "ed", "Ed", PW, false, 1)?;
            let vw = crate::domain::auth::create_user(tx, "vw", "Vw", PW, false, 1)?;
            crate::domain::auth::create_user(tx, "nobody", "Nobody", PW, false, 1)?;
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 1,
            })?;
            tx.set_user_role(eng, ed, Role::Editor)?;
            tx.set_user_role(eng, vw, Role::Viewer)?;
            Ok(())
        })
        .await
        .unwrap();

        let cfg = ApiConfig {
            base_url: "https://wiki.example.com".into(),
            trust_proxy: false,
        };
        let app = router(db, cfg).unwrap();
        let ed_cookie = login(&app, "ed").await;
        let vw_cookie = login(&app, "vw").await;
        let nobody_cookie = login(&app, "nobody").await;

        // Anonymous is 401.
        let unauth = app
            .clone()
            .oneshot(
                Request::get("/api/spaces/eng/tree")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // No role is 404.
        let hidden = app
            .clone()
            .oneshot(
                Request::get("/api/spaces/eng/tree")
                    .header(header::COOKIE, &nobody_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(hidden.status(), StatusCode::NOT_FOUND);

        // Create two roots and a child under the first root.
        let create = |title: &str, parent_id: Option<i64>| {
            let mut body = json!({ "title": title, "markdown": "hi" });
            if let Some(p) = parent_id {
                body["parent_id"] = json!(p);
            }
            Request::post("/api/spaces/eng/pages")
                .header(header::HOST, "wiki.example.com")
                .header(header::COOKIE, &ed_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .header("sec-fetch-site", "same-origin")
                .body(Body::from(body.to_string()))
                .unwrap()
        };
        let r1 = json_body(app.clone().oneshot(create("Guides", None)).await.unwrap()).await;
        let r1_id = r1["page"]["id"].as_i64().unwrap();
        let r2 = json_body(app.clone().oneshot(create("Notes", None)).await.unwrap()).await;
        let r2_id = r2["page"]["id"].as_i64().unwrap();
        let c1 = json_body(
            app.clone()
                .oneshot(create("Setup", Some(r1_id)))
                .await
                .unwrap(),
        )
        .await;
        let c1_id = c1["page"]["id"].as_i64().unwrap();

        let res = app
            .clone()
            .oneshot(
                Request::get("/api/spaces/eng/tree")
                    .header(header::COOKIE, &vw_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = json_body(res).await;
        assert_eq!(
            body,
            json!({
                "pages": [
                    { "id": r1_id, "parent_id": null, "title": "Guides", "slug": "guides", "position": 0, "template": false },
                    { "id": r2_id, "parent_id": null, "title": "Notes", "slug": "notes", "position": 1, "template": false },
                    { "id": c1_id, "parent_id": r1_id, "title": "Setup", "slug": "setup", "position": 0, "template": false },
                ]
            })
        );
    }

    #[tokio::test]
    async fn recent_endpoint_enforces_visibility_across_two_spaces_and_paginates() {
        let db = Db::open_in_memory().unwrap();
        let (eng1_id, eng2_id, hr1_id) = db
            .write(|tx| {
                let alice_id = crate::domain::auth::create_user(tx, "alice", "Alice", PW, true, 1)?;
                let bob_id = crate::domain::auth::create_user(tx, "bob", "Bob", PW, false, 1)?;
                let alice = tx.user(alice_id)?.unwrap();
                let eng = tx.create_space(&NewSpace {
                    key: "eng".into(),
                    name: "Engineering".into(),
                    created_at: 1,
                })?;
                let hr = tx.create_space(&NewSpace {
                    key: "hr".into(),
                    name: "HR".into(),
                    created_at: 1,
                })?;
                tx.set_user_role(eng, alice_id, Role::Admin)?;
                tx.set_user_role(hr, alice_id, Role::Admin)?;
                tx.set_user_role(eng, bob_id, Role::Viewer)?;
                let client = crate::domain::auth::Client::web(None);
                let eng1 = crate::domain::pages::create_page(
                    tx, &alice, "eng", None, "Deploy", "body", "init", &client, 100,
                )?;
                let eng2 = crate::domain::pages::create_page(
                    tx,
                    &alice,
                    "eng",
                    None,
                    "Alerts",
                    "body",
                    "init alerts",
                    &client,
                    200,
                )?;
                let hr1 = crate::domain::pages::create_page(
                    tx, &alice, "hr", None, "Payroll", "body", "secret", &client, 250,
                )?;
                Ok((eng1.page.id.0, eng2.page.id.0, hr1.page.id.0))
            })
            .await
            .unwrap();

        let cfg = ApiConfig {
            base_url: "https://wiki.example.com".into(),
            trust_proxy: false,
        };
        let app = router(db, cfg).unwrap();
        let alice_cookie = login(&app, "alice").await;
        let bob_cookie = login(&app, "bob").await;

        // Unauthenticated is 401.
        let unauth = app
            .clone()
            .oneshot(Request::get("/api/recent").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // Alice updates the first eng page via HTTP (current wall time > 250).
        let edit_res = app
            .clone()
            .oneshot(
                Request::put(format!("/api/spaces/eng/pages/{eng1_id}"))
                    .header(header::HOST, "wiki.example.com")
                    .header(header::COOKIE, &alice_cookie)
                    .header(header::CONTENT_TYPE, "application/json")
                    .header("sec-fetch-site", "same-origin")
                    .body(Body::from(
                        json!({
                            "title": "Deploy guide",
                            "markdown": "updated",
                            "summary": "Add rollback",
                            "base_version": 1,
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(edit_res.status(), StatusCode::OK);

        // Bob (viewer in eng only) sees eng pages only, never hr, paginated with cursor.
        let p1 = json_body(
            app.clone()
                .oneshot(
                    Request::get("/api/recent?limit=1")
                        .header(header::COOKIE, &bob_cookie)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(p1["changes"].as_array().unwrap().len(), 1);
        let first_change = &p1["changes"][0];
        assert_eq!(first_change["page_id"], eng1_id);
        assert_eq!(first_change["slug"], "deploy-guide");
        assert_eq!(first_change["title"], "Deploy guide");
        assert_eq!(first_change["space_key"], "eng");
        assert_eq!(first_change["space_name"], "Engineering");
        assert_eq!(first_change["version"], 2);
        assert_eq!(first_change["actor"], "Alice");
        assert!(first_change["via"].is_null());
        assert!(first_change["at"].is_i64());
        assert_eq!(first_change["summary"], "Add rollback");
        let cursor = p1["next_cursor"].as_str().unwrap().to_string();

        let p2 = json_body(
            app.clone()
                .oneshot(
                    Request::get(format!("/api/recent?limit=1&cursor={cursor}"))
                        .header(header::COOKIE, &bob_cookie)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(p2["changes"].as_array().unwrap().len(), 1);
        assert_eq!(p2["changes"][0]["page_id"], eng2_id);
        assert!(p2["next_cursor"].is_null());

        // Site admin sees both spaces including hr.
        let alice_all = json_body(
            app.clone()
                .oneshot(
                    Request::get("/api/recent")
                        .header(header::COOKIE, &alice_cookie)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap(),
        )
        .await;
        let ids: Vec<i64> = alice_all["changes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["page_id"].as_i64().unwrap())
            .collect();
        assert_eq!(ids.len(), 3);
        assert!(ids.contains(&hr1_id));
        assert!(ids.contains(&eng1_id));
        assert!(ids.contains(&eng2_id));

        // `?space=` narrows to one space; a space the caller cannot see gives an empty list.
        let only_hr = json_body(
            app.clone()
                .oneshot(
                    Request::get("/api/recent?space=hr")
                        .header(header::COOKIE, &alice_cookie)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(only_hr["changes"].as_array().unwrap().len(), 1);
        assert_eq!(only_hr["changes"][0]["page_id"], hr1_id);
        let hidden = json_body(
            app.clone()
                .oneshot(
                    Request::get("/api/recent?space=hr")
                        .header(header::COOKIE, &bob_cookie)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap(),
        )
        .await;
        assert!(hidden["changes"].as_array().unwrap().is_empty());

        // Invalid cursor returns 422.
        let bad = app
            .oneshot(
                Request::get("/api/recent?cursor=bad")
                    .header(header::COOKIE, &bob_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn second_editor_from_the_same_version_gets_409_with_diffs_and_nothing_is_overwritten() {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            let a = crate::domain::auth::create_user(tx, "ann", "Ann", PW, false, 1)?;
            let b = crate::domain::auth::create_user(tx, "bob", "Bob", PW, false, 1)?;
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 1,
            })?;
            tx.set_user_role(eng, a, Role::Editor)?;
            tx.set_user_role(eng, b, Role::Editor)?;
            Ok(())
        })
        .await
        .unwrap();
        let cfg = ApiConfig {
            base_url: "https://wiki.example.com".into(),
            trust_proxy: false,
        };
        let app = router(db, cfg).unwrap();
        let (ann, bob) = (login(&app, "ann").await, login(&app, "bob").await);
        let send = |method: &str, uri: &str, cookie: &str, body: Value| {
            Request::builder()
                .method(method)
                .uri(uri)
                .header(header::HOST, "wiki.example.com")
                .header(header::COOKIE, cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .header("sec-fetch-site", "same-origin")
                .body(Body::from(body.to_string()))
                .unwrap()
        };
        let made = json_body(
            app.clone()
                .oneshot(send(
                    "POST",
                    "/api/spaces/eng/pages",
                    &ann,
                    json!({ "title": "Deploy", "markdown": "one two three" }),
                ))
                .await
                .unwrap(),
        )
        .await;
        let id = made["page"]["id"].as_i64().unwrap();
        let url = format!("/api/spaces/eng/pages/{id}");

        // Both start from version 1. Ann saves first.
        let ok = app
            .clone()
            .oneshot(send(
                "PUT",
                &url,
                &ann,
                json!({ "markdown": "one TWO three", "base_version": 1 }),
            ))
            .await
            .unwrap();
        assert_eq!(ok.status(), StatusCode::OK);

        // Bob's save from version 1 is rejected with everything the screen needs.
        let res = app
            .clone()
            .oneshot(send(
                "PUT",
                &url,
                &bob,
                json!({ "markdown": "one two three four", "base_version": 1 }),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CONFLICT);
        let c = json_body(res).await;
        assert_eq!(c["code"], "conflict");
        assert_eq!(c["current"], 2);
        assert!(c["merged"].is_null(), "same line edited twice cannot merge");
        assert_eq!(c["page"]["version"], 2);
        assert_eq!(c["page"]["updated_by"], "Ann");
        assert_eq!(c["page"]["markdown"], "one TWO three\n");
        let theirs = c["theirs"]["inline"].as_array().unwrap();
        assert!(
            theirs
                .iter()
                .any(|s| s["op"] == "insert" && s["text"] == "TWO")
        );
        assert!(
            theirs
                .iter()
                .any(|s| s["op"] == "delete" && s["text"] == "two")
        );
        let yours = c["yours"]["lines"].as_array().unwrap();
        assert!(
            yours
                .iter()
                .any(|l| l["op"] == "insert" && l["text"] == "one two three four")
        );

        // Nothing was overwritten.
        let still = json_body(
            app.clone()
                .oneshot(
                    Request::get(&url)
                        .header(header::COOKIE, &bob)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(still["page"]["version"], 2);
        assert_eq!(still["page"]["markdown"], "one TWO three\n");

        // Keep my text: Bob saves again on top of the current version. History has both.
        let kept = app
            .clone()
            .oneshot(send(
                "PUT",
                &url,
                &bob,
                json!({ "markdown": "one two three four", "base_version": 2 }),
            ))
            .await
            .unwrap();
        assert_eq!(kept.status(), StatusCode::OK);
        let kept = json_body(kept).await;
        assert_eq!(kept["page"]["version"], 3);
        assert_eq!(kept["page"]["updated_by"], "Bob");
    }

    #[tokio::test]
    async fn conflict_carries_merged_text_when_the_edits_do_not_overlap() {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            let a = crate::domain::auth::create_user(tx, "ann", "Ann", PW, false, 1)?;
            let b = crate::domain::auth::create_user(tx, "bob", "Bob", PW, false, 1)?;
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 1,
            })?;
            tx.set_user_role(eng, a, Role::Editor)?;
            tx.set_user_role(eng, b, Role::Editor)?;
            Ok(())
        })
        .await
        .unwrap();
        let cfg = ApiConfig {
            base_url: "https://wiki.example.com".into(),
            trust_proxy: false,
        };
        let app = router(db, cfg).unwrap();
        let (ann, bob) = (login(&app, "ann").await, login(&app, "bob").await);
        let send = |method: &str, uri: &str, cookie: &str, body: Value| {
            Request::builder()
                .method(method)
                .uri(uri)
                .header(header::HOST, "wiki.example.com")
                .header(header::COOKIE, cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .header("sec-fetch-site", "same-origin")
                .body(Body::from(body.to_string()))
                .unwrap()
        };
        let made = json_body(
            app.clone()
                .oneshot(send(
                    "POST",
                    "/api/spaces/eng/pages",
                    &ann,
                    json!({ "title": "Plan", "markdown": "First paragraph.\n\nSecond paragraph.\n\nThird paragraph.\n" }),
                ))
                .await
                .unwrap(),
        )
        .await;
        let url = format!("/api/spaces/eng/pages/{}", made["page"]["id"]);
        // Ann appends a line; Bob, who started from version 1, edits the first paragraph.
        let appended =
            "First paragraph.\n\nSecond paragraph.\n\nThird paragraph.\n\nAnn added this line.\n";
        let ok = app
            .clone()
            .oneshot(send(
                "PUT",
                &url,
                &ann,
                json!({ "markdown": appended, "base_version": 1 }),
            ))
            .await
            .unwrap();
        assert_eq!(ok.status(), StatusCode::OK);
        let mine = "First paragraph, edited.\n\nSecond paragraph.\n\nThird paragraph.\n";
        let res = app
            .clone()
            .oneshot(send(
                "PUT",
                &url,
                &bob,
                json!({ "markdown": mine, "base_version": 1 }),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CONFLICT);
        let c = json_body(res).await;
        assert_eq!(
            c["merged"],
            "First paragraph, edited.\n\nSecond paragraph.\n\nThird paragraph.\n\nAnn added this line.\n"
        );

        // Saving the merged text on top of the current version works.
        let saved = app
            .clone()
            .oneshot(send(
                "PUT",
                &url,
                &bob,
                json!({ "markdown": c["merged"], "base_version": c["current"] }),
            ))
            .await
            .unwrap();
        assert_eq!(saved.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn history_and_diff_endpoints_paginate_compare_versions_and_enforce_visibility() {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            let ed = crate::domain::auth::create_user(tx, "ed", "Ed Editor", PW, false, 1)?;
            let vw = crate::domain::auth::create_user(tx, "vw", "Vic Viewer", PW, false, 1)?;
            crate::domain::auth::create_user(tx, "nobody", "Nobody", PW, false, 1)?;
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 1,
            })?;
            tx.set_user_role(eng, ed, Role::Editor)?;
            tx.set_user_role(eng, vw, Role::Viewer)?;
            Ok(())
        })
        .await
        .unwrap();

        let cfg = ApiConfig {
            base_url: "https://wiki.example.com".into(),
            trust_proxy: false,
        };
        let app = router(db, cfg).unwrap();
        let (ed, vw, nobody) = (
            login(&app, "ed").await,
            login(&app, "vw").await,
            login(&app, "nobody").await,
        );
        let send = |method: &str, uri: &str, cookie: &str, body: Option<Value>| {
            Request::builder()
                .method(method)
                .uri(uri)
                .header(header::HOST, "wiki.example.com")
                .header(header::COOKIE, cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .header("sec-fetch-site", "same-origin")
                .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
                .unwrap()
        };

        let created = json_body(
            app.clone()
                .oneshot(send(
                    "POST",
                    "/api/spaces/eng/pages",
                    &ed,
                    Some(json!({ "title": "Guide", "markdown": "line one\nline two", "summary": "created" })),
                ))
                .await
                .unwrap(),
        )
        .await;
        let id = created["page"]["id"].as_i64().unwrap();
        let base_url = format!("/api/spaces/eng/pages/{id}");

        assert_eq!(
            app.clone()
                .oneshot(send(
                    "PUT",
                    &base_url,
                    &ed,
                    Some(json!({ "markdown": "line one\nline two edited", "summary": "second", "base_version": 1 })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            app.clone()
                .oneshot(send(
                    "PUT",
                    &base_url,
                    &ed,
                    Some(json!({ "markdown": "line one\nline three\nline four", "summary": "third", "base_version": 2 })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );

        // Unauthenticated is 401; non-member is 404 (even with bad query params).
        for path in [
            format!("{base_url}/versions"),
            format!("{base_url}/diff?from=1&to=3"),
        ] {
            let unauth = app
                .clone()
                .oneshot(Request::get(&path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);
            let hidden = app
                .clone()
                .oneshot(send("GET", &path, &nobody, None))
                .await
                .unwrap();
            assert_eq!(hidden.status(), StatusCode::NOT_FOUND);
        }
        assert_eq!(
            app.clone()
                .oneshot(send(
                    "GET",
                    &format!("{base_url}/diff?to=abc"),
                    &nobody,
                    None
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );

        // Viewer reads paginated history newest first.
        let p1_res = app
            .clone()
            .oneshot(send(
                "GET",
                &format!("{base_url}/versions?limit=2"),
                &vw,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(p1_res.status(), StatusCode::OK);
        let p1 = json_body(p1_res).await;
        assert_eq!(p1["versions"].as_array().unwrap().len(), 2);
        assert_eq!(p1["versions"][0]["version"], 3);
        assert_eq!(p1["versions"][0]["author"], "Ed Editor");
        assert_eq!(p1["versions"][0]["summary"], "third");
        assert_eq!(p1["versions"][1]["version"], 2);
        let cursor = p1["next_cursor"].as_str().unwrap();

        let p2_res = app
            .clone()
            .oneshot(send(
                "GET",
                &format!("{base_url}/versions?limit=2&cursor={cursor}"),
                &vw,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(p2_res.status(), StatusCode::OK);
        let p2 = json_body(p2_res).await;
        assert_eq!(p2["versions"].as_array().unwrap().len(), 1);
        assert_eq!(p2["versions"][0]["version"], 1);
        assert!(p2["next_cursor"].is_null());

        // Viewer compares non-adjacent versions v1 -> v3.
        let d13_res = app
            .clone()
            .oneshot(send(
                "GET",
                &format!("{base_url}/diff?from=1&to=3"),
                &vw,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(d13_res.status(), StatusCode::OK);
        let d13 = json_body(d13_res).await;
        assert_eq!(d13["from"]["version"], 1);
        assert_eq!(d13["to"]["version"], 3);
        assert!(
            d13["diff"]["inline"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["op"] == "delete" && s["text"] == "two")
        );
        assert!(
            d13["diff"]["lines"]
                .as_array()
                .unwrap()
                .iter()
                .any(|l| l["op"] == "insert" && l["text"] == "line four")
        );

        // Omitting `from` defaults to `to - 1` (and empty base when `to=1`).
        let d_prev = json_body(
            app.clone()
                .oneshot(send(
                    "GET",
                    &format!("{base_url}/diff?from=&to=3"),
                    &vw,
                    None,
                ))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(d_prev["from"]["version"], 2);
        assert_eq!(d_prev["to"]["version"], 3);

        let d_v1 = json_body(
            app.clone()
                .oneshot(send("GET", &format!("{base_url}/diff?to=1"), &vw, None))
                .await
                .unwrap(),
        )
        .await;
        assert!(d_v1["from"].is_null());
        assert_eq!(d_v1["to"]["version"], 1);

        // Bad version param is 422; missing version is 404.
        assert_eq!(
            app.clone()
                .oneshot(send("GET", &format!("{base_url}/diff?to=0"), &vw, None))
                .await
                .unwrap()
                .status(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(
            app.clone()
                .oneshot(send(
                    "GET",
                    &format!("{base_url}/diff?from=1&to=99"),
                    &vw,
                    None
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn restore_endpoint_adds_a_version_with_old_text_and_keeps_history() {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            let ed = crate::domain::auth::create_user(tx, "ed", "Ed", PW, false, 1)?;
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 1,
            })?;
            tx.set_user_role(eng, ed, Role::Editor)?;
            Ok(())
        })
        .await
        .unwrap();
        let app = router(
            db,
            ApiConfig {
                base_url: "https://wiki.example.com".into(),
                trust_proxy: false,
            },
        )
        .unwrap();
        let ed = login(&app, "ed").await;
        let send = |method: &str, uri: &str, body: Option<Value>| {
            Request::builder()
                .method(method)
                .uri(uri)
                .header(header::HOST, "wiki.example.com")
                .header(header::COOKIE, &ed)
                .header(header::CONTENT_TYPE, "application/json")
                .header("sec-fetch-site", "same-origin")
                .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
                .unwrap()
        };
        let created = json_body(
            app.clone()
                .oneshot(send(
                    "POST",
                    "/api/spaces/eng/pages",
                    Some(json!({ "title": "P", "markdown": "one" })),
                ))
                .await
                .unwrap(),
        )
        .await;
        let base = format!("/api/spaces/eng/pages/{}", created["page"]["id"]);
        for (text, v) in [("two", 1), ("three", 2)] {
            let res = app
                .clone()
                .oneshot(send(
                    "PUT",
                    &base,
                    Some(json!({ "markdown": text, "base_version": v })),
                ))
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::OK);
        }
        let res = app
            .clone()
            .oneshot(send("POST", &format!("{base}/versions/1/restore"), None))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let page = json_body(res).await;
        assert_eq!(page["page"]["version"], 4);
        assert_eq!(page["page"]["markdown"], "one\n");
        let list = json_body(
            app.clone()
                .oneshot(send("GET", &format!("{base}/versions"), None))
                .await
                .unwrap(),
        )
        .await;
        let versions = list["versions"].as_array().unwrap();
        assert_eq!(versions.len(), 4);
        assert_eq!(versions[0]["summary"], "Restored from version 1");
        // Restoring the text that is already current saves nothing.
        let again = app
            .clone()
            .oneshot(send("POST", &format!("{base}/versions/4/restore"), None))
            .await
            .unwrap();
        let again = json_body(again).await;
        assert_eq!(
            (&again["page"]["version"], &again["unchanged"]),
            (&json!(4), &json!(true))
        );
        for uri in ["versions/99/restore", "versions/0/restore"] {
            let res = app
                .clone()
                .oneshot(send("POST", &format!("{base}/{uri}"), None))
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::NOT_FOUND);
        }
    }

    #[tokio::test]
    async fn move_endpoint_updates_breadcrumbs_and_tree_and_validates_roles_and_cycles() {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            let ed = crate::domain::auth::create_user(tx, "ed", "Ed", PW, false, 1)?;
            let vw = crate::domain::auth::create_user(tx, "vw", "Vw", PW, false, 1)?;
            crate::domain::auth::create_user(tx, "nobody", "Nobody", PW, false, 1)?;
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 1,
            })?;
            tx.set_user_role(eng, ed, Role::Editor)?;
            tx.set_user_role(eng, vw, Role::Viewer)?;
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
        let ed_cookie = login(&app, "ed").await;
        let vw_cookie = login(&app, "vw").await;
        let nobody_cookie = login(&app, "nobody").await;

        let post_json = |path: &str, cookie: Option<&str>, body: Value| {
            let mut req = Request::post(path)
                .header(header::HOST, "wiki.example.com")
                .header(header::CONTENT_TYPE, "application/json")
                .header("sec-fetch-site", "same-origin");
            if let Some(c) = cookie {
                req = req.header(header::COOKIE, c);
            }
            req.body(Body::from(body.to_string())).unwrap()
        };

        let a = json_body(
            app.clone()
                .oneshot(post_json(
                    "/api/spaces/eng/pages",
                    Some(&ed_cookie),
                    json!({ "title": "A", "markdown": "a" }),
                ))
                .await
                .unwrap(),
        )
        .await;
        let a_id = a["page"]["id"].as_i64().unwrap();
        let b = json_body(
            app.clone()
                .oneshot(post_json(
                    "/api/spaces/eng/pages",
                    Some(&ed_cookie),
                    json!({ "title": "B", "markdown": "b" }),
                ))
                .await
                .unwrap(),
        )
        .await;
        let b_id = b["page"]["id"].as_i64().unwrap();
        let a1 = json_body(
            app.clone()
                .oneshot(post_json(
                    "/api/spaces/eng/pages",
                    Some(&ed_cookie),
                    json!({ "title": "A1", "markdown": "a1", "parent_id": a_id }),
                ))
                .await
                .unwrap(),
        )
        .await;
        let a1_id = a1["page"]["id"].as_i64().unwrap();

        // Anonymous 401, viewer 403, no role 404.
        let unauth = app
            .clone()
            .oneshot(post_json(
                &format!("/api/spaces/eng/pages/{a1_id}/move"),
                None,
                json!({ "parent_id": b_id, "position": 0 }),
            ))
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        let viewer = app
            .clone()
            .oneshot(post_json(
                &format!("/api/spaces/eng/pages/{a1_id}/move"),
                Some(&vw_cookie),
                json!({ "parent_id": b_id, "position": 0 }),
            ))
            .await
            .unwrap();
        assert_eq!(viewer.status(), StatusCode::FORBIDDEN);

        let hidden = app
            .clone()
            .oneshot(post_json(
                &format!("/api/spaces/eng/pages/{a1_id}/move"),
                Some(&nobody_cookie),
                json!({ "parent_id": b_id, "position": 0 }),
            ))
            .await
            .unwrap();
        assert_eq!(hidden.status(), StatusCode::NOT_FOUND);

        // Move A1 under B -> 200 with fresh breadcrumbs and unchanged version.
        let res = app
            .clone()
            .oneshot(post_json(
                &format!("/api/spaces/eng/pages/{a1_id}/move"),
                Some(&ed_cookie),
                json!({ "parent_id": b_id, "position": 0 }),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let moved = json_body(res).await;
        assert_eq!(moved["page"]["parent_id"], b_id);
        assert_eq!(moved["page"]["version"], 1);
        assert_eq!(
            moved["page"]["breadcrumbs"],
            json!([{ "id": b_id, "title": "B", "slug": "b" }])
        );

        // Self/descendant move -> 422.
        let cycle = app
            .clone()
            .oneshot(post_json(
                &format!("/api/spaces/eng/pages/{b_id}/move"),
                Some(&ed_cookie),
                json!({ "parent_id": a1_id, "position": 0 }),
            ))
            .await
            .unwrap();
        assert_eq!(cycle.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(json_body(cycle).await["code"], "invalid");

        // Move A1 to top level at position 1 (between A and B) -> empty breadcrumbs.
        let res = app
            .clone()
            .oneshot(post_json(
                &format!("/api/spaces/eng/pages/{a1_id}/move"),
                Some(&ed_cookie),
                json!({ "parent_id": null, "position": 1 }),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let top = json_body(res).await;
        assert_eq!(top["page"]["parent_id"], Value::Null);
        assert_eq!(top["page"]["breadcrumbs"], json!([]));

        let tree_res = app
            .clone()
            .oneshot(
                Request::get("/api/spaces/eng/tree")
                    .header(header::COOKIE, &vw_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            json_body(tree_res).await,
            json!({
                "pages": [
                    { "id": a_id, "parent_id": null, "title": "A", "slug": "a", "position": 0, "template": false },
                    { "id": a1_id, "parent_id": null, "title": "A1", "slug": "a1", "position": 1, "template": false },
                    { "id": b_id, "parent_id": null, "title": "B", "slug": "b", "position": 2, "template": false },
                ]
            })
        );

        let events = db.read(|tx| tx.audit_events(10)).await.unwrap();
        assert_eq!(
            events
                .iter()
                .filter(|e| e.event.action == "page.moved")
                .count(),
            2
        );
    }

    #[tokio::test]
    async fn get_page_returns_headings_visible_backlinks_and_hides_secret_space_links() {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            let sa = crate::domain::auth::create_user(tx, "sa", "Site Admin", PW, true, 1)?;
            let vw = crate::domain::auth::create_user(tx, "vw", "Viewer", PW, false, 1)?;
            let hrv = crate::domain::auth::create_user(tx, "hrv", "HR Viewer", PW, false, 1)?;
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 1,
            })?;
            let hr = tx.create_space(&NewSpace {
                key: "hr".into(),
                name: "HR".into(),
                created_at: 1,
            })?;
            tx.set_user_role(eng, vw, Role::Viewer)?;
            tx.set_user_role(hr, hrv, Role::Viewer)?;
            let _ = sa;
            Ok(())
        })
        .await
        .unwrap();

        let app = router(
            db,
            ApiConfig {
                base_url: "https://wiki.example.com".into(),
                trust_proxy: false,
            },
        )
        .unwrap();
        let sa = login(&app, "sa").await;
        let vw = login(&app, "vw").await;
        let hrv = login(&app, "hrv").await;

        let post = |path: &str, cookie: &str, body: Value| {
            Request::post(path)
                .header(header::HOST, "wiki.example.com")
                .header(header::COOKIE, cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .header("sec-fetch-site", "same-origin")
                .body(Body::from(body.to_string()))
                .unwrap()
        };

        let target = json_body(
            app.clone()
                .oneshot(post(
                    "/api/spaces/eng/pages",
                    &sa,
                    json!({ "title": "Deploy", "markdown": "## Rollback\n\n### Steps\n\nPara ^p1" }),
                ))
                .await
                .unwrap(),
        )
        .await;
        let target_id = target["page"]["id"].as_i64().unwrap();

        let secret = json_body(
            app.clone()
                .oneshot(post(
                    "/api/spaces/hr/pages",
                    &sa,
                    json!({ "title": "Payroll", "markdown": "See [[eng:Deploy]]" }),
                ))
                .await
                .unwrap(),
        )
        .await;
        let secret_id = secret["page"]["id"].as_i64().unwrap();

        let linker = json_body(
            app.clone()
                .oneshot(post(
                    "/api/spaces/eng/pages",
                    &sa,
                    json!({
                        "title": "Runbook",
                        "markdown": "[[Deploy#Rollback|go]] [[Deploy#^p1]] [[hr:Payroll]] [[nosuch:Payroll]] [[Missing]]",
                    }),
                ))
                .await
                .unwrap(),
        )
        .await;
        let linker_id = linker["page"]["id"].as_i64().unwrap();

        // Viewer in eng reads Deploy: sees headings and Runbook backlink only (never Payroll from hr).
        let res = app
            .clone()
            .oneshot(
                Request::get(format!("/api/spaces/eng/pages/{target_id}"))
                    .header(header::COOKIE, &vw)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = json_body(res).await;
        assert_eq!(
            body["page"]["headings"],
            json!([
                { "level": 2, "text": "Rollback", "id": "rollback" },
                { "level": 3, "text": "Steps", "id": "steps" },
            ])
        );
        assert_eq!(
            body["page"]["linked_from"],
            json!([
                { "id": linker_id, "space_key": "eng", "title": "Runbook", "slug": "runbook" }
            ])
        );

        // Site admin sees both Payroll (hr) and Runbook (eng) in linked_from.
        let sa_body = json_body(
            app.clone()
                .oneshot(
                    Request::get(format!("/api/spaces/eng/pages/{target_id}"))
                        .header(header::COOKIE, &sa)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(
            sa_body["page"]["linked_from"],
            json!([
                { "id": secret_id, "space_key": "hr", "title": "Payroll", "slug": "payroll" },
                { "id": linker_id, "space_key": "eng", "title": "Runbook", "slug": "runbook" }
            ])
        );

        // Viewer in eng reads Runbook: resolved links work, hr:Payroll reveals nothing.
        let link_body = json_body(
            app.clone()
                .oneshot(
                    Request::get(format!("/api/spaces/eng/pages/{linker_id}"))
                        .header(header::COOKIE, &vw)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap(),
        )
        .await;
        let html = link_body["page"]["html"].as_str().unwrap();
        assert!(html.contains(&format!("/s/eng/p/{target_id}-deploy#rollback")));
        assert!(html.contains(&format!("/s/eng/p/{target_id}-deploy#%5Ep1")));
        assert!(!html.contains(&format!("/s/hr/p/{secret_id}")));
        assert!(html.contains("data-title=\"Payroll\" data-space=\"hr\""));
        assert!(html.contains("data-title=\"Payroll\" data-space=\"nosuch\""));

        // HR viewer reading Payroll sees no backlink from eng.
        let hr_body = json_body(
            app.oneshot(
                Request::get(format!("/api/spaces/hr/pages/{secret_id}"))
                    .header(header::COOKIE, &hrv)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
        )
        .await;
        assert_eq!(hr_body["page"]["linked_from"], json!([]));
    }

    #[tokio::test]
    async fn trash_endpoints_delete_list_restore_purge_and_audit() {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            let adm = crate::domain::auth::create_user(tx, "adm", "Adm Admin", PW, false, 1)?;
            let ed = crate::domain::auth::create_user(tx, "ed", "Ed Editor", PW, false, 1)?;
            let vw = crate::domain::auth::create_user(tx, "vw", "Vw Viewer", PW, false, 1)?;
            crate::domain::auth::create_user(tx, "nobody", "Nobody", PW, false, 1)?;
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 1,
            })?;
            tx.set_user_role(eng, adm, Role::Admin)?;
            tx.set_user_role(eng, ed, Role::Editor)?;
            tx.set_user_role(eng, vw, Role::Viewer)?;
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
        let adm_cookie = login(&app, "adm").await;
        let ed_cookie = login(&app, "ed").await;
        let vw_cookie = login(&app, "vw").await;
        let nobody_cookie = login(&app, "nobody").await;

        let req_with = |method: &str, uri: &str, cookie: &str, body: Option<Value>| {
            Request::builder()
                .method(method)
                .uri(uri)
                .header(header::HOST, "wiki.example.com")
                .header(header::COOKIE, cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .header("sec-fetch-site", "same-origin")
                .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
                .unwrap()
        };

        let p = json_body(
            app.clone()
                .oneshot(req_with(
                    "POST",
                    "/api/spaces/eng/pages",
                    &ed_cookie,
                    Some(json!({ "title": "Runbook", "markdown": "deploy steps" })),
                ))
                .await
                .unwrap(),
        )
        .await;
        let p_id = p["page"]["id"].as_i64().unwrap();
        let c = json_body(
            app.clone()
                .oneshot(req_with(
                    "POST",
                    "/api/spaces/eng/pages",
                    &ed_cookie,
                    Some(json!({ "title": "Checklist", "markdown": "subitem", "parent_id": p_id })),
                ))
                .await
                .unwrap(),
        )
        .await;
        let c_id = c["page"]["id"].as_i64().unwrap();

        // Viewer gets 403 and no-role gets 404 on delete.
        let res = app
            .clone()
            .oneshot(req_with(
                "DELETE",
                &format!("/api/spaces/eng/pages/{p_id}"),
                &vw_cookie,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        let res = app
            .clone()
            .oneshot(req_with(
                "DELETE",
                &format!("/api/spaces/eng/pages/{p_id}"),
                &nobody_cookie,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);

        // Editor deletes parent -> moves subtree (Runbook + Checklist) to trash.
        let del_res = app
            .clone()
            .oneshot(req_with(
                "DELETE",
                &format!("/api/spaces/eng/pages/{p_id}"),
                &ed_cookie,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(del_res.status(), StatusCode::OK);
        let del_json = json_body(del_res).await;
        assert_eq!(del_json["ok"], true);
        assert_eq!(del_json["child_count"], 1);

        // Deleted page disappears from tree and search.
        let tree = json_body(
            app.clone()
                .oneshot(req_with("GET", "/api/spaces/eng/tree", &vw_cookie, None))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(tree["pages"], json!([]));
        let search = json_body(
            app.clone()
                .oneshot(req_with("GET", "/api/search?q=subitem", &vw_cookie, None))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(search["results"], json!([]));

        // Editor cannot read trash, restore, or purge (403); nobody gets 404.
        assert_eq!(
            app.clone()
                .oneshot(req_with("GET", "/api/spaces/eng/trash", &ed_cookie, None))
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            app.clone()
                .oneshot(req_with(
                    "GET",
                    "/api/spaces/eng/trash",
                    &nobody_cookie,
                    None
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            app.clone()
                .oneshot(req_with(
                    "POST",
                    &format!("/api/spaces/eng/trash/{p_id}/restore"),
                    &ed_cookie,
                    None,
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            app.clone()
                .oneshot(req_with(
                    "DELETE",
                    &format!("/api/spaces/eng/trash/{p_id}"),
                    &ed_cookie,
                    None,
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );

        // Space admin lists trash -> one deleted root with title, deleted_by, deleted_at, child_count.
        let trash_res = app
            .clone()
            .oneshot(req_with("GET", "/api/spaces/eng/trash", &adm_cookie, None))
            .await
            .unwrap();
        assert_eq!(trash_res.status(), StatusCode::OK);
        let trash_json = json_body(trash_res).await;
        assert_eq!(trash_json["pages"].as_array().unwrap().len(), 1);
        assert_eq!(trash_json["pages"][0]["id"], p_id);
        assert_eq!(trash_json["pages"][0]["title"], "Runbook");
        assert_eq!(trash_json["pages"][0]["deleted_by"], "Ed Editor");
        assert!(trash_json["pages"][0]["deleted_at"].is_i64());
        assert_eq!(trash_json["pages"][0]["child_count"], 1);

        // Restore as space admin -> 200 with page, reappears in tree and search.
        let restore_res = app
            .clone()
            .oneshot(req_with(
                "POST",
                &format!("/api/spaces/eng/trash/{p_id}/restore"),
                &adm_cookie,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(restore_res.status(), StatusCode::OK);
        let restored = json_body(restore_res).await;
        assert_eq!(restored["page"]["id"], p_id);
        assert_eq!(restored["restored_to_top_level"], false);

        let tree_after = json_body(
            app.clone()
                .oneshot(req_with("GET", "/api/spaces/eng/tree", &vw_cookie, None))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(tree_after["pages"].as_array().unwrap().len(), 2);

        // Delete again, then purge as space admin -> 200, trash empty, audit preserves title on target.label.
        assert_eq!(
            app.clone()
                .oneshot(req_with(
                    "DELETE",
                    &format!("/api/spaces/eng/pages/{p_id}"),
                    &ed_cookie,
                    None,
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        let purge_res = app
            .clone()
            .oneshot(req_with(
                "DELETE",
                &format!("/api/spaces/eng/trash/{p_id}"),
                &adm_cookie,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(purge_res.status(), StatusCode::OK);
        let purge_json = json_body(purge_res).await;
        assert_eq!(purge_json["ok"], true);
        assert_eq!(purge_json["title"], "Runbook");
        assert_eq!(purge_json["child_count"], 1);

        let trash_empty = json_body(
            app.clone()
                .oneshot(req_with("GET", "/api/spaces/eng/trash", &adm_cookie, None))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(trash_empty["pages"], json!([]));

        let audit = json_body(
            app.clone()
                .oneshot(req_with("GET", "/api/spaces/eng/audit", &adm_cookie, None))
                .await
                .unwrap(),
        )
        .await;
        let events = audit["events"].as_array().unwrap();
        let purged_ev = events
            .iter()
            .find(|e| e["action"] == "page.purged")
            .unwrap();
        assert_eq!(purged_ev["target"]["label"], "Runbook");
        assert!(events.iter().any(|e| e["action"] == "page.restored"));
        assert!(events.iter().any(|e| e["action"] == "page.deleted"));
        let _ = c_id;
    }

    #[tokio::test]
    async fn mentioned_in_and_link_mention_endpoints_enforce_roles_and_handle_conflicts() {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            let ed = crate::domain::auth::create_user(tx, "ed", "Ed", PW, false, 1)?;
            let vw = crate::domain::auth::create_user(tx, "vw", "Vw", PW, false, 1)?;
            crate::domain::auth::create_user(tx, "nobody", "Nobody", PW, false, 1)?;
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 1,
            })?;
            tx.set_user_role(eng, ed, Role::Editor)?;
            tx.set_user_role(eng, vw, Role::Viewer)?;
            Ok(())
        })
        .await
        .unwrap();

        let app = router(
            db,
            ApiConfig {
                base_url: "https://wiki.example.com".into(),
                trust_proxy: false,
            },
        )
        .unwrap();
        let ed_cookie = login(&app, "ed").await;
        let vw_cookie = login(&app, "vw").await;
        let nobody_cookie = login(&app, "nobody").await;

        let req_with = |method: &str, path: &str, cookie: &str, body: Option<Value>| {
            Request::builder()
                .method(method)
                .uri(path)
                .header(header::HOST, "wiki.example.com")
                .header(header::COOKIE, cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .header("sec-fetch-site", "same-origin")
                .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
                .unwrap()
        };

        let target = json_body(
            app.clone()
                .oneshot(req_with(
                    "POST",
                    "/api/spaces/eng/pages",
                    &ed_cookie,
                    Some(json!({ "title": "Deploy Guide", "markdown": "Overview" })),
                ))
                .await
                .unwrap(),
        )
        .await;
        let t_id = target["page"]["id"].as_i64().unwrap();

        let mentioning = json_body(
            app.clone()
                .oneshot(req_with(
                    "POST",
                    "/api/spaces/eng/pages",
                    &ed_cookie,
                    Some(json!({ "title": "Checklist", "markdown": "Read deploy guide first." })),
                ))
                .await
                .unwrap(),
        )
        .await;
        let m_id = mentioning["page"]["id"].as_i64().unwrap();

        // GET target includes mentioned_in with Checklist.
        let get_res = json_body(
            app.clone()
                .oneshot(req_with(
                    "GET",
                    &format!("/api/spaces/eng/pages/{t_id}"),
                    &vw_cookie,
                    None,
                ))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(
            get_res["page"]["mentioned_in"],
            json!([{ "id": m_id, "space_key": "eng", "title": "Checklist", "slug": "checklist" }])
        );

        // Viewer gets 403; no-role gets 404.
        assert_eq!(
            app.clone()
                .oneshot(req_with(
                    "POST",
                    &format!("/api/spaces/eng/pages/{m_id}/link-mention"),
                    &vw_cookie,
                    Some(json!({ "target_id": t_id, "base_version": 1 })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            app.clone()
                .oneshot(req_with(
                    "POST",
                    &format!("/api/spaces/eng/pages/{m_id}/link-mention"),
                    &nobody_cookie,
                    Some(json!({ "target_id": t_id, "base_version": 1 })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );

        // Stale base_version gets 409 conflict with current.
        let conflict = app
            .clone()
            .oneshot(req_with(
                "POST",
                &format!("/api/spaces/eng/pages/{m_id}/link-mention"),
                &ed_cookie,
                Some(json!({ "target_id": t_id, "base_version": 99 })),
            ))
            .await
            .unwrap();
        assert_eq!(conflict.status(), StatusCode::CONFLICT);
        let conflict_json = json_body(conflict).await;
        assert_eq!(conflict_json["code"], "conflict");
        assert_eq!(conflict_json["current"], 1);

        // Editor succeeds with 200 {page} and updates target's linked_from / mentioned_in.
        let link_res = app
            .clone()
            .oneshot(req_with(
                "POST",
                &format!("/api/spaces/eng/pages/{m_id}/link-mention"),
                &ed_cookie,
                Some(json!({ "target_id": t_id, "base_version": 1 })),
            ))
            .await
            .unwrap();
        assert_eq!(link_res.status(), StatusCode::OK);
        let link_json = json_body(link_res).await;
        assert_eq!(link_json["page"]["version"], 2);
        assert_eq!(
            link_json["page"]["markdown"],
            "Read [[Deploy Guide|deploy guide]] first.\n"
        );

        let after_res = json_body(
            app.clone()
                .oneshot(req_with(
                    "GET",
                    &format!("/api/spaces/eng/pages/{t_id}"),
                    &vw_cookie,
                    None,
                ))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(after_res["page"]["mentioned_in"], json!([]));
        assert_eq!(
            after_res["page"]["linked_from"],
            json!([{ "id": m_id, "space_key": "eng", "title": "Checklist", "slug": "checklist" }])
        );
    }

    #[tokio::test]
    async fn cached_tree_follows_writes_and_still_checks_the_role() {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            let ed = crate::domain::auth::create_user(tx, "ed", "Ed", PW, false, 1)?;
            crate::domain::auth::create_user(tx, "nobody", "Nobody", PW, false, 1)?;
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 1,
            })?;
            tx.set_user_role(eng, ed, Role::Editor)?;
            Ok(())
        })
        .await
        .unwrap();
        let cfg = ApiConfig {
            base_url: "https://wiki.example.com".into(),
            trust_proxy: false,
        };
        let app = router(db, cfg).unwrap();
        let ed = login(&app, "ed").await;
        let nobody = login(&app, "nobody").await;
        let call = |method: &'static str, path: String, cookie: String, body: Option<Value>| {
            let app = app.clone();
            async move {
                let b = Request::builder()
                    .method(method)
                    .uri(path)
                    .header(header::HOST, "wiki.example.com")
                    .header(header::COOKIE, cookie)
                    .header(header::CONTENT_TYPE, "application/json")
                    .header("sec-fetch-site", "same-origin");
                let res = app
                    .oneshot(
                        b.body(body.map_or_else(Body::empty, |v| Body::from(v.to_string())))
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                let status = res.status();
                (status, json_body(res).await)
            }
        };
        let titles = |v: &Value| -> Vec<String> {
            v["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p["title"].as_str().unwrap().to_string())
                .collect()
        };
        let (_, made) = call(
            "POST",
            "/api/spaces/eng/pages".into(),
            ed.clone(),
            Some(json!({ "title": "Alpha", "markdown": "one" })),
        )
        .await;
        let id = made["page"]["id"].as_i64().unwrap();
        let tree = |c: &str| call("GET", "/api/spaces/eng/tree".into(), c.to_string(), None);
        assert_eq!(titles(&tree(&ed).await.1), ["Alpha"]);
        // Served from the cache now; a reader with no role still gets 404.
        assert_eq!(titles(&tree(&ed).await.1), ["Alpha"]);
        assert_eq!(tree(&nobody).await.0, StatusCode::NOT_FOUND);
        // A rename shows at once.
        let (s, _) = call(
            "PUT",
            format!("/api/spaces/eng/pages/{id}"),
            ed.clone(),
            Some(json!({ "title": "Beta", "markdown": "one", "base_version": 1 })),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(titles(&tree(&ed).await.1), ["Beta"]);
        // So does a delete.
        let (s, _) = call(
            "DELETE",
            format!("/api/spaces/eng/pages/{id}"),
            ed.clone(),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert!(titles(&tree(&ed).await.1).is_empty());
    }
}
