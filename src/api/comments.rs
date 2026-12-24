//! Page comments. Thin: parse, call `domain::comments`, serialise.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::{AuthUser, ClientIp};
use super::{AppState, error_response, now};
use crate::domain::comments::{self, CommentAnchor, CommentThread, CommentView};
use crate::domain::{CommentId, Error, PageId};

fn comment_json(c: &CommentView) -> Value {
    json!({
        "id": c.id.0,
        "parent_id": c.parent_id.map(|p| p.0),
        "author": c.author.as_ref().map(|a| json!({
            "id": a.id.0,
            "username": a.username,
            "display_name": a.display_name,
        })),
        "via": c.via,
        "html": c.html,
        "markdown": c.markdown,
        "created_at": c.created_at,
        "edited_at": c.edited_at,
        "deleted": c.deleted,
        "anchor": c.anchor,
        "resolved_at": c.resolved_at,
    })
}

fn thread_json(t: &CommentThread) -> Value {
    let mut v = comment_json(&t.comment);
    v["replies"] = json!(t.replies.iter().map(comment_json).collect::<Vec<_>>());
    v
}

pub async fn list(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, id)): Path<(String, String)>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .read(move |tx| comments::list_comments(tx, &user, &key, PageId(id)))
        .await
    {
        Ok(threads) => Json(json!({
            "comments": threads.iter().map(thread_json).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct CreateBody {
    #[serde(default)]
    markdown: String,
    #[serde(default)]
    parent_id: Option<i64>,
    /// A new comment on selected text: {quote, prefix, suffix}.
    #[serde(default)]
    anchor: Option<CommentAnchor>,
}

pub async fn create(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
    Json(body): Json<CreateBody>,
) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return error_response(Error::NotFound);
    };
    let made = st
        .db
        .write(move |tx| {
            comments::create_comment_on(
                tx,
                &user,
                &key,
                PageId(id),
                body.parent_id.map(CommentId),
                &body.markdown,
                body.anchor,
                &client,
                now(),
            )
        })
        .await;
    match made {
        Ok(c) => (
            StatusCode::CREATED,
            Json(json!({
                "comment": comment_json(&c),
                "mentions_without_access": c.mentions_without_access,
                "unknown_mentions": c.unknown_mentions,
            })),
        )
            .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct ResolveBody {
    #[serde(default)]
    resolved: bool,
}

pub async fn resolve(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id, cid)): Path<(String, String, String)>,
    Json(body): Json<ResolveBody>,
) -> Response {
    let (Ok(id), Ok(cid)) = (id.parse::<i64>(), cid.parse::<i64>()) else {
        return error_response(Error::NotFound);
    };
    let done = st
        .db
        .write(move |tx| {
            comments::resolve_comment(
                tx,
                &user,
                &key,
                PageId(id),
                CommentId(cid),
                body.resolved,
                &client,
                now(),
            )
        })
        .await;
    match done {
        Ok(c) => Json(json!({ "comment": comment_json(&c) })).into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct EditBody {
    #[serde(default)]
    markdown: String,
}

pub async fn edit(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id, cid)): Path<(String, String, String)>,
    Json(body): Json<EditBody>,
) -> Response {
    let (Ok(id), Ok(cid)) = (id.parse::<i64>(), cid.parse::<i64>()) else {
        return error_response(Error::NotFound);
    };
    let edited = st
        .db
        .write(move |tx| {
            comments::edit_comment(
                tx,
                &user,
                &key,
                PageId(id),
                CommentId(cid),
                &body.markdown,
                &client,
                now(),
            )
        })
        .await;
    match edited {
        Ok(c) => Json(json!({ "comment": comment_json(&c) })).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn delete(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id, cid)): Path<(String, String, String)>,
) -> Response {
    let (Ok(id), Ok(cid)) = (id.parse::<i64>(), cid.parse::<i64>()) else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .write(move |tx| {
            comments::delete_comment(tx, &user, &key, PageId(id), CommentId(cid), &client, now())
        })
        .await
    {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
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

    async fn json_body(res: axum::response::Response) -> Value {
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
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

    fn req(method: &str, path: &str, auth: &str, body: Option<Value>) -> Request<Body> {
        let mut b = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, "wiki.example.com")
            .header(header::CONTENT_TYPE, "application/json");
        b = if !auth.is_empty() && !auth.contains('=') {
            b.header(header::AUTHORIZATION, format!("Bearer {auth}"))
        } else {
            b.header(header::COOKIE, auth)
                .header("sec-fetch-site", "same-origin")
        };
        let mut r = b
            .body(body.map_or_else(Body::empty, |v| Body::from(v.to_string())))
            .unwrap();
        r.extensions_mut().insert(axum::extract::ConnectInfo(
            PEER.parse::<std::net::SocketAddr>().unwrap(),
        ));
        r
    }

    #[tokio::test]
    async fn comments_api_crud_threading_validation_and_permissions() {
        let db = Db::open_in_memory().unwrap();
        let (page_id, bob_key) = db
            .write(|tx| {
                let alice_id = create_user(tx, "alice", "Alice", PW, true, 1)?;
                let bob_id = create_user(tx, "bob", "Bob", PW, false, 1)?;
                let carol_id = create_user(tx, "carol", "Carol", PW, false, 1)?;
                create_user(tx, "nobody", "Nobody", PW, false, 1)?;
                let alice = tx.user(alice_id)?.unwrap();
                let bob = tx.user(bob_id)?.unwrap();
                let c = Client::web(None);
                create_space(tx, &alice, "eng", "Engineering", &c, 1)?;
                set_member_role(tx, &alice, "eng", "bob", Role::Viewer, &c, 2)?;
                set_member_role(tx, &alice, "eng", "carol", Role::Editor, &c, 2)?;
                let _ = carol_id;
                let page = create_page(tx, &alice, "eng", None, "Runbook", "steps", "", &c, 3)?;
                let (_, secret) = create_token(tx, &bob, "Claude Code", &c, 4)?;
                Ok((page.page.id.0, secret))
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
        let alice = login(&app, "alice").await;
        let bob = login(&app, "bob").await;
        let carol = login(&app, "carol").await;
        let nobody = login(&app, "nobody").await;
        let base = format!("/api/spaces/eng/pages/{page_id}/comments");

        // Unauthenticated is 401; no role is 404 even on empty body.
        assert_eq!(
            app.clone()
                .oneshot(Request::get(&base).body(Body::empty()).unwrap())
                .await
                .unwrap()
                .status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            app.clone()
                .oneshot(req("POST", &base, &nobody, Some(json!({ "markdown": "" }))))
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );

        // Empty markdown is 400 with a clear message; > 64 KB is 413.
        let empty = app
            .clone()
            .oneshot(req("POST", &base, &bob, Some(json!({ "markdown": "   " }))))
            .await
            .unwrap();
        assert_eq!(empty.status(), StatusCode::BAD_REQUEST);
        let empty_json = json_body(empty).await;
        assert!(!empty_json["message"].as_str().unwrap().is_empty());

        let too_big = "x".repeat(64 * 1024 + 1);
        let big_res = app
            .clone()
            .oneshot(req(
                "POST",
                &base,
                &bob,
                Some(json!({ "markdown": too_big })),
            ))
            .await
            .unwrap();
        assert_eq!(big_res.status(), StatusCode::PAYLOAD_TOO_LARGE);

        // Viewer creates comment via Bearer key; via and rendered wiki link are returned.
        let c1_res = app
            .clone()
            .oneshot(req(
                "POST",
                &base,
                &bob_key,
                Some(json!({ "markdown": "Check [[Runbook]]" })),
            ))
            .await
            .unwrap();
        assert_eq!(c1_res.status(), StatusCode::CREATED);
        let c1 = json_body(c1_res).await["comment"].clone();
        let c1_id = c1["id"].as_i64().unwrap();
        assert_eq!(c1["via"], "Claude Code");
        assert_eq!(c1["author"]["username"], "bob");
        assert_eq!(c1["author"]["display_name"], "Bob");
        assert_eq!(c1["deleted"], false);
        assert!(c1["edited_at"].is_null());
        assert!(
            c1["html"]
                .as_str()
                .unwrap()
                .contains(&format!("/s/eng/p/{page_id}-runbook"))
        );

        // Carol replies to c1; replying to a reply is 422.
        let r1_res = app
            .clone()
            .oneshot(req(
                "POST",
                &base,
                &carol,
                Some(json!({ "markdown": "Reply", "parent_id": c1_id })),
            ))
            .await
            .unwrap();
        assert_eq!(r1_res.status(), StatusCode::CREATED);
        let r1_id = json_body(r1_res).await["comment"]["id"].as_i64().unwrap();

        let nested = app
            .clone()
            .oneshot(req(
                "POST",
                &base,
                &bob,
                Some(json!({ "markdown": "Too deep", "parent_id": r1_id })),
            ))
            .await
            .unwrap();
        assert_eq!(nested.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // Author edits; non-author gets 403.
        assert_eq!(
            app.clone()
                .oneshot(req(
                    "PATCH",
                    &format!("{base}/{c1_id}"),
                    &alice,
                    Some(json!({ "markdown": "nope" }))
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        let patch_res = app
            .clone()
            .oneshot(req(
                "PATCH",
                &format!("{base}/{c1_id}"),
                &bob,
                Some(json!({ "markdown": "Updated" })),
            ))
            .await
            .unwrap();
        assert_eq!(patch_res.status(), StatusCode::OK);
        let patched = json_body(patch_res).await["comment"].clone();
        assert!(patched["edited_at"].is_i64());
        assert_eq!(patched["markdown"], "Updated\n");

        // Editor cannot delete Bob's comment (403); space admin deletes c1 (200); Bob deletes own? (already deleted -> 404).
        assert_eq!(
            app.clone()
                .oneshot(req("DELETE", &format!("{base}/{c1_id}"), &carol, None))
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            app.clone()
                .oneshot(req("DELETE", &format!("{base}/{c1_id}"), &alice, None))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );

        // GET returns threaded list: deleted c1 placeholder with live reply r1.
        let list_res = app
            .clone()
            .oneshot(req("GET", &base, &bob, None))
            .await
            .unwrap();
        assert_eq!(list_res.status(), StatusCode::OK);
        let comments = json_body(list_res).await["comments"].clone();
        let arr = comments.as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["id"], c1_id);
        assert_eq!(arr[0]["deleted"], true);
        assert!(arr[0]["author"].is_null());
        assert!(arr[0]["markdown"].is_null());
        assert!(arr[0]["html"].is_null());
        assert_eq!(arr[0]["replies"].as_array().unwrap().len(), 1);
        assert_eq!(arr[0]["replies"][0]["id"], r1_id);

        // Carol (author, editor role) deletes her own reply r1 -> whole thread disappears.
        assert_eq!(
            app.clone()
                .oneshot(req("DELETE", &format!("{base}/{r1_id}"), &carol, None))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        let empty_list = json_body(
            app.clone()
                .oneshot(req("GET", &base, &bob, None))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(empty_list["comments"], json!([]));
    }
}
