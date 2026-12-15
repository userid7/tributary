//! Pages: create and read (SPEC sections 6, 7 and 8). Sync and I/O free: the caller passes `now`.
//! The save steps of SPEC section 7 live here so the web API and MCP share them.

use std::collections::HashMap;

use serde_json::json;

use crate::domain::auth::Client;
use crate::domain::diff::{self, Diff};
use crate::domain::markdown::{self, wiki_links};
use crate::domain::spaces::{self, Role};
use crate::domain::{Error, PageId, Result};
use crate::store::{
    NewAuditEvent, Page, PageVersion, PageWrite, Space, TreeNode, Tx, User, VersionMeta,
};

pub const TITLE_MAX_CHARS: usize = 200;
pub const TITLE_TAKEN: &str = "A page with this title already exists in this space.";
pub const HISTORY_DEFAULT_PAGE_SIZE: u32 = 50;
pub const HISTORY_MAX_PAGE_SIZE: u32 = 100;
const VERSION_CURSOR_PREFIX: &str = "v1_";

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

/// What the save-conflict screen needs once `update_page` said `Error::Conflict` (SPEC section 9).
#[derive(Debug, Clone)]
pub struct ConflictView {
    /// The page as it is now, with who saved it and when.
    pub current: PageView,
    /// What others changed: the version you started from -> the current version.
    pub theirs: Diff,
    /// What saving would change: the current version -> your text.
    pub yours: Diff,
}

/// Editors and above, so it shows nothing `get_page` would not. `base_version` is the version
/// the editor started from; if it no longer exists the "theirs" diff starts from empty text.
pub fn conflict_view(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: PageId,
    base_version: u32,
    markdown: &str,
) -> Result<ConflictView> {
    spaces::require_role(tx, actor, key, Role::Editor)?;
    let current = get_page(tx, actor, key, id)?;
    let base = tx
        .page_version(id, base_version)?
        .map(|v| v.body)
        .unwrap_or_default();
    let theirs = diff::diff(&base, &current.page.body);
    let yours = diff::diff(&current.page.body, &markdown::normalise(markdown));
    Ok(ConflictView {
        current,
        theirs,
        yours,
    })
}

/// Paginated version history of a page, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionList {
    pub versions: Vec<VersionMeta>,
    pub next_cursor: Option<String>,
}

/// Diff between two saved versions of a page (SPEC section 9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionDiff {
    pub from: Option<VersionMeta>,
    pub to: VersionMeta,
    pub diff: Diff,
}

fn encode_version_cursor(version: u32) -> String {
    format!("{VERSION_CURSOR_PREFIX}{version:08x}")
}

fn decode_version_cursor(cursor: &str) -> Result<u32> {
    let hex = cursor
        .strip_prefix(VERSION_CURSOR_PREFIX)
        .ok_or(Error::Invalid("Invalid cursor."))?;
    if hex.len() != 8 {
        return Err(Error::Invalid("Invalid cursor."));
    }
    let version = u32::from_str_radix(hex, 16).map_err(|_| Error::Invalid("Invalid cursor."))?;
    if version == 0 {
        return Err(Error::Invalid("Invalid cursor."));
    }
    Ok(version)
}

/// Viewers and above. Lists versions of a live page newest first with cursor pagination.
/// A deleted page, a page in another space, or a space you cannot see are all `NotFound`.
pub fn list_versions(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: PageId,
    cursor: Option<&str>,
    limit: Option<u32>,
) -> Result<VersionList> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let _page = tx
        .page(id)?
        .filter(|p| p.space_id == view.space.id)
        .ok_or(Error::NotFound)?;
    let before_version = match cursor.map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => Some(decode_version_cursor(c)?),
        None => None,
    };
    let page_size = limit
        .unwrap_or(HISTORY_DEFAULT_PAGE_SIZE)
        .clamp(1, HISTORY_MAX_PAGE_SIZE);
    let mut versions = tx.list_versions(id, before_version, page_size + 1)?;
    let next_cursor = if versions.len() > page_size as usize {
        versions.truncate(page_size as usize);
        versions.last().map(|v| encode_version_cursor(v.version))
    } else {
        None
    };
    Ok(VersionList {
        versions,
        next_cursor,
    })
}

/// Viewers and above. Compares two versions of a live page using `domain::diff`.
/// `to` defaults to the page's current version; `from` defaults to `to - 1` (or empty text when `to == 1`).
pub fn version_diff(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: PageId,
    from: Option<u32>,
    to: Option<u32>,
) -> Result<VersionDiff> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let page = tx
        .page(id)?
        .filter(|p| p.space_id == view.space.id)
        .ok_or(Error::NotFound)?;
    let to_num = to.unwrap_or(page.version);
    if to_num == 0 {
        return Err(Error::Invalid("Invalid version number."));
    }
    let to_pv = tx.page_version(id, to_num)?.ok_or(Error::NotFound)?;
    let from_pv = match from {
        Some(0) => return Err(Error::Invalid("Invalid version number.")),
        Some(f) => Some(tx.page_version(id, f)?.ok_or(Error::NotFound)?),
        None if to_num > 1 => Some(tx.page_version(id, to_num - 1)?.ok_or(Error::NotFound)?),
        None => None,
    };
    let old_body = from_pv.as_ref().map(|v| v.body.as_str()).unwrap_or("");
    let diff = diff::diff(old_body, &to_pv.body);
    Ok(VersionDiff {
        from: from_pv.as_ref().map(PageVersion::meta),
        to: to_pv.meta(),
        diff,
    })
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
    fn list_versions_paginates_newest_first_with_opaque_cursor() {
        block_on(async {
            let (db, ed, vw, _) = world().await;
            let p = make(&db, &ed, "eng", None, "Doc", "one").await.unwrap();
            let id = p.page.id;
            let ed_id = ed.id;
            db.write(move |tx| {
                tx.save_page(&PageWrite {
                    id: Some(id),
                    space_id: crate::domain::SpaceId(1),
                    parent_id: None,
                    position: 0,
                    slug: "doc".into(),
                    title: "Doc".into(),
                    body: "two\n".into(),
                    base_version: Some(1),
                    actor_id: ed_id,
                    via: Some("Claude Code".into()),
                    summary: "agent edit".into(),
                    now: 60,
                })?;
                tx.save_page(&PageWrite {
                    id: Some(id),
                    space_id: crate::domain::SpaceId(1),
                    parent_id: None,
                    position: 0,
                    slug: "doc".into(),
                    title: "Doc".into(),
                    body: "three\n".into(),
                    base_version: Some(2),
                    actor_id: ed_id,
                    via: None,
                    summary: "human edit".into(),
                    now: 70,
                })
            })
            .await
            .unwrap();

            let p1 = db
                .read({
                    let vw = vw.clone();
                    move |tx| list_versions(tx, &vw, "eng", id, None, Some(2))
                })
                .await
                .unwrap();
            assert_eq!(
                p1.versions
                    .iter()
                    .map(|v| (
                        v.version,
                        v.author_name.as_str(),
                        v.via.as_deref(),
                        v.summary.as_str()
                    ))
                    .collect::<Vec<_>>(),
                vec![
                    (3, "ed", None, "human edit"),
                    (2, "ed", Some("Claude Code"), "agent edit"),
                ]
            );
            let c1 = p1.next_cursor.clone().expect("cursor to v1");

            let p2 = db
                .read({
                    let vw = vw.clone();
                    move |tx| list_versions(tx, &vw, "eng", id, Some(&c1), Some(2))
                })
                .await
                .unwrap();
            assert_eq!(p2.versions.len(), 1);
            assert_eq!(p2.versions[0].version, 1);
            assert_eq!(p2.versions[0].summary, "first");
            assert!(p2.next_cursor.is_none());

            let bad = db
                .read(move |tx| list_versions(tx, &vw, "eng", id, Some("bogus"), None))
                .await
                .unwrap_err();
            assert!(matches!(bad, Error::Invalid(_)));
        });
    }

    #[test]
    fn list_versions_and_diff_enforce_visibility_and_hide_deleted_or_other_space() {
        block_on(async {
            let (db, ed, vw, nobody) = world().await;
            let p = make(&db, &ed, "eng", None, "Doc", "one").await.unwrap();
            let id = p.page.id;
            edit(&db, &ed, id, None, "two", 1).await.unwrap();

            // Viewer can read both history and diff.
            assert!(
                db.read({
                    let vw = vw.clone();
                    move |tx| list_versions(tx, &vw, "eng", id, None, None)
                })
                .await
                .is_ok()
            );
            assert!(
                db.read({
                    let vw = vw.clone();
                    move |tx| version_diff(tx, &vw, "eng", id, Some(1), Some(2))
                })
                .await
                .is_ok()
            );

            // No role and wrong space key both get NotFound.
            for (u, key) in [(&nobody, "eng"), (&ed, "hr")] {
                let u1 = u.clone();
                let u2 = u.clone();
                assert!(matches!(
                    db.read(move |tx| list_versions(tx, &u1, key, id, None, None))
                        .await,
                    Err(Error::NotFound)
                ));
                assert!(matches!(
                    db.read(move |tx| version_diff(tx, &u2, key, id, Some(1), Some(2)))
                        .await,
                    Err(Error::NotFound)
                ));
            }

            // Deleted page returns NotFound for both.
            let ed_id = ed.id;
            db.write(move |tx| tx.set_deleted(id, Some(ed_id), 120))
                .await
                .unwrap();
            assert!(matches!(
                db.read({
                    let vw = vw.clone();
                    move |tx| list_versions(tx, &vw, "eng", id, None, None)
                })
                .await,
                Err(Error::NotFound)
            ));
            assert!(matches!(
                db.read(move |tx| version_diff(tx, &vw, "eng", id, Some(1), Some(2)))
                    .await,
                Err(Error::NotFound)
            ));
        });
    }

    #[test]
    fn version_diff_compares_non_adjacent_versions_and_defaults_from_to_previous() {
        block_on(async {
            let (db, ed, vw, _) = world().await;
            let p = make(&db, &ed, "eng", None, "Doc", "alpha\nbeta")
                .await
                .unwrap();
            let id = p.page.id;
            edit(&db, &ed, id, None, "alpha\ngamma", 1).await.unwrap();
            edit(&db, &ed, id, None, "alpha\ndelta\nepsilon", 2)
                .await
                .unwrap();

            // Non-adjacent: v1 -> v3.
            let d13 = db
                .read({
                    let vw = vw.clone();
                    move |tx| version_diff(tx, &vw, "eng", id, Some(1), Some(3))
                })
                .await
                .unwrap();
            assert_eq!(d13.from.as_ref().map(|v| v.version), Some(1));
            assert_eq!(d13.to.version, 3);
            assert!(
                d13.diff
                    .inline
                    .iter()
                    .any(|s| s.op == diff::Op::Delete && s.text == "beta")
            );
            assert!(
                d13.diff
                    .inline
                    .iter()
                    .any(|s| s.op == diff::Op::Insert && s.text.contains("delta"))
            );
            assert!(
                d13.diff
                    .lines
                    .iter()
                    .any(|l| l.op == diff::Op::Insert && l.text == "epsilon")
            );

            // Default from: to=3 with from=None diffs v2 -> v3.
            let d_prev = db
                .read({
                    let vw = vw.clone();
                    move |tx| version_diff(tx, &vw, "eng", id, None, Some(3))
                })
                .await
                .unwrap();
            assert_eq!(d_prev.from.as_ref().map(|v| v.version), Some(2));
            assert_eq!(d_prev.to.version, 3);
            assert!(
                d_prev
                    .diff
                    .inline
                    .iter()
                    .any(|s| s.op == diff::Op::Delete && s.text == "gamma")
            );

            // to=1 with from=None diffs empty text -> v1.
            let d_first = db
                .read({
                    let vw = vw.clone();
                    move |tx| version_diff(tx, &vw, "eng", id, None, Some(1))
                })
                .await
                .unwrap();
            assert!(d_first.from.is_none());
            assert_eq!(d_first.to.version, 1);
            assert!(d_first.diff.inline.iter().all(|s| s.op == diff::Op::Insert));

            // Missing version is NotFound; version 0 is Invalid.
            assert!(matches!(
                db.read({
                    let vw = vw.clone();
                    move |tx| version_diff(tx, &vw, "eng", id, Some(1), Some(9))
                })
                .await,
                Err(Error::NotFound)
            ));
            assert!(matches!(
                db.read(move |tx| version_diff(tx, &vw, "eng", id, Some(0), Some(2)))
                    .await,
                Err(Error::Invalid(_))
            ));
        });
    }
}
