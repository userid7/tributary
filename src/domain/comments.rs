//! Page comments: create, threaded list, edit and soft delete (SPEC sections 6, 7, 8 and 13).
//! Sync and I/O free: the caller passes `now`.

use std::collections::{HashMap, HashSet};

use serde_json::json;

use crate::domain::auth::Client;
use crate::domain::markdown;
use crate::domain::notify;
use crate::domain::pages::{self, Resolved};
use crate::domain::spaces::{self, Role};
use crate::domain::{CommentId, Error, PageId, Result, SpaceId, UserId};
use crate::store::{Comment, NewAuditEvent, NewComment, Page, Space, SpaceView, Tx, User};

/// Maximum size of a comment body in UTF-8 bytes (64 KB).
pub const MAX_BODY_BYTES: usize = 64 * 1024;
pub const EMPTY_BODY: &str = "Enter a comment.";
pub const BODY_TOO_LARGE: &str = "Comments can be at most 64 KB.";
/// Longest quote a comment on selected text can carry, in characters.
pub const MAX_QUOTE_CHARS: usize = 500;
/// Characters of text kept either side of the quote, to tell repeats apart.
pub const MAX_CONTEXT_CHARS: usize = 32;
pub const BAD_QUOTE: &str = "Select between 1 and 500 characters of text to comment on.";
pub const BAD_CONTEXT: &str = "The text around the quote can be at most 32 characters either side.";
pub const NOT_ANCHORED: &str = "Only comments on selected text can be resolved.";
pub const QUOTE_NOT_FOUND: &str = "That quote is not in the page text. Quote text as it reads on the page, without Markdown marks.";
pub const ANCHOR_ON_REPLY: &str = "Only a new comment can be on selected text, not a reply.";

/// The text a comment is on: the quote and a little text either side (SPEC, writing extras).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CommentAnchor {
    pub quote: String,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub suffix: String,
}

impl CommentAnchor {
    /// Checks the limits and collapses the whitespace of the quote the way the page view reads text.
    pub fn checked(self) -> Result<CommentAnchor> {
        let quote = markdown::collapse(&self.quote);
        if quote.is_empty() || quote.chars().count() > MAX_QUOTE_CHARS {
            return Err(Error::Invalid(BAD_QUOTE));
        }
        if self.prefix.chars().count() > MAX_CONTEXT_CHARS
            || self.suffix.chars().count() > MAX_CONTEXT_CHARS
        {
            return Err(Error::Invalid(BAD_CONTEXT));
        }
        Ok(CommentAnchor {
            quote,
            prefix: self.prefix,
            suffix: self.suffix,
        })
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub(crate) fn from_json(s: &str) -> Option<CommentAnchor> {
        serde_json::from_str(s).ok()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentAuthor {
    pub id: UserId,
    pub username: String,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentView {
    pub id: CommentId,
    pub parent_id: Option<CommentId>,
    pub author: Option<CommentAuthor>,
    pub via: Option<String>,
    pub html: Option<String>,
    pub markdown: Option<String>,
    pub created_at: i64,
    pub edited_at: Option<i64>,
    pub deleted: bool,
    /// Set on a top-level comment made on selected text.
    pub anchor: Option<CommentAnchor>,
    /// When an anchored comment was resolved; None while it is open.
    pub resolved_at: Option<i64>,
    pub mentions_without_access: Vec<String>,
    /// `@names` in the body that nobody has; only set on the comment just created.
    pub unknown_mentions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentThread {
    pub comment: CommentView,
    pub replies: Vec<CommentView>,
}

fn live_page(tx: &mut dyn Tx, space_id: SpaceId, page_id: PageId) -> Result<Page> {
    tx.page(page_id)?
        .filter(|p| p.space_id == space_id)
        .ok_or(Error::NotFound)
}

fn check_and_normalise_body(markdown: &str) -> Result<String> {
    if markdown.trim().is_empty() {
        return Err(Error::BadRequest(EMPTY_BODY.into()));
    }
    if markdown.len() > MAX_BODY_BYTES {
        return Err(Error::PayloadTooLarge(BODY_TOO_LARGE));
    }
    let body = markdown::normalise(markdown);
    if body.trim().is_empty() {
        return Err(Error::BadRequest(EMPTY_BODY.into()));
    }
    if body.len() > MAX_BODY_BYTES {
        return Err(Error::PayloadTooLarge(BODY_TOO_LARGE));
    }
    Ok(body)
}

fn render_comment(
    tx: &mut dyn Tx,
    actor: &User,
    space: &Space,
    c: Comment,
    cache: &mut Resolved,
    existing_mentions: &HashSet<String>,
) -> Result<CommentView> {
    let html = pages::render_in_space(tx, actor, space, &c.body, cache, existing_mentions)?;
    Ok(CommentView {
        id: c.id,
        parent_id: c.parent_id,
        author: Some(CommentAuthor {
            id: c.author_id,
            username: c.author_username,
            display_name: c.author_display_name,
        }),
        via: c.via,
        html: Some(html),
        markdown: Some(c.body),
        created_at: c.created_at,
        edited_at: c.edited_at,
        deleted: false,
        anchor: c.anchor.as_deref().and_then(CommentAnchor::from_json),
        resolved_at: c.resolved_at,
        mentions_without_access: Vec::new(),
        unknown_mentions: Vec::new(),
    })
}

fn deleted_placeholder(c: &Comment) -> CommentView {
    CommentView {
        id: c.id,
        parent_id: None,
        author: None,
        via: None,
        html: None,
        markdown: None,
        created_at: c.created_at,
        edited_at: None,
        deleted: true,
        anchor: None,
        resolved_at: None,
        mentions_without_access: Vec::new(),
        unknown_mentions: Vec::new(),
    }
}

fn existing_mentions_for_bodies(
    tx: &mut dyn Tx,
    bodies: impl IntoIterator<Item = impl AsRef<str>>,
) -> Result<HashSet<String>> {
    let mut seen = HashSet::new();
    let mut candidates = Vec::new();
    for body in bodies {
        for name in markdown::mentions(body.as_ref()) {
            if seen.insert(name.clone()) {
                candidates.push(name);
            }
        }
    }
    if candidates.is_empty() {
        return Ok(HashSet::new());
    }
    Ok(tx
        .users_by_names(&candidates)?
        .into_iter()
        .map(|u| u.username)
        .collect())
}

fn list_in_view(
    tx: &mut dyn Tx,
    actor: &User,
    view: &SpaceView,
    page_id: PageId,
) -> Result<Vec<CommentThread>> {
    let rows = tx.comments(page_id)?;
    let existing_mentions = existing_mentions_for_bodies(
        tx,
        rows.iter()
            .filter(|r| r.deleted_at.is_none())
            .map(|r| r.body.as_str()),
    )?;
    let mut top_level: Vec<Comment> = Vec::new();
    let mut replies_by_parent: HashMap<CommentId, Vec<Comment>> = HashMap::new();

    for row in rows {
        match row.parent_id {
            None => top_level.push(row),
            Some(pid) => {
                if row.deleted_at.is_none() {
                    replies_by_parent.entry(pid).or_default().push(row);
                }
            }
        }
    }

    let mut cache = Resolved::new();
    let mut threads = Vec::new();

    for parent in top_level {
        let raw_replies = replies_by_parent.remove(&parent.id).unwrap_or_default();
        if parent.deleted_at.is_some() && raw_replies.is_empty() {
            continue;
        }
        let comment = if parent.deleted_at.is_some() {
            deleted_placeholder(&parent)
        } else {
            render_comment(
                tx,
                actor,
                &view.space,
                parent,
                &mut cache,
                &existing_mentions,
            )?
        };
        let mut replies = Vec::with_capacity(raw_replies.len());
        for reply in raw_replies {
            replies.push(render_comment(
                tx,
                actor,
                &view.space,
                reply,
                &mut cache,
                &existing_mentions,
            )?);
        }
        threads.push(CommentThread { comment, replies });
    }

    Ok(threads)
}

/// Viewers and above. Lists comments on a live page as threads (top-level oldest first,
/// each with live replies oldest first). Deleted parents with live replies stay as `{deleted: true}`;
/// deleted comments without live replies are omitted.
pub fn list_comments(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    page_id: PageId,
) -> Result<Vec<CommentThread>> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let _page = live_page(tx, view.space.id, page_id)?;
    list_in_view(tx, actor, &view, page_id)
}

/// Viewers and above. Resolves a live page by id across visible spaces and lists its threaded comments.
pub fn list_comments_by_id(
    tx: &mut dyn Tx,
    actor: &User,
    page_id: PageId,
) -> Result<Vec<CommentThread>> {
    let (view, _page) = pages::visible_page(tx, actor, page_id)?;
    list_in_view(tx, actor, &view, page_id)
}

/// Viewers and above. Creates a comment or one-level reply on a live page.
#[allow(clippy::too_many_arguments)]
pub fn create_comment(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    page_id: PageId,
    parent_id: Option<CommentId>,
    markdown: &str,
    client: &Client,
    now: i64,
) -> Result<CommentView> {
    create_comment_on(
        tx, actor, key, page_id, parent_id, markdown, None, client, now,
    )
}

/// Like `create_comment`, with an optional anchor: a new top-level comment on selected text.
#[allow(clippy::too_many_arguments)]
pub fn create_comment_on(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    page_id: PageId,
    parent_id: Option<CommentId>,
    markdown: &str,
    anchor: Option<CommentAnchor>,
    client: &Client,
    now: i64,
) -> Result<CommentView> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let page = live_page(tx, view.space.id, page_id)?;
    let body = check_and_normalise_body(markdown)?;
    let anchor = match anchor {
        Some(_) if parent_id.is_some() => return Err(Error::Invalid(ANCHOR_ON_REPLY)),
        Some(a) => Some(a.checked()?),
        None => None,
    };

    let parent_author = if let Some(pid) = parent_id {
        let parent = tx
            .comment(pid)?
            .filter(|c| c.page_id == page_id)
            .ok_or(Error::Invalid("Parent comment was not found on this page."))?;
        if parent.parent_id.is_some() {
            return Err(Error::Invalid("Replies can only be one level deep."));
        }
        Some(parent.author_id)
    } else {
        None
    };

    let mention_candidates = markdown::mentions(&body);
    let resolved_mentions = notify::resolve_mentions(tx, view.space.id, &mention_candidates, None)?;
    let anchor_flag = anchor.is_some();

    let id = tx.add_comment(&NewComment {
        page_id,
        parent_id,
        author_id: actor.id,
        via: client.via.clone(),
        body,
        anchor: anchor.map(|a| a.to_json()),
        now,
    })?;

    notify::auto_watch(tx, actor.id, page_id)?;
    notify::notify(
        tx,
        actor,
        client,
        notify::Event::CommentAdded {
            page: page_id,
            comment: id,
            parent_author,
            mentions: resolved_mentions.notify,
        },
        now,
    )?;

    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
        space_id: Some(view.space.id),
        action: "comment.created".into(),
        target_type: Some("comment".into()),
        target_id: Some(id.0),
        detail: json!({
            "page_id": page.id.0,
            "title": page.title,
            "parent_id": parent_id.map(|p| p.0),
            "anchored": anchor_flag,
        })
        .to_string(),
        ip: client.ip.clone(),
    })?;

    let saved = tx.comment(id)?.ok_or(Error::NotFound)?;
    let existing_mentions = existing_mentions_for_bodies(tx, [saved.body.as_str()])?;
    let mut cache = Resolved::new();
    let mut comment_view = render_comment(
        tx,
        actor,
        &view.space,
        saved,
        &mut cache,
        &existing_mentions,
    )?;
    comment_view.mentions_without_access = resolved_mentions.without_access;
    comment_view.unknown_mentions = resolved_mentions.unknown;
    Ok(comment_view)
}

/// The anchor for a comment an agent makes on quoted text: the quote must read the same in the page's text
/// (Markdown marks gone, whitespace collapsed). The first match wins; the text either side is kept.
pub fn anchor_for_quote(page_body: &str, quote: &str) -> Result<CommentAnchor> {
    let anchor = CommentAnchor {
        quote: quote.into(),
        prefix: String::new(),
        suffix: String::new(),
    }
    .checked()?;
    let text = markdown::plain_text(page_body);
    let at = text
        .find(&anchor.quote)
        .ok_or(Error::Invalid(QUOTE_NOT_FOUND))?;
    let before: Vec<char> = text[..at].chars().rev().take(MAX_CONTEXT_CHARS).collect();
    Ok(CommentAnchor {
        prefix: before.into_iter().rev().collect(),
        suffix: text[at + anchor.quote.len()..]
            .chars()
            .take(MAX_CONTEXT_CHARS)
            .collect(),
        ..anchor
    })
}

/// Editors, space admins and the comment's author. Marks a comment on selected text resolved, or open again.
/// Nobody is notified; the comment keeps its place in the thread list (SPEC, writing extras).
#[allow(clippy::too_many_arguments)]
pub fn resolve_comment(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    page_id: PageId,
    comment_id: CommentId,
    resolved: bool,
    client: &Client,
    now: i64,
) -> Result<CommentView> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let page = live_page(tx, view.space.id, page_id)?;
    let existing = tx
        .comment(comment_id)?
        .filter(|c| c.page_id == page_id)
        .ok_or(Error::NotFound)?;
    if existing.author_id != actor.id && view.role < Role::Editor {
        return Err(Error::RoleTooLow);
    }
    if existing.anchor.is_none() {
        return Err(Error::Invalid(NOT_ANCHORED));
    }
    if !tx.set_comment_resolved(comment_id, resolved.then_some((actor.id, now)))? {
        return Err(Error::NotFound);
    }

    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
        space_id: Some(view.space.id),
        action: if resolved {
            "comment.resolved"
        } else {
            "comment.reopened"
        }
        .into(),
        target_type: Some("comment".into()),
        target_id: Some(comment_id.0),
        detail: json!({
            "page_id": page.id.0,
            "title": page.title,
        })
        .to_string(),
        ip: client.ip.clone(),
    })?;

    let saved = tx.comment(comment_id)?.ok_or(Error::NotFound)?;
    let existing_mentions = existing_mentions_for_bodies(tx, [saved.body.as_str()])?;
    let mut cache = Resolved::new();
    render_comment(
        tx,
        actor,
        &view.space,
        saved,
        &mut cache,
        &existing_mentions,
    )
}

/// Comment author only. Edits a live comment's Markdown and sets `edited_at`.
#[allow(clippy::too_many_arguments)]
pub fn edit_comment(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    page_id: PageId,
    comment_id: CommentId,
    markdown: &str,
    client: &Client,
    now: i64,
) -> Result<CommentView> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let page = live_page(tx, view.space.id, page_id)?;
    let existing = tx
        .comment(comment_id)?
        .filter(|c| c.page_id == page_id)
        .ok_or(Error::NotFound)?;
    if existing.author_id != actor.id {
        return Err(Error::RoleTooLow);
    }
    let body = check_and_normalise_body(markdown)?;

    if !tx.update_comment(comment_id, &body, now)? {
        return Err(Error::NotFound);
    }

    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
        space_id: Some(view.space.id),
        action: "comment.updated".into(),
        target_type: Some("comment".into()),
        target_id: Some(comment_id.0),
        detail: json!({
            "page_id": page.id.0,
            "title": page.title,
        })
        .to_string(),
        ip: client.ip.clone(),
    })?;

    let saved = tx.comment(comment_id)?.ok_or(Error::NotFound)?;
    let existing_mentions = existing_mentions_for_bodies(tx, [saved.body.as_str()])?;
    let mut cache = Resolved::new();
    render_comment(
        tx,
        actor,
        &view.space,
        saved,
        &mut cache,
        &existing_mentions,
    )
}

/// Comment author or space admin. Soft-deletes a live comment.
pub fn delete_comment(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    page_id: PageId,
    comment_id: CommentId,
    client: &Client,
    now: i64,
) -> Result<()> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let page = live_page(tx, view.space.id, page_id)?;
    let existing = tx
        .comment(comment_id)?
        .filter(|c| c.page_id == page_id)
        .ok_or(Error::NotFound)?;
    if existing.author_id != actor.id && view.role != Role::Admin {
        return Err(Error::RoleTooLow);
    }
    if !tx.delete_comment(comment_id, now)? {
        return Err(Error::NotFound);
    }

    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
        space_id: Some(view.space.id),
        action: "comment.deleted".into(),
        target_type: Some("comment".into()),
        target_id: Some(comment_id.0),
        detail: json!({
            "page_id": page.id.0,
            "title": page.title,
        })
        .to_string(),
        ip: client.ip.clone(),
    })?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::auth::create_user;
    use crate::domain::pages::{create_page, delete_page};
    use crate::domain::spaces::{create_space, delete_space, set_member_role};
    use crate::store::block_on;
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";

    async fn seed() -> (Db, User, User, User, User, PageId, PageId) {
        let db = Db::open_in_memory().unwrap();
        let (admin, viewer, editor, nobody, eng_page, hr_page) = db
            .write(|tx| {
                let a_id = create_user(tx, "alice", "Alice", PW, true, 1)?;
                let v_id = create_user(tx, "bob", "Bob", PW, false, 1)?;
                let e_id = create_user(tx, "carol", "Carol", PW, false, 1)?;
                let n_id = create_user(tx, "nobody", "Nobody", PW, false, 1)?;
                let a = tx.user(a_id)?.unwrap();
                let v = tx.user(v_id)?.unwrap();
                let e = tx.user(e_id)?.unwrap();
                let n = tx.user(n_id)?.unwrap();

                let c = Client::web(None);
                create_space(tx, &a, "eng", "Engineering", &c, 1)?;
                create_space(tx, &a, "hr", "HR", &c, 1)?;
                set_member_role(tx, &a, "eng", "bob", Role::Viewer, &c, 2)?;
                set_member_role(tx, &a, "eng", "carol", Role::Editor, &c, 2)?;

                let eng_p = create_page(tx, &a, "eng", None, "Runbook", "body", "", &c, 3)?;
                let hr_p = create_page(tx, &a, "hr", None, "Secret", "body", "", &c, 3)?;
                Ok((a, v, e, n, eng_p.page.id, hr_p.page.id))
            })
            .await
            .unwrap();
        (db, admin, viewer, editor, nobody, eng_page, hr_page)
    }

    #[test]
    fn create_reply_threading_render_edit_delete_and_audit() {
        block_on(async {
            let (db, admin, viewer, editor, nobody, eng_page, hr_page) = seed().await;
            let key_client = Client::key(Some("10.0.0.1".into()), "Claude Code".into());
            let web_client = Client::web(Some("10.0.0.2".into()));

            // Viewer creates a top-level comment with a [[wiki link]] and script tag (dropped by comrak).
            let c1 = db
                .write({
                    let v = viewer.clone();
                    let kc = key_client.clone();
                    move |tx| {
                        create_comment(
                            tx,
                            &v,
                            "eng",
                            eng_page,
                            None,
                            "See [[Runbook]] and [[hr:Secret]] <script>x</script>",
                            &kc,
                            10,
                        )
                    }
                })
                .await
                .unwrap();
            assert_eq!(c1.via.as_deref(), Some("Claude Code"));
            assert!(!c1.deleted);
            assert!(c1.edited_at.is_none());
            let html = c1.html.as_deref().unwrap();
            assert!(html.contains(&format!("/s/eng/p/{}-runbook", eng_page.0)));
            assert!(html.contains("wikilink-missing"));
            assert!(!html.contains("<script>"));

            // Editor replies to c1; replying to a reply is rejected.
            let c2 = db
                .write({
                    let e = editor.clone();
                    let wc = web_client.clone();
                    let c1_id = c1.id;
                    move |tx| {
                        create_comment(tx, &e, "eng", eng_page, Some(c1_id), "Reply one", &wc, 20)
                    }
                })
                .await
                .unwrap();
            assert_eq!(c2.parent_id, Some(c1.id));

            let nested = db
                .write({
                    let v = viewer.clone();
                    let wc = web_client.clone();
                    let c2_id = c2.id;
                    move |tx| {
                        create_comment(tx, &v, "eng", eng_page, Some(c2_id), "Reply two", &wc, 21)
                    }
                })
                .await;
            assert!(matches!(nested, Err(Error::Invalid(_))));

            // Second top-level comment (without replies) so we can test deletion omission.
            let c3 = db
                .write({
                    let v = viewer.clone();
                    let wc = web_client.clone();
                    move |tx| create_comment(tx, &v, "eng", eng_page, None, "Second top", &wc, 30)
                })
                .await
                .unwrap();

            // Non-author (even admin) cannot edit someone else's comment.
            let edit_by_admin = db
                .write({
                    let a = admin.clone();
                    let wc = web_client.clone();
                    let c1_id = c1.id;
                    move |tx| edit_comment(tx, &a, "eng", eng_page, c1_id, "hijack", &wc, 35)
                })
                .await;
            assert!(matches!(edit_by_admin, Err(Error::RoleTooLow)));

            // Author edits c1; edited_at is set.
            let edited = db
                .write({
                    let v = viewer.clone();
                    let wc = web_client.clone();
                    let c1_id = c1.id;
                    move |tx| edit_comment(tx, &v, "eng", eng_page, c1_id, "Edited body", &wc, 40)
                })
                .await
                .unwrap();
            assert_eq!(edited.edited_at, Some(40));
            assert_eq!(edited.markdown.as_deref(), Some("Edited body\n"));

            // Editor cannot delete viewer's comment, but admin can delete any; author deletes own.
            let del_by_editor = db
                .write({
                    let e = editor.clone();
                    let wc = web_client.clone();
                    let c1_id = c1.id;
                    move |tx| delete_comment(tx, &e, "eng", eng_page, c1_id, &wc, 50)
                })
                .await;
            assert!(matches!(del_by_editor, Err(Error::RoleTooLow)));

            db.write({
                let a = admin.clone();
                let wc = web_client.clone();
                let c1_id = c1.id;
                move |tx| delete_comment(tx, &a, "eng", eng_page, c1_id, &wc, 51)
            })
            .await
            .unwrap();
            db.write({
                let v = viewer.clone();
                let wc = web_client.clone();
                let c3_id = c3.id;
                move |tx| delete_comment(tx, &v, "eng", eng_page, c3_id, &wc, 52)
            })
            .await
            .unwrap();

            // c1 stays as {deleted: true} because c2 is live; c3 is omitted because it has no replies.
            let threads = db
                .read({
                    let v = viewer.clone();
                    move |tx| list_comments(tx, &v, "eng", eng_page)
                })
                .await
                .unwrap();
            assert_eq!(threads.len(), 1);
            assert!(threads[0].comment.deleted);
            assert!(threads[0].comment.author.is_none());
            assert!(threads[0].comment.markdown.is_none());
            assert!(threads[0].comment.html.is_none());
            assert!(threads[0].comment.via.is_none());
            assert_eq!(threads[0].replies.len(), 1);
            assert_eq!(threads[0].replies[0].id, c2.id);

            // Deleting the last live reply causes the deleted parent to be omitted too.
            db.write({
                let e = editor.clone();
                let wc = web_client.clone();
                let c2_id = c2.id;
                move |tx| delete_comment(tx, &e, "eng", eng_page, c2_id, &wc, 55)
            })
            .await
            .unwrap();
            let after = db
                .read({
                    let v = viewer.clone();
                    move |tx| list_comments(tx, &v, "eng", eng_page)
                })
                .await
                .unwrap();
            assert!(after.is_empty());

            // Audit events carry space_id and actor_via.
            let events = db.read(|tx| tx.audit_events(20)).await.unwrap();
            let comment_events: Vec<_> = events
                .iter()
                .filter(|e| e.event.action.starts_with("comment."))
                .collect();
            assert_eq!(comment_events.len(), 7);
            assert!(comment_events.iter().all(|e| e.event.space_id.is_some()));
            assert!(
                comment_events
                    .iter()
                    .any(|e| e.event.actor_via.as_deref() == Some("Claude Code"))
            );

            // Validation: empty is BadRequest, >64KB is PayloadTooLarge; no-role is NotFound.
            let empty_err = db
                .write({
                    let v = viewer.clone();
                    let wc = web_client.clone();
                    move |tx| create_comment(tx, &v, "eng", eng_page, None, "   ", &wc, 60)
                })
                .await;
            assert!(matches!(empty_err, Err(Error::BadRequest(_))));

            let big = "a".repeat(MAX_BODY_BYTES + 1);
            let big_err = db
                .write({
                    let v = viewer.clone();
                    let wc = web_client.clone();
                    move |tx| create_comment(tx, &v, "eng", eng_page, None, &big, &wc, 61)
                })
                .await;
            assert!(matches!(big_err, Err(Error::PayloadTooLarge(_))));

            let no_role = db
                .read({
                    let n = nobody.clone();
                    move |tx| list_comments(tx, &n, "eng", eng_page)
                })
                .await;
            assert!(matches!(no_role, Err(Error::NotFound)));

            let cross_space = db
                .read({
                    let v = viewer.clone();
                    move |tx| list_comments(tx, &v, "eng", hr_page)
                })
                .await;
            assert!(matches!(cross_space, Err(Error::NotFound)));

            // Deleted page and deleted space return NotFound.
            db.write({
                let a = admin.clone();
                let wc = web_client.clone();
                move |tx| delete_page(tx, &a, "eng", eng_page, &wc, 70)
            })
            .await
            .unwrap();
            let on_deleted_page = db
                .read({
                    let v = viewer.clone();
                    move |tx| list_comments(tx, &v, "eng", eng_page)
                })
                .await;
            assert!(matches!(on_deleted_page, Err(Error::NotFound)));

            db.write({
                let a = admin.clone();
                let wc = web_client.clone();
                move |tx| delete_space(tx, &a, "hr", &wc, 80)
            })
            .await
            .unwrap();
            let on_deleted_space = db
                .read(move |tx| list_comments(tx, &admin, "hr", hr_page))
                .await;
            assert!(matches!(on_deleted_space, Err(Error::NotFound)));
        });
    }

    fn anchor(quote: &str) -> CommentAnchor {
        CommentAnchor {
            quote: quote.into(),
            prefix: String::new(),
            suffix: String::new(),
        }
    }

    #[test]
    fn a_comment_on_selected_text_keeps_its_anchor_and_the_limits_hold() {
        block_on(async {
            let (db, _admin, viewer, _editor, _nobody, eng_page, _hr) = seed().await;
            let web = Client::web(None);
            let on = |a: CommentAnchor, parent: Option<CommentId>| {
                let (v, w) = (viewer.clone(), web.clone());
                db.write(move |tx| {
                    create_comment_on(tx, &v, "eng", eng_page, parent, "why?", Some(a), &w, 10)
                })
            };

            let made = on(
                CommentAnchor {
                    quote: "  two\n words ".into(),
                    prefix: "a".repeat(32),
                    suffix: "b".into(),
                },
                None,
            )
            .await
            .unwrap();
            let kept = made.anchor.clone().unwrap();
            assert_eq!(
                kept.quote, "two words",
                "the quote is stored the way the page reads"
            );
            assert_eq!((kept.prefix.len(), kept.suffix.as_str()), (32, "b"));
            assert_eq!(made.resolved_at, None);

            let v = viewer.clone();
            let listed = db
                .read(move |tx| list_comments(tx, &v, "eng", eng_page))
                .await
                .unwrap();
            assert_eq!(listed[0].comment.anchor, made.anchor);

            for (bad, why) in [
                (anchor("   "), BAD_QUOTE),
                (anchor(&"x".repeat(MAX_QUOTE_CHARS + 1)), BAD_QUOTE),
                (
                    CommentAnchor {
                        prefix: "a".repeat(33),
                        ..anchor("ok")
                    },
                    BAD_CONTEXT,
                ),
                (
                    CommentAnchor {
                        suffix: "b".repeat(33),
                        ..anchor("ok")
                    },
                    BAD_CONTEXT,
                ),
            ] {
                assert!(matches!(on(bad, None).await, Err(Error::Invalid(m)) if m == why));
            }
            assert!(on(anchor(&"x".repeat(MAX_QUOTE_CHARS)), None).await.is_ok());
            // A reply cannot carry an anchor.
            assert!(
                matches!(on(anchor("ok"), Some(made.id)).await, Err(Error::Invalid(m)) if m == ANCHOR_ON_REPLY)
            );
        });
    }

    #[test]
    fn quotes_from_an_agent_must_be_in_the_page_text() {
        let body = "# Plan\n\nRestart the **worker** before the migration.\n\n```\nrun it\n```\n";
        let a = anchor_for_quote(body, "Restart the worker before").unwrap();
        assert_eq!(
            (a.prefix.as_str(), a.suffix.as_str()),
            ("Plan ", " the migration. run it")
        );
        assert!(
            matches!(anchor_for_quote(body, "**worker**"), Err(Error::Invalid(m)) if m == QUOTE_NOT_FOUND)
        );
        assert!(matches!(anchor_for_quote(body, " "), Err(Error::Invalid(m)) if m == BAD_QUOTE));
    }

    #[test]
    fn resolving_is_for_editors_admins_and_the_author_and_only_for_anchored_comments() {
        block_on(async {
            let (db, admin, viewer, editor, nobody, eng_page, _hr) = seed().await;
            let web = Client::web(None);
            let make = |who: &User, a: Option<CommentAnchor>| {
                let (u, w) = (who.clone(), web.clone());
                db.write(move |tx| {
                    create_comment_on(tx, &u, "eng", eng_page, None, "why?", a, &w, 10)
                })
            };
            let resolve = |who: &User, id: CommentId, on: bool| {
                let (u, w) = (who.clone(), web.clone());
                db.write(move |tx| resolve_comment(tx, &u, "eng", eng_page, id, on, &w, 20))
            };
            let by_viewer = make(&viewer, Some(anchor("one"))).await.unwrap().id;
            let by_editor = make(&editor, Some(anchor("two"))).await.unwrap().id;
            let plain = make(&viewer, None).await.unwrap().id;

            // A viewer who is not the author, and someone who cannot see the space, are refused.
            assert!(matches!(
                resolve(&viewer, by_editor, true).await,
                Err(Error::RoleTooLow)
            ));
            assert!(matches!(
                resolve(&nobody, by_viewer, true).await,
                Err(Error::NotFound)
            ));
            // The author (a viewer) can, an editor can, and so can reopening.
            let done = resolve(&viewer, by_viewer, true).await.unwrap();
            assert_eq!(done.resolved_at, Some(20));
            let again = resolve(&editor, by_viewer, false).await.unwrap();
            assert_eq!(again.resolved_at, None);
            assert!(
                resolve(&admin, by_editor, true)
                    .await
                    .unwrap()
                    .resolved_at
                    .is_some()
            );
            // An ordinary comment has nothing to resolve.
            assert!(
                matches!(resolve(&editor, plain, true).await, Err(Error::Invalid(m)) if m == NOT_ANCHORED)
            );
            assert!(matches!(
                resolve(&editor, CommentId(999), true).await,
                Err(Error::NotFound)
            ));

            let actions = db
                .read(|tx| {
                    Ok(tx
                        .audit_events(100)?
                        .into_iter()
                        .map(|e| e.event.action)
                        .collect::<Vec<_>>())
                })
                .await
                .unwrap();
            for a in ["comment.resolved", "comment.reopened"] {
                assert!(actions.iter().any(|x| x == a), "{a} in {actions:?}");
            }
        });
    }
}
