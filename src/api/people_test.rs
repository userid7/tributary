//! The people search and sign-in link routes, end to end through the router.

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use super::*;

const PW: &str = "correct horse battery";
const PEER: &str = "198.51.100.7:5555";

async fn app() -> (Router, Db) {
    let db = Db::open_in_memory().unwrap();
    db.write(|tx| {
        crate::domain::auth::create_user(tx, "alice", "Alice Admin", PW, true, 1)?;
        crate::domain::auth::create_user(tx, "bob", "Bob Member", PW, false, 1)?;
        crate::domain::auth::create_user(tx, "carol", "Carol Mallory", PW, false, 1)?;
        Ok(())
    })
    .await
    .unwrap();
    let cfg = ApiConfig {
        base_url: "https://wiki.example.com".into(),
        trust_proxy: false,
    };
    (router(db.clone(), cfg).unwrap(), db)
}

fn req(method: &str, path: &str, cookie: Option<&str>, body: Option<Value>) -> Request<Body> {
    let mut b = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, "wiki.example.com")
        .header(header::CONTENT_TYPE, "application/json")
        .header("sec-fetch-site", "same-origin");
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    let mut r = b
        .body(body.map_or_else(Body::empty, |v| Body::from(v.to_string())))
        .unwrap();
    r.extensions_mut().insert(axum::extract::ConnectInfo(
        PEER.parse::<std::net::SocketAddr>().unwrap(),
    ));
    r
}

async fn send(app: &Router, r: Request<Body>) -> (StatusCode, Value, Option<String>) {
    let res = app.clone().oneshot(r).await.unwrap();
    let status = res.status();
    let cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .map(|v| v.to_str().unwrap().split(';').next().unwrap().to_string());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, body, cookie)
}

async fn login(app: &Router, user: &str) -> String {
    let body = json!({ "username": user, "password": PW });
    let (s, _, cookie) = send(app, req("POST", "/api/login", None, Some(body))).await;
    assert_eq!(s, StatusCode::OK);
    cookie.unwrap()
}

#[tokio::test]
async fn people_search_serves_any_user_matches_anywhere_and_clamps_the_limit() {
    let (app, db) = app().await;
    let bob = login(&app, "bob").await;

    let (s, _, _) = send(&app, req("GET", "/api/people?q=a", None, None)).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    let (s, body, _) = send(&app, req("GET", "/api/people?q=ALI", Some(&bob), None)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        body,
        json!({ "people": [{ "username": "alice", "display_name": "Alice Admin" }] })
    );
    // Contains, on the display name.
    let (_, body, _) = send(&app, req("GET", "/api/people?q=mallory", Some(&bob), None)).await;
    assert_eq!(body["people"][0]["username"], "carol");

    // Default limit 10, bounds 1..=25, and the answer never carries more than the two fields.
    db.write(|tx| {
        for i in 0..30 {
            crate::domain::auth::create_user(tx, &format!("user-{i:02}"), "U", PW, false, 1)?;
        }
        Ok(())
    })
    .await
    .unwrap();
    for (path, n) in [
        ("/api/people", 10),
        ("/api/people?q=user&limit=500", 25),
        ("/api/people?q=user&limit=0", 1),
        ("/api/people?q=user&limit=3", 3),
    ] {
        let (_, body, _) = send(&app, req("GET", path, Some(&bob), None)).await;
        assert_eq!(body["people"].as_array().unwrap().len(), n, "{path}");
    }
    let (_, body, _) = send(&app, req("GET", "/api/people?q=bob", Some(&bob), None)).await;
    assert_eq!(body["people"][0].as_object().unwrap().len(), 2);

    // A deactivated person drops out.
    let alice = login(&app, "alice").await;
    let (s, _, _) = send(
        &app,
        req(
            "POST",
            "/api/admin/users/carol/deactivate",
            Some(&alice),
            None,
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (_, body, _) = send(&app, req("GET", "/api/people?q=carol", Some(&bob), None)).await;
    assert!(body["people"].as_array().unwrap().is_empty());
}
