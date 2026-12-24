//! `list_comments` and `add_comment`. They call the same domain functions as the JSON API,
//! as the key's owner, so a comment records "via <key name>" and audits `actor_via` and
//! `actor_client` with `space_id`.

use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};

use super::{Wiki, tool_error};
use crate::api::now;
use crate::domain::comments::{self, CommentView};
use crate::domain::pages;
use crate::domain::spaces::Role;
use crate::domain::{CommentId, PageId};

#[derive(Deserialize, schemars::JsonSchema)]
pub struct ListCommentsParams {
    /// Page id.
    page_id: i64,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct AddCommentParams {
    /// Page id.
    page_id: i64,
    /// Comment body in Markdown (up to 64 KB).
    markdown: String,
    /// Optional top-level comment id to reply to. Replies are one level deep.
    parent_id: Option<i64>,
    /// Optional text from the page to comment on (a new top-level comment, not a reply). It must read the
    /// same in the page's current text, without Markdown marks; otherwise the call fails and says so.
    quote: Option<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct CommentAuthorItem {
    id: i64,
    username: String,
    display_name: String,
}

/// The text a comment is on.
#[derive(Serialize, schemars::JsonSchema)]
pub struct AnchorItem {
    quote: String,
    /// Up to 32 characters of page text before the quote.
    prefix: String,
    /// Up to 32 characters of page text after the quote.
    suffix: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct CommentItem {
    id: i64,
    parent_id: Option<i64>,
    author: Option<CommentAuthorItem>,
    via: Option<String>,
    markdown: Option<String>,
    created_at: i64,
    edited_at: Option<i64>,
    deleted: bool,
    /// Present on a comment made on selected text.
    anchor: Option<AnchorItem>,
    /// True once such a comment was resolved.
    resolved: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct CommentThreadItem {
    id: i64,
    parent_id: Option<i64>,
    author: Option<CommentAuthorItem>,
    via: Option<String>,
    markdown: Option<String>,
    created_at: i64,
    edited_at: Option<i64>,
    deleted: bool,
    anchor: Option<AnchorItem>,
    resolved: bool,
    replies: Vec<CommentItem>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ListCommentsOutput {
    page_id: i64,
    comments: Vec<CommentThreadItem>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct AddCommentOutput {
    comment_id: i64,
    /// Mentioned usernames that exist but cannot see the space (nobody was notified for them).
    mentions_without_access: Vec<String>,
    /// `@names` in the comment that nobody has (nobody was pinged for them). The comment is still posted.
    unknown_mentions: Vec<String>,
    /// Said only when `unknown_mentions` is not empty: who to look up and how.
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
}

fn comment_item(c: CommentView) -> CommentItem {
    CommentItem {
        id: c.id.0,
        parent_id: c.parent_id.map(|p| p.0),
        author: c.author.map(|a| CommentAuthorItem {
            id: a.id.0,
            username: a.username,
            display_name: a.display_name,
        }),
        via: c.via,
        markdown: c.markdown,
        created_at: c.created_at,
        edited_at: c.edited_at,
        deleted: c.deleted,
        anchor: c.anchor.map(|a| AnchorItem {
            quote: a.quote,
            prefix: a.prefix,
            suffix: a.suffix,
        }),
        resolved: c.resolved_at.is_some(),
    }
}

#[tool_router(router = comments_router, vis = "pub(super)")]
impl Wiki {
    #[tool(
        description = "List threaded comments on a page you can see, oldest first, with one level of replies.",
        annotations(read_only_hint = true)
    )]
    async fn list_comments(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(params): Parameters<ListCommentsParams>,
    ) -> Result<Json<ListCommentsOutput>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let threads = self
            .db
            .read(move |tx| comments::list_comments_by_id(tx, &user, PageId(params.page_id)))
            .await
            .map_err(tool_error)?;
        Ok(Json(ListCommentsOutput {
            page_id: params.page_id,
            comments: threads
                .into_iter()
                .map(|t| {
                    let c = comment_item(t.comment);
                    CommentThreadItem {
                        id: c.id,
                        parent_id: c.parent_id,
                        author: c.author,
                        via: c.via,
                        markdown: c.markdown,
                        created_at: c.created_at,
                        edited_at: c.edited_at,
                        deleted: c.deleted,
                        anchor: c.anchor,
                        resolved: c.resolved,
                        replies: t.replies.into_iter().map(comment_item).collect(),
                    }
                })
                .collect(),
        }))
    }

    #[tool(
        description = "Add a comment or a one-level reply (parent_id) on a page you can see. Any space role including viewer can comment. Give quote to put the comment on text from the page (a new top-level comment). Returns the new comment_id. An @name that nobody has still posts the comment and comes back in unknown_mentions with a note: call list_people for the right username. mentions_without_access lists real people who cannot see the space."
    )]
    async fn add_comment(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(params): Parameters<AddCommentParams>,
    ) -> Result<Json<AddCommentOutput>, ErrorData> {
        let (user, client) = self.acting(&context).await?;
        let view = self
            .db
            .write(move |tx| {
                let page_id = PageId(params.page_id);
                let key = pages::page_space_key(tx, &user, page_id, Role::Viewer)?;
                let anchor = match &params.quote {
                    Some(q) => {
                        let page = tx.page(page_id)?.ok_or(crate::domain::Error::NotFound)?;
                        Some(comments::anchor_for_quote(&page.body, q)?)
                    }
                    None => None,
                };
                comments::create_comment_on(
                    tx,
                    &user,
                    &key,
                    page_id,
                    params.parent_id.map(CommentId),
                    &params.markdown,
                    anchor,
                    &client,
                    now(),
                )
            })
            .await
            .map_err(tool_error)?;
        let note = (!view.unknown_mentions.is_empty()).then(|| {
            let names = view.unknown_mentions.join(" or @");
            format!("Nobody is called @{names}. Call list_people to find the right username.")
        });
        Ok(Json(AddCommentOutput {
            comment_id: view.id.0,
            mentions_without_access: view.mentions_without_access,
            unknown_mentions: view.unknown_mentions,
            note,
        }))
    }
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};

    use crate::domain::CommentId;
    use crate::domain::auth::Client;
    use crate::domain::comments::{create_comment, delete_comment};
    use crate::domain::pages::{create_page, delete_page};
    use crate::domain::spaces::delete_space;
    use crate::mcp::tests::{Fixture, failure, fixture, mcp};

    async fn call(f: &Fixture, tool: &str, args: Value) -> (StatusCode, Value) {
        let body = json!({
            "jsonrpc": "2.0", "id": 11, "method": "tools/call",
            "params": { "name": tool, "arguments": args },
        });
        let (s, v, _) = mcp(&f.app, Some(&f.key), &[], body).await;
        (s, v)
    }

    #[tokio::test]
    async fn add_and_list_comments_record_via_thread_replies_and_enforce_visibility() {
        let f = fixture().await;
        // Bob is viewer in eng and has no role in ops.
        let (eng_page, ops_page, deleted_page, archived_page, alice_c) =
            f.db.write(|tx| {
                let a = tx.user_by_name("alice")?.unwrap();
                let c = Client::web(None);
                let eng_p = create_page(tx, &a, "eng", None, "Runbook", "body", "", &c, 5)?;
                let ops_p = create_page(tx, &a, "ops", None, "Secret", "body", "", &c, 5)?;
                let del_p = create_page(tx, &a, "eng", None, "Gone", "body", "", &c, 5)?;
                delete_page(tx, &a, "eng", del_p.page.id, &c, 6)?;
                crate::domain::spaces::create_space(tx, &a, "old", "Old", &c, 6)?;
                let old_p = create_page(tx, &a, "old", None, "Old", "body", "", &c, 7)?;
                delete_space(tx, &a, "old", &c, 8)?;
                let ac =
                    create_comment(tx, &a, "eng", eng_p.page.id, None, "Parent by Alice", &c, 9)?;
                Ok((
                    eng_p.page.id,
                    ops_p.page.id,
                    del_p.page.id,
                    old_p.page.id,
                    ac.id,
                ))
            })
            .await
            .unwrap();

        // Initialize so actor_client is recorded.
        mcp(
            &f.app,
            Some(&f.key),
            &[],
            json!({
                "jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": { "protocolVersion": "2025-06-18", "capabilities": {},
                    "clientInfo": { "name": "claude-code", "version": "2.1" } },
            }),
        )
        .await;

        // Viewer adds a reply using the API key -> records via = "Claude Code" and space_id.
        let (s, added) = call(
            &f,
            "add_comment",
            json!({ "page_id": eng_page.0, "markdown": "Reply via MCP", "parent_id": alice_c.0 }),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let reply_id = added["result"]["structuredContent"]["comment_id"]
            .as_i64()
            .unwrap();

        // Reply to a reply is rejected.
        let (_, nested) = call(
            &f,
            "add_comment",
            json!({ "page_id": eng_page.0, "markdown": "Too deep", "parent_id": reply_id }),
        )
        .await;
        failure(&nested);

        // Soft-delete Alice's parent -> stays as {deleted: true} with Bob's live reply.
        f.db.write(move |tx| {
            let a = tx.user_by_name("alice")?.unwrap();
            delete_comment(tx, &a, "eng", eng_page, alice_c, &Client::web(None), 12)
        })
        .await
        .unwrap();

        let (s, listed) = call(&f, "list_comments", json!({ "page_id": eng_page.0 })).await;
        assert_eq!(s, StatusCode::OK);
        let comments = listed["result"]["structuredContent"]["comments"]
            .as_array()
            .unwrap();
        assert_eq!(comments.len(), 1);
        assert_eq!(comments[0]["id"], alice_c.0);
        assert_eq!(comments[0]["deleted"], true);
        assert!(comments[0]["author"].is_null());
        assert_eq!(comments[0]["replies"].as_array().unwrap().len(), 1);
        assert_eq!(comments[0]["replies"][0]["id"], reply_id);
        assert_eq!(comments[0]["replies"][0]["via"], "Claude Code");
        assert_eq!(comments[0]["replies"][0]["markdown"], "Reply via MCP\n");

        // Audit event carries actor_via, actor_client and space_id.
        let events = f.db.read(|tx| tx.audit_events(20)).await.unwrap();
        let created = events
            .iter()
            .find(|e| e.event.action == "comment.created" && e.event.target_id == Some(reply_id))
            .unwrap();
        assert_eq!(created.event.actor_via.as_deref(), Some("Claude Code"));
        assert_eq!(created.event.actor_client.as_deref(), Some("claude-code"));
        assert!(created.event.space_id.is_some());

        // Visibility: no role (ops), deleted page, deleted space and missing page all look identical.
        let (_, missing) = call(&f, "list_comments", json!({ "page_id": 99999 })).await;
        for id in [ops_page.0, deleted_page.0, archived_page.0, 99999] {
            let (_, r1) = call(&f, "list_comments", json!({ "page_id": id })).await;
            assert_eq!(r1["result"], missing["result"], "list_comments id={id}");
            let (_, r2) = call(
                &f,
                "add_comment",
                json!({ "page_id": id, "markdown": "hi" }),
            )
            .await;
            assert_eq!(r2["result"], missing["result"], "add_comment id={id}");
        }

        // Empty comment is rejected.
        let (_, empty) = call(
            &f,
            "add_comment",
            json!({ "page_id": eng_page.0, "markdown": "   " }),
        )
        .await;
        failure(&empty);

        // Mentioning an accessible user notifies with Mention; inaccessible returns in mentions_without_access.
        f.db.write(|tx| {
            crate::domain::auth::create_user(
                tx,
                "outsider",
                "Outsider",
                "correct horse battery",
                false,
                1,
            )?;
            Ok(())
        })
        .await
        .unwrap();
        let (s, m_res) = call(
            &f,
            "add_comment",
            json!({ "page_id": eng_page.0, "markdown": "Hey @alice and @outsider" }),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(
            m_res["result"]["structuredContent"]["mentions_without_access"],
            json!(["outsider"])
        );
        assert_eq!(
            m_res["result"]["structuredContent"]["unknown_mentions"],
            json!([])
        );
        assert!(m_res["result"]["structuredContent"]["note"].is_null());

        // A name nobody has: the comment posts, the result names it and says what to do.
        let (s, u_res) = call(
            &f,
            "add_comment",
            json!({ "page_id": eng_page.0, "markdown": "Ping @nosuchperson" }),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let out = &u_res["result"]["structuredContent"];
        assert!(out["comment_id"].as_i64().unwrap() > 0);
        assert_eq!(out["unknown_mentions"], json!(["nosuchperson"]));
        assert_eq!(
            out["note"],
            "Nobody is called @nosuchperson. Call list_people to find the right username."
        );
        assert!(
            u_res["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Nobody is called @nosuchperson.")
        );

        // Mixed: a real person, a person without access and an unknown name.
        let (_, x_res) = call(
            &f,
            "add_comment",
            json!({ "page_id": eng_page.0, "markdown": "@alice @outsider @ghost" }),
        )
        .await;
        let out = &x_res["result"]["structuredContent"];
        assert_eq!(out["mentions_without_access"], json!(["outsider"]));
        assert_eq!(out["unknown_mentions"], json!(["ghost"]));

        let alice_notices =
            f.db.read(|tx| {
                let alice_id = tx.user_by_name("alice")?.unwrap().id;
                tx.notifications(&crate::store::InboxQuery {
                    user: alice_id,
                    site_admin: true,
                    unread_only: false,
                    before: None,
                    limit: 10,
                })
            })
            .await
            .unwrap();
        assert_eq!(alice_notices[0].kind, crate::store::NoticeKind::Mention);
        let _ = CommentId(reply_id);
    }

    #[tokio::test]
    async fn add_comment_with_a_quote_anchors_it_and_list_comments_shows_anchor_and_resolved() {
        let f = fixture().await;
        let page =
            f.db.write(|tx| {
                let a = tx.user_by_name("alice")?.unwrap();
                let p = create_page(
                    tx,
                    &a,
                    "eng",
                    None,
                    "Plan",
                    "Restart the **worker** before the migration.",
                    "",
                    &Client::web(None),
                    5,
                )?;
                Ok(p.page.id)
            })
            .await
            .unwrap();

        // Quote text as the page reads, not as it is written in Markdown.
        let (_, ok) = call(
            &f,
            "add_comment",
            json!({ "page_id": page.0, "markdown": "Why first?", "quote": "the worker before" }),
        )
        .await;
        let id = ok["result"]["structuredContent"]["comment_id"]
            .as_i64()
            .unwrap();
        let (_, wrong) = call(
            &f,
            "add_comment",
            json!({ "page_id": page.0, "markdown": "x", "quote": "the **worker**" }),
        )
        .await;
        assert!(failure(&wrong).contains("not in the page text"), "{wrong}");
        let (_, reply) = call(
            &f,
            "add_comment",
            json!({ "page_id": page.0, "markdown": "x", "quote": "the worker", "parent_id": id }),
        )
        .await;
        failure(&reply);

        let (_, listed) = call(&f, "list_comments", json!({ "page_id": page.0 })).await;
        let first = &listed["result"]["structuredContent"]["comments"][0];
        assert_eq!(first["anchor"]["quote"], "the worker before");
        assert_eq!(first["anchor"]["prefix"], "Restart ");
        assert_eq!(first["anchor"]["suffix"], " the migration.");
        assert_eq!(first["resolved"], false);

        // A resolved comment says so (alice is a site admin).
        f.db.write(move |tx| {
            let a = tx.user_by_name("alice")?.unwrap();
            crate::domain::comments::resolve_comment(
                tx,
                &a,
                "eng",
                page,
                CommentId(id),
                true,
                &Client::web(None),
                9,
            )?;
            Ok(())
        })
        .await
        .unwrap();
        let (_, listed) = call(&f, "list_comments", json!({ "page_id": page.0 })).await;
        assert_eq!(
            listed["result"]["structuredContent"]["comments"][0]["resolved"],
            true
        );
    }
}
