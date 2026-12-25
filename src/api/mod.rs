mod attachments;
mod audit;
mod auth;
mod comments;
mod export;
mod groups;
mod hosts;
mod notify;
mod page_download;
mod pages;
mod saved_filters;
mod search;
mod spaces;
mod templates;
mod ticket_bulk;
mod ticket_links;
mod tickets;
mod tokens;
mod users;

pub use auth::now;
pub(crate) use auth::{authenticate_key, bearer_from, client_ip};
pub use hosts::ServeMode;
pub(crate) use hosts::{host_name, known_host, trusted};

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
use crate::store::blobs::FsBlobs;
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

/// Space id to (`Db::tree_gen` when built, the JSON).
pub type TreeCache = Arc<std::sync::Mutex<std::collections::HashMap<i64, CachedTree>>>;
type CachedTree = ((u64, i64), Arc<Vec<u8>>);

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub trust_proxy: bool,
    /// The session cookie carries `Secure` only when `TRIB_BASE_URL` is https.
    pub secure_cookie: bool,
    /// Personal use: a request without a session or key acts as the owner.
    pub no_login: bool,
    /// `TRIB_BASE_URL` without a trailing slash: sign-in links are built on it.
    pub base_url: String,
    /// One password hash at a time (SPEC section 5, Passwords).
    pub hash_gate: Arc<Semaphore>,
    /// Serialised page trees by space. Only read after the role check.
    pub tree_cache: TreeCache,
    /// Attachment bytes on disk (`<data>/files`).
    pub blobs: Arc<FsBlobs>,
    /// `TRIB_MAX_UPLOAD_MB` in bytes.
    pub max_upload_bytes: u64,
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
        Error::BadRequest(message) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "code": "bad_request", "message": message })),
        )
            .into_response(),
        Error::PayloadTooLarge(message) => (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(json!({ "code": "payload_too_large", "message": message })),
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

/// Where attachment bytes live and how big one upload may be (SPEC section 13).
#[derive(Debug, Clone)]
pub struct FilesConfig {
    pub dir: std::path::PathBuf,
    pub max_upload_bytes: u64,
}

impl Default for FilesConfig {
    fn default() -> Self {
        Self {
            dir: "./data/files".into(),
            max_upload_bytes: 25 * 1024 * 1024,
        }
    }
}

#[cfg(test)]
pub fn router(db: Db, cfg: ApiConfig) -> Result<Router, ConfigError> {
    router_with_files(db, cfg, FilesConfig::default())
}

#[cfg(test)]
pub fn router_with_files(
    db: Db,
    cfg: ApiConfig,
    files: FilesConfig,
) -> Result<Router, ConfigError> {
    router_with_mode(db, cfg, files, ServeMode::default())
}

pub fn router_with_mode(
    db: Db,
    cfg: ApiConfig,
    files: FilesConfig,
    mode: ServeMode,
) -> Result<Router, ConfigError> {
    let (hosts, origins) = trusted(&cfg.base_url, &mode);
    let mut csrf = CsrfLayer::new();
    for origin in &origins {
        csrf = csrf.add_trusted_origin(origin)?;
    }
    let blobs = Arc::new(FsBlobs::new(files.dir));
    let mcp = crate::mcp::router(
        db.clone(),
        &cfg.base_url,
        (hosts.clone(), origins),
        cfg.trust_proxy,
        &mode,
        blobs.clone(),
        files.max_upload_bytes,
    );
    let state = AppState {
        db,
        trust_proxy: cfg.trust_proxy,
        secure_cookie: cfg.base_url.starts_with("https://"),
        no_login: mode.no_login,
        base_url: cfg.base_url.trim_end_matches('/').to_string(),
        hash_gate: Arc::new(Semaphore::new(1)),
        tree_cache: Default::default(),
        blobs,
        max_upload_bytes: files.max_upload_bytes,
    };
    // Every route that can make an account, a password or a sign-in link.
    let account_admin = Router::new()
        .route("/admin/users", get(users::list).post(users::create))
        .route("/admin/users/{username}", get(users::detail))
        .route(
            "/admin/users/{username}/reset-password",
            post(users::reset_password),
        )
        .route(
            "/admin/users/{username}/sign-in-link",
            post(users::sign_in_link),
        )
        .route(
            "/admin/users/{username}/deactivate",
            post(users::deactivate),
        )
        .route(
            "/admin/users/{username}/reactivate",
            post(users::reactivate),
        )
        .route(
            "/admin/users/{username}/site-admin",
            put(users::set_site_admin),
        )
        .route_layer(axum::middleware::from_extractor_with_state::<
            auth::AccountAdmin,
            _,
        >(state.clone()));
    let api = Router::new()
        .route("/health", get(health))
        .route("/login", post(auth::login))
        .route("/logout", post(auth::logout))
        .route(
            "/welcome/{token}",
            get(auth::welcome_peek).post(auth::welcome_use),
        )
        .route("/me", get(auth::me).patch(auth::update_profile))
        .route("/me/password", post(auth::change_password))
        .route("/me/tokens", get(tokens::list).post(tokens::create))
        .route("/me/tokens/{id}", axum::routing::delete(tokens::revoke))
        .route("/me/watches", get(notify::my_watches))
        .route("/me/notifications", get(notify::inbox))
        .route("/me/notifications/count", get(notify::unread_count))
        .route("/me/notifications/read", post(notify::mark_read))
        .route(
            "/spaces/{key}/pages/{id}/watch",
            put(notify::watch).delete(notify::unwatch),
        )
        .route("/spaces", get(spaces::list).post(spaces::create))
        .route("/recent", get(pages::recent))
        .route(
            "/spaces/{key}",
            get(spaces::get)
                .patch(spaces::update)
                .delete(spaces::delete),
        )
        .route("/admin/spaces/deleted", get(spaces::deleted))
        .route("/admin/spaces/{key}/restore", post(spaces::restore))
        .route("/spaces/{key}/export.zip", get(export::space_zip))
        .route("/spaces/{key}/members", get(spaces::members))
        .route("/spaces/{key}/people", get(spaces::people))
        .route("/spaces/{key}/audit", get(audit::space_list))
        .route(
            "/spaces/{key}/members/{username}",
            put(spaces::set_member).delete(spaces::remove_member),
        )
        .route("/spaces/{key}/groups", get(spaces::groups))
        .route(
            "/spaces/{key}/groups/{group_id}",
            put(spaces::set_group).delete(spaces::remove_group),
        )
        .route("/admin/groups", get(groups::list).post(groups::create))
        .route(
            "/admin/groups/{id}",
            get(groups::detail)
                .patch(groups::rename)
                .delete(groups::delete),
        )
        .route("/admin/groups/{id}/members", put(groups::add_member))
        .route(
            "/admin/groups/{id}/members/{username}",
            axum::routing::delete(groups::remove_member),
        )
        .route("/admin/audit", get(audit::admin_list))
        .route("/spaces/{key}/tree", get(pages::tree))
        .route("/spaces/{key}/templates", get(templates::list))
        .route("/spaces/{key}/pages/{id}/template", put(templates::set))
        .route("/search", get(search::query))
        .route("/switch", get(search::switch))
        .route("/spaces/{key}/pages", post(pages::create))
        .route(
            "/spaces/{key}/pages/{id}",
            get(pages::get).put(pages::update).delete(pages::delete),
        )
        .route("/spaces/{key}/pages/{id}/versions", get(pages::versions))
        .route("/spaces/{key}/pages/{id}/diff", get(pages::diff))
        .route(
            "/spaces/{key}/pages/{id}/versions/{version}/restore",
            post(pages::restore_version),
        )
        .route("/spaces/{key}/pages/{id}/move", post(pages::move_page))
        .route(
            "/spaces/{key}/pages/{id}/link-mention",
            post(pages::link_mention),
        )
        .route(
            "/spaces/{key}/pages/{id}/comments",
            get(comments::list).post(comments::create),
        )
        .route(
            "/spaces/{key}/pages/{id}/comments/{cid}",
            axum::routing::patch(comments::edit).delete(comments::delete),
        )
        .route(
            "/spaces/{key}/pages/{id}/comments/{cid}/resolved",
            axum::routing::put(comments::resolve),
        )
        .route(
            "/spaces/{key}/pages/{id}/markdown",
            get(page_download::markdown),
        )
        .route(
            "/spaces/{key}/pages/{id}/attachments",
            get(attachments::list).post(attachments::upload),
        )
        .route(
            "/spaces/{key}/pages/{id}/attachments/{aid}",
            axum::routing::delete(attachments::delete),
        )
        .route(
            "/spaces/{key}/pages/{id}/attachments/{aid}/restore",
            post(attachments::restore),
        )
        .route(
            "/spaces/{key}/tickets/settings",
            get(tickets::get_settings).put(tickets::put_settings),
        )
        .route(
            "/spaces/{key}/ticket-statuses",
            get(tickets::list_statuses).post(tickets::create_status),
        )
        .route(
            "/spaces/{key}/ticket-statuses/order",
            post(tickets::order_statuses),
        )
        .route(
            "/spaces/{key}/ticket-statuses/{id}",
            axum::routing::patch(tickets::update_status).delete(tickets::delete_status),
        )
        .route(
            "/spaces/{key}/ticket-fields",
            get(tickets::list_fields).post(tickets::create_field),
        )
        .route(
            "/spaces/{key}/ticket-fields/order",
            post(tickets::order_fields),
        )
        .route(
            "/spaces/{key}/ticket-fields/{id}",
            axum::routing::patch(tickets::update_field).delete(tickets::delete_field),
        )
        .route(
            "/spaces/{key}/tickets",
            get(tickets::list).post(tickets::create),
        )
        .route("/spaces/{key}/tickets/bulk", post(ticket_bulk::bulk))
        .route(
            "/spaces/{key}/filters",
            get(saved_filters::list).post(saved_filters::create),
        )
        .route(
            "/spaces/{key}/filters/{id}",
            axum::routing::patch(saved_filters::rename).delete(saved_filters::remove),
        )
        .route(
            "/spaces/{key}/tickets/{number}",
            get(tickets::get).patch(tickets::patch),
        )
        .route(
            "/spaces/{key}/tickets/{number}/markdown",
            get(page_download::ticket_markdown),
        )
        .route(
            "/spaces/{key}/tickets/{number}/move",
            post(tickets::move_ticket),
        )
        .route(
            "/spaces/{key}/tickets/{number}/links",
            post(ticket_links::add).delete(ticket_links::remove),
        )
        .route(
            "/spaces/{key}/sprints",
            get(tickets::list_sprints).post(tickets::create_sprint),
        )
        .route(
            "/spaces/{key}/sprints/{id}",
            axum::routing::patch(tickets::patch_sprint),
        )
        .route(
            "/spaces/{key}/sprints/{id}/start",
            post(tickets::start_sprint),
        )
        .route(
            "/spaces/{key}/sprints/{id}/close",
            post(tickets::close_sprint),
        )
        .route(
            "/spaces/{key}/sprints/{id}/burndown",
            get(tickets::sprint_burndown),
        )
        .route(
            "/spaces/{key}/reports/velocity",
            get(tickets::velocity_report),
        )
        .route("/spaces/{key}/reports/flow", get(tickets::flow_report))
        .route("/tickets/mine", get(tickets::mine))
        .route("/spaces/{key}/trash", get(pages::trash))
        .route("/spaces/{key}/trash/{id}/restore", post(pages::restore))
        .route(
            "/spaces/{key}/trash/{id}",
            axum::routing::delete(pages::purge),
        )
        .route("/people", get(users::people))
        .merge(account_admin)
        .fallback(api_not_found)
        .layer(csrf)
        .with_state(state.clone());
    let files = Router::new()
        .route("/files/{sha}/{filename}", get(attachments::serve))
        .with_state(state);

    let app = Router::new().nest("/api", api).merge(files).merge(mcp);
    let mut app = if mode.headless {
        let gone = format!(
            "This Tributary runs without a web app. Agents connect at {}/mcp.",
            cfg.base_url.trim_end_matches('/')
        );
        app.route("/health", get(health))
            .fallback(move || std::future::ready((StatusCode::NOT_FOUND, gone.clone())))
    } else {
        app.fallback(assets::serve)
    };
    if mode.no_login {
        let names: Vec<String> = hosts.iter().map(|h| host_name(h)).collect();
        app = app.layer(axum::middleware::from_fn_with_state(
            Arc::new(names),
            known_host,
        ));
    }
    Ok(SECURITY_HEADERS.into_iter().fold(app, |r, (name, value)| {
        r.layer(SetResponseHeaderLayer::overriding(
            name,
            HeaderValue::from_static(value),
        ))
    }))
}

#[cfg(test)]
mod no_login_test;
#[cfg(test)]
mod people_test;

#[cfg(test)]
mod permissions_test;
#[cfg(test)]
mod writing_test;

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
    async fn session_json_carries_max_upload_bytes() {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| crate::domain::auth::create_user(tx, "alice", "Alice", PW, false, 1))
            .await
            .unwrap();
        let dir = std::env::temp_dir().join(format!("trib-api-me-limit-{}", std::process::id()));
        let app = router_with_files(
            db,
            ApiConfig {
                base_url: "https://wiki.example.com".into(),
                trust_proxy: false,
            },
            FilesConfig {
                dir: dir.clone(),
                max_upload_bytes: 12 * 1024 * 1024,
            },
        )
        .unwrap();

        let res = app.clone().oneshot(login_req("alice", PW)).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let cookie = cookie_pair(&res);
        assert_eq!(json_body(res).await["max_upload_bytes"], 12 * 1024 * 1024);

        let res = app
            .clone()
            .oneshot(
                Request::get("/api/me")
                    .header(header::COOKIE, cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(json_body(res).await["max_upload_bytes"], 12 * 1024 * 1024);
        let _ = std::fs::remove_dir_all(&dir);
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
        let body = json_body(res).await;
        assert_eq!(body["space"]["name"], "Engineering");
        assert_eq!(body["space"]["tickets_enabled"], false);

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

        let res = error_response(Error::BadRequest("empty".into()));
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        let body = json_body(res).await;
        assert_eq!(body["code"], "bad_request");
        assert_eq!(body["message"], "empty");

        let res = error_response(Error::PayloadTooLarge("too big"));
        assert_eq!(res.status(), StatusCode::PAYLOAD_TOO_LARGE);
        let body = json_body(res).await;
        assert_eq!(body["code"], "payload_too_large");
        assert_eq!(body["message"], "too big");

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

    // ---- admin users ----

    #[tokio::test]
    async fn admin_users_endpoints_hide_from_non_admins_and_unauthenticated() {
        let (app, db) = app_with_alice(false).await;
        db.write(|tx| crate::domain::auth::create_user(tx, "bob", "Bob", PW, false, 1))
            .await
            .unwrap();
        let bob = session_for(&app, "bob").await;

        let create_body = serde_json::json!({ "username": "carol", "display_name": "Carol", "is_site_admin": false });
        let site_admin_body = serde_json::json!({ "site_admin": true });
        for (method, path, body) in [
            ("GET", "/api/admin/users", None),
            ("GET", "/api/admin/users?status=bogus", None),
            ("POST", "/api/admin/users", Some(create_body)),
            ("GET", "/api/admin/users/alice", None),
            ("GET", "/api/admin/users/nobody", None),
            ("POST", "/api/admin/users/alice/reset-password", None),
            ("POST", "/api/admin/users/alice/deactivate", None),
            ("POST", "/api/admin/users/alice/reactivate", None),
            (
                "PUT",
                "/api/admin/users/alice/site-admin",
                Some(site_admin_body),
            ),
        ] {
            let unauth = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(path)
                        .header(header::HOST, "wiki.example.com")
                        .header("sec-fetch-site", "same-origin")
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(
                            body.clone()
                                .map_or_else(Body::empty, |b| Body::from(b.to_string())),
                        )
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED, "{method} {path}");

            let non_admin = app
                .clone()
                .oneshot(authed(method, path, &bob, body))
                .await
                .unwrap();
            assert_eq!(
                non_admin.status(),
                StatusCode::NOT_FOUND,
                "non-admin must see 404 on {method} {path}"
            );
        }
    }

    #[tokio::test]
    async fn admin_users_create_validates_returns_temp_password_once_and_forces_change() {
        let (app, db) = app_with_alice(false).await;
        let alice = session_for(&app, "alice").await;

        let mut msgs = Vec::new();
        for bad in ["a", "BadUser", "bad_user", "bad user"] {
            let body = serde_json::json!({ "username": bad, "display_name": "Bad" });
            let res = app
                .clone()
                .oneshot(authed("POST", "/api/admin/users", &alice, Some(body)))
                .await
                .unwrap();
            assert_eq!(
                res.status(),
                StatusCode::UNPROCESSABLE_ENTITY,
                "username={bad}"
            );
            msgs.push(
                json_body(res).await["message"]
                    .as_str()
                    .unwrap()
                    .to_string(),
            );
        }
        assert_ne!(msgs[0], msgs[1]);
        assert_eq!(msgs[1], msgs[2]);
        assert_eq!(msgs[2], msgs[3]);

        // Duplicate username.
        let dup = serde_json::json!({ "username": "alice", "display_name": "Dup" });
        let res = app
            .clone()
            .oneshot(authed("POST", "/api/admin/users", &alice, Some(dup)))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(
            json_body(res).await["message"]
                .as_str()
                .unwrap()
                .contains("already taken")
        );

        // Valid create: returns temporary_password once, never again in list/detail/audit.
        let ok_body = serde_json::json!({ "username": "carol", "display_name": "Carol", "is_site_admin": false });
        let res = app
            .clone()
            .oneshot(authed("POST", "/api/admin/users", &alice, Some(ok_body)))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
        let created = json_body(res).await;
        let temp_pw = created["temporary_password"].as_str().unwrap().to_string();
        assert!(temp_pw.chars().count() >= 12);
        assert_eq!(created["user"]["username"], "carol");
        assert_eq!(created["user"]["must_change_password"], true);
        assert_eq!(created["user"]["status"], "active");

        // List and detail never contain the temporary password or password_hash.
        let list_res = app
            .clone()
            .oneshot(authed("GET", "/api/admin/users", &alice, None))
            .await
            .unwrap();
        assert_eq!(list_res.status(), StatusCode::OK);
        let list_text = list_res.into_body().collect().await.unwrap().to_bytes();
        let list_str = std::str::from_utf8(&list_text).unwrap();
        assert!(!list_str.contains(&temp_pw));
        assert!(!list_str.contains("password_hash"));
        assert!(!list_str.contains("temporary_password"));

        let detail_res = app
            .clone()
            .oneshot(authed("GET", "/api/admin/users/carol", &alice, None))
            .await
            .unwrap();
        assert_eq!(detail_res.status(), StatusCode::OK);
        let detail_text = detail_res.into_body().collect().await.unwrap().to_bytes();
        let detail_str = std::str::from_utf8(&detail_text).unwrap();
        assert!(!detail_str.contains(&temp_pw));
        assert!(!detail_str.contains("password_hash"));
        assert!(!detail_str.contains("temporary_password"));

        // Audit log never contains the temporary password.
        let events = db.read(|tx| tx.audit_events(20)).await.unwrap();
        assert!(events.iter().any(|e| e.event.action == "user.created"));
        for e in &events {
            assert!(!e.event.detail.contains(&temp_pw));
        }

        // Carol logs in with the temporary password and hits password_change_required.
        let login_res = app
            .clone()
            .oneshot(login_req("carol", &temp_pw))
            .await
            .unwrap();
        assert_eq!(login_res.status(), StatusCode::OK);
        let carol_cookie = cookie_pair(&login_res);
        let me_res = app
            .clone()
            .oneshot(authed("GET", "/api/me", &carol_cookie, None))
            .await
            .unwrap();
        assert_eq!(me_res.status(), StatusCode::FORBIDDEN);
        assert_eq!(json_body(me_res).await["code"], "password_change_required");
    }

    #[tokio::test]
    async fn admin_users_list_filters_paginates_and_detail_lists_spaces() {
        let (app, db) = app_with_alice(false).await;
        let alice = session_for(&app, "alice").await;

        db.write(|tx| {
            let bob = crate::domain::auth::create_user(tx, "bob", "Bob Smith", PW, false, 10)?;
            crate::domain::auth::create_user(tx, "carol", "Carol Smith", PW, false, 11)?;
            let dave = crate::domain::auth::create_user(tx, "dave", "Dave Jones", PW, false, 12)?;
            tx.set_deactivated(dave, Some(99))?;
            let eng = tx.create_space(&crate::store::NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 10,
            })?;
            tx.set_user_role(eng, bob, crate::domain::spaces::Role::Editor)?;
            Ok(())
        })
        .await
        .unwrap();

        // Search + status combined.
        let res = app
            .clone()
            .oneshot(authed(
                "GET",
                "/api/admin/users?q=smith&status=active",
                &alice,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = json_body(res).await;
        let usernames: Vec<_> = body["users"]
            .as_array()
            .unwrap()
            .iter()
            .map(|u| u["username"].as_str().unwrap())
            .collect();
        assert_eq!(usernames, ["bob", "carol"]);
        assert!(body["next_cursor"].is_null());

        let res = app
            .clone()
            .oneshot(authed(
                "GET",
                "/api/admin/users?q=dave&status=active",
                &alice,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(json_body(res).await["users"].as_array().unwrap().len(), 0);

        let res = app
            .clone()
            .oneshot(authed(
                "GET",
                "/api/admin/users?q=dave&status=deactivated",
                &alice,
                None,
            ))
            .await
            .unwrap();
        let body = json_body(res).await;
        assert_eq!(body["users"][0]["username"], "dave");
        assert_eq!(body["users"][0]["status"], "deactivated");

        // Cursor pagination across pages with no gaps or repeats.
        let p1 = json_body(
            app.clone()
                .oneshot(authed("GET", "/api/admin/users?limit=2", &alice, None))
                .await
                .unwrap(),
        )
        .await;
        let cursor = p1["next_cursor"].as_str().unwrap().to_string();
        assert_eq!(
            p1["users"]
                .as_array()
                .unwrap()
                .iter()
                .map(|u| u["username"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["alice", "bob"]
        );

        let p2 = json_body(
            app.clone()
                .oneshot(authed(
                    "GET",
                    &format!("/api/admin/users?limit=2&cursor={cursor}"),
                    &alice,
                    None,
                ))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(
            p2["users"]
                .as_array()
                .unwrap()
                .iter()
                .map(|u| u["username"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["carol", "dave"]
        );
        assert!(p2["next_cursor"].is_null());

        // Detail includes spaces with role, groups, and last_login_at.
        let detail = json_body(
            app.clone()
                .oneshot(authed("GET", "/api/admin/users/bob", &alice, None))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(detail["user"]["username"], "bob");
        assert_eq!(detail["spaces"][0]["key"], "eng");
        assert_eq!(detail["spaces"][0]["role"], "editor");
        assert_eq!(detail["groups"], serde_json::json!([]));

        let alice_detail = json_body(
            app.clone()
                .oneshot(authed("GET", "/api/admin/users/alice", &alice, None))
                .await
                .unwrap(),
        )
        .await;
        assert!(alice_detail["user"]["last_login_at"].is_i64());

        let missing = app
            .oneshot(authed("GET", "/api/admin/users/nobody", &alice, None))
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn admin_user_actions_reset_deactivate_reactivate_site_admin_and_guards() {
        let (app, db) = app_with_alice(false).await;
        db.write(|tx| crate::domain::auth::create_user(tx, "bob", "Bob Builder", PW, false, 10))
            .await
            .unwrap();
        let alice = session_for(&app, "alice").await;
        let bob_cookie = session_for(&app, "bob").await;

        // Reset password: returns temp password once, ends old session, forces password change.
        let res = app
            .clone()
            .oneshot(authed(
                "POST",
                "/api/admin/users/bob/reset-password",
                &alice,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let reset_body = json_body(res).await;
        let temp_pw = reset_body["temporary_password"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(reset_body["user"]["must_change_password"], true);

        let me_old = app
            .clone()
            .oneshot(authed("GET", "/api/me", &bob_cookie, None))
            .await
            .unwrap();
        assert_eq!(me_old.status(), StatusCode::UNAUTHORIZED);

        let old_login = app.clone().oneshot(login_req("bob", PW)).await.unwrap();
        assert_eq!(old_login.status(), StatusCode::UNAUTHORIZED);

        let new_login = app
            .clone()
            .oneshot(login_req("bob", &temp_pw))
            .await
            .unwrap();
        assert_eq!(new_login.status(), StatusCode::OK);
        let bob_temp_cookie = cookie_pair(&new_login);
        let me_forced = app
            .clone()
            .oneshot(authed("GET", "/api/me", &bob_temp_cookie, None))
            .await
            .unwrap();
        assert_eq!(me_forced.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            json_body(me_forced).await["code"],
            "password_change_required"
        );

        // Deactivate ends sessions immediately and blocks login with 403 deactivated.
        let res = app
            .clone()
            .oneshot(authed(
                "POST",
                "/api/admin/users/bob/deactivate",
                &alice,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(json_body(res).await["user"]["status"], "deactivated");

        let me_after_deact = app
            .clone()
            .oneshot(authed("GET", "/api/me", &bob_temp_cookie, None))
            .await
            .unwrap();
        assert_eq!(me_after_deact.status(), StatusCode::UNAUTHORIZED);

        let deact_login = app
            .clone()
            .oneshot(login_req("bob", &temp_pw))
            .await
            .unwrap();
        assert_eq!(deact_login.status(), StatusCode::FORBIDDEN);
        assert_eq!(json_body(deact_login).await["code"], "deactivated");

        // Detail still returns Bob's display name.
        let detail = app
            .clone()
            .oneshot(authed("GET", "/api/admin/users/bob", &alice, None))
            .await
            .unwrap();
        assert_eq!(
            json_body(detail).await["user"]["display_name"],
            "Bob Builder"
        );

        // Reactivate restores login with the same account.
        let res = app
            .clone()
            .oneshot(authed(
                "POST",
                "/api/admin/users/bob/reactivate",
                &alice,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(json_body(res).await["user"]["status"], "active");
        let react_login = app
            .clone()
            .oneshot(login_req("bob", &temp_pw))
            .await
            .unwrap();
        assert_eq!(react_login.status(), StatusCode::OK);

        // Grant & revoke site admin.
        let grant = app
            .clone()
            .oneshot(authed(
                "PUT",
                "/api/admin/users/bob/site-admin",
                &alice,
                Some(serde_json::json!({ "site_admin": true })),
            ))
            .await
            .unwrap();
        assert_eq!(grant.status(), StatusCode::OK);
        assert_eq!(json_body(grant).await["user"]["is_site_admin"], true);

        // Self guards return 422 with the guard messages.
        let self_revoke = app
            .clone()
            .oneshot(authed(
                "PUT",
                "/api/admin/users/alice/site-admin",
                &alice,
                Some(serde_json::json!({ "site_admin": false })),
            ))
            .await
            .unwrap();
        assert_eq!(self_revoke.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            json_body(self_revoke).await["message"],
            "You cannot remove your own site admin access."
        );

        let self_deact = app
            .clone()
            .oneshot(authed(
                "POST",
                "/api/admin/users/alice/deactivate",
                &alice,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(self_deact.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            json_body(self_deact).await["message"],
            "You cannot deactivate your own account."
        );

        let revoke = app
            .clone()
            .oneshot(authed(
                "PUT",
                "/api/admin/users/bob/site-admin",
                &alice,
                Some(serde_json::json!({ "site_admin": false })),
            ))
            .await
            .unwrap();
        assert_eq!(revoke.status(), StatusCode::OK);
        assert_eq!(json_body(revoke).await["user"]["is_site_admin"], false);

        // Audit log contains all events with before/after and never the password.
        let events = db.read(|tx| tx.audit_events(30)).await.unwrap();
        let actions: Vec<_> = events.iter().map(|e| e.event.action.as_str()).collect();
        for expected in [
            "user.password_reset",
            "user.deactivated",
            "user.reactivated",
            "user.site_admin_granted",
            "user.site_admin_revoked",
        ] {
            assert!(
                actions.contains(&expected),
                "missing audit action {expected}"
            );
        }
        for e in &events {
            assert!(!e.event.detail.contains(&temp_pw));
        }

        // Unknown target returns 404.
        let missing = app
            .oneshot(authed(
                "POST",
                "/api/admin/users/nobody/deactivate",
                &alice,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    // ---- admin groups and space group roles ----

    #[tokio::test]
    async fn admin_groups_endpoints_hide_from_non_admins_and_unauthenticated() {
        let (app, db) = app_with_alice(false).await;
        db.write(|tx| crate::domain::auth::create_user(tx, "bob", "Bob", PW, false, 1))
            .await
            .unwrap();
        let bob = session_for(&app, "bob").await;

        for (method, path, body) in [
            ("GET", "/api/admin/groups", None),
            (
                "POST",
                "/api/admin/groups",
                Some(json!({ "name": "Platform" })),
            ),
            ("GET", "/api/admin/groups/1", None),
            (
                "PATCH",
                "/api/admin/groups/1",
                Some(json!({ "name": "Core" })),
            ),
            ("DELETE", "/api/admin/groups/1", None),
            (
                "PUT",
                "/api/admin/groups/1/members",
                Some(json!({ "username": "bob" })),
            ),
            ("DELETE", "/api/admin/groups/1/members/bob", None),
        ] {
            let unauth = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(path)
                        .header(header::HOST, "wiki.example.com")
                        .header("sec-fetch-site", "same-origin")
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(
                            body.clone()
                                .map_or_else(Body::empty, |b| Body::from(b.to_string())),
                        )
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED, "{method} {path}");

            let non_admin = app
                .clone()
                .oneshot(authed(method, path, &bob, body))
                .await
                .unwrap();
            assert_eq!(
                non_admin.status(),
                StatusCode::NOT_FOUND,
                "non-admin must see 404 on {method} {path}"
            );
        }
    }

    #[tokio::test]
    async fn admin_groups_crud_name_rules_duplicate_nocase_members_and_soft_delete() {
        let (app, db) = app_with_alice(false).await;
        db.write(|tx| crate::domain::auth::create_user(tx, "bob", "Bob", PW, false, 1))
            .await
            .unwrap();
        let alice = session_for(&app, "alice").await;
        let bob = session_for(&app, "bob").await;

        // Create space eng.
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "POST",
                    "/api/spaces",
                    &alice,
                    Some(json!({ "key": "eng", "name": "Engineering" })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::CREATED
        );

        // Name rules: blank and >80 rejected.
        for bad in ["   ", &"x".repeat(81)] {
            let res = app
                .clone()
                .oneshot(authed(
                    "POST",
                    "/api/admin/groups",
                    &alice,
                    Some(json!({ "name": bad })),
                ))
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
        }

        // Create group.
        let res = app
            .clone()
            .oneshot(authed(
                "POST",
                "/api/admin/groups",
                &alice,
                Some(json!({ "name": "Platform", "description": "Core infra" })),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
        let created = json_body(res).await;
        let gid = created["group"]["id"].as_i64().unwrap();
        assert_eq!(created["group"]["name"], "Platform");
        assert_eq!(created["group"]["member_count"], 0);

        // Duplicate ignoring case rejected.
        let dup = app
            .clone()
            .oneshot(authed(
                "POST",
                "/api/admin/groups",
                &alice,
                Some(json!({ "name": "platform" })),
            ))
            .await
            .unwrap();
        assert_eq!(dup.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // Add member + give group editor role in eng.
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "PUT",
                    &format!("/api/admin/groups/{gid}/members"),
                    &alice,
                    Some(json!({ "username": "bob" })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "PUT",
                    &format!("/api/spaces/eng/groups/{gid}"),
                    &alice,
                    Some(json!({ "role": "editor" })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );

        // Bob now sees eng with editor role.
        let bob_eng = app
            .clone()
            .oneshot(authed("GET", "/api/spaces/eng", &bob, None))
            .await
            .unwrap();
        assert_eq!(bob_eng.status(), StatusCode::OK);
        assert_eq!(json_body(bob_eng).await["space"]["role"], "editor");

        // Detail shows member and space.
        let detail = json_body(
            app.clone()
                .oneshot(authed(
                    "GET",
                    &format!("/api/admin/groups/{gid}"),
                    &alice,
                    None,
                ))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(detail["members"][0]["username"], "bob");
        assert_eq!(detail["spaces"][0]["key"], "eng");

        // Rename group.
        let renamed = app
            .clone()
            .oneshot(authed(
                "PATCH",
                &format!("/api/admin/groups/{gid}"),
                &alice,
                Some(json!({ "name": "Platform Core" })),
            ))
            .await
            .unwrap();
        assert_eq!(renamed.status(), StatusCode::OK);
        assert_eq!(json_body(renamed).await["group"]["name"], "Platform Core");

        // Soft delete stops Bob's role on the very next request.
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "DELETE",
                    &format!("/api/admin/groups/{gid}"),
                    &alice,
                    None,
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "GET",
                    &format!("/api/admin/groups/{gid}"),
                    &alice,
                    None
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            app.clone()
                .oneshot(authed("GET", "/api/spaces/eng", &bob, None))
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );

        // Reusing deleted group's name works.
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "POST",
                    "/api/admin/groups",
                    &alice,
                    Some(json!({ "name": "Platform Core" })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::CREATED
        );

        // Audit events recorded for all changes.
        let events = db.read(|tx| tx.audit_events(50)).await.unwrap();
        let actions: Vec<_> = events.iter().map(|e| e.event.action.as_str()).collect();
        for expected in [
            "group.created",
            "group.member_added",
            "space.role_granted",
            "group.renamed",
            "group.deleted",
        ] {
            assert!(
                actions.contains(&expected),
                "missing audit action {expected}"
            );
        }
    }

    #[tokio::test]
    async fn space_group_roles_enforce_last_admin_and_audit_space_id() {
        let (app, db) = app_with_alice(false).await;
        db.write(|tx| crate::domain::auth::create_user(tx, "bob", "Bob", PW, false, 1))
            .await
            .unwrap();
        let alice = session_for(&app, "alice").await;
        let bob = session_for(&app, "bob").await;

        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "POST",
                    "/api/spaces",
                    &alice,
                    Some(json!({ "key": "eng", "name": "Engineering" })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::CREATED
        );
        let g = json_body(
            app.clone()
                .oneshot(authed(
                    "POST",
                    "/api/admin/groups",
                    &alice,
                    Some(json!({ "name": "Platform" })),
                ))
                .await
                .unwrap(),
        )
        .await;
        let gid = g["group"]["id"].as_i64().unwrap();
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "PUT",
                    &format!("/api/admin/groups/{gid}/members"),
                    &alice,
                    Some(json!({ "username": "bob" })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );

        // Give Platform admin, then demote alice to viewer: Platform is now the last admin.
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "PUT",
                    &format!("/api/spaces/eng/groups/{gid}"),
                    &alice,
                    Some(json!({ "role": "admin" })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "PUT",
                    "/api/spaces/eng/members/alice",
                    &alice,
                    Some(json!({ "role": "viewer" })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );

        // Lowering or removing Platform's admin role is refused by last-admin rule.
        let lower = app
            .clone()
            .oneshot(authed(
                "PUT",
                &format!("/api/spaces/eng/groups/{gid}"),
                &bob,
                Some(json!({ "role": "editor" })),
            ))
            .await
            .unwrap();
        assert_eq!(lower.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            json_body(lower).await["message"],
            "This space needs at least one admin."
        );

        let remove = app
            .clone()
            .oneshot(authed(
                "DELETE",
                &format!("/api/spaces/eng/groups/{gid}"),
                &bob,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(remove.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // Make alice admin again, then Platform can be lowered and removed.
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "PUT",
                    "/api/spaces/eng/members/alice",
                    &bob,
                    Some(json!({ "role": "admin" })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "PUT",
                    &format!("/api/spaces/eng/groups/{gid}"),
                    &alice,
                    Some(json!({ "role": "editor" })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        let listed = json_body(
            app.clone()
                .oneshot(authed("GET", "/api/spaces/eng/groups", &alice, None))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(listed["groups"][0]["name"], "Platform");
        assert_eq!(listed["groups"][0]["role"], "editor");
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "DELETE",
                    &format!("/api/spaces/eng/groups/{gid}"),
                    &alice,
                    None,
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );

        let events = db.read(|tx| tx.audit_events(50)).await.unwrap();
        for ev in events
            .iter()
            .filter(|e| e.event.action.starts_with("space.role_"))
        {
            assert!(
                ev.event.space_id.is_some(),
                "space_id missing on {}",
                ev.event.action
            );
        }
    }

    #[tokio::test]
    async fn space_delete_hides_everywhere_and_site_admin_restores_with_pages_roles_trash_and_audit()
     {
        let (app, db) = app_with_alice(false).await;
        db.write(|tx| {
            crate::domain::auth::create_user(tx, "bob", "Bob", PW, false, 1)?;
            crate::domain::auth::create_user(tx, "cy", "Cy", PW, false, 1)?;
            Ok(())
        })
        .await
        .unwrap();
        let alice = session_for(&app, "alice").await;
        let bob = session_for(&app, "bob").await;
        let cy = session_for(&app, "cy").await;

        // Alice creates eng and ops; bob is admin of eng, cy is viewer of eng.
        for (key, name) in [("eng", "Engineering"), ("ops", "Operations")] {
            assert_eq!(
                app.clone()
                    .oneshot(authed(
                        "POST",
                        "/api/spaces",
                        &alice,
                        Some(json!({ "key": key, "name": name })),
                    ))
                    .await
                    .unwrap()
                    .status(),
                StatusCode::CREATED
            );
        }
        for (user, role) in [("bob", "admin"), ("cy", "viewer")] {
            assert_eq!(
                app.clone()
                    .oneshot(authed(
                        "PUT",
                        &format!("/api/spaces/eng/members/{user}"),
                        &alice,
                        Some(json!({ "role": role })),
                    ))
                    .await
                    .unwrap()
                    .status(),
                StatusCode::OK
            );
        }

        // Create ops Runbook first, then a live page (linking to Runbook) and a trashed page in eng,
        // and update Runbook so it also links back to [[eng:Deploy]].
        let ops_page = json_body(
            app.clone()
                .oneshot(authed(
                    "POST",
                    "/api/spaces/ops/pages",
                    &alice,
                    Some(json!({ "title": "Runbook", "markdown": "ops home" })),
                ))
                .await
                .unwrap(),
        )
        .await["page"]["id"]
            .as_i64()
            .unwrap();
        let eng_live = json_body(
            app.clone()
                .oneshot(authed(
                    "POST",
                    "/api/spaces/eng/pages",
                    &alice,
                    Some(
                        json!({ "title": "Deploy", "markdown": "canary rollout [[ops:Runbook]]" }),
                    ),
                ))
                .await
                .unwrap(),
        )
        .await["page"]["id"]
            .as_i64()
            .unwrap();
        let eng_trashed = json_body(
            app.clone()
                .oneshot(authed(
                    "POST",
                    "/api/spaces/eng/pages",
                    &bob,
                    Some(json!({ "title": "Scratch", "markdown": "old" })),
                ))
                .await
                .unwrap(),
        )
        .await["page"]["id"]
            .as_i64()
            .unwrap();
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "DELETE",
                    &format!("/api/spaces/eng/pages/{eng_trashed}"),
                    &bob,
                    None,
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "PUT",
                    &format!("/api/spaces/ops/pages/{ops_page}"),
                    &alice,
                    Some(json!({ "markdown": "See [[eng:Deploy]]", "base_version": 1 })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );

        // Viewer gets 403; non-member gets 404.
        assert_eq!(
            app.clone()
                .oneshot(authed("DELETE", "/api/spaces/eng", &cy, None))
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            app.clone()
                .oneshot(authed("DELETE", "/api/spaces/ops", &bob, None))
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );

        // Space admin bob deletes eng.
        let del = app
            .clone()
            .oneshot(authed("DELETE", "/api/spaces/eng", &bob, None))
            .await
            .unwrap();
        assert_eq!(del.status(), StatusCode::OK);
        assert_eq!(json_body(del).await, json!({ "ok": true }));

        // Space-scoped calls return 404 for everyone (site admin alice included).
        for (method, path) in [
            ("GET", "/api/spaces/eng".to_string()),
            ("GET", "/api/spaces/eng/tree".to_string()),
            ("GET", format!("/api/spaces/eng/pages/{eng_live}")),
            ("GET", "/api/spaces/eng/trash".to_string()),
            ("GET", "/api/spaces/eng/audit".to_string()),
            ("DELETE", "/api/spaces/eng".to_string()),
        ] {
            for cookie in [&alice, &bob, &cy] {
                assert_eq!(
                    app.clone()
                        .oneshot(authed(method, &path, cookie, None))
                        .await
                        .unwrap()
                        .status(),
                    StatusCode::NOT_FOUND,
                    "{method} {path}"
                );
            }
        }

        // Home, search, recent changes, backlinks, and wiki links hide eng.
        let spaces = json_body(
            app.clone()
                .oneshot(authed("GET", "/api/spaces", &alice, None))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(spaces["spaces"].as_array().unwrap().len(), 1);
        assert_eq!(spaces["spaces"][0]["key"], "ops");

        let search = json_body(
            app.clone()
                .oneshot(authed("GET", "/api/search?q=canary", &alice, None))
                .await
                .unwrap(),
        )
        .await;
        assert!(search["results"].as_array().unwrap().is_empty());

        let recent = json_body(
            app.clone()
                .oneshot(authed("GET", "/api/recent", &alice, None))
                .await
                .unwrap(),
        )
        .await;
        assert!(
            recent["changes"]
                .as_array()
                .unwrap()
                .iter()
                .all(|c| c["space_key"] != "eng")
        );

        let ops_view = json_body(
            app.clone()
                .oneshot(authed(
                    "GET",
                    &format!("/api/spaces/ops/pages/{ops_page}"),
                    &alice,
                    None,
                ))
                .await
                .unwrap(),
        )
        .await;
        assert!(
            ops_view["page"]["linked_from"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(
            ops_view["page"]["html"]
                .as_str()
                .unwrap()
                .contains("wikilink-missing")
        );

        // Creating a space with the deleted space's key is refused.
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "POST",
                    "/api/spaces",
                    &alice,
                    Some(json!({ "key": "eng", "name": "Reused" })),
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::UNPROCESSABLE_ENTITY
        );

        // Non-site-admin gets 404 on admin deleted spaces & restore endpoints; unauth gets 401.
        assert_eq!(
            app.clone()
                .oneshot(
                    Request::get("/api/admin/spaces/deleted")
                        .body(Body::empty())
                        .unwrap()
                )
                .await
                .unwrap()
                .status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            app.clone()
                .oneshot(authed("GET", "/api/admin/spaces/deleted", &bob, None))
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            app.clone()
                .oneshot(authed("POST", "/api/admin/spaces/eng/restore", &bob, None))
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );

        // Site admin lists deleted spaces and restores eng.
        let list_res = app
            .clone()
            .oneshot(authed("GET", "/api/admin/spaces/deleted", &alice, None))
            .await
            .unwrap();
        assert_eq!(list_res.status(), StatusCode::OK);
        let list_json = json_body(list_res).await;
        let listed = list_json["spaces"].as_array().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0]["key"], "eng");
        assert_eq!(listed[0]["name"], "Engineering");
        assert_eq!(listed[0]["deleted_by"], "Bob");
        assert_eq!(listed[0]["page_count"], 1);

        let restore_res = app
            .clone()
            .oneshot(authed(
                "POST",
                "/api/admin/spaces/eng/restore",
                &alice,
                None,
            ))
            .await
            .unwrap();
        assert_eq!(restore_res.status(), StatusCode::OK);
        let restore_json = json_body(restore_res).await;
        assert_eq!(restore_json["space"]["key"], "eng");
        assert_eq!(restore_json["space"]["role"], "admin");

        // Restored space brings back pages, roles, page trash, and links.
        assert_eq!(
            app.clone()
                .oneshot(authed(
                    "GET",
                    &format!("/api/spaces/eng/pages/{eng_live}"),
                    &cy,
                    None,
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        let trash = json_body(
            app.clone()
                .oneshot(authed("GET", "/api/spaces/eng/trash", &bob, None))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(trash["pages"].as_array().unwrap().len(), 1);
        let ops_after = json_body(
            app.clone()
                .oneshot(authed(
                    "GET",
                    &format!("/api/spaces/ops/pages/{ops_page}"),
                    &alice,
                    None,
                ))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(
            ops_after["page"]["linked_from"].as_array().unwrap().len(),
            1
        );
        assert!(
            !ops_after["page"]["html"]
                .as_str()
                .unwrap()
                .contains("wikilink-missing")
        );

        // Both space.deleted and space.restored are in the space & site audit logs.
        let audit = json_body(
            app.clone()
                .oneshot(authed("GET", "/api/spaces/eng/audit", &bob, None))
                .await
                .unwrap(),
        )
        .await;
        let actions: Vec<_> = audit["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["action"].as_str().unwrap())
            .collect();
        assert!(actions.contains(&"space.deleted"));
        assert!(actions.contains(&"space.restored"));
    }
}
