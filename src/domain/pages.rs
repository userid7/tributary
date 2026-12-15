//! Pages: create and read (SPEC sections 6, 7 and 8). Sync and I/O free: the caller passes `now`.
//! The save steps of SPEC section 7 live here so the web API and MCP share them.

use std::collections::HashMap;

use serde_json::json;

use crate::domain::auth::Client;
use crate::domain::markdown::{self, wiki_links};
use crate::domain::spaces::{self, Role};
use crate::domain::{Error, PageId, Result};
use crate::store::{
    NewAuditEvent, Page, PageWrite, RecentChange, RecentQuery, Space, TreeNode, Tx, User,
};

pub const TITLE_MAX_CHARS: usize = 200;
pub const TITLE_TAKEN: &str = "A page with this title already exists in this space.";
pub const RECENT_DEFAULT_LIMIT: u32 = 20;
pub const RECENT_MAX_LIMIT: u32 = 100;
const RECENT_CURSOR_PREFIX: &str = "r1_";

/// A page of newest live-page versions visible to the caller, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentPage {
    pub changes: Vec<RecentChange>,
    pub next_cursor: Option<String>,
}

/// A page as a reader sees it: the stored fields plus everything the page view needs.
#[derive(Debug, Clone)]
pub struct PageView {
    pub page: Page,
    pub space_key: String,
    /// The reader's role in the space, so the client can hide controls they cannot use.
    pub role: Role,
    pub html: String,
    /// Ancestors, top-most first.
    pub breadcrumbs: Vec<TreeNode>,
    /// Display name of whoever saved this version.
    pub updated_by_name: String,
}

/// `eng:12-deploy-guide`'s path: the id is what matters, the slug is for people.
pub fn page_path(space_key: &str, id: PageId, slug: &str) -> String {
    format!("/s/{space_key}/p/{}-{slug}", id.0)
}

/// Lowercase letters and digits joined by single dashes; never empty.
pub fn slugify(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out: String = out.trim_end_matches('-').chars().take(60).collect();
    let out = out.trim_end_matches('-');
    if out.is_empty() {
        "page".into()
    } else {
        out.into()
    }
}

fn check_title(title: &str) -> Result<&str> {
    let title = title.trim();
    if title.is_empty() {
        return Err(Error::Invalid("Enter a title for the page."));
    }
    if title.chars().count() > TITLE_MAX_CHARS {
        return Err(Error::Invalid("The title can be at most 200 characters."));
    }
    Ok(title)
}

/// Editors and above. `parent` None puts the page at the top of the space. Runs the SPEC
/// section 7 save steps: normalise, write version 1, rebuild `page_links`, audit.
#[allow(clippy::too_many_arguments)]
pub fn create_page(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    parent: Option<PageId>,
    title: &str,
    markdown: &str,
    summary: &str,
    client: &Client,
    now: i64,
) -> Result<PageView> {
    let view = spaces::require_role(tx, actor, key, Role::Editor)?;
    let space = view.space;
    let title = check_title(title)?;
    let tree = tx.tree(space.id)?;
    if let Some(p) = parent
        && !tree.iter().any(|n| n.id == p)
    {
        return Err(Error::Invalid("Choose a parent page in this space."));
    }
    if tx.page_by_title(space.id, title)?.is_some() {
        return Err(Error::Invalid(TITLE_TAKEN));
    }
    let position = tree
        .iter()
        .filter(|n| n.parent_id == parent)
        .map(|n| n.position + 1)
        .max()
        .unwrap_or(0);
    let body = markdown::normalise(markdown);
    let saved = tx.save_page(&PageWrite {
        id: None,
        space_id: space.id,
        parent_id: parent,
        position,
        slug: slugify(title),
        title: title.into(),
        body: body.clone(),
        base_version: None,
        actor_id: actor.id,
        via: None,
        summary: summary.trim().into(),
        now,
    })?;
    let links = resolve_links(tx, actor, &space, &body)?;
    let targets: Vec<PageId> = links.values().flatten().map(|(id, _)| *id).collect();
    tx.set_links(saved.id, &targets)?;
    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(if client.web { "web" } else { "cli" }.into()),
        action: "page.created".into(),
        target_type: Some("page".into()),
        target_id: Some(saved.id.0),
        space_id: Some(space.id),
        detail: json!({ "title": title, "version": 1 }).to_string(),
        ip: client.ip.clone(),
    })?;
    get_page(tx, actor, key, saved.id)
}

/// Viewers and above. Returns every live page in the space ordered by parent then position.
/// Visibility goes through `spaces::get_space` so a hidden space returns `NotFound`.
pub fn get_tree(tx: &mut dyn Tx, actor: &User, key: &str) -> Result<Vec<TreeNode>> {
    let view = spaces::get_space(tx, actor, key)?;
    tx.tree(view.space.id)
}

/// Editors and above. Runs the SPEC section 7 save steps on an existing page. `base_version`
/// is the version the editor started from: if the page moved on, nothing is written and the
/// caller gets `Error::Conflict` with the current version. `title` None keeps the title.
#[allow(clippy::too_many_arguments)]
pub fn update_page(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: PageId,
    title: Option<&str>,
    markdown: &str,
    summary: &str,
    base_version: u32,
    client: &Client,
    now: i64,
) -> Result<PageView> {
    let view = spaces::require_role(tx, actor, key, Role::Editor)?;
    let space = view.space;
    let old = tx
        .page(id)?
        .filter(|p| p.space_id == space.id)
        .ok_or(Error::NotFound)?;
    let title = match title {
        Some(t) => check_title(t)?.to_string(),
        None => old.title.clone(),
    };
    if title != old.title
        && tx
            .page_by_title(space.id, &title)?
            .is_some_and(|n| n.id != id)
    {
        return Err(Error::Invalid(TITLE_TAKEN));
    }
    let body = markdown::normalise(markdown);
    let saved = tx.save_page(&PageWrite {
        id: Some(id),
        space_id: space.id,
        parent_id: old.parent_id,
        position: old.position,
        slug: if title == old.title {
            old.slug.clone()
        } else {
            slugify(&title)
        },
        title: title.clone(),
        body: body.clone(),
        base_version: Some(base_version),
        actor_id: actor.id,
        via: None,
        summary: summary.trim().into(),
        now,
    })?;
    let links = resolve_links(tx, actor, &space, &body)?;
    let targets: Vec<PageId> = links.values().flatten().map(|(id, _)| *id).collect();
    tx.set_links(id, &targets)?;
    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(if client.web { "web" } else { "cli" }.into()),
        action: "page.updated".into(),
        target_type: Some("page".into()),
        target_id: Some(id.0),
        space_id: Some(space.id),
        detail: json!({ "title": title, "version": saved.version }).to_string(),
        ip: client.ip.clone(),
    })?;
    get_page(tx, actor, key, id)
}

/// Viewers and above. A page id from another space, a deleted page and a space you cannot
/// see are all `NotFound`.
pub fn get_page(tx: &mut dyn Tx, actor: &User, key: &str, id: PageId) -> Result<PageView> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let page = tx
        .page(id)?
        .filter(|p| p.space_id == view.space.id)
        .ok_or(Error::NotFound)?;
    let links = resolve_links(tx, actor, &view.space, &page.body)?;
    let html = markdown::render(&page.body, &|k: Option<&str>, t: &str| {
        links
            .get(&(k.map(String::from), t.to_string()))
            .and_then(|v| v.as_ref().map(|(_, url)| url.clone()))
    });
    let breadcrumbs = tx.ancestors(id)?;
    let updated_by_name = tx
        .user(page.updated_by)?
        .map(|u| u.display_name)
        .unwrap_or_default();
    Ok(PageView {
        page,
        space_key: view.space.key,
        role: view.role,
        html,
        breadcrumbs,
        updated_by_name,
    })
}

type Resolved = HashMap<(Option<String>, String), Option<(PageId, String)>>;

/// Looks every `[[link]]` up as this reader. A page that does not exist and a space the
/// reader cannot see both come back `None`, so they render the same (SPEC section 8).
fn resolve_links(tx: &mut dyn Tx, actor: &User, here: &Space, md: &str) -> Result<Resolved> {
    let mut out = Resolved::new();
    for l in wiki_links(md) {
        let k = (l.space_key.clone(), l.title.clone());
        if out.contains_key(&k) {
            continue;
        }
        let space = match &l.space_key {
            None => Some(here.clone()),
            Some(sk) => match spaces::get_space(tx, actor, sk) {
                Ok(v) => Some(v.space),
                Err(Error::NotFound) => None,
                Err(e) => return Err(e),
            },
        };
        let hit = match space {
            Some(s) => tx
                .page_by_title(s.id, &l.title)?
                .map(|n| (n.id, page_path(&s.key, n.id, &n.slug))),
            None => None,
        };
        out.insert(k, hit);
    }
    Ok(out)
}

fn encode_recent_cursor(at: i64, page_id: PageId) -> String {
    let mut out = String::with_capacity(RECENT_CURSOR_PREFIX.len() + 32);
    out.push_str(RECENT_CURSOR_PREFIX);
    for b in at.to_be_bytes() {
        out.push_str(&format!("{b:02x}"));
    }
    for b in page_id.0.to_be_bytes() {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn decode_recent_cursor(cursor: &str) -> Result<(i64, PageId)> {
    let hex = cursor
        .strip_prefix(RECENT_CURSOR_PREFIX)
        .ok_or(Error::Invalid("Invalid cursor."))?;
    if hex.len() != 32 {
        return Err(Error::Invalid("Invalid cursor."));
    }
    let mut bytes = [0u8; 16];
    let (pairs, _) = hex.as_bytes().as_chunks::<2>();
    for (i, pair) in pairs.iter().enumerate() {
        let s = std::str::from_utf8(pair).map_err(|_| Error::Invalid("Invalid cursor."))?;
        bytes[i] = u8::from_str_radix(s, 16).map_err(|_| Error::Invalid("Invalid cursor."))?;
    }
    let mut at_bytes = [0u8; 8];
    let mut id_bytes = [0u8; 8];
    at_bytes.copy_from_slice(&bytes[..8]);
    id_bytes.copy_from_slice(&bytes[8..]);
    let at = i64::from_be_bytes(at_bytes);
    let id = i64::from_be_bytes(id_bytes);
    if id <= 0 {
        return Err(Error::Invalid("Invalid cursor."));
    }
    Ok((at, PageId(id)))
}

/// Newest versions of live pages across spaces the actor can see (site admins all;
/// deactivated users nothing), ordered newest first.
pub fn recent_changes(
    tx: &mut dyn Tx,
    actor: &User,
    limit: Option<u32>,
    cursor: Option<&str>,
) -> Result<RecentPage> {
    let before = match cursor.map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => Some(decode_recent_cursor(c)?),
        None => None,
    };
    if actor.deactivated_at.is_some() {
        return Ok(RecentPage {
            changes: Vec::new(),
            next_cursor: None,
        });
    }
    let page_size = limit
        .unwrap_or(RECENT_DEFAULT_LIMIT)
        .clamp(1, RECENT_MAX_LIMIT);
    let mut changes = tx.recent_changes(&RecentQuery {
        user_id: actor.id,
        site_admin: actor.is_site_admin,
        before,
        limit: page_size + 1,
    })?;
    let next_cursor = if changes.len() > page_size as usize {
        changes.truncate(page_size as usize);
        changes
            .last()
            .map(|c| encode_recent_cursor(c.at, c.page_id))
    } else {
        None
    };
    Ok(RecentPage {
        changes,
        next_cursor,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::auth::create_user;
    use crate::store::block_on;
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";

    async fn user(db: &Db, name: &str, admin: bool) -> User {
        let n = name.to_string();
        db.write(move |tx| {
            let id = create_user(tx, &n, &n, PW, admin, 1)?;
            Ok(tx.user(id)?.unwrap())
        })
        .await
        .unwrap()
    }

    /// eng and hr spaces; ed is editor in eng, vw is viewer in eng; ed has no role in hr.
    async fn world() -> (Db, User, User, User) {
        let db = Db::open_in_memory().unwrap();
        let ed = user(&db, "ed", false).await;
        let vw = user(&db, "vw", false).await;
        let nobody = user(&db, "nobody", false).await;
        let (e, v) = (ed.id, vw.id);
        db.write(move |tx| {
            let eng = tx.create_space(&crate::store::NewSpace {
                key: "eng".into(),
                name: "Eng".into(),
                created_at: 1,
            })?;
            tx.create_space(&crate::store::NewSpace {
                key: "hr".into(),
                name: "HR".into(),
                created_at: 1,
            })?;
            tx.set_user_role(eng, e, Role::Editor)?;
            tx.set_user_role(eng, v, Role::Viewer)
        })
        .await
        .unwrap();
        (db, ed, vw, nobody)
    }

    async fn make(
        db: &Db,
        u: &User,
        key: &str,
        parent: Option<PageId>,
        title: &str,
        md: &str,
    ) -> Result<PageView> {
        let (u, key, title, md) = (
            u.clone(),
            key.to_string(),
            title.to_string(),
            md.to_string(),
        );
        db.write(move |tx| {
            create_page(
                tx,
                &u,
                &key,
                parent,
                &title,
                &md,
                "first",
                &Client::web(None),
                50,
            )
        })
        .await
    }

    async fn get(db: &Db, u: &User, key: &str, id: PageId) -> Result<PageView> {
        let (u, key) = (u.clone(), key.to_string());
        db.read(move |tx| get_page(tx, &u, &key, id)).await
    }

    #[test]
    fn slugs() {
        assert_eq!(slugify("Deploy guide: v2!"), "deploy-guide-v2");
        assert_eq!(slugify("  ???  "), "page");
    }

    #[test]
    fn version_one_stores_normalised_markdown() {
        block_on(async {
            let (db, ed, ..) = world().await;
            let v = make(&db, &ed, "eng", None, "Home", "a\n\n\n\n\nb \\$1 [[Other]]")
                .await
                .unwrap();
            assert_eq!(v.page.version, 1);
            assert_eq!(
                v.page.body,
                markdown::normalise("a\n\n\n\n\nb \\$1 [[Other]]")
            );
            assert!(!v.page.body.contains("\n\n\n"));
        });
    }

    #[test]
    fn page_links_are_rebuilt_and_titles_are_unique() {
        block_on(async {
            let (db, ed, ..) = world().await;
            let a = make(&db, &ed, "eng", None, "Alpha", "x").await.unwrap();
            let b = make(
                &db,
                &ed,
                "eng",
                None,
                "Beta",
                "see [[Alpha]] and [[eng:Alpha]] and [[Nope]]",
            )
            .await
            .unwrap();
            let id = a.page.id;
            let from = db.read(move |tx| tx.linked_from(id)).await.unwrap();
            assert_eq!(from, vec![b.page.id]);
            assert!(b.html.contains("href=\"/s/eng/p/1-alpha\""));
            assert!(b.html.contains("wikilink-missing"));
            let err = make(&db, &ed, "eng", None, " Alpha ", "")
                .await
                .unwrap_err();
            assert!(matches!(err, Error::Invalid(m) if m == TITLE_TAKEN));
        });
    }

    #[test]
    fn raw_html_is_dropped_and_unseen_space_links_render_as_missing() {
        block_on(async {
            let (db, ed, ..) = world().await;
            let ed_id = ed.id;
            db.write(move |tx| {
                let hr = tx.space_id_by_key("hr")?.unwrap();
                tx.save_page(&PageWrite {
                    id: None,
                    space_id: hr,
                    parent_id: None,
                    position: 0,
                    slug: "secret".into(),
                    title: "Secret".into(),
                    body: String::new(),
                    base_version: None,
                    actor_id: ed_id,
                    via: None,
                    summary: String::new(),
                    now: 1,
                })
            })
            .await
            .unwrap();
            let v = make(
                &db,
                &ed,
                "eng",
                None,
                "P",
                "<script>alert(1)</script>\n\n[[hr:Secret]] [[Ghost]] [[hr:Ghost]]",
            )
            .await
            .unwrap();
            assert!(!v.html.contains("<script"));
            assert!(!v.html.contains("/s/hr/"));
            let missing = v.html.matches("wikilink-missing").count();
            assert_eq!(missing, 3);
        });
    }

    #[test]
    fn roles_decide_create_and_read() {
        block_on(async {
            let (db, ed, vw, nobody) = world().await;
            let p = make(&db, &ed, "eng", None, "Home", "hi").await.unwrap();
            assert!(matches!(
                make(&db, &vw, "eng", None, "X", "").await,
                Err(Error::RoleTooLow)
            ));
            assert!(matches!(
                make(&db, &nobody, "eng", None, "X", "").await,
                Err(Error::NotFound)
            ));
            assert!(matches!(
                make(&db, &ed, "hr", None, "X", "").await,
                Err(Error::NotFound)
            ));
            assert!(get(&db, &vw, "eng", p.page.id).await.is_ok());
            assert!(matches!(
                get(&db, &nobody, "eng", p.page.id).await,
                Err(Error::NotFound)
            ));
            // A real page id under the wrong space key is not found either.
            assert!(matches!(
                get(&db, &ed, "hr", p.page.id).await,
                Err(Error::NotFound)
            ));
        });
    }

    #[test]
    fn nested_page_has_breadcrumbs_and_an_actor_line_and_an_audit_event_with_the_space() {
        block_on(async {
            let (db, ed, ..) = world().await;
            let a = make(&db, &ed, "eng", None, "A", "").await.unwrap();
            let b = make(&db, &ed, "eng", Some(a.page.id), "B", "")
                .await
                .unwrap();
            let c = make(&db, &ed, "eng", Some(b.page.id), "C", "")
                .await
                .unwrap();
            let crumbs: Vec<_> = c.breadcrumbs.iter().map(|n| n.title.as_str()).collect();
            assert_eq!(crumbs, ["A", "B"]);
            assert_eq!(
                (
                    c.updated_by_name.as_str(),
                    c.page.version,
                    c.page.updated_at
                ),
                ("ed", 1, 50)
            );
            let bad = make(&db, &ed, "eng", Some(PageId(999)), "D", "").await;
            assert!(matches!(bad, Err(Error::Invalid(_))));
            let events = db.read(|tx| tx.audit_events(10)).await.unwrap();
            let e = events
                .iter()
                .find(|e| e.event.action == "page.created")
                .unwrap();
            assert_eq!(e.event.space_id.map(|s| s.0), Some(1));
            assert_eq!(e.event.target_type.as_deref(), Some("page"));
        });
    }

    #[test]
    fn get_tree_orders_by_parent_then_position_hides_deleted_and_checks_visibility() {
        block_on(async {
            let (db, ed, vw, nobody) = world().await;
            let a = make(&db, &ed, "eng", None, "Root A", "").await.unwrap();
            let b = make(&db, &ed, "eng", None, "Root B", "").await.unwrap();
            let c1 = make(&db, &ed, "eng", Some(a.page.id), "Child 1", "")
                .await
                .unwrap();
            let c2 = make(&db, &ed, "eng", Some(a.page.id), "Child 2", "")
                .await
                .unwrap();
            let gone = make(&db, &ed, "eng", Some(b.page.id), "Gone", "")
                .await
                .unwrap();
            let gone_id = gone.page.id;
            let ed_id = ed.id;
            db.write(move |tx| tx.set_deleted(gone_id, Some(ed_id), 60))
                .await
                .unwrap();

            let nodes = db.read(move |tx| get_tree(tx, &vw, "eng")).await.unwrap();
            let summary: Vec<_> = nodes
                .iter()
                .map(|n| {
                    (
                        n.id,
                        n.parent_id,
                        n.title.as_str(),
                        n.slug.as_str(),
                        n.position,
                    )
                })
                .collect();
            assert_eq!(
                summary,
                vec![
                    (a.page.id, None, "Root A", "root-a", 0),
                    (b.page.id, None, "Root B", "root-b", 1),
                    (c1.page.id, Some(a.page.id), "Child 1", "child-1", 0),
                    (c2.page.id, Some(a.page.id), "Child 2", "child-2", 1),
                ]
            );

            let err = db
                .read(move |tx| get_tree(tx, &nobody, "eng"))
                .await
                .unwrap_err();
            assert!(matches!(err, Error::NotFound));
        });
    }

    async fn edit(
        db: &Db,
        u: &User,
        id: PageId,
        title: Option<&str>,
        md: &str,
        base: u32,
    ) -> Result<PageView> {
        let (u, title, md) = (u.clone(), title.map(String::from), md.to_string());
        db.write(move |tx| {
            update_page(
                tx,
                &u,
                "eng",
                id,
                title.as_deref(),
                &md,
                "tweak",
                base,
                &Client::web(None),
                99,
            )
        })
        .await
    }

    #[test]
    fn an_edit_stores_a_normalised_new_version_and_audits_it() {
        block_on(async {
            let (db, ed, ..) = world().await;
            let a = make(&db, &ed, "eng", None, "Alpha", "x").await.unwrap();
            let b = make(&db, &ed, "eng", None, "Beta", "y").await.unwrap();
            let id = a.page.id;
            let v = edit(&db, &ed, b.page.id, None, "see \\[\\[Alpha]]\n\n\n\nend", 1)
                .await
                .unwrap();
            assert_eq!((v.page.version, v.page.updated_at), (2, 99));
            assert_eq!(v.page.body, "see [[Alpha]]\n\nend\n");
            assert_eq!(v.page.title, "Beta");
            // The rebuilt links see the unescaped [[Alpha]].
            let from = db.read(move |tx| tx.linked_from(id)).await.unwrap();
            assert_eq!(from, vec![b.page.id]);
            let events = db.read(|tx| tx.audit_events(10)).await.unwrap();
            assert!(events.iter().any(
                |e| e.event.action == "page.updated" && e.event.target_id == Some(b.page.id.0)
            ));
        });
    }

    #[test]
    fn a_stale_base_version_is_refused_and_nothing_is_overwritten() {
        block_on(async {
            let (db, ed, ..) = world().await;
            let p = make(&db, &ed, "eng", None, "Home", "one").await.unwrap();
            let pid = p.page.id;
            edit(&db, &ed, pid, None, "two", 1).await.unwrap();
            let err = edit(&db, &ed, pid, Some("Changed"), "mine", 1)
                .await
                .unwrap_err();
            assert!(matches!(err, Error::Conflict { current: 2 }));
            let now = get(&db, &ed, "eng", pid).await.unwrap();
            assert_eq!((now.page.version, now.page.body.as_str()), (2, "two\n"));
            assert_eq!(now.page.title, "Home");
            let log = db.read(|tx| tx.audit_events(10)).await.unwrap();
            assert_eq!(
                log.iter()
                    .filter(|e| e.event.action == "page.updated")
                    .count(),
                1
            );
        });
    }

    #[test]
    fn get_tree_returns_all_1000_pages_several_levels_deep() {
        block_on(async {
            let (db, ed, vw, _) = world().await;
            let ed_id = ed.id;
            db.write(move |tx| {
                let eng = tx.space_id_by_key("eng")?.unwrap();
                let mut parents_by_level: Vec<Vec<PageId>> = Vec::new();
                let mut created = 0usize;
                // 5 levels: 10 roots, 90 at depth 2, 300 at depth 3, 300 at depth 4, 300 at depth 5.
                for (depth, count) in [(0, 10usize), (1, 90), (2, 300), (3, 300), (4, 300)] {
                    let mut level_ids = Vec::with_capacity(count);
                    for i in 0..count {
                        let parent_id = if depth == 0 {
                            None
                        } else {
                            let prev = &parents_by_level[depth - 1];
                            Some(prev[i % prev.len()])
                        };
                        created += 1;
                        let title = format!("Page {created:04}");
                        let saved = tx.save_page(&PageWrite {
                            id: None,
                            space_id: eng,
                            parent_id,
                            position: (i as i64),
                            slug: format!("page-{created:04}"),
                            title,
                            body: String::new(),
                            base_version: None,
                            actor_id: ed_id,
                            via: None,
                            summary: String::new(),
                            now: 100,
                        })?;
                        level_ids.push(saved.id);
                    }
                    parents_by_level.push(level_ids);
                }
                assert_eq!(created, 1000);
                Ok(())
            })
            .await
            .unwrap();

            let nodes = db.read(move |tx| get_tree(tx, &vw, "eng")).await.unwrap();
            assert_eq!(nodes.len(), 1000);
            // Roots come first (parent_id None), and the deepest node has a parent chain of 4.
            assert!(nodes.iter().take(10).all(|n| n.parent_id.is_none()));
            let by_id: HashMap<PageId, Option<PageId>> =
                nodes.iter().map(|n| (n.id, n.parent_id)).collect();
            let mut max_depth = 0usize;
            for n in &nodes {
                let mut depth = 1;
                let mut cur = n.parent_id;
                while let Some(p) = cur {
                    depth += 1;
                    cur = by_id[&p];
                }
                max_depth = max_depth.max(depth);
            }
            assert_eq!(max_depth, 5);
        });
    }

    #[test]
    fn renaming_updates_the_slug_and_titles_stay_unique() {
        block_on(async {
            let (db, ed, ..) = world().await;
            let a = make(&db, &ed, "eng", None, "Alpha", "").await.unwrap();
            make(&db, &ed, "eng", None, "Beta", "").await.unwrap();
            let pid = a.page.id;
            let same = edit(&db, &ed, pid, Some(" Alpha "), "x", 1).await.unwrap();
            assert_eq!((same.page.slug.as_str(), same.page.version), ("alpha", 2));
            let taken = edit(&db, &ed, pid, Some("Beta"), "x", 2).await;
            assert!(matches!(taken, Err(Error::Invalid(m)) if m == TITLE_TAKEN));
            let blank = edit(&db, &ed, pid, Some("  "), "x", 2).await;
            assert!(matches!(blank, Err(Error::Invalid(_))));
            let moved = edit(&db, &ed, pid, Some("Gamma Ray"), "x", 2)
                .await
                .unwrap();
            assert_eq!(
                (moved.page.slug.as_str(), moved.page.version),
                ("gamma-ray", 3)
            );
        });
    }

    #[test]
    fn roles_decide_who_may_edit() {
        block_on(async {
            let (db, ed, vw, nobody) = world().await;
            let p = make(&db, &ed, "eng", None, "Home", "hi").await.unwrap();
            let id = p.page.id;
            assert!(matches!(
                edit(&db, &vw, id, None, "x", 1).await,
                Err(Error::RoleTooLow)
            ));
            assert!(matches!(
                edit(&db, &nobody, id, None, "x", 1).await,
                Err(Error::NotFound)
            ));
            assert!(matches!(
                edit(&db, &ed, PageId(999), None, "x", 1).await,
                Err(Error::NotFound)
            ));
        });
    }

    #[test]
    fn recent_changes_scopes_by_space_visibility_and_paginates_with_opaque_cursor() {
        block_on(async {
            let (db, ed, vw, nobody) = world().await;
            let ed_id = ed.id;
            // Create two pages in eng (t=50 via make) and one in hr (t=60 via store).
            let p1 = make(&db, &ed, "eng", None, "First", "a").await.unwrap();
            let p2 = make(&db, &ed, "eng", None, "Second", "b").await.unwrap();
            let p1_updated = edit(&db, &ed, p1.page.id, None, "updated", 1)
                .await
                .unwrap();

            let p_hr = db
                .write(move |tx| {
                    let hr = tx.space_id_by_key("hr")?.unwrap();
                    tx.save_page(&PageWrite {
                        id: None,
                        space_id: hr,
                        parent_id: None,
                        position: 0,
                        slug: "secret".into(),
                        title: "Secret".into(),
                        body: "s".into(),
                        base_version: None,
                        actor_id: ed_id,
                        via: None,
                        summary: "hr init".into(),
                        now: 200,
                    })
                })
                .await
                .unwrap();

            // Viewer in eng sees only eng pages, newest first: p1 (t=99, v2), p2 (t=50, v1).
            let vw1 = vw.clone();
            let page1 = db
                .read(move |tx| recent_changes(tx, &vw1, Some(1), None))
                .await
                .unwrap();
            assert_eq!(page1.changes.len(), 1);
            assert_eq!(page1.changes[0].page_id, p1_updated.page.id);
            assert_eq!(page1.changes[0].version, 2);
            assert_eq!(page1.changes[0].summary, "tweak");
            assert_eq!(page1.changes[0].space_key, "eng");
            assert_eq!(page1.changes[0].space_name, "Eng");
            let cursor = page1.next_cursor.clone().expect("next cursor");

            let vw2 = vw.clone();
            let c1 = cursor.clone();
            let page2 = db
                .read(move |tx| recent_changes(tx, &vw2, Some(1), Some(&c1)))
                .await
                .unwrap();
            assert_eq!(page2.changes.len(), 1);
            assert_eq!(page2.changes[0].page_id, p2.page.id);
            assert!(page2.next_cursor.is_none());

            // Nobody sees nothing; deactivated user sees nothing; invalid cursor fails.
            let n1 = nobody.clone();
            assert!(
                db.read(move |tx| recent_changes(tx, &n1, None, None))
                    .await
                    .unwrap()
                    .changes
                    .is_empty()
            );
            let mut deactivated = vw.clone();
            deactivated.deactivated_at = Some(500);
            assert!(
                db.read(move |tx| recent_changes(tx, &deactivated, None, None))
                    .await
                    .unwrap()
                    .changes
                    .is_empty()
            );
            assert!(matches!(
                db.read(move |tx| recent_changes(tx, &vw, None, Some("bad")))
                    .await,
                Err(Error::Invalid(_))
            ));

            // Site admin sees hr as well.
            let sa = user(&db, "sa", true).await;
            let sa_all = db
                .read(move |tx| recent_changes(tx, &sa, None, None))
                .await
                .unwrap();
            assert_eq!(
                sa_all.changes.iter().map(|c| c.page_id).collect::<Vec<_>>(),
                vec![p_hr.id, p1_updated.page.id, p2.page.id]
            );
        });
    }
}
