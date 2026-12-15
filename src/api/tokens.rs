//! My API keys. Thin: parse, call `domain::tokens`, serialise. Cookie sessions only.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::{ClientIp, SessionUser};
use super::{AppState, error_response, now};
use crate::domain::tokens;
use crate::store::ApiToken;

fn token_json(t: &ApiToken) -> Value {
    json!({
        "id": t.id,
        "name": t.name,
        "created_at": t.created_at,
        "last_used_at": t.last_used_at,
        "client_last_seen": t.client_last_seen,
    })
}

pub async fn list(State(st): State<AppState>, SessionUser(user): SessionUser) -> Response {
    match st.db.read(move |tx| tokens::list_tokens(tx, &user)).await {
        Ok(list) => Json(json!({ "tokens": list.iter().map(token_json).collect::<Vec<_>>() }))
            .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct CreateBody {
    name: String,
}

pub async fn create(
    State(st): State<AppState>,
    ClientIp(client): ClientIp,
    SessionUser(user): SessionUser,
    Json(body): Json<CreateBody>,
) -> Response {
    match st
        .db
        .write(move |tx| tokens::create_token(tx, &user, &body.name, &client, now()))
        .await
    {
        Ok((token, secret)) => (
            StatusCode::CREATED,
            Json(json!({ "token": token_json(&token), "secret": secret })),
        )
            .into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn revoke(
    State(st): State<AppState>,
    ClientIp(client): ClientIp,
    SessionUser(user): SessionUser,
    Path(id): Path<i64>,
) -> Response {
    match st
        .db
        .write(move |tx| tokens::revoke_token(tx, &user, id, &client, now()))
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
    use crate::domain::spaces::create_space;
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";
    const PEER: &str = "198.51.100.7:5555";

    /// `auth` is a cookie pair or a Bearer secret. A key call is built like curl: no
    /// `Sec-Fetch-Site`, no `Origin`. A cookie call is built like the browser.
    async fn call(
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
        b = match auth {
            "" => b,
            a if !a.contains('=') => b.header(header::AUTHORIZATION, format!("Bearer {a}")),
            a => b
                .header(header::COOKIE, a)
                .header("sec-fetch-site", "same-origin"),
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
        let c = res
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap();
        c.split(';').next().unwrap().to_string()
    }

    async fn setup() -> (Router, Db) {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            let alice = create_user(tx, "alice", "Alice", PW, true, 1)?;
            create_user(tx, "bob", "Bob", PW, false, 1)?;
            let a = tx.user(alice)?.unwrap();
            create_space(tx, &a, "eng", "Engineering", &Client::web(None), 1)?;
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

    async fn make_key(app: &Router, cookie: &str, name: &str) -> (i64, String) {
        let (s, v) = call(
            app,
            "POST",
            "/api/me/tokens",
            cookie,
            Some(json!({ "name": name })),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);
        (
            v["token"]["id"].as_i64().unwrap(),
            v["secret"].as_str().unwrap().into(),
        )
    }

    #[tokio::test]
    async fn create_shows_the_secret_once_list_and_revoke_follow_the_rules() {
        let (app, _) = setup().await;
        let (alice, bob) = (login(&app, "alice").await, login(&app, "bob").await);

        let (s, v) = call(
            &app,
            "POST",
            "/api/me/tokens",
            &alice,
            Some(json!({ "name": " Claude Code " })),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);
        assert_eq!(v["token"]["name"], "Claude Code");
        assert_eq!(v["token"]["last_used_at"], Value::Null);
        assert_eq!(v["token"]["client_last_seen"], Value::Null);
        let secret = v["secret"].as_str().unwrap().to_string();
        assert!(secret.starts_with("trib_") && secret.len() == 69);
        let id = v["token"]["id"].as_i64().unwrap();

        // The list never carries the secret; names are unique ignoring case; empty is 422.
        let (s, v) = call(&app, "GET", "/api/me/tokens", &alice, None).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(v["tokens"].as_array().unwrap().len(), 1);
        assert!(!v.to_string().contains(&secret));
        for name in ["claude code", "  "] {
            let (s, v) = call(
                &app,
                "POST",
                "/api/me/tokens",
                &alice,
                Some(json!({ "name": name })),
            )
            .await;
            assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
            assert!(v["message"].as_str().is_some());
        }

        // Bob sees nothing of Alice's, and cannot revoke her key.
        let (_, v) = call(&app, "GET", "/api/me/tokens", &bob, None).await;
        assert_eq!(v["tokens"].as_array().unwrap().len(), 0);
        let (s, _) = call(&app, "DELETE", &format!("/api/me/tokens/{id}"), &bob, None).await;
        assert_eq!(s, StatusCode::NOT_FOUND);

        let (s, _) = call(
            &app,
            "DELETE",
            &format!("/api/me/tokens/{id}"),
            &alice,
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let (_, v) = call(&app, "GET", "/api/me/tokens", &alice, None).await;
        assert_eq!(v["tokens"].as_array().unwrap().len(), 0);
        let (s, _) = call(
            &app,
            "DELETE",
            &format!("/api/me/tokens/{id}"),
            &alice,
            None,
        )
        .await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        let (s, _) = call(&app, "GET", "/api/me/tokens", "", None).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn a_key_acts_as_its_owner_with_the_key_name_as_via_until_revoked_or_deactivated() {
        let (app, db) = setup().await;
        let (alice, bob) = (login(&app, "alice").await, login(&app, "bob").await);
        let (id, secret) = make_key(&app, &alice, "Claude Code").await;
        let (_, bob_secret) = make_key(&app, &bob, "Bobs agent").await;

        let (s, v) = call(&app, "GET", "/api/me", &secret, None).await;
        assert_eq!(
            (s, v["user"]["username"].as_str()),
            (StatusCode::OK, Some("alice"))
        );

        // Saved with the key: the page, its versions and the audit event say "via Claude Code".
        let (s, v) = call(
            &app,
            "POST",
            "/api/spaces/eng/pages",
            &secret,
            Some(json!({ "title": "Deploy", "markdown": "one" })),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);
        assert_eq!(v["page"]["updated_via"], "Claude Code");
        let pid = v["page"]["id"].as_i64().unwrap();
        let (s, v) = call(
            &app,
            "PUT",
            &format!("/api/spaces/eng/pages/{pid}"),
            &secret,
            Some(json!({ "markdown": "two", "base_version": 1 })),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let (_, v2) = call(
            &app,
            "GET",
            &format!("/api/spaces/eng/pages/{pid}/versions"),
            &alice,
            None,
        )
        .await;
        assert!(
            v2["versions"]
                .as_array()
                .unwrap()
                .iter()
                .all(|x| x["via"] == "Claude Code"),
            "{v2}"
        );
        let (_, edit) = call(
            &app,
            "PUT",
            &format!("/api/spaces/eng/pages/{pid}"),
            &alice,
            Some(json!({ "markdown": "three", "base_version": 2 })),
        )
        .await;
        assert_eq!(
            edit["page"]["updated_via"],
            Value::Null,
            "the browser stays unlabelled: {v}"
        );
        let events = db.read(|tx| tx.audit_events(50)).await.unwrap();
        let vias: Vec<_> = events
            .iter()
            .filter(|e| e.event.action.starts_with("page."))
            .map(|e| e.event.actor_via.clone().unwrap())
            .collect();
        assert!(
            vias.iter().filter(|v| *v == "Claude Code").count() == 2,
            "{vias:?}"
        );

        // Exactly the owner's permissions: Bob has no role in eng, so his key sees nothing.
        let (s, _) = call(&app, "GET", "/api/spaces/eng", &bob_secret, None).await;
        assert_eq!(s, StatusCode::NOT_FOUND);

        // last_used_at shows in the list.
        let (_, v) = call(&app, "GET", "/api/me/tokens", &alice, None).await;
        assert!(v["tokens"][0]["last_used_at"].as_i64().is_some());

        // A key cannot make or revoke keys.
        let (s, _) = call(
            &app,
            "POST",
            "/api/me/tokens",
            &secret,
            Some(json!({ "name": "More" })),
        )
        .await;
        assert_eq!(s, StatusCode::FORBIDDEN);
        let (s, _) = call(
            &app,
            "DELETE",
            &format!("/api/me/tokens/{id}"),
            &secret,
            None,
        )
        .await;
        assert_eq!(s, StatusCode::FORBIDDEN);

        // Junk keys, a revoked key and a deactivated owner are 401 on the next request.
        for bad in ["trib_nope", &format!("trib_{}", "0".repeat(64))] {
            assert_eq!(
                call(&app, "GET", "/api/me", bad, None).await.0,
                StatusCode::UNAUTHORIZED
            );
        }
        let bob_id = db
            .read(|tx| Ok(tx.user_by_name("bob")?.unwrap().id))
            .await
            .unwrap();
        db.write(move |tx| tx.set_deactivated(bob_id, Some(5)))
            .await
            .unwrap();
        assert_eq!(
            call(&app, "GET", "/api/me", &bob_secret, None).await.0,
            StatusCode::UNAUTHORIZED
        );
        call(
            &app,
            "DELETE",
            &format!("/api/me/tokens/{id}"),
            &alice,
            None,
        )
        .await;
        assert_eq!(
            call(&app, "GET", "/api/me", &secret, None).await.0,
            StatusCode::UNAUTHORIZED
        );
    }
}
