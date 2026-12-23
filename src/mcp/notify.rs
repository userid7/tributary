//! `watch_page`, `unwatch_page`, `list_notifications` and `mark_notifications_read`. They call
//! the same `domain::notify` functions as the JSON API, as the key's owner.

use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};

use super::{Wiki, tool_error};
use crate::api::now;
use crate::domain::PageId;
use crate::domain::notify;
use crate::domain::pages;
use crate::domain::spaces::Role;

#[derive(Deserialize, schemars::JsonSchema)]
pub struct WatchParams {
    /// Page id.
    page_id: i64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct WatchOutput {
    ok: bool,
    watching: bool,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct ListNotificationsParams {
    /// Only unread ones. Default false.
    unread_only: Option<bool>,
    /// 1 to 100, default 30.
    limit: Option<i64>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct MarkReadParams {
    /// Notification ids to mark read. Ids that are not yours are ignored.
    ids: Option<Vec<i64>>,
    /// Mark every notification read. Use this or `ids`.
    all: Option<bool>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct NotificationActor {
    username: String,
    display_name: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct NotificationItem {
    id: i64,
    /// `edit`, `comment`, `reply` or `mention`.
    kind: String,
    page_id: i64,
    space: String,
    title: String,
    version: Option<i64>,
    comment_id: Option<i64>,
    actor: NotificationActor,
    /// The key name when an agent did it, else null.
    via: Option<String>,
    created_at: i64,
    read: bool,
    /// How many saves an `edit` notification covers (collapsed edits); 1 otherwise.
    edit_count: i64,
    /// The first version a collapsed `edit` covers; equals `version` for a single save.
    from_version: Option<i64>,
    /// Distinct actors other than the shown actor across collapsed `edit` versions; 0 otherwise.
    others_count: i64,
    /// First 140 characters of the comment's Markdown for comment/reply/comment-mention rows.
    snippet: Option<String>,
    /// `TRIB_BASE_URL` + the page path, then `#v<version>` (the diff of that version) or
    /// `#comment-<id>`.
    url: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ListNotificationsOutput {
    notifications: Vec<NotificationItem>,
    has_more: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct MarkReadOutput {
    count: i64,
}

#[tool_router(router = notify_router, vis = "pub(super)")]
impl Wiki {
    #[tool(
        description = "Watch a page you can see: you are told in your inbox when it changes. It also works for a ticket: pass the ticket's page_id. Watching again is fine. You already watch pages you create, edit or comment on."
    )]
    async fn watch_page(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(params): Parameters<WatchParams>,
    ) -> Result<Json<WatchOutput>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        self.db
            .write(move |tx| {
                let id = PageId(params.page_id);
                let key = pages::page_space_key(tx, &user, id, Role::Viewer)?;
                notify::watch_page(tx, &user, &key, id)
            })
            .await
            .map_err(tool_error)?;
        Ok(Json(WatchOutput {
            ok: true,
            watching: true,
        }))
    }

    #[tool(
        description = "Stop watching a page or a ticket (pass its page_id). Unwatching a page you do not watch is fine."
    )]
    async fn unwatch_page(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(params): Parameters<WatchParams>,
    ) -> Result<Json<WatchOutput>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        self.db
            .write(move |tx| {
                let id = PageId(params.page_id);
                let key = pages::page_space_key(tx, &user, id, Role::Viewer)?;
                notify::unwatch_page(tx, &user, &key, id)
            })
            .await
            .map_err(tool_error)?;
        Ok(Json(WatchOutput {
            ok: true,
            watching: false,
        }))
    }

    #[tool(
        description = "List your notifications, newest first: people changed, commented on or mentioned you on pages you can still see. Each has a url to open the change.",
        annotations(read_only_hint = true)
    )]
    async fn list_notifications(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(params): Parameters<ListNotificationsParams>,
    ) -> Result<Json<ListNotificationsOutput>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let limit = params.limit.map(|l| u32::try_from(l).unwrap_or(0));
        let inbox = self
            .db
            .read(move |tx| {
                notify::list_notifications(
                    tx,
                    &user,
                    params.unread_only.unwrap_or(false),
                    None,
                    limit,
                )
            })
            .await
            .map_err(tool_error)?;
        let notifications = inbox
            .items
            .into_iter()
            .map(|n| {
                let anchor = match (n.comment, n.version) {
                    (Some(c), _) => format!("#comment-{}", c.0),
                    (None, Some(v)) => format!("#v{v}"),
                    (None, None) => String::new(),
                };
                NotificationItem {
                    id: n.id,
                    kind: n.kind.as_str().into(),
                    page_id: n.page.0,
                    url: format!(
                        "{}{}{anchor}",
                        self.base_url,
                        pages::page_path(&n.space_key, n.page, &n.slug)
                    ),
                    space: n.space_key,
                    title: n.title,
                    version: n.version.map(i64::from),
                    comment_id: n.comment.map(|c| c.0),
                    actor: NotificationActor {
                        username: n.actor_username,
                        display_name: n.actor_display_name,
                    },
                    via: n.via,
                    created_at: n.created_at,
                    read: n.read_at.is_some(),
                    edit_count: i64::from(n.edit_count),
                    from_version: n.from_version.map(i64::from),
                    others_count: i64::from(n.others_count),
                    snippet: n.snippet,
                }
            })
            .collect();
        Ok(Json(ListNotificationsOutput {
            notifications,
            has_more: inbox.next_cursor.is_some(),
        }))
    }

    #[tool(
        description = "Mark notifications read: pass ids, or all: true. Returns how many changed. Ids that are not yours are ignored."
    )]
    async fn mark_notifications_read(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(params): Parameters<MarkReadParams>,
    ) -> Result<Json<MarkReadOutput>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let count = self
            .db
            .write(move |tx| {
                notify::mark_read(
                    tx,
                    &user,
                    params.ids.as_deref(),
                    params.all.unwrap_or(false),
                    now(),
                )
            })
            .await
            .map_err(tool_error)?;
        Ok(Json(MarkReadOutput {
            count: i64::from(count),
        }))
    }
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};

    use crate::domain::auth::Client;
    use crate::domain::pages::create_page;
    use crate::mcp::tests::{Fixture, fixture, mcp};

    async fn call(f: &Fixture, tool: &str, args: Value) -> (StatusCode, Value) {
        let body = json!({
            "jsonrpc": "2.0", "id": 11, "method": "tools/call",
            "params": { "name": tool, "arguments": args },
        });
        let (s, v, _) = mcp(&f.app, Some(&f.key), &[], body).await;
        (s, v)
    }

    #[tokio::test]
    async fn watch_and_unwatch_page_follow_visibility() {
        let f = fixture().await;
        // Bob is a viewer in eng and has no role in ops.
        let (eng, ops) =
            f.db.write(|tx| {
                let a = tx.user_by_name("alice")?.unwrap();
                let c = Client::web(None);
                let e = create_page(tx, &a, "eng", None, "Runbook", "b", "", &c, 5)?;
                let o = create_page(tx, &a, "ops", None, "Secret", "b", "", &c, 5)?;
                Ok((e.page.id, o.page.id))
            })
            .await
            .unwrap();
        let bob =
            f.db.read(|tx| Ok(tx.user_by_name("bob")?.unwrap()))
                .await
                .unwrap();

        let (s, v) = call(&f, "watch_page", json!({ "page_id": eng.0 })).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(
            v["result"]["structuredContent"],
            json!({ "ok": true, "watching": true })
        );
        assert!(
            f.db.read(move |tx| tx.watch_state(eng, bob.id))
                .await
                .unwrap()
                .you
        );

        let (_, v) = call(&f, "unwatch_page", json!({ "page_id": eng.0 })).await;
        assert_eq!(
            v["result"]["structuredContent"],
            json!({ "ok": true, "watching": false })
        );

        // No role, and a page that does not exist, give the same answer.
        let (_, missing) = call(&f, "watch_page", json!({ "page_id": 99999 })).await;
        assert!(missing["error"].is_object());
        for tool in ["watch_page", "unwatch_page"] {
            let (_, hidden) = call(&f, tool, json!({ "page_id": ops.0 })).await;
            assert_eq!(hidden["error"], missing["error"], "{tool}");
        }
    }

    #[tokio::test]
    async fn list_and_mark_notifications_with_links_and_visibility() {
        use crate::domain::pages::{delete_page, update_page};
        let f = fixture().await;
        let eng =
            f.db.write(|tx| {
                let a = tx.user_by_name("alice")?.unwrap();
                let p = create_page(
                    tx,
                    &a,
                    "eng",
                    None,
                    "Runbook",
                    "b",
                    "",
                    &Client::web(None),
                    5,
                )?;
                Ok(p.page.id)
            })
            .await
            .unwrap();
        call(&f, "watch_page", json!({ "page_id": eng.0 })).await;
        let alice_saves = |text: &'static str, base: u32, at: i64| {
            let db = f.db.clone();
            async move {
                db.write(move |tx| {
                    let a = tx.user_by_name("alice")?.unwrap();
                    let c = Client::key(None, "Claude Code".into());
                    update_page(tx, &a, "eng", eng, None, text, "", base, &c, at)
                })
                .await
                .unwrap();
            }
        };
        alice_saves("two", 1, 10).await;
        alice_saves("three", 2, 20).await;

        // Two saves, one unread line, linking to the diff of the newest version.
        let (s, v) = call(&f, "list_notifications", json!({})).await;
        assert_eq!(s, StatusCode::OK);
        let out = &v["result"]["structuredContent"];
        assert_eq!(out["has_more"], false);
        let list = out["notifications"].as_array().unwrap();
        assert_eq!(list.len(), 1);
        let n = &list[0];
        assert_eq!(n["kind"], "edit");
        assert_eq!(n["page_id"], eng.0);
        assert_eq!(
            (n["space"].as_str(), n["title"].as_str()),
            (Some("eng"), Some("Runbook"))
        );
        assert_eq!(n["version"], 3);
        assert_eq!(
            n["actor"],
            json!({ "username": "alice", "display_name": "Alice" })
        );
        assert_eq!(n["via"], "Claude Code");
        assert_eq!(n["read"], false);
        assert_eq!(n["edit_count"], 2);
        assert_eq!(n["from_version"], 2);
        assert_eq!(n["others_count"], 0);
        assert_eq!(n["snippet"], Value::Null);
        assert_eq!(
            n["url"],
            format!("https://wiki.example.com/s/eng/p/{}-runbook#v3", eng.0)
        );

        // A bad limit is an invalid-params error; unread_only works.
        let (_, bad) = call(&f, "list_notifications", json!({ "limit": 0 })).await;
        assert_eq!(bad["error"]["code"], -32602);
        let (_, v) = call(&f, "list_notifications", json!({ "unread_only": true })).await;
        assert_eq!(
            v["result"]["structuredContent"]["notifications"]
                .as_array()
                .unwrap()
                .len(),
            1
        );

        // Neither ids nor all is an error; an id that is not yours changes nothing.
        let (_, bad) = call(&f, "mark_notifications_read", json!({})).await;
        assert_eq!(bad["error"]["code"], -32602);
        let id = n["id"].as_i64().unwrap();
        let (_, v) = call(&f, "mark_notifications_read", json!({ "ids": [id + 1000] })).await;
        assert_eq!(v["result"]["structuredContent"]["count"], 0);
        let (_, v) = call(&f, "mark_notifications_read", json!({ "ids": [id] })).await;
        assert_eq!(v["result"]["structuredContent"]["count"], 1);
        let (_, v) = call(&f, "list_notifications", json!({ "unread_only": true })).await;
        assert_eq!(v["result"]["structuredContent"]["notifications"], json!([]));

        // A new save inserts a second row; mark all clears it; a trashed page hides the rest.
        alice_saves("four", 3, 30).await;
        let (_, v) = call(&f, "list_notifications", json!({})).await;
        assert_eq!(
            v["result"]["structuredContent"]["notifications"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let (_, v) = call(&f, "mark_notifications_read", json!({ "all": true })).await;
        assert_eq!(v["result"]["structuredContent"]["count"], 1);
        f.db.write(move |tx| {
            let a = tx.user_by_name("alice")?.unwrap();
            delete_page(tx, &a, "eng", eng, &Client::web(None), 40)
        })
        .await
        .unwrap();
        let (_, v) = call(&f, "list_notifications", json!({})).await;
        assert_eq!(v["result"]["structuredContent"]["notifications"], json!([]));
    }

    #[tokio::test]
    async fn add_comment_notifies_and_list_notifications_links_to_comment_anchor() {
        use crate::domain::comments::create_comment;
        use crate::domain::tokens::create_token;
        let f = fixture().await;
        // Alice creates a page and a top-level comment, then unwatches so she relies on
        // reply delivery when Bob replies via MCP. Also mint a key for Alice to read her inbox.
        let (eng, alice_c, alice_key) =
            f.db.write(|tx| {
                let a = tx.user_by_name("alice")?.unwrap();
                let c = Client::web(None);
                let p = create_page(tx, &a, "eng", None, "Runbook", "b", "", &c, 5)?;
                let ac = create_comment(tx, &a, "eng", p.page.id, None, "Question", &c, 6)?;
                crate::domain::notify::unwatch_page(tx, &a, "eng", p.page.id)?;
                let (_, key) = create_token(tx, &a, "Alice MCP", &c, 7)?;
                Ok((p.page.id, ac.id, key))
            })
            .await
            .unwrap();

        // Bob replies via MCP add_comment using his key "Claude Code".
        let (s, added) = call(
            &f,
            "add_comment",
            json!({ "page_id": eng.0, "markdown": "Answer via MCP", "parent_id": alice_c.0 }),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let reply_id = added["result"]["structuredContent"]["comment_id"]
            .as_i64()
            .unwrap();

        // Bob (the actor's own agent) gets nothing.
        let (_, bob_v) = call(&f, "list_notifications", json!({})).await;
        assert_eq!(
            bob_v["result"]["structuredContent"]["notifications"],
            json!([])
        );

        // Alice gets a "reply" notification with comment_id, via "Claude Code", and url ending in #comment-<id>.
        let (s, alice_v, _) = mcp(
            &f.app,
            Some(&alice_key),
            &[],
            json!({
                "jsonrpc": "2.0", "id": 12, "method": "tools/call",
                "params": { "name": "list_notifications", "arguments": {} },
            }),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let list = alice_v["result"]["structuredContent"]["notifications"]
            .as_array()
            .unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["kind"], "reply");
        assert_eq!(list[0]["comment_id"], reply_id);
        assert_eq!(list[0]["version"], Value::Null);
        assert_eq!(list[0]["via"], "Claude Code");
        assert_eq!(list[0]["others_count"], 0);
        assert_eq!(list[0]["snippet"], "Answer via MCP");
        assert_eq!(
            list[0]["actor"],
            json!({ "username": "bob", "display_name": "Bob" })
        );
        assert_eq!(
            list[0]["url"],
            format!(
                "https://wiki.example.com/s/eng/p/{}-runbook#comment-{}",
                eng.0, reply_id
            )
        );
    }
}
