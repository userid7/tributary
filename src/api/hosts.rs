//! The names this server answers to (SPEC section 13, "Personal and agent-only use").

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

/// How `trib serve` was started, beyond the environment settings. All empty for a team instance.
#[derive(Debug, Clone, Default)]
pub struct ServeMode {
    /// Origins of this machine's own addresses, trusted besides the base URL.
    pub local_origins: Vec<String>,
    /// Extra host names accepted in a `Host` header.
    pub local_hosts: Vec<String>,
    /// Requests without a session or key act as the owner, and every `Host` is checked.
    pub no_login: bool,
    /// No web app: `/mcp`, `/api`, `/files` and `/health` only.
    pub headless: bool,
}

/// A `Host` value without port or brackets, lowercase.
pub(crate) fn host_name(host: &str) -> String {
    without_port(host)
        .unwrap_or(host)
        .trim_matches(['[', ']'])
        .to_ascii_lowercase()
}

/// The no-login Host check (DNS rebinding): exactly one `Host`, and one of ours. No cookie
/// protects these routes, so a foreign name is refused before any handler runs.
pub(crate) async fn known_host(
    State(names): State<Arc<Vec<String>>>,
    req: Request,
    next: Next,
) -> Response {
    let mut all = req.headers().get_all(header::HOST).iter();
    let host = all.next().and_then(|h| h.to_str().ok());
    match (host, all.next()) {
        (Some(h), None) if names.contains(&host_name(h)) => next.run(req).await,
        _ => (
            StatusCode::FORBIDDEN,
            "This Tributary does not answer to that host name. Open it by its own address, or set TRIB_BASE_URL.",
        )
            .into_response(),
    }
}

/// `(hosts, origins)` that count as this server. The CSRF layer and the MCP Host/Origin check
/// both read it, so the two lists cannot drift.
pub(crate) fn trusted(base_url: &str, mode: &ServeMode) -> (Vec<String>, Vec<String>) {
    let mut origins = vec![base_url.trim_end_matches('/').to_string()];
    origins.extend(mode.local_origins.iter().cloned());
    let mut hosts = Vec::new();
    for origin in &origins {
        let authority = origin.split_once("://").map_or(&**origin, |(_, rest)| rest);
        let authority = authority.split('/').next().unwrap_or_default();
        hosts.push(authority.to_string());
        // `[::1]:8080` and `host:8080` lose the port; a Host header without one is still ours.
        if let Some(bare) = without_port(authority) {
            hosts.push(bare.to_string());
        }
    }
    hosts.extend(["localhost", "127.0.0.1", "::1"].map(String::from));
    hosts.extend(mode.local_hosts.iter().cloned());
    hosts.dedup();
    (hosts, origins)
}

fn without_port(authority: &str) -> Option<&str> {
    authority
        .rsplit_once(':')
        .filter(|(h, p)| {
            !h.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) && !h.ends_with(':')
        })
        .map(|(h, _)| h)
}
