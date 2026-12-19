//! Watches, the bell and the inbox. Thin: parse, call `domain::notify`, serialise.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::AuthUser;
use super::{AppState, error_response, now};
use crate::domain::notify;
use crate::domain::{Error, PageId};
use crate::store::Notice;

pub async fn watch(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, id)): Path<(String, String)>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .write(move |tx| notify::watch_page(tx, &user, &key, PageId(id)))
        .await
    {
        Ok(()) => Json(json!({ "watching": true })).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn unwatch(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, id)): Path<(String, String)>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .write(move |tx| notify::unwatch_page(tx, &user, &key, PageId(id)))
        .await
    {
        Ok(()) => Json(json!({ "watching": false })).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn my_watches(State(st): State<AppState>, AuthUser(user): AuthUser) -> Response {
    match st.db.read(move |tx| notify::watched_pages(tx, &user)).await {
        Ok(pages) => Json(json!({
            "pages": pages.iter().map(|p| json!({
                "id": p.id.0,
                "space_key": p.space_key,
                "title": p.title,
                "slug": p.slug,
            })).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

fn notice_json(n: &Notice) -> Value {
    json!({
        "id": n.id,
        "kind": n.kind.as_str(),
        "page": { "id": n.page.0, "space_key": n.space_key, "title": n.title, "slug": n.slug },
        "version": n.version,
        "comment_id": n.comment.map(|c| c.0),
        "actor": { "username": n.actor_username, "display_name": n.actor_display_name },
        "via": n.via,
        "created_at": n.created_at,
        "read_at": n.read_at,
        "edit_count": n.edit_count,
        "from_version": n.from_version,
        "others_count": n.others_count,
        "snippet": n.snippet,
    })
}

#[derive(Deserialize)]
pub struct InboxParams {
    #[serde(default)]
    unread_only: bool,
    cursor: Option<String>,
    limit: Option<u32>,
}

/// Only your own notifications, for pages you can still see. Session or API key.
pub async fn inbox(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Query(p): Query<InboxParams>,
) -> Response {
    match st
        .db
        .read(move |tx| {
            notify::list_notifications(tx, &user, p.unread_only, p.cursor.as_deref(), p.limit)
        })
        .await
    {
        Ok(inbox) => Json(json!({
            "notifications": inbox.items.iter().map(notice_json).collect::<Vec<_>>(),
            "next_cursor": inbox.next_cursor,
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn unread_count(State(st): State<AppState>, AuthUser(user): AuthUser) -> Response {
    match st.db.read(move |tx| notify::unread_count(tx, &user)).await {
        Ok(unread) => Json(json!({ "unread": unread })).into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct ReadBody {
    ids: Option<Vec<i64>>,
    #[serde(default)]
    all: bool,
}

pub async fn mark_read(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Json(body): Json<ReadBody>,
) -> Response {
    match st
        .db
        .write(move |tx| notify::mark_read(tx, &user, body.ids.as_deref(), body.all, now()))
        .await
    {
        Ok(count) => Json(json!({ "count": count })).into_response(),
        Err(e) => error_response(e),
    }
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use crate::api::{ApiConfig, router};
    use crate::domain::auth::{Client, create_user};
    use crate::domain::pages::create_page;
    use crate::domain::spaces::{Role, create_space, set_member_role};
    use crate::domain::tokens::create_token;
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";
    const PEER: &str = "198.51.100.7:5555";

    pub(super) struct World {
        pub app: Router,
        pub page_id: i64,
        pub bob_key: String,
        pub carol_key: String,
    }

    /// alice: site admin, creates "Runbook" in eng. bob: viewer in eng, has an API key.
    /// carol: editor in eng. nobody: no role.
    pub(super) async fn world() -> World {
        let db = Db::open_in_memory().unwrap();
        let (page_id, bob_key, carol_key) = db
            .write(|tx| {
                let mut u = Vec::new();
                for (name, admin) in [
                    ("alice", true),
                    ("bob", false),
                    ("carol", false),
                    ("nobody", false),
                ] {
                    let id = create_user(tx, name, name, PW, admin, 1)?;
                    u.push(tx.user(id)?.unwrap());
                }
                let c = Client::web(None);
                create_space(tx, &u[0], "eng", "Engineering", &c, 1)?;
                set_member_role(tx, &u[0], "eng", "bob", Role::Viewer, &c, 2)?;
                set_member_role(tx, &u[0], "eng", "carol", Role::Editor, &c, 2)?;
                let page = create_page(tx, &u[0], "eng", None, "Runbook", "one", "", &c, 3)?;
                let (_, bob_key) = create_token(tx, &u[1], "Claude Code", &c, 4)?;
                let (_, carol_key) = create_token(tx, &u[2], "Cursor Agent", &c, 4)?;
                Ok((page.page.id.0, bob_key, carol_key))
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
        World {
            app,
            page_id,
            bob_key,
            carol_key,
        }
    }

    pub(super) async fn login(app: &Router, user: &str) -> String {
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

    /// `auth` is a session cookie (`name=value`) or a bare API key.
    pub(super) async fn send(
        app: &Router,
        method: &str,
        path: &str,
        auth: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut b = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, "wiki.example.com")
            .header(header::CONTENT_TYPE, "application/json");
        b = if auth.is_empty() {
            b
        } else if auth.contains('=') {
            b.header(header::COOKIE, auth)
                .header("sec-fetch-site", "same-origin")
        } else {
            b.header(header::AUTHORIZATION, format!("Bearer {auth}"))
        };
        let mut req = b
            .body(body.map_or_else(Body::empty, |v| Body::from(v.to_string())))
            .unwrap();
        req.extensions_mut().insert(axum::extract::ConnectInfo(
            PEER.parse::<std::net::SocketAddr>().unwrap(),
        ));
        let res = app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    #[tokio::test]
    async fn watch_unwatch_page_json_and_my_watches() {
        let w = world().await;
        let (bob, nobody) = (login(&w.app, "bob").await, login(&w.app, "nobody").await);
        let url = format!("/api/spaces/eng/pages/{}/watch", w.page_id);
        let page = format!("/api/spaces/eng/pages/{}", w.page_id);

        // Not signed in: 401. No role: 404, the same as a page that does not exist.
        assert_eq!(
            send(&w.app, "PUT", &url, "", None).await.0,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            send(&w.app, "PUT", &url, &nobody, None).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            send(&w.app, "PUT", "/api/spaces/eng/pages/999/watch", &bob, None)
                .await
                .0,
            StatusCode::NOT_FOUND
        );

        // The creator already watches: one watcher, and bob is not it.
        let (_, p) = send(&w.app, "GET", &page, &bob, None).await;
        assert_eq!(p["page"]["watching"], false);
        assert_eq!(p["page"]["watchers"], json!({ "count": 1, "you": false }));

        // A viewer can watch, twice, and sees it on the page and in /api/me/watches.
        for _ in 0..2 {
            let (s, v) = send(&w.app, "PUT", &url, &bob, None).await;
            assert_eq!((s, v), (StatusCode::OK, json!({ "watching": true })));
        }
        let (_, p) = send(&w.app, "GET", &page, &bob, None).await;
        assert_eq!(p["page"]["watching"], true);
        assert_eq!(p["page"]["watchers"], json!({ "count": 2, "you": true }));
        let (s, v) = send(&w.app, "GET", "/api/me/watches", &bob, None).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(
            v,
            json!({ "pages": [{
                "id": w.page_id, "space_key": "eng", "title": "Runbook", "slug": "runbook"
            }] })
        );

        // An API key works the same way; unwatching is idempotent.
        for _ in 0..2 {
            let (s, v) = send(&w.app, "DELETE", &url, &w.bob_key, None).await;
            assert_eq!((s, v), (StatusCode::OK, json!({ "watching": false })));
        }
        let (_, v) = send(&w.app, "GET", "/api/me/watches", &w.bob_key, None).await;
        assert_eq!(v, json!({ "pages": [] }));
        assert_eq!(
            send(&w.app, "GET", "/api/me/watches", "", None).await.0,
            StatusCode::UNAUTHORIZED
        );
    }

    async fn edit(w: &World, who: &str, version: u32, text: &str) {
        let (s, _) = send(
            &w.app,
            "PUT",
            &format!("/api/spaces/eng/pages/{}", w.page_id),
            who,
            Some(json!({ "markdown": text, "base_version": version })),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
    }

    #[tokio::test]
    async fn inbox_json_count_pagination_and_mark_read() {
        let w = world().await;
        let (alice, bob, carol) = (
            login(&w.app, "alice").await,
            login(&w.app, "bob").await,
            login(&w.app, "carol").await,
        );
        let watch = format!("/api/spaces/eng/pages/{}/watch", w.page_id);
        assert_eq!(
            send(&w.app, "PUT", &watch, &bob, None).await.0,
            StatusCode::OK
        );

        // Nothing yet; not signed in is 401.
        let (_, v) = send(&w.app, "GET", "/api/me/notifications/count", &bob, None).await;
        assert_eq!(v, json!({ "unread": 0 }));
        for (m, path) in [
            ("GET", "/api/me/notifications"),
            ("GET", "/api/me/notifications/count"),
            ("POST", "/api/me/notifications/read"),
        ] {
            assert_eq!(
                send(&w.app, m, path, "", None).await.0,
                StatusCode::UNAUTHORIZED
            );
        }

        // carol edits twice: bob and alice each get ONE row, for version 3. Carol gets none.
        edit(&w, &carol, 1, "two").await;
        edit(&w, &carol, 2, "three").await;
        let (s, v) = send(&w.app, "GET", "/api/me/notifications", &bob, None).await;
        assert_eq!(s, StatusCode::OK);
        let list = v["notifications"].as_array().unwrap();
        assert_eq!(list.len(), 1);
        let n = &list[0];
        assert_eq!(n["kind"], "edit");
        assert_eq!(n["version"], 3);
        assert_eq!(n["comment_id"], Value::Null);
        assert_eq!(
            n["page"],
            json!({ "id": w.page_id, "space_key": "eng", "title": "Runbook", "slug": "runbook" })
        );
        assert_eq!(
            n["actor"],
            json!({ "username": "carol", "display_name": "carol" })
        );
        assert_eq!(n["via"], Value::Null);
        assert_eq!(n["read_at"], Value::Null);
        assert_eq!(n["edit_count"], 2);
        assert_eq!(n["from_version"], 2);
        assert_eq!(n["others_count"], 0);
        assert_eq!(n["snippet"], Value::Null);
        assert!(n["created_at"].is_i64() && n["id"].is_i64());
        assert_eq!(v["next_cursor"], Value::Null);
        let (_, v) = send(&w.app, "GET", "/api/me/notifications/count", &bob, None).await;
        assert_eq!(v, json!({ "unread": 1 }));
        let (_, v) = send(&w.app, "GET", "/api/me/notifications/count", &carol, None).await;
        assert_eq!(v, json!({ "unread": 0 }));

        // carol's agent key saves version 4: carol is still the actor, so she hears nothing,
        // and bob's unread row moves forward and shows the key name.
        edit(&w, &w.carol_key, 3, "four").await;
        let (_, v) = send(&w.app, "GET", "/api/me/notifications", &w.bob_key, None).await;
        let list = v["notifications"].as_array().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["version"], 4);
        assert_eq!(list[0]["via"], "Cursor Agent");
        assert_eq!(list[0]["id"], n["id"]);
        let (_, v) = send(&w.app, "GET", "/api/me/notifications/count", &carol, None).await;
        assert_eq!(v, json!({ "unread": 0 }));

        // Nobody can read or mark anyone else's notifications.
        let id = n["id"].as_i64().unwrap();
        let (s, v) = send(
            &w.app,
            "POST",
            "/api/me/notifications/read",
            &carol,
            Some(json!({ "ids": [id] })),
        )
        .await;
        assert_eq!((s, v), (StatusCode::OK, json!({ "count": 0 })));
        let (_, v) = send(&w.app, "GET", "/api/me/notifications", &carol, None).await;
        assert_eq!(v["notifications"], json!([]));
        let (_, v) = send(&w.app, "GET", "/api/me/notifications/count", &bob, None).await;
        assert_eq!(v, json!({ "unread": 1 }));
        // alice has her own row for the same page; her ids are hers alone.
        let (_, a) = send(&w.app, "GET", "/api/me/notifications", &alice, None).await;
        assert_eq!(a["notifications"].as_array().unwrap().len(), 1);
        assert_ne!(a["notifications"][0]["id"], n["id"]);

        // bob marks his own: 1 changed, then 0.
        for expect in [1, 0] {
            let (s, v) = send(
                &w.app,
                "POST",
                "/api/me/notifications/read",
                &bob,
                Some(json!({ "ids": [id] })),
            )
            .await;
            assert_eq!((s, v), (StatusCode::OK, json!({ "count": expect })));
        }
        let (_, v) = send(
            &w.app,
            "GET",
            "/api/me/notifications?unread_only=true",
            &bob,
            None,
        )
        .await;
        assert_eq!(v["notifications"], json!([]));
        let (_, v) = send(&w.app, "GET", "/api/me/notifications", &bob, None).await;
        assert!(v["notifications"][0]["read_at"].is_i64());

        // A save after reading makes a second row. Newest first, paged by cursor.
        edit(&w, &carol, 4, "five").await;
        let (_, v) = send(&w.app, "GET", "/api/me/notifications?limit=1", &bob, None).await;
        assert_eq!(v["notifications"][0]["version"], 5);
        let cursor = v["next_cursor"].as_str().unwrap().to_string();
        let (_, v) = send(
            &w.app,
            "GET",
            &format!("/api/me/notifications?limit=1&cursor={cursor}"),
            &bob,
            None,
        )
        .await;
        assert_eq!(v["notifications"][0]["version"], 4);
        assert_eq!(v["next_cursor"], Value::Null);

        // Bad input is 422, and mark-all counts what changed.
        for (path, body) in [
            ("/api/me/notifications?limit=0", None),
            ("/api/me/notifications?limit=101", None),
            ("/api/me/notifications?cursor=junk", None),
        ] {
            assert_eq!(
                send(&w.app, "GET", path, &bob, body).await.0,
                StatusCode::UNPROCESSABLE_ENTITY,
                "{path}"
            );
        }
        let (s, _) = send(
            &w.app,
            "POST",
            "/api/me/notifications/read",
            &bob,
            Some(json!({})),
        )
        .await;
        assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
        let (s, v) = send(
            &w.app,
            "POST",
            "/api/me/notifications/read",
            &bob,
            Some(json!({ "all": true })),
        )
        .await;
        assert_eq!((s, v), (StatusCode::OK, json!({ "count": 1 })));
    }

    #[tokio::test]
    async fn notifications_disappear_when_the_page_is_trashed_or_the_role_is_lost() {
        let w = world().await;
        let (alice, bob, carol) = (
            login(&w.app, "alice").await,
            login(&w.app, "bob").await,
            login(&w.app, "carol").await,
        );
        let watch = format!("/api/spaces/eng/pages/{}/watch", w.page_id);
        send(&w.app, "PUT", &watch, &bob, None).await;
        edit(&w, &carol, 1, "two").await;
        let count = |who: String| {
            let app = w.app.clone();
            async move {
                let (_, v) = send(&app, "GET", "/api/me/notifications/count", &who, None).await;
                let (_, l) = send(&app, "GET", "/api/me/notifications", &who, None).await;
                (
                    v["unread"].as_i64().unwrap(),
                    l["notifications"].as_array().unwrap().len(),
                )
            }
        };
        assert_eq!(count(bob.clone()).await, (1, 1));

        // Role removed: gone from both. Role back: the same row returns.
        let (s, _) = send(
            &w.app,
            "DELETE",
            "/api/spaces/eng/members/bob",
            &alice,
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(count(bob.clone()).await, (0, 0));
        let (s, _) = send(
            &w.app,
            "PUT",
            "/api/spaces/eng/members/bob",
            &alice,
            Some(json!({ "role": "viewer" })),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(count(bob.clone()).await, (1, 1));

        // Page trashed: gone.
        let (s, _) = send(
            &w.app,
            "DELETE",
            &format!("/api/spaces/eng/pages/{}", w.page_id),
            &alice,
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(count(bob.clone()).await, (0, 0));
        // Its watch drops out of "my watches" too.
        let (_, v) = send(&w.app, "GET", "/api/me/watches", &bob, None).await;
        assert_eq!(v, json!({ "pages": [] }));
    }

    #[tokio::test]
    async fn comment_and_reply_notifications_in_inbox_json() {
        let w = world().await;
        let (alice, bob, carol) = (
            login(&w.app, "alice").await,
            login(&w.app, "bob").await,
            login(&w.app, "carol").await,
        );
        let comments_url = format!("/api/spaces/eng/pages/{}/comments", w.page_id);

        // bob comments via his API key: alice (page creator, watching) gets kind "comment"
        // with comment_id, version null, via "Claude Code"; bob gets nothing.
        let (s, c1) = send(
            &w.app,
            "POST",
            &comments_url,
            &w.bob_key,
            Some(json!({ "markdown": "Looks good" })),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);
        let c1_id = c1["comment"]["id"].as_i64().unwrap();

        let (_, v) = send(&w.app, "GET", "/api/me/notifications", &alice, None).await;
        let list = v["notifications"].as_array().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["kind"], "comment");
        assert_eq!(list[0]["comment_id"], c1_id);
        assert_eq!(list[0]["version"], Value::Null);
        assert_eq!(list[0]["via"], "Claude Code");
        assert_eq!(list[0]["others_count"], 0);
        assert_eq!(list[0]["snippet"], "Looks good");
        assert_eq!(list[0]["actor"]["username"], "bob");
        let (_, v) = send(&w.app, "GET", "/api/me/notifications", &bob, None).await;
        assert_eq!(v["notifications"], json!([]));

        // carol replies to bob's comment: bob (watching & parent author) gets ONLY one "reply"
        // row, alice (watcher) gets a "comment" row, carol gets nothing.
        let (s, r1) = send(
            &w.app,
            "POST",
            &comments_url,
            &carol,
            Some(json!({ "markdown": "Thanks!", "parent_id": c1_id })),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);
        let r1_id = r1["comment"]["id"].as_i64().unwrap();

        let (_, v) = send(&w.app, "GET", "/api/me/notifications", &bob, None).await;
        let bob_list = v["notifications"].as_array().unwrap();
        assert_eq!(bob_list.len(), 1);
        assert_eq!(bob_list[0]["kind"], "reply");
        assert_eq!(bob_list[0]["comment_id"], r1_id);
        assert_eq!(bob_list[0]["version"], Value::Null);
        assert_eq!(bob_list[0]["via"], Value::Null);
        assert_eq!(bob_list[0]["actor"]["username"], "carol");

        let (_, v) = send(&w.app, "GET", "/api/me/notifications", &alice, None).await;
        let alice_list = v["notifications"].as_array().unwrap();
        assert_eq!(alice_list.len(), 2);
        assert_eq!(alice_list[0]["kind"], "comment");
        assert_eq!(alice_list[0]["comment_id"], r1_id);

        let (_, v) = send(&w.app, "GET", "/api/me/notifications", &carol, None).await;
        assert_eq!(v["notifications"], json!([]));
    }

    #[tokio::test]
    async fn page_and_comment_mentions_in_api_return_warnings_and_notify() {
        let w = world().await;
        let (alice, bob, carol) = (
            login(&w.app, "alice").await,
            login(&w.app, "bob").await,
            login(&w.app, "carol").await,
        );

        // Save page mentioning @bob (can see), @nobody (cannot see), @carol (actor), @ghost.
        let (s, saved) = send(
            &w.app,
            "PUT",
            &format!("/api/spaces/eng/pages/{}", w.page_id),
            &carol,
            Some(json!({
                "markdown": "Ask @Bob @nobody @carol @ghost",
                "base_version": 1
            })),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(saved["mentions_without_access"], json!(["nobody"]));
        let html = saved["page"]["html"].as_str().unwrap();
        assert!(html.contains("<span class=\"mention\" data-username=\"bob\">@bob</span>"));
        assert!(html.contains("<span class=\"mention\" data-username=\"nobody\">@nobody</span>"));
        assert!(!html.contains("data-username=\"ghost\""));

        let (_, bob_inbox) = send(&w.app, "GET", "/api/me/notifications", &bob, None).await;
        let list = bob_inbox["notifications"].as_array().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["kind"], "mention");
        assert_eq!(list[0]["version"], 2);
        assert_eq!(list[0]["comment_id"], Value::Null);
        assert_eq!(list[0]["others_count"], 0);
        assert_eq!(list[0]["snippet"], Value::Null);

        // Comment mentioning @alice (watcher) and @nobody.
        let (s, comment_res) = send(
            &w.app,
            "POST",
            &format!("/api/spaces/eng/pages/{}/comments", w.page_id),
            &w.bob_key,
            Some(json!({ "markdown": "Ping @alice and @nobody" })),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);
        assert_eq!(comment_res["mentions_without_access"], json!(["nobody"]));
        assert!(
            comment_res["comment"]["html"]
                .as_str()
                .unwrap()
                .contains("<span class=\"mention\" data-username=\"alice\">@alice</span>")
        );

        let (_, alice_inbox) = send(&w.app, "GET", "/api/me/notifications", &alice, None).await;
        let a_list = alice_inbox["notifications"].as_array().unwrap();
        assert_eq!(a_list[0]["kind"], "mention");
        assert_eq!(a_list[0]["via"], "Claude Code");
    }

    #[tokio::test]
    async fn space_people_route_shape_ordering_limit_and_permissions() {
        let w = world().await;
        let (bob, nobody) = (login(&w.app, "bob").await, login(&w.app, "nobody").await);

        // Unauthenticated is 401; no role is 404.
        assert_eq!(
            send(&w.app, "GET", "/api/spaces/eng/people", "", None)
                .await
                .0,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            send(&w.app, "GET", "/api/spaces/eng/people", &nobody, None)
                .await
                .0,
            StatusCode::NOT_FOUND
        );

        // Viewer (via session or Bearer) gets active users ordered with can_see=true first.
        let (s, body) = send(&w.app, "GET", "/api/spaces/eng/people", &bob, None).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(
            body,
            json!({
                "people": [
                    { "username": "alice", "display_name": "alice", "can_see": true },
                    { "username": "bob", "display_name": "bob", "can_see": true },
                    { "username": "carol", "display_name": "carol", "can_see": true },
                    { "username": "nobody", "display_name": "nobody", "can_see": false },
                ]
            })
        );

        let (s, q_body) = send(
            &w.app,
            "GET",
            "/api/spaces/eng/people?q=NO&limit=5",
            &w.bob_key,
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(
            q_body,
            json!({
                "people": [
                    { "username": "nobody", "display_name": "nobody", "can_see": false },
                ]
            })
        );

        let (s, lim_body) = send(&w.app, "GET", "/api/spaces/eng/people?limit=2", &bob, None).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(lim_body["people"].as_array().unwrap().len(), 2);
    }
}
