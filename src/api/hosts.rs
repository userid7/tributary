//! The names this server answers to (SPEC section 13, "Personal and agent-only use").

/// How `trib serve` was started, beyond the environment settings. All empty for a team instance.
#[derive(Debug, Clone, Default)]
pub struct ServeMode {
    /// Origins of this machine's own addresses, trusted besides the base URL.
    pub local_origins: Vec<String>,
    /// Extra host names accepted in a `Host` header.
    pub local_hosts: Vec<String>,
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
