//! Pages. Thin: parse, call `domain::pages`, serialise.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::{AuthUser, ClientIp};
use super::{AppState, error_response, now};
use crate::domain::pages::{self, PageView};
use crate::domain::{Error, PageId};
use crate::store::{RecentChange, TreeNode};

fn tree_node_json(n: &TreeNode) -> Value {
    json!({
        "id": n.id.0,
        "parent_id": n.parent_id.map(|i| i.0),
        "title": n.title,
        "slug": n.slug,
        "position": n.position,
    })
}

fn page_json(v: &PageView) -> Value {
    let p = &v.page;
    json!({
        "id": p.id.0,
        "space_key": v.space_key,
        "parent_id": p.parent_id.map(|i| i.0),
        "title": p.title,
        "slug": p.slug,
        "version": p.version,
        "markdown": p.body,
        "html": v.html,
        "role": v.role.as_str(),
        "breadcrumbs": v.breadcrumbs.iter()
            .map(|n| json!({ "id": n.id.0, "title": n.title, "slug": n.slug }))
            .collect::<Vec<_>>(),
        "updated_by": v.updated_by_name,
        "updated_via": p.updated_via,
        "updated_at": p.updated_at,
    })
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
}

pub async fn create(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path(key): Path<String>,
    Json(body): Json<CreateBody>,
) -> Response {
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
        Ok(v) => (StatusCode::CREATED, Json(json!({ "page": page_json(&v) }))).into_response(),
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
        .read(move |tx| pages::get_page(tx, &user, &key, PageId(id)))
        .await
    {
        Ok(v) => Json(json!({ "page": page_json(&v) })).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn tree(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path(key): Path<String>,
) -> Response {
    match st.db.read(move |tx| pages::get_tree(tx, &user, &key)).await {
        Ok(nodes) => Json(json!({
            "pages": nodes.iter().map(tree_node_json).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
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
        Ok(v) => Json(json!({ "page": page_json(&v) })).into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct RecentParams {
    limit: Option<u32>,
    cursor: Option<String>,
}

fn recent_change_json(c: &RecentChange) -> Value {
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
    })
}

pub async fn recent(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Query(q): Query<RecentParams>,
) -> Response {
    match st
        .db
        .read(move |tx| pages::recent_changes(tx, &user, q.limit, q.cursor.as_deref()))
        .await
    {
        Ok(page) => Json(json!({
            "changes": page.changes.iter().map(recent_change_json).collect::<Vec<_>>(),
            "next_cursor": page.next_cursor,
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
                    { "id": r1_id, "parent_id": null, "title": "Guides", "slug": "guides", "position": 0 },
                    { "id": r2_id, "parent_id": null, "title": "Notes", "slug": "notes", "position": 1 },
                    { "id": c1_id, "parent_id": r1_id, "title": "Setup", "slug": "setup", "position": 0 },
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
}
