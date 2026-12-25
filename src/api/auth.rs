//! Login, logout and "who am I". Thin: parse, call `domain::auth`, serialise.

use std::net::SocketAddr;

use axum::Json;
use axum::extract::{ConnectInfo, FromRequestParts, Path, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{AppState, error_response};
use crate::domain::Error;
use crate::domain::auth::{self, Client, LoginOutcome, PasswordOutcome, SESSION_SECS};
use crate::domain::{tokens, users, welcome};
use crate::store::sqlite::Db;
use crate::store::{ApiToken, User};

const COOKIE: &str = "trib_session";

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// `Secure` only over https: browsers drop a Secure cookie from a plain-http, non-localhost origin.
pub(crate) fn set_cookie(value: &str, max_age: i64, secure: bool) -> HeaderValue {
    let secure = if secure { " Secure;" } else { "" };
    HeaderValue::from_str(&format!(
        "{COOKIE}={value}; Path=/; Max-Age={max_age}; HttpOnly;{secure} SameSite=Lax"
    ))
    .expect("cookie is ASCII")
}

fn token_from(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|pair| pair.trim().strip_prefix(COOKIE)?.strip_prefix('='))
        .filter(|t| !t.is_empty())
        .map(String::from)
}

/// `Authorization: Bearer trib_...`: an API key instead of the cookie (SPEC section 12).
pub(crate) fn bearer_from(headers: &HeaderMap) -> Option<String> {
    let v = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, secret) = v.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("bearer") && !secret.trim().is_empty())
        .then(|| secret.trim().to_string())
}

/// The owner and key behind a Bearer request, resolved once per request.
#[derive(Clone)]
struct KeyAuth(User, ApiToken);

/// The owner and key behind a secret. The MCP endpoint (SPEC section 12) uses it too.
pub(crate) async fn authenticate_key(db: &Db, secret: String) -> Result<(User, ApiToken), Error> {
    let (user, token) = db.read(move |tx| tokens::lookup_token(tx, &secret)).await?;
    // Reads stay on the reader pool; the write happens at most once a minute per key.
    if tokens::needs_touch(&token, now()) {
        let id = token.id;
        // Best effort: a failed bookkeeping write must not fail the request.
        let _ = db.write(move |tx| tx.touch_token(id, now())).await;
    }
    Ok((user, token))
}

async fn key_auth(parts: &mut Parts, st: &AppState, secret: String) -> Result<KeyAuth, Error> {
    if let Some(k) = parts.extensions.get::<KeyAuth>() {
        return Ok(k.clone());
    }
    let (user, token) = authenticate_key(&st.db, secret).await?;
    let k = KeyAuth(user, token);
    parts.extensions.insert(k.clone());
    Ok(k)
}

/// The peer address, or the first `X-Forwarded-For` hop when `TRIB_TRUST_PROXY=1`.
pub(crate) fn client_ip(parts: &Parts, trust_proxy: bool) -> Option<String> {
    let forwarded = trust_proxy
        .then(|| parts.headers.get("x-forwarded-for")?.to_str().ok())
        .flatten()
        .and_then(|v| v.split(',').next())
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty());
    let peer = parts
        .extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip().to_string());
    forwarded.or(peer)
}

/// The peer address, or the first `X-Forwarded-For` hop when `TRIB_TRUST_PROXY=1`.
pub struct ClientIp(pub Client);

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, Response> {
        let ip = client_ip(parts, st.trust_proxy);
        // A key's name is the via label on everything its request does. A bad key is
        // ignored here: `AuthUser` rejects it.
        if let Some(secret) = bearer_from(&parts.headers)
            && let Ok(KeyAuth(_, token)) = key_auth(parts, st, secret).await
        {
            return Ok(ClientIp(Client::key(ip, token.name)));
        }
        Ok(ClientIp(Client::web(ip)))
    }
}

/// Marks a request that acts as the owner because it carried no session or key.
#[derive(Clone)]
struct NoLogin;

/// A logged-in user, from the session cookie or an API key. In no-login mode, else the owner.
pub struct AuthUser(pub User);

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, Response> {
        if let Some(secret) = bearer_from(&parts.headers) {
            return key_auth(parts, st, secret)
                .await
                .map(|KeyAuth(user, _)| AuthUser(user))
                .map_err(error_response);
        }
        let session = match token_from(&parts.headers) {
            Some(token) => {
                st.db
                    .read(move |tx| auth::authenticate(tx, &token, now()))
                    .await
            }
            None => Err(Error::Unauthenticated),
        };
        match session {
            Err(Error::Unauthenticated) if st.no_login => {
                let owner = st.db.read(users::owner).await.map_err(error_response)?;
                parts.extensions.insert(NoLogin);
                Ok(AuthUser(owner))
            }
            other => other.map(AuthUser).map_err(error_response),
        }
    }
}

/// Like `AuthUser` but only the session cookie counts: neither a key nor a request without
/// sign-in can make or revoke keys.
pub struct SessionUser(pub User);

impl FromRequestParts<AppState> for SessionUser {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, Response> {
        if bearer_from(&parts.headers).is_some() {
            return Err(session_required(
                "API keys can't make or revoke keys. Do that in the browser.",
            ));
        }
        signed_in(
            parts,
            st,
            "Without sign-in, keys can't be made or revoked here. Run trib user create-key on this machine.",
        )
        .await
        .map(SessionUser)
    }
}

/// The user of a real session or key, never the owner of a request without sign-in.
async fn signed_in(parts: &mut Parts, st: &AppState, refusal: &str) -> Result<User, Response> {
    let AuthUser(user) = AuthUser::from_request_parts(parts, st).await?;
    if parts.extensions.get::<NoLogin>().is_some() {
        return Err(session_required(refusal));
    }
    Ok(user)
}

/// Guards the routes that make accounts, passwords and sign-in links: they would outlive
/// `--no-login`. A route layer, so no handler checks it.
pub struct AccountAdmin;

impl FromRequestParts<AppState> for AccountAdmin {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, Response> {
        signed_in(
            parts,
            st,
            "Without sign-in, accounts can't be managed here. Use trib user on this machine.",
        )
        .await
        .map(|_| AccountAdmin)
    }
}

fn session_required(message: &str) -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(json!({ "code": "session_required", "message": message })),
    )
        .into_response()
}

fn user_json(u: &User) -> Value {
    json!({
        "id": u.id.0,
        "username": u.username,
        "display_name": u.display_name,
        "email": u.email,
        "is_site_admin": u.is_site_admin,
        "must_change_password": u.must_change_password,
    })
}

#[derive(Deserialize)]
pub struct LoginBody {
    username: String,
    password: String,
}

pub async fn login(
    State(st): State<AppState>,
    ClientIp(client): ClientIp,
    Json(body): Json<LoginBody>,
) -> Response {
    let _one_hash_at_a_time = st.hash_gate.acquire().await;
    let outcome = st
        .db
        .write(move |tx| auth::login(tx, &body.username, &body.password, &client, now()))
        .await;
    match outcome {
        Err(e) => error_response(e),
        Ok(LoginOutcome::Success { user, token }) => (
            [(
                header::SET_COOKIE,
                set_cookie(&token, SESSION_SECS, st.secure_cookie),
            )],
            Json(json!({
                "user": user_json(&user),
                "max_upload_bytes": st.max_upload_bytes,
            })),
        )
            .into_response(),
        Ok(LoginOutcome::BadCredentials) => (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "code": "bad_credentials",
                "message": "Wrong username or password. Check both and try again.",
            })),
        )
            .into_response(),
        Ok(LoginOutcome::Locked { until }) => (
            StatusCode::LOCKED,
            Json(json!({
                "code": "locked",
                "message": "Too many failed attempts. This account is locked for a while.",
                "until": until,
            })),
        )
            .into_response(),
        Ok(LoginOutcome::Deactivated) => (
            StatusCode::FORBIDDEN,
            Json(json!({
                "code": "deactivated",
                "message": "This account is deactivated. Ask a site admin to turn it back on.",
            })),
        )
            .into_response(),
    }
}

/// The one answer for every link that cannot be used: unknown, used, expired or the person is
/// deactivated. It says nothing about which.
fn link_invalid() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(json!({
            "code": "link_invalid",
            "message": "This link has expired or was already used. Ask your admin for a new one.",
        })),
    )
        .into_response()
}

/// Public: whose sign-in link this is, so the page can say "Welcome, <name>" and tell them their
/// username.
pub async fn welcome_peek(State(st): State<AppState>, Path(token): Path<String>) -> Response {
    match st.db.read(move |tx| welcome::peek(tx, &token, now())).await {
        Ok(Some((display_name, username))) => {
            Json(json!({ "display_name": display_name, "username": username })).into_response()
        }
        Ok(None) => link_invalid(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct WelcomeBody {
    new_password: String,
}

/// Public: choose a password with a sign-in link. Signs the person in like `login` does.
pub async fn welcome_use(
    State(st): State<AppState>,
    ClientIp(client): ClientIp,
    Path(token): Path<String>,
    Json(body): Json<WelcomeBody>,
) -> Response {
    let _one_hash_at_a_time = st.hash_gate.acquire().await;
    let outcome = st
        .db
        .write(move |tx| welcome::use_link(tx, &token, &body.new_password, &client, now()))
        .await;
    match outcome {
        Err(e) => error_response(e),
        Ok(None) => link_invalid(),
        Ok(Some(w)) => (
            [(
                header::SET_COOKIE,
                set_cookie(&w.session, SESSION_SECS, st.secure_cookie),
            )],
            Json(json!({
                "user": user_json(&w.user),
                "max_upload_bytes": st.max_upload_bytes,
            })),
        )
            .into_response(),
    }
}

pub async fn logout(
    State(st): State<AppState>,
    ClientIp(client): ClientIp,
    headers: HeaderMap,
) -> Response {
    if let Some(token) = token_from(&headers)
        && let Err(e) = st
            .db
            .write(move |tx| auth::logout(tx, &token, &client, now()))
            .await
    {
        return error_response(e);
    }
    (
        [(header::SET_COOKIE, set_cookie("", 0, st.secure_cookie))],
        Json(json!({ "ok": true })),
    )
        .into_response()
}

pub async fn me(State(st): State<AppState>, AuthUser(user): AuthUser) -> Json<Value> {
    Json(json!({
        "user": user_json(&user),
        "max_upload_bytes": st.max_upload_bytes,
        "no_login": st.no_login,
    }))
}

#[derive(Deserialize)]
pub struct ProfileBody {
    display_name: String,
    #[serde(default)]
    email: String,
}

pub async fn update_profile(
    State(st): State<AppState>,
    ClientIp(client): ClientIp,
    AuthUser(user): AuthUser,
    Json(body): Json<ProfileBody>,
) -> Response {
    let id = user.id;
    match st
        .db
        .write(move |tx| {
            auth::update_profile(tx, id, &body.display_name, &body.email, &client, now())
        })
        .await
    {
        Ok(user) => Json(json!({ "user": user_json(&user) })).into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct PasswordBody {
    current_password: Option<String>,
    new_password: String,
}

/// The one call a forced-change user may make, so it skips the `AuthUser` guard.
pub async fn change_password(
    State(st): State<AppState>,
    ClientIp(client): ClientIp,
    headers: HeaderMap,
    Json(body): Json<PasswordBody>,
) -> Response {
    let Some(token) = token_from(&headers) else {
        return error_response(Error::Unauthenticated);
    };
    let _one_hash_at_a_time = st.hash_gate.acquire().await;
    let outcome = st
        .db
        .write(move |tx| {
            let user = auth::authenticate_any(tx, &token, now())?;
            auth::change_password(
                tx,
                user.id,
                body.current_password.as_deref(),
                &body.new_password,
                &token,
                &client,
                now(),
            )
        })
        .await;
    match outcome {
        Err(e) => error_response(e),
        Ok(PasswordOutcome::Changed { ended }) => {
            Json(json!({ "ok": true, "sessions_ended": ended })).into_response()
        }
        Ok(PasswordOutcome::WrongCurrent) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "code": "wrong_password",
                "message": "That is not your current password. Check it and try again.",
            })),
        )
            .into_response(),
        Ok(PasswordOutcome::Locked { until }) => (
            StatusCode::LOCKED,
            Json(json!({
                "code": "locked",
                "message": "Too many failed attempts. This account is locked for a while.",
                "until": until,
            })),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, header};
    use tower::ServiceExt;

    use crate::api::{ApiConfig, router};
    use crate::domain::auth::create_user;
    use crate::store::sqlite::Db;

    async fn login_cookie_header(base_url: &str) -> String {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            create_user(tx, "alice", "Alice", "correct horse battery", true, 100).map(|_| ())
        })
        .await
        .unwrap();
        let cfg = ApiConfig {
            base_url: base_url.into(),
            trust_proxy: false,
        };
        let req = Request::post("/api/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                r#"{"username":"alice","password":"correct horse battery"}"#,
            ))
            .unwrap();
        let res = router(db, cfg).unwrap().oneshot(req).await.unwrap();
        res.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .to_string()
    }

    #[tokio::test]
    async fn cookie_is_secure_only_on_an_https_base_url() {
        let https = login_cookie_header("https://wiki.example.com").await;
        assert!(https.contains("; Secure;"), "{https}");
        let http = login_cookie_header("http://wiki.lan:8080").await;
        assert!(!http.contains("Secure"), "{http}");
        for c in [https, http] {
            assert!(
                c.contains("HttpOnly;") && c.ends_with("SameSite=Lax"),
                "{c}"
            );
        }
    }
}
