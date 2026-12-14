mod auth;
mod spaces;

pub use auth::now;

use std::sync::Arc;

use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde_json::json;
use tokio::sync::Semaphore;
use tower_http::csrf::{ConfigError, CsrfLayer};
use tower_http::set_header::SetResponseHeaderLayer;

use crate::assets;
use crate::domain::Error;
use crate::store::sqlite::Db;

#[derive(Debug, Clone)]
pub struct ApiConfig {
    /// Trusted for the CSRF Origin check, so a proxy that rewrites `Host` still works.
    pub base_url: String,
    /// `TRIB_TRUST_PROXY=1`: the client IP is the first `X-Forwarded-For` hop.
    pub trust_proxy: bool,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            base_url: "http://127.0.0.1:8080".into(),
            trust_proxy: false,
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub trust_proxy: bool,
    /// One password hash at a time (SPEC section 5, Passwords).
    pub hash_gate: Arc<Semaphore>,
}

pub fn error_response(err: Error) -> Response {
    match err {
        Error::Unauthenticated => (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "code": "unauthenticated", "message": "log in to continue" })),
        )
            .into_response(),
        Error::PasswordChangeRequired => (
            StatusCode::FORBIDDEN,
            Json(json!({
                "code": "password_change_required",
                "message": "choose a new password to continue",
            })),
        )
            .into_response(),
        Error::NotFound | Error::Forbidden => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": "not_found", "message": "not found" })),
        )
            .into_response(),
        Error::RoleTooLow => (
            StatusCode::FORBIDDEN,
            Json(json!({
                "code": "forbidden",
                "message": "Your role in this space does not allow that.",
            })),
        )
            .into_response(),
        Error::Conflict { current } => (
            StatusCode::CONFLICT,
            Json(json!({ "code": "conflict", "message": "conflict", "current": current })),
        )
            .into_response(),
        Error::Invalid(message) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "code": "invalid", "message": message })),
        )
            .into_response(),
        Error::Storage(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "storage", "message": "internal server error" })),
        )
            .into_response(),
    }
}

async fn health() -> impl IntoResponse {
    Json(json!({ "ok": true }))
}

async fn api_not_found() -> Response {
    error_response(Error::NotFound)
}

const SECURITY_HEADERS: [(header::HeaderName, &str); 3] = [
    (
        header::CONTENT_SECURITY_POLICY,
        "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
    ),
    (header::REFERRER_POLICY, "same-origin"),
    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
];

pub fn router(db: Db, cfg: ApiConfig) -> Result<Router, ConfigError> {
    let csrf = CsrfLayer::new().add_trusted_origin(cfg.base_url.trim_end_matches('/'))?;
    let state = AppState {
        db,
        trust_proxy: cfg.trust_proxy,
        hash_gate: Arc::new(Semaphore::new(1)),
    };
    let api = Router::new()
        .route("/health", get(health))
        .route("/login", post(auth::login))
        .route("/logout", post(auth::logout))
        .route("/me", get(auth::me).patch(auth::update_profile))
        .route("/me/password", post(auth::change_password))
        .route("/spaces", get(spaces::list).post(spaces::create))
        .route("/spaces/{key}", get(spaces::get).patch(spaces::update))
        .route("/spaces/{key}/members", get(spaces::members))
        .route(
            "/spaces/{key}/members/{username}",
            put(spaces::set_member).delete(spaces::remove_member),
        )
        .fallback(api_not_found)
        .layer(csrf)
        .with_state(state);

    let app = Router::new().nest("/api", api).fallback(assets::serve);
    Ok(SECURITY_HEADERS.into_iter().fold(app, |r, (name, value)| {
        r.layer(SetResponseHeaderLayer::overriding(
            name,
            HeaderValue::from_static(value),
        ))
    }))
}

#[cfg(test)]
mod permissions_test;

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use http_body_util::BodyExt;
    use serde_json::Value;
    use tower::ServiceExt;

    use super::*;

    async fn json_body(res: Response) -> Value {
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn health_returns_200_ok() {
        let db = Db::open_in_memory().unwrap();
        let app = router(db, ApiConfig::default()).unwrap();

        let res = app
            .oneshot(Request::get("/api/health").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(json_body(res).await, serde_json::json!({ "ok": true }));
    }

    #[tokio::test]
    async fn unknown_api_path_returns_404_json_error() {
        let db = Db::open_in_memory().unwrap();
        let app = router(db, ApiConfig::default()).unwrap();

        for path in ["/api/does-not-exist", "/api"] {
            let res = app
                .clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();

            assert_eq!(res.status(), StatusCode::NOT_FOUND, "path: {path}");
            let body = json_body(res).await;
            assert_eq!(body["code"], "not_found", "path: {path}");
            assert!(body["message"].is_string(), "path: {path}");
        }
    }

    #[tokio::test]
    async fn client_route_returns_index_html_fallback() {
        let db = Db::open_in_memory().unwrap();
        let app = router(db, ApiConfig::default()).unwrap();
        let expected = include_str!("../../web/dist/index.html");

        for path in ["/some/client/route", "/", "/index.html"] {
            let res = app
                .clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();

            assert_eq!(res.status(), StatusCode::OK, "path: {path}");
            let ct = res
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            assert!(ct.starts_with("text/html"), "unexpected content-type: {ct}");
            let body = res.into_body().collect().await.unwrap().to_bytes();
            assert_eq!(std::str::from_utf8(&body).unwrap(), expected);
        }
    }

    fn assert_security_headers(res: &Response, label: &str) {
        let headers = res.headers();
        assert_eq!(
            headers
                .get(header::CONTENT_SECURITY_POLICY)
                .and_then(|v| v.to_str().ok()),
            Some(
                "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
            ),
            "CSP mismatch on {label}"
        );
        assert_eq!(
            headers
                .get(header::REFERRER_POLICY)
                .and_then(|v| v.to_str().ok()),
            Some("same-origin"),
            "Referrer-Policy mismatch on {label}"
        );
        assert_eq!(
            headers
                .get(header::X_CONTENT_TYPE_OPTIONS)
                .and_then(|v| v.to_str().ok()),
            Some("nosniff"),
            "X-Content-Type-Options mismatch on {label}"
        );
    }

    fn embedded_script_asset_path() -> String {
        let html = include_str!("../../web/dist/index.html");
        let marker = "src=\"/assets/";
        let start = html.find(marker).expect("script asset in index.html") + "src=\"".len();
        let rest = &html[start..];
        let end = rest.find('"').expect("closing quote on asset src");
        rest[..end].to_string()
    }

    #[tokio::test]
    async fn every_response_carries_security_headers() {
        let db = Db::open_in_memory().unwrap();
        let app = router(db, ApiConfig::default()).unwrap();
        let asset_path = embedded_script_asset_path();

        let health_res = app
            .clone()
            .oneshot(Request::get("/api/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(health_res.status(), StatusCode::OK);
        assert_security_headers(&health_res, "GET /api/health");

        let not_found_res = app
            .clone()
            .oneshot(
                Request::get("/api/does-not-exist")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(not_found_res.status(), StatusCode::NOT_FOUND);
        assert_security_headers(&not_found_res, "GET /api/does-not-exist");

        let csrf_res = app
            .clone()
            .oneshot(
                Request::post("/api/login")
                    .header(header::HOST, "127.0.0.1:8080")
                    .header(header::ORIGIN, "https://evil.example")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(csrf_res.status(), StatusCode::FORBIDDEN);
        assert_security_headers(&csrf_res, "POST /api/login csrf 403");

        let spa_res = app
            .clone()
            .oneshot(Request::get("/login").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(spa_res.status(), StatusCode::OK);
        assert_security_headers(&spa_res, "GET /login");

        let asset_res = app
            .clone()
            .oneshot(Request::get(&asset_path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(asset_res.status(), StatusCode::OK);
        let asset_ct = asset_res
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        assert!(
            !asset_ct.starts_with("text/html"),
            "expected static asset, got {asset_ct}"
        );
        assert_security_headers(&asset_res, &format!("GET {asset_path}"));
    }

    #[tokio::test]
    async fn error_response_maps_unauthenticated_to_401() {
        let res = error_response(Error::Unauthenticated);
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(json_body(res).await["code"], "unauthenticated");
    }

    // ---- auth flow ----

    const PW: &str = "correct horse battery";
    const PEER: &str = "198.51.100.7:5555";

    async fn app_with_alice(trust_proxy: bool) -> (Router, Db) {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| crate::domain::auth::create_user(tx, "alice", "Alice", PW, true, 1))
            .await
            .unwrap();
        let cfg = ApiConfig {
            base_url: "https://wiki.example.com".into(),
            trust_proxy,
        };
        (router(db.clone(), cfg).unwrap(), db)
    }

    fn post(path: &str) -> axum::http::request::Builder {
        Request::post(path)
            .header(header::HOST, "wiki.example.com")
            .header(header::CONTENT_TYPE, "application/json")
    }

    fn login_req(user: &str, pw: &str) -> Request<Body> {
        let body = serde_json::json!({ "username": user, "password": pw });
        let mut req = post("/api/login")
            .header("sec-fetch-site", "same-origin")
            .body(Body::from(body.to_string()))
            .unwrap();
        let peer: std::net::SocketAddr = PEER.parse().unwrap();
        req.extensions_mut()
            .insert(axum::extract::ConnectInfo(peer));
        req
    }

    fn cookie_pair(res: &Response) -> String {
        let v = res
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap();
        v.split(';').next().unwrap().to_string()
    }

    #[tokio::test]
    async fn login_sets_a_30_day_hardened_cookie_and_me_works_until_logout() {
        let (app, db) = app_with_alice(false).await;

        let res = app.clone().oneshot(login_req("alice", PW)).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let set = res
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        for part in [
            "HttpOnly",
            "Secure",
            "SameSite=Lax",
            "Max-Age=2592000",
            "Path=/",
        ] {
            assert!(set.contains(part), "{part} missing in {set}");
        }
        let cookie = cookie_pair(&res);
        assert_eq!(json_body(res).await["user"]["username"], "alice");

        let me = |c: String| {
            Request::get("/api/me")
                .header(header::COOKIE, c)
                .body(Body::empty())
                .unwrap()
        };
        let res = app.clone().oneshot(me(cookie.clone())).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(json_body(res).await["user"]["display_name"], "Alice");

        let res = app
            .clone()
            .oneshot(Request::get("/api/me").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

        let mut out = post("/api/logout")
            .header(header::COOKIE, cookie.clone())
            .header("sec-fetch-site", "same-origin")
            .body(Body::empty())
            .unwrap();
        out.extensions_mut().insert(axum::extract::ConnectInfo(
            PEER.parse::<std::net::SocketAddr>().unwrap(),
        ));
        let res = app.clone().oneshot(out).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert!(
            res.headers()
                .get(header::SET_COOKIE)
                .unwrap()
                .to_str()
                .unwrap()
                .contains("Max-Age=0")
        );

        // The old cookie is dead on the server, not just cleared in the browser.
        let res = app.clone().oneshot(me(cookie)).await.unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

        let events = db.read(|tx| tx.audit_events(10)).await.unwrap();
        let actions: Vec<_> = events.iter().map(|e| e.event.action.as_str()).collect();
        assert_eq!(actions, ["auth.logout", "auth.login", "user.created"]);
        assert_eq!(events[0].event.ip.as_deref(), Some("198.51.100.7"));
    }

    #[tokio::test]
    async fn bad_credentials_answer_is_identical_for_user_and_password() {
        let (app, _) = app_with_alice(false).await;
        let mut bodies = Vec::new();
        for (u, p) in [("alice", "wrong password!!"), ("nobody", PW)] {
            let res = app.clone().oneshot(login_req(u, p)).await.unwrap();
            assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
            assert!(res.headers().get(header::SET_COOKIE).is_none());
            bodies.push(json_body(res).await);
        }
        assert_eq!(bodies[0], bodies[1]);
        assert_eq!(bodies[0]["code"], "bad_credentials");
    }

    #[tokio::test]
    async fn tenth_failure_locks_with_the_end_time_and_deactivated_has_its_own_message() {
        let (app, db) = app_with_alice(false).await;
        for _ in 0..9 {
            app.clone()
                .oneshot(login_req("alice", "wrong password!!"))
                .await
                .unwrap();
        }
        let res = app
            .clone()
            .oneshot(login_req("alice", "wrong password!!"))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::LOCKED);
        let body = json_body(res).await;
        assert_eq!(body["code"], "locked");
        let until = body["until"].as_i64().unwrap();
        assert!((until - (now() + 900)).abs() < 5);

        db.write(|tx| {
            let id = tx.user_by_name("alice")?.unwrap().id;
            tx.set_login_state(id, 0, None)?;
            tx.set_deactivated(id, Some(1))
        })
        .await
        .unwrap();
        let res = app.clone().oneshot(login_req("alice", PW)).await.unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        assert_eq!(json_body(res).await["code"], "deactivated");
    }

    #[tokio::test]
    async fn client_ip_uses_forwarded_for_only_when_proxy_is_trusted() {
        for (trust, expected) in [(true, "203.0.113.50"), (false, "198.51.100.7")] {
            let (app, db) = app_with_alice(trust).await;
            let mut req = login_req("alice", "wrong password!!");
            req.headers_mut()
                .insert("x-forwarded-for", "203.0.113.50, 10.0.0.1".parse().unwrap());
            app.oneshot(req).await.unwrap();
            let events = db.read(|tx| tx.audit_events(1)).await.unwrap();
            assert_eq!(
                events[0].event.ip.as_deref(),
                Some(expected),
                "trust_proxy={trust}"
            );
        }
    }

    #[tokio::test]
    async fn api_writes_are_rejected_cross_origin_but_allowed_from_the_base_url() {
        let (app, _) = app_with_alice(false).await;
        let body = serde_json::json!({ "username": "alice", "password": PW }).to_string();
        let attempt = |origin: Option<&str>, fetch_site: Option<&str>| {
            let mut b = post("/api/login");
            if let Some(o) = origin {
                b = b.header(header::ORIGIN, o);
            }
            if let Some(f) = fetch_site {
                b = b.header("sec-fetch-site", f);
            }
            b.body(Body::from(body.clone())).unwrap()
        };

        for (origin, site) in [
            (Some("https://evil.example"), Some("cross-site")),
            (Some("https://evil.example"), None),
        ] {
            let res = app.clone().oneshot(attempt(origin, site)).await.unwrap();
            assert_eq!(res.status(), StatusCode::FORBIDDEN, "{origin:?} {site:?}");
            assert!(res.headers().get(header::SET_COOKIE).is_none());
        }
        // The CSRF layer also covers unknown API paths, not only known routes.
        let res = app
            .clone()
            .oneshot(
                Request::post("/api/anything")
                    .header(header::HOST, "wiki.example.com")
                    .header(header::ORIGIN, "https://evil.example")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);

        let res = app
            .clone()
            .oneshot(attempt(Some("https://wiki.example.com"), None))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
    }

    // ---- spaces ----

    async fn session_for(app: &Router, user: &str) -> String {
        let res = app.clone().oneshot(login_req(user, PW)).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        cookie_pair(&res)
    }

    fn authed(method: &str, path: &str, cookie: &str, body: Option<Value>) -> Request<Body> {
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
        req
    }

    #[tokio::test]
    async fn spaces_api_creates_lists_and_hides_by_role() {
        let (app, db) = app_with_alice(false).await;
        db.write(|tx| crate::domain::auth::create_user(tx, "bob", "Bob", PW, false, 1))
            .await
            .unwrap();
        let alice = session_for(&app, "alice").await;
        let bob = session_for(&app, "bob").await;

        let body = serde_json::json!({ "key": "eng", "name": "Engineering" });
        let res = app
            .clone()
            .oneshot(authed("POST", "/api/spaces", &bob, Some(body.clone())))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);

        let res = app
            .clone()
            .oneshot(authed("POST", "/api/spaces", &alice, Some(body.clone())))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
        assert_eq!(json_body(res).await["space"]["role"], "admin");

        let res = app
            .clone()
            .oneshot(authed("POST", "/api/spaces", &alice, Some(body)))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(
            json_body(res).await["message"]
                .as_str()
                .unwrap()
                .contains("already taken")
        );

        let res = app
            .clone()
            .oneshot(authed("GET", "/api/spaces", &alice, None))
            .await
            .unwrap();
        assert_eq!(json_body(res).await["spaces"][0]["key"], "eng");
        let res = app
            .clone()
            .oneshot(authed("GET", "/api/spaces", &bob, None))
            .await
            .unwrap();
        assert_eq!(json_body(res).await["spaces"], serde_json::json!([]));

        let res = app
            .clone()
            .oneshot(authed("GET", "/api/spaces/eng", &bob, None))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        let res = app
            .clone()
            .oneshot(authed("GET", "/api/spaces/eng", &alice, None))
            .await
            .unwrap();
        assert_eq!(json_body(res).await["space"]["name"], "Engineering");

        let res = app
            .oneshot(Request::get("/api/spaces").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn error_response_maps_every_variant() {
        let res = error_response(Error::NotFound);
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        let body = json_body(res).await;
        assert_eq!(body["code"], "not_found");
        assert!(body["message"].is_string());

        let res = error_response(Error::Forbidden);
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        let body = json_body(res).await;
        assert_eq!(body["code"], "not_found");
        assert!(body["message"].is_string());

        let res = error_response(Error::Conflict { current: 7 });
        assert_eq!(res.status(), StatusCode::CONFLICT);
        let body = json_body(res).await;
        assert_eq!(body["code"], "conflict");
        assert_eq!(body["current"], 7);
        assert!(body["message"].is_string());

        let res = error_response(Error::Invalid("title taken"));
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = json_body(res).await;
        assert_eq!(body["code"], "invalid");
        assert_eq!(body["message"], "title taken");

        let res = error_response(Error::Storage("secret sqlite detail".into()));
        assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body = json_body(res).await;
        assert_eq!(body["code"], "storage");
        let msg = body["message"].as_str().unwrap();
        assert!(!msg.contains("secret sqlite detail"));
    }

    #[tokio::test]
    async fn forced_change_blocks_every_call_but_the_change_and_profile_and_password_flow_works() {
        let (app, db) = app_with_alice(false).await;
        let id = db
            .read(|tx| tx.user_by_name("alice"))
            .await
            .unwrap()
            .unwrap()
            .id;
        db.write(move |tx| {
            let h = crate::domain::auth::hash_password(PW)?;
            tx.set_password(id, &h, true)
        })
        .await
        .unwrap();
        let res = app.clone().oneshot(login_req("alice", PW)).await.unwrap();
        let cookie = cookie_pair(&res);
        let other = cookie_pair(&app.clone().oneshot(login_req("alice", PW)).await.unwrap());
        let send =
            |m: &str, p: &str, b: Option<Value>| app.clone().oneshot(authed(m, p, &cookie, b));

        for (m, p) in [("GET", "/api/me"), ("PATCH", "/api/me")] {
            let body = (m == "PATCH").then(|| serde_json::json!({ "display_name": "X" }));
            let res = send(m, p, body).await.unwrap();
            assert_eq!(res.status(), StatusCode::FORBIDDEN, "{m} {p}");
            assert_eq!(json_body(res).await["code"], "password_change_required");
        }
        let short = serde_json::json!({ "new_password": "short" });
        let res = send("POST", "/api/me/password", Some(short)).await.unwrap();
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let new_pw = serde_json::json!({ "new_password": "a brand new passphrase" });
        let res = send("POST", "/api/me/password", Some(new_pw))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(
            json_body(res).await["sessions_ended"],
            1,
            "the other login ends"
        );
        let res = send("GET", "/api/me", None).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        // Profile: change name and email, then the next password change needs the current one.
        let prof = serde_json::json!({ "display_name": "Alice B", "email": "a@example.com" });
        let res = send("PATCH", "/api/me", Some(prof)).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let user = json_body(res).await["user"].clone();
        assert_eq!(
            (user["display_name"].as_str(), user["email"].as_str()),
            (Some("Alice B"), Some("a@example.com"))
        );
        let wrong = serde_json::json!({ "current_password": "not it at all!", "new_password": "another passphrase!" });
        let res = send("POST", "/api/me/password", Some(wrong)).await.unwrap();
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(json_body(res).await["code"], "wrong_password");
        let right = serde_json::json!({ "current_password": "a brand new passphrase", "new_password": "another passphrase!" });
        let res = send("POST", "/api/me/password", Some(right)).await.unwrap();
        assert_eq!(json_body(res).await["sessions_ended"], 0);
        let res = app
            .clone()
            .oneshot(authed("GET", "/api/me", &other, None))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }
}
