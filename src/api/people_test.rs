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

fn token_of(link: &Value) -> String {
    let url = link["url"].as_str().unwrap();
    url.strip_prefix("https://wiki.example.com/welcome/")
        .expect("the link is built on the base url")
        .to_string()
}

const GONE: &str = "This link has expired or was already used. Ask your admin for a new one.";

#[tokio::test]
async fn a_new_user_gets_a_link_and_chooses_a_password_once() {
    let (app, db) = app().await;
    let alice = login(&app, "alice").await;
    let bob = login(&app, "bob").await;

    // Only site admins create users, with or without a link.
    let body =
        json!({ "username": "dana", "display_name": "Dana Whitfield", "sign_in_link": true });
    let (s, _, _) = send(
        &app,
        req("POST", "/api/admin/users", Some(&bob), Some(body.clone())),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    let (s, made, _) = send(
        &app,
        req("POST", "/api/admin/users", Some(&alice), Some(body)),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    assert!(made.get("temporary_password").is_none());
    assert_eq!(made["user"]["must_change_password"], true);
    assert!(made["link"]["expires_at"].as_i64().unwrap() > now());
    let token = token_of(&made["link"]);
    let path = format!("/api/welcome/{token}");

    // Public: no session needed to see the name.
    let (s, peek, _) = send(&app, req("GET", &path, None, None)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        peek,
        json!({ "display_name": "Dana Whitfield", "username": "dana" })
    );

    // A cross-origin post is refused before the link is touched, and a short password is refused.
    let mut evil = req("POST", &path, None, Some(json!({ "new_password": PW })));
    evil.headers_mut()
        .insert(header::ORIGIN, "https://evil.example".parse().unwrap());
    evil.headers_mut()
        .insert("sec-fetch-site", "cross-site".parse().unwrap());
    let (s, _, _) = send(&app, evil).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _, _) = send(
        &app,
        req(
            "POST",
            &path,
            None,
            Some(json!({ "new_password": "short" })),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);

    // The right password signs her in, and the cookie is the normal session cookie.
    let chosen = "Dana chooses this one";
    let (s, done, cookie) = send(
        &app,
        req("POST", &path, None, Some(json!({ "new_password": chosen }))),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(done["user"]["username"], "dana");
    assert_eq!(done["user"]["must_change_password"], false);
    let cookie = cookie.expect("a session cookie");
    let (s, me, _) = send(&app, req("GET", "/api/me", Some(&cookie), None)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(me["user"]["username"], "dana");
    let (s, _, _) = send(
        &app,
        req(
            "POST",
            "/api/login",
            None,
            Some(json!({ "username": "dana", "password": chosen })),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    // Used: same answer as a link that never existed.
    for p in [path.clone(), "/api/welcome/not-a-real-token".to_string()] {
        let (s, body, _) = send(&app, req("GET", &p, None, None)).await;
        assert_eq!(
            (s, body["message"].as_str().unwrap()),
            (StatusCode::NOT_FOUND, GONE),
            "{p}"
        );
        let (s, body, c) = send(
            &app,
            req("POST", &p, None, Some(json!({ "new_password": chosen }))),
        )
        .await;
        assert_eq!(
            (s, body["code"].as_str().unwrap()),
            (StatusCode::NOT_FOUND, "link_invalid"),
            "{p}"
        );
        assert!(c.is_none());
    }

    // The audit log says who made it and that it was used, and never holds the token.
    let events = db.read(|tx| tx.audit_events(30)).await.unwrap();
    for action in ["user.signin_link_created", "user.signin_link_used"] {
        assert!(events.iter().any(|e| e.event.action == action), "{action}");
    }
    assert!(events.iter().all(|e| !e.event.detail.contains(&token)));
}

#[tokio::test]
async fn an_admin_makes_a_link_for_someone_who_forgot_and_the_older_one_stops() {
    let (app, db) = app().await;
    let alice = login(&app, "alice").await;
    let bob = login(&app, "bob").await;
    let url = "/api/admin/users/bob/sign-in-link";

    let (s, _, _) = send(&app, req("POST", url, None, None)).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _, _) = send(&app, req("POST", url, Some(&bob), None)).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _, _) = send(
        &app,
        req(
            "POST",
            "/api/admin/users/nobody/sign-in-link",
            Some(&alice),
            None,
        ),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    let (s, first, _) = send(&app, req("POST", url, Some(&alice), None)).await;
    assert_eq!(s, StatusCode::OK);
    let (_, second, _) = send(&app, req("POST", url, Some(&alice), None)).await;
    let (old, new) = (token_of(&first["link"]), token_of(&second["link"]));
    assert_ne!(old, new);
    let (s, _, _) = send(&app, req("GET", &format!("/api/welcome/{old}"), None, None)).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, peek, _) = send(&app, req("GET", &format!("/api/welcome/{new}"), None, None)).await;
    assert_eq!(
        (s, peek["display_name"].as_str().unwrap()),
        (StatusCode::OK, "Bob Member")
    );

    // Using it ends bob's other sessions (his old cookie) and the old password stops working.
    let (s, _, _) = send(
        &app,
        req(
            "POST",
            &format!("/api/welcome/{new}"),
            None,
            Some(json!({ "new_password": "bob picks a new one" })),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (s, _, _) = send(&app, req("GET", "/api/me", Some(&bob), None)).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _, _) = send(
        &app,
        req(
            "POST",
            "/api/login",
            None,
            Some(json!({ "username": "bob", "password": PW })),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    // A deactivated person gets no link, and an unused one stops working at once.
    let (_, third, _) = send(&app, req("POST", url, Some(&alice), None)).await;
    let t = token_of(&third["link"]);
    db.write(|tx| {
        let id = tx.user_by_name("bob")?.unwrap().id;
        tx.set_deactivated(id, Some(now()))
    })
    .await
    .unwrap();
    let (s, _, _) = send(&app, req("GET", &format!("/api/welcome/{t}"), None, None)).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _, _) = send(
        &app,
        req(
            "POST",
            &format!("/api/welcome/{t}"),
            None,
            Some(json!({ "new_password": "bob picks again!" })),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, body, _) = send(&app, req("POST", url, Some(&alice), None)).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body["message"].as_str().unwrap().contains("back on"));
}
