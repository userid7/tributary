//! The MCP server (SPEC section 12). Streamable HTTP at `POST /mcp`, stateless, Bearer key.
//! Thin like the JSON API: parse, call the same `domain` functions, serialise. Permissions
//! are checked there. Each tool runs as the key's owner, read fresh on every request.
//!
//! Adding tools (tickets 10 and 11): make a file with its own
//! `#[tool_router(router = xyz_router, vis = "pub(super)")] impl Wiki { ... }` block and add
//! `+ Self::xyz_router()` to `Wiki::new`. No other shared file changes.

mod comments;
mod files;
mod notify;
mod read;
mod spaces;
mod sprints;
mod tickets;
mod write;

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorCode,
    Implementation, InitializeRequestParams, InitializeResult, JsonObject, ServerCapabilities,
    ServerConfig, Tool,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::transport::IntoTransport;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData, ServerHandler, ServiceExt, tool_handler};

use crate::api::{ServeMode, authenticate_key, bearer_from, client_ip, error_response, now};
use crate::domain::auth::Client;
use crate::domain::{Error, UserId};
use crate::domain::{tokens, users};
use crate::store::blobs::FsBlobs;
use crate::store::sqlite::Db;
use crate::store::{ApiToken, User};

/// Agent guide: the server `instructions` and the body of `GET /SKILL.md`.
pub const SKILL: &str = include_str!("../../SKILL.md");

/// Longest client name or version kept. Both are self-reported and go into the audit log.
const CLIENT_FIELD_MAX: usize = 100;

#[derive(Clone)]
pub struct Wiki {
    db: Db,
    /// The server's address. `None` for `trib mcp` without `TRIB_BASE_URL`.
    base_url: Option<String>,
    /// Tools answer web addresses: there is an address and a web app behind it.
    links: bool,
    /// `trib mcp`: the one person every call acts as. HTTP callers come with their request.
    stdio_user: Option<UserId>,
    blobs: Arc<FsBlobs>,
    max_upload_bytes: u64,
    tool_router: ToolRouter<Wiki>,
    /// The name and label a caller without a key last announced. A stateless server keeps no
    /// session, so like callers that share one key, the last to initialize names them all.
    keyless: Arc<Mutex<Option<Announced>>>,
}

/// A client's own `clientInfo`: the name, and the name with its version for the audit log.
#[derive(Clone)]
struct Announced {
    name: String,
    label: String,
}

impl Wiki {
    fn new(
        db: Db,
        base_url: Option<&str>,
        links: bool,
        blobs: Arc<FsBlobs>,
        max_upload_bytes: u64,
    ) -> Self {
        Self {
            db,
            base_url: base_url.map(|u| u.trim_end_matches('/').to_string()),
            links,
            stdio_user: None,
            blobs,
            max_upload_bytes,
            keyless: Default::default(),
            tool_router: Self::spaces_router()
                + Self::read_router()
                + Self::write_router()
                + Self::comments_router()
                + Self::files_router()
                + Self::notify_router()
                + Self::tickets_router()
                + Self::sprints_router(),
        }
    }
}

impl Wiki {
    /// `path` as a web address, or `None` when no page would open.
    fn web_url(&self, path: &str) -> Option<String> {
        let base = self.base_url.as_ref().filter(|_| self.links)?;
        Some(format!("{base}{path}"))
    }

    /// The server `trib mcp` runs: the same tools, acting as `user`.
    pub fn stdio(
        db: Db,
        base_url: Option<&str>,
        blobs: Arc<FsBlobs>,
        max_upload_bytes: u64,
        user: UserId,
    ) -> Self {
        Self {
            stdio_user: Some(user),
            ..Self::new(db, base_url, true, blobs, max_upload_bytes)
        }
    }

    /// Serves one MCP session until the client closes it. Standard input and output are
    /// `transport::stdio()`; only JSON-RPC is written to the transport.
    pub async fn serve_session<T, E, A>(
        self,
        transport: T,
    ) -> Result<(), Box<dyn std::error::Error>>
    where
        T: IntoTransport<RoleServer, E, A>,
        E: std::error::Error + Send + Sync + 'static,
    {
        self.serve(transport).await?.waiting().await?;
        Ok(())
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Wiki {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("tributary", env!("CARGO_PKG_VERSION")))
            .with_instructions(SKILL)
    }

    /// A tool that fails (not found, no access, bad input, stale `base_version`) answers with
    /// `isError: true` and the message as text, so the agent reads it. Only an unknown tool or a
    /// bad key stays a JSON-RPC error.
    async fn call_tool(
        &self,
        mut request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let known = self.tool_router.has_route(&request.name);
        if let Some(tool) = self.tool_router.get(&request.name) {
            let args = request.arguments.get_or_insert_default();
            space_alias(tool, args);
            if let Some(message) = unknown_param(tool, args)
                .or_else(|| missing_param(tool, args))
                .or_else(|| wrong_type(tool, args))
            {
                return Ok(CallToolResult::error(vec![ContentBlock::text(message)]).into());
            }
        }
        let ctx = ToolCallContext::new(self, request, context);
        match self.tool_router.call(ctx).await {
            Err(e)
                if known
                    && matches!(
                        e.code,
                        ErrorCode::INVALID_PARAMS | ErrorCode::INTERNAL_ERROR
                    ) =>
            {
                let mut failed =
                    CallToolResult::error(vec![ContentBlock::text(e.message.to_string())]);
                failed.structured_content = e.data;
                Ok(failed.into())
            }
            done => done,
        }
    }

    /// The name and version a client announces here are the only ones a stateless server
    /// sees for a legacy client, so a new name is recorded now.
    async fn initialize(
        &self,
        request: InitializeRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<InitializeResult, ErrorData> {
        let info = &request.client_info;
        self.note_client(&context, Some(announced(info))).await?;
        self.negotiate_initialize(&request)
    }
}

/// Who is calling: the key's owner, the key, and the request's address. No key means the owner
/// of a no-login instance.
#[derive(Clone)]
struct Caller {
    user: User,
    token: Option<ApiToken>,
    ip: Option<String>,
}

impl Wiki {
    async fn caller(&self, context: &RequestContext<RoleServer>) -> Result<Caller, ErrorData> {
        if let Some(id) = self.stdio_user {
            // Read fresh, like a key's owner: a deactivation takes effect on the next call.
            let user = self
                .db
                .read(move |tx| {
                    tx.user(id)?
                        .filter(|u| u.deactivated_at.is_none())
                        .ok_or(Error::Unauthenticated)
                })
                .await
                .map_err(tool_error)?;
            return Ok(Caller {
                user,
                token: None,
                ip: None,
            });
        }
        context
            .extensions
            .get::<axum::http::request::Parts>()
            .and_then(|p| p.extensions.get::<Caller>())
            .cloned()
            .ok_or_else(|| ErrorData::invalid_request("Missing or invalid API key.", None))
    }

    /// The owner and the `Client` (via = key name, agent = announced name and version) for
    /// everything a tool does. A client that announces itself on every request (`_meta`,
    /// newer protocol) is used and recorded; otherwise the name this key last announced at
    /// `initialize` is used, without its version. Without a key, via is the client's own name.
    async fn acting(
        &self,
        context: &RequestContext<RoleServer>,
    ) -> Result<(User, Client), ErrorData> {
        let said = context.meta.client_info().map(|i| announced(&i));
        let caller = self.note_client(context, said.clone()).await?;
        let client = match caller.token {
            Some(token) => Client {
                agent: said.map(|a| a.label).or(token.client_last_seen.clone()),
                ..Client::key(caller.ip, token.name)
            },
            None => {
                let said = said.or_else(|| self.keyless.lock().ok().and_then(|k| k.clone()));
                let via = via_name(said.as_ref().map_or("", |a| &a.name));
                Client {
                    agent: said.map(|a| a.label),
                    ..Client::key(caller.ip, via)
                }
            }
        };
        Ok((caller.user, client))
    }

    /// Writes `token.client_seen` when the key meets a client name it has not used before.
    /// Without a key there is nothing to write, only the name to remember.
    // shortcut: two first calls at the same moment can both write the event, once per key and name.
    async fn note_client(
        &self,
        context: &RequestContext<RoleServer>,
        said: Option<Announced>,
    ) -> Result<Caller, ErrorData> {
        let caller = self.caller(context).await?;
        let Some(said) = said else {
            return Ok(caller);
        };
        let Some(token) = caller.token.clone() else {
            if let Ok(mut k) = self.keyless.lock() {
                *k = Some(said);
            }
            return Ok(caller);
        };
        let name = said.label.split(' ').next().unwrap_or_default().to_string();
        if token.client_last_seen.as_deref() != Some(name.as_str()) {
            let (c, user) = (
                Client {
                    agent: Some(said.label),
                    ..Client::key(caller.ip.clone(), token.name.clone())
                },
                caller.user.clone(),
            );
            self.db
                .write(move |tx| tokens::note_client(tx, &user, &token, &c, &name, now()))
                .await
                .map_err(tool_error)?;
        }
        Ok(caller)
    }
}

fn announced(info: &Implementation) -> Announced {
    Announced {
        name: info.name.clone(),
        label: client_label(&info.name, &info.version),
    }
}

/// The via label of an agent without a key. "web" and "cli" mean a person, so no agent gets them.
fn via_name(client: &str) -> String {
    let name: String = client.trim().chars().take(CLIENT_FIELD_MAX).collect();
    match name.to_ascii_lowercase().as_str() {
        "" | "web" | "cli" => "MCP client".into(),
        _ => name,
    }
}

/// `name version` with both parts bounded and the name free of spaces (it is the key for
/// "has this key seen this client before", and a space separates it from the version).
fn client_label(name: &str, version: &str) -> String {
    let clip = |s: &str| s.trim().chars().take(CLIENT_FIELD_MAX).collect::<String>();
    let name = clip(name).replace(' ', "-");
    match clip(version).as_str() {
        "" => name,
        v => format!("{name} {v}"),
    }
}

/// Page tools name the space `space`, ticket and sprint tools `space_key`. Either spelling is
/// renamed to the one the tool's schema has.
fn space_alias(tool: &Tool, args: &mut JsonObject) {
    let Some(props) = tool
        .input_schema
        .get("properties")
        .and_then(|p| p.as_object())
    else {
        return;
    };
    for (name, other) in [("space", "space_key"), ("space_key", "space")] {
        if props.contains_key(name)
            && !args.contains_key(name)
            && let Some(value) = args.remove(other)
        {
            args.insert(name.to_string(), value);
        }
    }
}

/// An argument the tool does not take is refused, so a misspelled one is never silently dropped.
fn unknown_param(tool: &Tool, args: &JsonObject) -> Option<String> {
    let props = tool
        .input_schema
        .get("properties")
        .and_then(|p| p.as_object());
    let name = args
        .keys()
        .find(|k| !props.is_some_and(|p| p.contains_key(*k)))?;
    let takes: Vec<&str> = props
        .into_iter()
        .flat_map(|p| p.keys())
        .map(String::as_str)
        .collect();
    if matches!(name.as_str(), "space" | "space_key")
        && (takes.contains(&"space") || takes.contains(&"space_key"))
    {
        return Some("Give space or space_key, not both.".into());
    }
    let takes = match takes.as_slice() {
        [] => "It takes no arguments.".to_string(),
        t => format!("It takes: {}.", t.join(", ")),
    };
    Some(format!("{} does not take `{name}`. {takes}", tool.name))
}

/// A short message for the first required parameter that is absent, with the schema's own
/// description of it, so the agent does not get rmcp's "failed to deserialize parameters".
fn missing_param(tool: &Tool, args: &JsonObject) -> Option<String> {
    let name = tool
        .input_schema
        .get("required")?
        .as_array()?
        .iter()
        .filter_map(|n| n.as_str())
        .find(|n| !args.contains_key(*n))?;
    let about = tool
        .input_schema
        .get("properties")
        .and_then(|p| p.get(name))
        .and_then(|p| p.get("description"))
        .and_then(|d| d.as_str())
        .map(|d| format!(" {}.", d.trim_end_matches('.')))
        .unwrap_or_default();
    Some(format!(
        "The {name} parameter is missing.{about} Add it and call {} again.",
        tool.name
    ))
}

/// A short message for the first argument whose JSON type the tool's schema does not allow, such as
/// a string where `page_id` is an integer. (rmcp's own message names no parameter.)
fn wrong_type(tool: &Tool, args: &JsonObject) -> Option<String> {
    let props = tool.input_schema.get("properties")?.as_object()?;
    args.iter().find_map(|(name, value)| {
        let allowed = props.get(name)?.get("type")?;
        let allowed: Vec<&str> = match allowed {
            serde_json::Value::String(s) => vec![s.as_str()],
            serde_json::Value::Array(a) => a.iter().filter_map(|v| v.as_str()).collect(),
            _ => return None,
        };
        let got = match value {
            serde_json::Value::Null => "null",
            serde_json::Value::Bool(_) => "boolean",
            serde_json::Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
            serde_json::Value::Number(_) => "number",
            serde_json::Value::String(_) => "string",
            serde_json::Value::Array(_) => "array",
            serde_json::Value::Object(_) => "object",
        };
        if allowed
            .iter()
            .any(|a| *a == got || (*a == "number" && got == "integer"))
        {
            return None;
        }
        let words = |t: &str| match t {
            "integer" => "an integer",
            "number" => "a number",
            "string" => "a string",
            "boolean" => "a boolean",
            "array" => "a list",
            "null" => "null",
            _ => "an object",
        };
        let want: Vec<&str> = allowed
            .iter()
            .filter(|a| **a != "null")
            .map(|a| words(a))
            .collect();
        Some(format!(
            "The {name} parameter must be {}, not {}. Fix it and call {} again.",
            want.join(" or "),
            words(got),
            tool.name
        ))
    })
}

/// Domain errors for a tool. `call_tool` turns them into `isError` results. The text is for the
/// agent: it says what to do next.
fn tool_error(e: Error) -> ErrorData {
    match e {
        Error::Unauthenticated | Error::PasswordChangeRequired => {
            ErrorData::invalid_request("Missing or invalid API key.", None)
        }
        Error::NotFound | Error::Forbidden => ErrorData::invalid_params(
            "Not found. Check the key or id, and that you can see it.",
            None,
        ),
        Error::RoleTooLow => ErrorData::invalid_params(
            "Your role in this space does not allow that. Ask a space admin for the editor role.",
            None,
        ),
        Error::BadRequest(m) => ErrorData::invalid_params(m, None),
        Error::PayloadTooLarge(m) | Error::Invalid(m) => ErrorData::invalid_params(m, None),
        Error::Conflict { current } => ErrorData::invalid_params(
            format!(
                "Conflict: the page is at version {current}. Read it again, merge your change and save with base_version {current}."
            ),
            Some(serde_json::json!({ "current": current })),
        ),
        Error::Storage(_) => ErrorData::internal_error("Internal error. Try again.", None),
    }
}

#[derive(Clone)]
struct McpState {
    db: Db,
    trust_proxy: bool,
    no_login: bool,
}

/// 401 with `WWW-Authenticate: Bearer` for a missing, unknown or revoked key, a deactivated
/// owner, or an owner who must still change a temporary password. In no-login mode a request
/// without a key acts as the owner; a bad key is still refused.
async fn bearer(State(st): State<McpState>, req: Request, next: Next) -> Response {
    let (mut parts, body) = req.into_parts();
    let found = match bearer_from(&parts.headers) {
        Some(secret) => authenticate_key(&st.db, secret)
            .await
            .map(|(user, token)| (user, Some(token))),
        None if st.no_login => st.db.read(users::owner).await.map(|user| (user, None)),
        None => return unauthorized(),
    };
    match found {
        Ok((user, token)) => {
            let ip = client_ip(&parts, st.trust_proxy);
            parts.extensions.insert(Caller { user, token, ip });
            next.run(Request::from_parts(parts, body)).await
        }
        Err(Error::Storage(_)) => error_response(Error::Storage("mcp auth".into())),
        Err(_) => unauthorized(),
    }
}

fn unauthorized() -> Response {
    let mut res = error_response(Error::Unauthenticated);
    res.headers_mut()
        .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    res
}

async fn skill() -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/markdown; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=300"),
        ],
        SKILL,
    )
        .into_response()
}

/// `/mcp` (Bearer key, outside the CSRF layer: it takes no cookie) and `GET /SKILL.md`.
pub fn router(
    db: Db,
    base_url: &str,
    (hosts, origins): (Vec<String>, Vec<String>),
    trust_proxy: bool,
    mode: &ServeMode,
    blobs: Arc<FsBlobs>,
    max_upload_bytes: u64,
) -> Router {
    let (no_login, headless) = (mode.no_login, mode.headless);
    let cfg = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_allowed_hosts(hosts)
        .with_allowed_origins(origins);
    let wiki = Wiki::new(
        db.clone(),
        Some(base_url),
        !headless,
        blobs,
        max_upload_bytes,
    );
    let svc = StreamableHttpService::new(
        move || Ok(wiki.clone()),
        Arc::new(NeverSessionManager::default()),
        cfg,
    );
    let router = Router::new()
        .route_service("/mcp", svc)
        .layer(middleware::from_fn_with_state(
            McpState {
                db,
                trust_proxy,
                no_login,
            },
            bearer,
        ));
    // A headless server serves no pages; the guide still travels as the MCP `instructions`.
    if headless {
        router
    } else {
        router.route("/SKILL.md", get(skill))
    }
}

#[cfg(test)]
mod read_tests;
#[cfg(test)]
mod stdio_tests;
#[cfg(test)]
mod tests;
