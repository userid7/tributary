//! Pages: create and read (SPEC sections 6, 7 and 8). Sync and I/O free: the caller passes `now`.
//! The save steps of SPEC section 7 live here so the web API and MCP share them.

use std::collections::{HashMap, HashSet};

use serde_json::json;

use crate::domain::auth::Client;
use crate::domain::diff::{self, Diff};
use crate::domain::markdown::{self, Heading, wiki_links};
use crate::domain::notify::{self, Event};
use crate::domain::spaces::{self, Role};
use crate::domain::tickets;
use crate::domain::{Error, PageId, Result, SpaceId};
use crate::store::{
    Attachment, NewAuditEvent, Page, PageKind, PageRef, PageVersion, PageWrite, RecentChange,
    RecentQuery, Space, SpaceView, TrashEntry, TreeNode, Tx, User, VersionMeta, WatchState,
};

pub const TITLE_MAX_CHARS: usize = 200;
pub const TITLE_TAKEN: &str = "A page with this title already exists in this space.";
pub const HISTORY_DEFAULT_PAGE_SIZE: u32 = 50;
pub const HISTORY_MAX_PAGE_SIZE: u32 = 100;
const VERSION_CURSOR_PREFIX: &str = "v1_";
pub const RECENT_DEFAULT_LIMIT: u32 = 20;
pub const RECENT_MAX_LIMIT: u32 = 100;
const RECENT_CURSOR_PREFIX: &str = "r1_";

/// A page of newest live-page versions visible to the caller, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentPage {
    pub changes: Vec<RecentChange>,
    pub next_cursor: Option<String>,
    /// The changes whose page is a ticket, by page id.
    pub tickets: HashMap<PageId, tickets::TicketRef>,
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
    /// Headings in document order for "On this page".
    pub headings: Vec<Heading>,
    /// Live pages in spaces visible to the reader that link here.
    pub linked_from: Vec<PageRef>,
    /// Live pages in spaces visible to the reader that mention this title without linking here.
    pub mentioned_in: Vec<PageRef>,
    /// Display name of whoever saved this version.
    pub updated_by_name: String,
    /// Live attachments, newest first (one indexed query).
    pub attachments: Vec<Attachment>,
    /// Active watchers and whether the reader is one (one indexed query).
    pub watch: WatchState,
    /// Mentioned usernames that exist but cannot see the space (populated on save).
    pub mentions_without_access: Vec<String>,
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

pub(crate) fn check_title(title: &str) -> Result<&str> {
    let title = title.trim();
    if title.is_empty() {
        return Err(Error::Invalid("Enter a title for the page."));
    }
    if title.chars().count() > TITLE_MAX_CHARS {
        return Err(Error::Invalid("The title can be at most 200 characters."));
    }
    Ok(title)
}

/// The key of the live space that holds live page `id`, if the actor has at least role `min`
/// there. No role, a deleted page and a page in a deleted space are all `NotFound`, the same
/// as a page that never existed; a role below `min` is `RoleTooLow`. For callers that have
/// only a page id (MCP); the space-scoped functions below then run their own checks.
pub fn page_space_key(tx: &mut dyn Tx, actor: &User, id: PageId, min: Role) -> Result<String> {
    let page = tx.page(id)?.ok_or(Error::NotFound)?;
    let view = spaces::list_spaces(tx, actor)?
        .into_iter()
        .find(|v| v.space.id == page.space_id)
        .ok_or(Error::NotFound)?;
    if view.role < min {
        return Err(Error::RoleTooLow);
    }
    Ok(view.space.key)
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
    let (id, without_access) = create_in_space(
        tx,
        actor,
        &space,
        parent,
        position,
        PageKind::Page,
        title,
        markdown,
        summary,
        client,
        now,
    )?;
    let mut page_view = get_page(tx, actor, key, id)?;
    page_view.mentions_without_access = without_access;
    Ok(page_view)
}

/// The save steps of SPEC section 7 for a new page or ticket text: version 1, links, search,
/// watch, mentions and the `page.created` audit event. The caller has checked the role, the
/// title and the parent. Returns the page id and the mentioned users who cannot see the space.
#[allow(clippy::too_many_arguments)]
pub(crate) fn create_in_space(
    tx: &mut dyn Tx,
    actor: &User,
    space: &Space,
    parent: Option<PageId>,
    position: i64,
    kind: PageKind,
    title: &str,
    markdown: &str,
    summary: &str,
    client: &Client,
    now: i64,
) -> Result<(PageId, Vec<String>)> {
    let body = markdown::normalise(markdown);
    let saved = tx.save_page_kind(
        &PageWrite {
            id: None,
            space_id: space.id,
            parent_id: parent,
            position,
            slug: slugify(title),
            title: title.into(),
            body: body.clone(),
            base_version: None,
            actor_id: actor.id,
            via: client.via.clone(),
            summary: summary.trim().into(),
            now,
        },
        kind,
    )?;
    let links = resolve_links(tx, actor, space, &body)?;
    let targets: Vec<PageId> = links.values().flatten().map(|(id, _)| *id).collect();
    tx.set_links(saved.id, &targets)?;
    tx.sync_search_index(saved.id)?;
    notify::auto_watch(tx, actor.id, saved.id)?;
    let mention_candidates = markdown::mentions(&body);
    let resolved_mentions = notify::resolve_mentions(tx, space.id, &mention_candidates, None)?;
    if !resolved_mentions.notify.is_empty() {
        notify::notify(
            tx,
            actor,
            client,
            Event::PageSaved {
                page: saved.id,
                version: 1,
                mentions: resolved_mentions.notify,
            },
            now,
        )?;
    }
    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
        action: "page.created".into(),
        target_type: Some("page".into()),
        target_id: Some(saved.id.0),
        space_id: Some(space.id),
        detail: json!({ "title": title, "version": 1 }).to_string(),
        ip: client.ip.clone(),
    })?;
    Ok((saved.id, resolved_mentions.without_access))
}

/// Viewers and above: the space whose tree the actor may read. The API checks this on every tree
/// request, then serves a cached tree for that space when nothing changed (`Db::tree_gen`).
pub fn tree_space(tx: &mut dyn Tx, actor: &User, key: &str) -> Result<SpaceId> {
    Ok(spaces::get_space(tx, actor, key)?.space.id)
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
        via: client.via.clone(),
        summary: summary.trim().into(),
        now,
    })?;
    let links = resolve_links(tx, actor, &space, &body)?;
    let targets: Vec<PageId> = links.values().flatten().map(|(id, _)| *id).collect();
    tx.set_links(id, &targets)?;
    tx.sync_search_index(id)?;
    notify::auto_watch(tx, actor.id, id)?;
    let old_candidates: HashSet<String> = markdown::mentions(&old.body).into_iter().collect();
    let new_candidates = markdown::mentions(&body);
    let resolved_mentions =
        notify::resolve_mentions(tx, space.id, &new_candidates, Some(&old_candidates))?;
    notify::notify(
        tx,
        actor,
        client,
        Event::PageSaved {
            page: id,
            version: saved.version,
            mentions: resolved_mentions.notify,
        },
        now,
    )?;
    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
        action: "page.updated".into(),
        target_type: Some("page".into()),
        target_id: Some(id.0),
        space_id: Some(space.id),
        detail: json!({ "title": title, "version": saved.version }).to_string(),
        ip: client.ip.clone(),
    })?;
    let mut page_view = get_page(tx, actor, key, id)?;
    page_view.mentions_without_access = resolved_mentions.without_access;
    Ok(page_view)
}

/// Editors and above. Saves the text of an old version as a new version on top of the current
/// one, with the summary "Restored from version N". The title stays as it is now. Restoring text
/// equal to the current text saves nothing: the answer is the page as it is and `false`. Nothing
/// in history is touched. Returns the page and whether a version was saved.
pub fn restore_version(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: PageId,
    version: u32,
    client: &Client,
    now: i64,
) -> Result<(PageView, bool)> {
    let view = spaces::require_role(tx, actor, key, Role::Editor)?;
    let page = tx
        .page(id)?
        .filter(|p| p.space_id == view.space.id)
        .ok_or(Error::NotFound)?;
    let old = tx.page_version(id, version)?.ok_or(Error::NotFound)?;
    if old.body == page.body {
        return Ok((get_page(tx, actor, key, id)?, false));
    }
    let saved = update_page(
        tx,
        actor,
        key,
        id,
        None,
        &old.body,
        &format!("Restored from version {version}"),
        page.version,
        client,
        now,
    )?;
    Ok((saved, true))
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
    /// Both sets of changes in one text, when they touch different parts of the page.
    pub merged: Option<String>,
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
    let base = tx.page_version(id, base_version)?.map(|v| v.body);
    let mine = markdown::normalise(markdown);
    // No merge without the version the editor started from.
    let merged = base
        .as_deref()
        .and_then(|b| diff::merge3(b, &current.page.body, &mine));
    let theirs = diff::diff(base.as_deref().unwrap_or_default(), &current.page.body);
    let yours = diff::diff(&current.page.body, &mine);
    Ok(ConflictView {
        current,
        theirs,
        yours,
        merged,
    })
}

/// True when a rejected save from `base_version` could be combined with the newer version.
pub fn conflict_merges(
    tx: &mut dyn Tx,
    actor: &User,
    id: PageId,
    base_version: u32,
    markdown: &str,
) -> Result<bool> {
    let key = page_space_key(tx, actor, id, Role::Editor)?;
    let view = conflict_view(tx, actor, &key, id, base_version, markdown)?;
    Ok(view.merged.is_some())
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

fn list_versions_for_page(
    tx: &mut dyn Tx,
    id: PageId,
    cursor: Option<&str>,
    limit: Option<u32>,
) -> Result<VersionList> {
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
    list_versions_for_page(tx, id, cursor, limit)
}

/// Viewers and above. Lists versions of a live page resolved by id across visible spaces.
pub fn list_versions_by_id(
    tx: &mut dyn Tx,
    actor: &User,
    id: PageId,
    cursor: Option<&str>,
    limit: Option<u32>,
) -> Result<VersionList> {
    let (_view, _page) = visible_page(tx, actor, id)?;
    list_versions_for_page(tx, id, cursor, limit)
}

/// Viewers and above. Reads one saved version of a live page resolved by id.
pub fn read_version(
    tx: &mut dyn Tx,
    actor: &User,
    id: PageId,
    version: u32,
) -> Result<PageVersion> {
    let (_view, _page) = visible_page(tx, actor, id)?;
    if version == 0 {
        return Err(Error::Invalid("Invalid version number."));
    }
    tx.page_version(id, version)?.ok_or(Error::NotFound)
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

/// Resolves a live page by id in a live space the actor has a role in (viewer or above).
/// Missing pages, deleted pages, deleted spaces, deactivated users, and spaces without a role
/// all return `Error::NotFound`.
pub fn visible_page(tx: &mut dyn Tx, actor: &User, id: PageId) -> Result<(SpaceView, Page)> {
    if actor.deactivated_at.is_some() {
        return Err(Error::NotFound);
    }
    let page = tx.page(id)?.ok_or(Error::NotFound)?;
    let view = spaces::list_spaces(tx, actor)?
        .into_iter()
        .find(|v| v.space.id == page.space_id)
        .ok_or(Error::NotFound)?;
    Ok((view, page))
}

fn get_page_in_view(
    tx: &mut dyn Tx,
    actor: &User,
    view: SpaceView,
    page: Page,
) -> Result<PageView> {
    let id = page.id;
    let links = resolve_links(tx, actor, &view.space, &page.body)?;
    let mention_candidates = markdown::mentions(&page.body);
    let existing_mentions: HashSet<String> = if mention_candidates.is_empty() {
        HashSet::new()
    } else {
        tx.users_by_names(&mention_candidates)?
            .into_iter()
            .map(|u| u.username)
            .collect()
    };
    let html = markdown::render_with_mentions(
        &page.body,
        &|k: Option<&str>, t: &str| {
            links
                .get(&(k.map(String::from), t.to_string()))
                .and_then(|v| v.as_ref().map(|(_, url)| url.clone()))
        },
        &|u: &str| existing_mentions.contains(u),
    );
    let breadcrumbs = tx.ancestors(id)?;
    let headings = markdown::headings(&page.body);
    let linked_from = tx.backlinks(id, actor.id, actor.is_site_admin)?;
    let mentioned_in = tx.mentioned_in(id, &page.title, actor.id, actor.is_site_admin)?;
    let attachments = tx.attachments(id, false)?;
    let watch = tx.watch_state(id, actor.id)?;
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
        headings,
        linked_from,
        mentioned_in,
        updated_by_name,
        attachments,
        watch,
        mentions_without_access: Vec::new(),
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
    get_page_in_view(tx, actor, view, page)
}

/// Viewers and above. Resolves a live page by id across spaces the actor can see.
pub fn get_page_by_id(tx: &mut dyn Tx, actor: &User, id: PageId) -> Result<PageView> {
    let (view, page) = visible_page(tx, actor, id)?;
    get_page_in_view(tx, actor, view, page)
}

/// Viewers and above. Resolves a live page by space key and exact title.
pub fn get_page_by_title(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    title: &str,
) -> Result<PageView> {
    let view = spaces::require_role(tx, actor, key.trim(), Role::Viewer)?;
    let title = check_title(title)?;
    let node = tx
        .page_by_title(view.space.id, title)?
        .ok_or(Error::NotFound)?;
    let page = tx.page(node.id)?.ok_or(Error::NotFound)?;
    get_page_in_view(tx, actor, view, page)
}

/// Viewers and above. Lists live visible pages linking to `id`.
pub fn backlinks(tx: &mut dyn Tx, actor: &User, id: PageId) -> Result<Vec<PageRef>> {
    let (_view, _page) = visible_page(tx, actor, id)?;
    tx.backlinks(id, actor.id, actor.is_site_admin)
}

/// Editors and above on the mentioning page (`id` in space `key`). Replaces the first plain
/// mention of `target_id`'s title with `[[Title]]` (or `[[Title|as written]]` when casing
/// differs, and `[[space:Title...]]` across spaces) and saves through `update_page` with
/// summary `"Linked to <Title>"`.
#[allow(clippy::too_many_arguments)]
pub fn link_mention(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: PageId,
    target_id: PageId,
    base_version: u32,
    client: &Client,
    now: i64,
) -> Result<PageView> {
    let view = spaces::require_role(tx, actor, key, Role::Editor)?;
    let mentioning = tx
        .page(id)?
        .filter(|p| p.space_id == view.space.id)
        .ok_or(Error::NotFound)?;
    if target_id == id {
        return Err(Error::Invalid("A page cannot link to itself."));
    }
    let target = tx.page(target_id)?.ok_or(Error::NotFound)?;
    let target_space_key = if target.space_id == view.space.id {
        None
    } else {
        let visible = tx.spaces_for(actor.id, actor.is_site_admin)?;
        let ts = visible
            .into_iter()
            .find(|s| s.space.id == target.space_id)
            .ok_or(Error::NotFound)?;
        Some(ts.space.key)
    };
    if mentioning.version != base_version {
        return Err(Error::Conflict {
            current: mentioning.version,
        });
    }
    let updated_body =
        markdown::link_first_mention(&mentioning.body, target_space_key.as_deref(), &target.title)
            .ok_or(Error::Invalid("No plain mention of that page was found."))?;
    let summary = format!("Linked to {}", target.title);
    update_page(
        tx,
        actor,
        key,
        id,
        None,
        &updated_body,
        &summary,
        base_version,
        client,
        now,
    )
}

pub(crate) type Resolved = HashMap<(Option<String>, String), Option<(PageId, String)>>;

pub(crate) fn render_in_space(
    tx: &mut dyn Tx,
    actor: &User,
    here: &Space,
    md: &str,
    cache: &mut Resolved,
    existing_mentions: &HashSet<String>,
) -> Result<String> {
    resolve_links_into(tx, actor, here, md, cache)?;
    Ok(markdown::render_with_mentions(
        md,
        &|k: Option<&str>, t: &str| {
            cache
                .get(&(k.map(String::from), t.to_string()))
                .and_then(|v| v.as_ref().map(|(_, url)| url.clone()))
        },
        &|u: &str| existing_mentions.contains(u),
    ))
}

/// Looks every `[[link]]` up as this reader. A page that does not exist and a space the
/// reader cannot see both come back `None`, so they render the same (SPEC section 8).
fn resolve_links(tx: &mut dyn Tx, actor: &User, here: &Space, md: &str) -> Result<Resolved> {
    let mut out = Resolved::new();
    resolve_links_into(tx, actor, here, md, &mut out)?;
    Ok(out)
}

fn resolve_links_into(
    tx: &mut dyn Tx,
    actor: &User,
    here: &Space,
    md: &str,
    out: &mut Resolved,
) -> Result<()> {
    for l in wiki_links(md) {
        if l.title.is_empty() {
            continue;
        }
        let k = (l.space_key.clone(), l.title.clone());
        if out.contains_key(&k) {
            continue;
        }
        // A key such as ENG-42 names the ticket, in any space the reader can see.
        if l.space_key.is_none()
            && let Some(hit) = tickets::link_target(tx, actor, &l.title)?
        {
            out.insert(k, Some(hit));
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
    Ok(())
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
#[cfg(test)] // the API and MCP call `recent_changes_filtered`; the tests keep this short form
pub fn recent_changes(
    tx: &mut dyn Tx,
    actor: &User,
    limit: Option<u32>,
    cursor: Option<&str>,
) -> Result<RecentPage> {
    recent_changes_filtered(tx, actor, None, None, limit, cursor)
}

/// Same as `recent_changes`, optionally filtered to one space key and `at >= since`.
pub fn recent_changes_filtered(
    tx: &mut dyn Tx,
    actor: &User,
    space_key: Option<&str>,
    since: Option<i64>,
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
            tickets: HashMap::new(),
        });
    }
    let space_key = space_key
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);
    let page_size = limit
        .unwrap_or(RECENT_DEFAULT_LIMIT)
        .clamp(1, RECENT_MAX_LIMIT);
    let mut changes = tx.recent_changes_filtered(
        &RecentQuery {
            user_id: actor.id,
            site_admin: actor.is_site_admin,
            before,
            limit: page_size + 1,
        },
        space_key.as_deref(),
        since,
    )?;
    let next_cursor = if changes.len() > page_size as usize {
        changes.truncate(page_size as usize);
        changes
            .last()
            .map(|c| encode_recent_cursor(c.at, c.page_id))
    } else {
        None
    };
    let ids: Vec<PageId> = changes.iter().map(|c| c.page_id).collect();
    let tickets = tickets::ticket_refs(tx, &ids)?;
    Ok(RecentPage {
        changes,
        next_cursor,
        tickets,
    })
}

/// Editors and above. Moves a live page under `new_parent` (or to the top level when `None`)
/// at 0-based `position` among the target parent's other live children, renumbering old and
/// new siblings `0..n` without creating a new page version. Audits `page.moved` when parent
/// or position changed.
#[allow(clippy::too_many_arguments)]
pub fn move_page(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: PageId,
    new_parent: Option<PageId>,
    position: i64,
    client: &Client,
    now: i64,
) -> Result<PageView> {
    let view = spaces::require_role(tx, actor, key, Role::Editor)?;
    let space = view.space;
    let old = tx
        .page(id)?
        .filter(|p| p.space_id == space.id)
        .ok_or(Error::NotFound)?;
    if old.kind == PageKind::Ticket {
        return Err(Error::Invalid("A ticket is not part of the page tree."));
    }
    if position < 0 {
        return Err(Error::Invalid("Position must be zero or greater."));
    }
    if new_parent == Some(id) {
        return Err(Error::Invalid("A page cannot be moved under itself."));
    }
    let tree = tx.tree(space.id)?;
    if let Some(p) = new_parent {
        if !tree.iter().any(|n| n.id == p) {
            return Err(Error::Invalid("Choose a parent page in this space."));
        }
        let parent_map: HashMap<PageId, Option<PageId>> =
            tree.iter().map(|n| (n.id, n.parent_id)).collect();
        let mut cur = Some(p);
        let mut steps = 0usize;
        while let Some(nid) = cur {
            if nid == id {
                return Err(Error::Invalid(
                    "A page cannot be moved under one of its own child pages.",
                ));
            }
            steps += 1;
            if steps > tree.len() {
                break;
            }
            cur = parent_map.get(&nid).copied().flatten();
        }
    }

    tx.move_page(id, new_parent, position)?;
    let after = tx.page(id)?.ok_or(Error::NotFound)?;
    if (old.parent_id, old.position) != (after.parent_id, after.position) {
        tx.audit(&NewAuditEvent {
            at: now,
            actor_id: Some(actor.id),
            actor_via: Some(client.label()),
            actor_client: client.agent.clone(),
            space_id: Some(space.id),
            action: "page.moved".into(),
            target_type: Some("page".into()),
            target_id: Some(id.0),
            detail: json!({
                "title": after.title,
                "before": {
                    "parent_id": old.parent_id.map(|p| p.0),
                    "position": old.position,
                },
                "after": {
                    "parent_id": after.parent_id.map(|p| p.0),
                    "position": after.position,
                },
            })
            .to_string(),
            ip: client.ip.clone(),
        })?;
    }
    get_page(tx, actor, key, id)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedPage {
    pub id: PageId,
    pub title: String,
    pub child_count: u32,
}

#[derive(Debug, Clone)]
pub struct RestoredPage {
    pub page: PageView,
    pub restored_to_top_level: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurgedPage {
    pub id: PageId,
    pub title: String,
    pub child_count: u32,
}

/// Editors and above. Moves the page and its whole live subtree to the trash in one
/// transaction, updates the search index, and audits `page.deleted` with `space_id`.
pub fn delete_page(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: PageId,
    client: &Client,
    now: i64,
) -> Result<DeletedPage> {
    let view = spaces::require_role(tx, actor, key, Role::Editor)?;
    let deleted = tx.delete_subtree(view.space.id, id, actor.id, now)?;
    for pid in &deleted.deleted_ids {
        tx.sync_search_index(*pid)?;
    }
    let child_count = deleted.deleted_ids.len().saturating_sub(1) as u32;
    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
        space_id: Some(view.space.id),
        action: "page.deleted".into(),
        target_type: Some("page".into()),
        target_id: Some(id.0),
        detail: json!({
            "title": deleted.title,
            "children": child_count,
        })
        .to_string(),
        ip: client.ip.clone(),
    })?;
    Ok(DeletedPage {
        id: deleted.id,
        title: deleted.title,
        child_count,
    })
}

/// Space admins only. Lists deleted root pages in the space, newest deleted first.
pub fn list_trash(tx: &mut dyn Tx, actor: &User, key: &str) -> Result<Vec<TrashEntry>> {
    let view = spaces::require_role(tx, actor, key, Role::Admin)?;
    tx.list_trash(view.space.id)
}

/// Space admins only. Restores a deleted root and its subtree under its old parent (or at the
/// top level if the parent is gone or deleted), re-indexes search, and audits `page.restored`.
pub fn restore_page(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: PageId,
    client: &Client,
    now: i64,
) -> Result<RestoredPage> {
    let view = spaces::require_role(tx, actor, key, Role::Admin)?;
    let restored = tx.restore_subtree(view.space.id, id)?;
    for pid in &restored.restored_ids {
        tx.sync_search_index(*pid)?;
    }
    let child_count = restored.restored_ids.len().saturating_sub(1) as u32;
    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
        space_id: Some(view.space.id),
        action: "page.restored".into(),
        target_type: Some("page".into()),
        target_id: Some(id.0),
        detail: json!({
            "title": restored.title,
            "children": child_count,
            "parent_id": restored.parent_id.map(|p| p.0),
            "restored_to_top_level": restored.restored_to_top_level,
        })
        .to_string(),
        ip: client.ip.clone(),
    })?;
    let page = get_page(tx, actor, key, id)?;
    Ok(RestoredPage {
        page,
        restored_to_top_level: restored.restored_to_top_level,
    })
}

/// Space admins only. Permanently deletes a trashed root, its subtree, versions and links while
/// keeping audit rows, and audits `page.purged` with `space_id`.
pub fn purge_page(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: PageId,
    client: &Client,
    now: i64,
) -> Result<PurgedPage> {
    let view = spaces::require_role(tx, actor, key, Role::Admin)?;
    let purged = tx.purge_subtree(view.space.id, id)?;
    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
        space_id: Some(view.space.id),
        action: "page.purged".into(),
        target_type: Some("page".into()),
        target_id: Some(id.0),
        detail: json!({
            "title": purged.title,
            "children": purged.child_count,
        })
        .to_string(),
        ip: client.ip.clone(),
    })?;
    Ok(PurgedPage {
        id: purged.id,
        title: purged.title,
        child_count: purged.child_count,
    })
}

/// Recomputes `page_links` for an existing live page without creating a new version.
/// Used by multi-page importers after every page in a batch exists.
pub fn rebuild_page_links(tx: &mut dyn Tx, actor: &User, key: &str, id: PageId) -> Result<()> {
    let view = spaces::require_role(tx, actor, key, Role::Editor)?;
    let page = tx
        .page(id)?
        .filter(|p| p.space_id == view.space.id)
        .ok_or(Error::NotFound)?;
    let links = resolve_links(tx, actor, &view.space, &page.body)?;
    let targets: Vec<PageId> = links.values().flatten().map(|(pid, _)| *pid).collect();
    tx.set_links(id, &targets)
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

    async fn mv(
        db: &Db,
        u: &User,
        key: &str,
        id: PageId,
        new_parent: Option<PageId>,
        position: i64,
    ) -> Result<PageView> {
        let (u, key) = (u.clone(), key.to_string());
        db.write(move |tx| {
            move_page(
                tx,
                &u,
                &key,
                id,
                new_parent,
                position,
                &Client::web(Some("198.51.100.7".into())),
                120,
            )
        })
        .await
    }

    #[test]
    fn move_page_under_another_page_and_to_top_level_keeps_siblings_dense_and_updates_breadcrumbs()
    {
        block_on(async {
            let (db, ed, ..) = world().await;
            let a = make(&db, &ed, "eng", None, "A", "a").await.unwrap();
            let b = make(&db, &ed, "eng", None, "B", "b").await.unwrap();
            let c = make(&db, &ed, "eng", None, "C", "c").await.unwrap();
            let a1 = make(&db, &ed, "eng", Some(a.page.id), "A1", "a1")
                .await
                .unwrap();
            let a2 = make(&db, &ed, "eng", Some(a.page.id), "A2", "a2")
                .await
                .unwrap();

            // Move A1 from A to under B at position 0.
            let moved = mv(&db, &ed, "eng", a1.page.id, Some(b.page.id), 0)
                .await
                .unwrap();
            assert_eq!(moved.page.parent_id, Some(b.page.id));
            assert_eq!(moved.page.position, 0);
            assert_eq!(moved.page.version, 1);
            let crumbs: Vec<_> = moved.breadcrumbs.iter().map(|n| n.title.as_str()).collect();
            assert_eq!(crumbs, ["B"]);

            // A's remaining child A2 is renumbered to position 0.
            let space_id = a.page.space_id;
            let tree = db.read(move |tx| tx.tree(space_id)).await.unwrap();
            let a_kids: Vec<_> = tree
                .iter()
                .filter(|n| n.parent_id == Some(a.page.id))
                .map(|n| (n.id, n.position))
                .collect();
            assert_eq!(a_kids, vec![(a2.page.id, 0)]);

            // Move A1 to top level at position 1 (between A and B).
            let root_moved = mv(&db, &ed, "eng", a1.page.id, None, 1).await.unwrap();
            assert_eq!(root_moved.page.parent_id, None);
            assert_eq!(root_moved.page.position, 1);
            assert!(root_moved.breadcrumbs.is_empty());

            let tree = db.read(move |tx| tx.tree(space_id)).await.unwrap();
            let roots: Vec<_> = tree
                .iter()
                .filter(|n| n.parent_id.is_none())
                .map(|n| (n.id, n.position))
                .collect();
            assert_eq!(
                roots,
                vec![
                    (a.page.id, 0),
                    (a1.page.id, 1),
                    (b.page.id, 2),
                    (c.page.id, 3)
                ]
            );

            // Both moves were audited with page.moved, space_id, and before/after parent_id & position.
            let events = db.read(|tx| tx.audit_events(10)).await.unwrap();
            let moved_events: Vec<_> = events
                .iter()
                .filter(|e| e.event.action == "page.moved")
                .collect();
            assert_eq!(moved_events.len(), 2);
            let latest = &moved_events[0].event;
            assert_eq!(latest.space_id, Some(a.page.space_id));
            assert_eq!(latest.target_type.as_deref(), Some("page"));
            assert_eq!(latest.target_id, Some(a1.page.id.0));
            let detail: serde_json::Value = serde_json::from_str(&latest.detail).unwrap();
            assert_eq!(
                detail["before"],
                json!({ "parent_id": b.page.id.0, "position": 0 })
            );
            assert_eq!(
                detail["after"],
                json!({ "parent_id": serde_json::Value::Null, "position": 1 })
            );

            // Moving to the exact same parent and position is a no-op and writes no extra audit event.
            mv(&db, &ed, "eng", a1.page.id, None, 1).await.unwrap();
            let events = db.read(|tx| tx.audit_events(10)).await.unwrap();
            assert_eq!(
                events
                    .iter()
                    .filter(|e| e.event.action == "page.moved")
                    .count(),
                2
            );
        });
    }

    #[test]
    fn move_page_refuses_self_descendant_foreign_parent_and_enforces_roles() {
        block_on(async {
            let (db, ed, vw, nobody) = world().await;
            let a = make(&db, &ed, "eng", None, "A", "").await.unwrap();
            let b = make(&db, &ed, "eng", Some(a.page.id), "B", "")
                .await
                .unwrap();
            let c = make(&db, &ed, "eng", Some(b.page.id), "C", "")
                .await
                .unwrap();

            // Foreign page in hr space.
            let ed_id = ed.id;
            let hr_page = db
                .write(move |tx| {
                    let hr = tx.space_id_by_key("hr")?.unwrap();
                    tx.save_page(&PageWrite {
                        id: None,
                        space_id: hr,
                        parent_id: None,
                        position: 0,
                        slug: "hr-doc".into(),
                        title: "HR Doc".into(),
                        body: String::new(),
                        base_version: None,
                        actor_id: ed_id,
                        via: None,
                        summary: String::new(),
                        now: 1,
                    })
                })
                .await
                .unwrap()
                .id;

            assert!(matches!(
                mv(&db, &ed, "eng", a.page.id, Some(a.page.id), 0).await,
                Err(Error::Invalid(m)) if m.contains("itself")
            ));
            assert!(matches!(
                mv(&db, &ed, "eng", a.page.id, Some(c.page.id), 0).await,
                Err(Error::Invalid(m)) if m.contains("child")
            ));
            assert!(matches!(
                mv(&db, &ed, "eng", a.page.id, Some(hr_page), 0).await,
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                mv(&db, &ed, "eng", a.page.id, None, -1).await,
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                mv(&db, &vw, "eng", b.page.id, None, 0).await,
                Err(Error::RoleTooLow)
            ));
            assert!(matches!(
                mv(&db, &nobody, "eng", b.page.id, None, 0).await,
                Err(Error::NotFound)
            ));
            assert!(matches!(
                mv(&db, &ed, "hr", b.page.id, None, 0).await,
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

    #[test]
    fn delete_moves_subtree_to_trash_hides_from_tree_search_and_links_and_audits() {
        block_on(async {
            let (db, ed, vw, nobody) = world().await;
            let adm = user(&db, "adm", false).await;
            let adm_id = adm.id;
            db.write(move |tx| {
                let eng = tx.space_id_by_key("eng")?.unwrap();
                tx.set_user_role(eng, adm_id, Role::Admin)
            })
            .await
            .unwrap();

            let parent = make(&db, &ed, "eng", None, "Guides", "links [[Deploy]]")
                .await
                .unwrap();
            let child = make(
                &db,
                &ed,
                "eng",
                Some(parent.page.id),
                "Deploy",
                "deploy steps [[Keep]]",
            )
            .await
            .unwrap();
            let grand = make(
                &db,
                &ed,
                "eng",
                Some(child.page.id),
                "Rollback",
                "rollback steps",
            )
            .await
            .unwrap();
            let keep = make(&db, &ed, "eng", None, "Keep", "see [[Deploy]]")
                .await
                .unwrap();

            // Viewer gets RoleTooLow; nobody gets NotFound; foreign space gets NotFound.
            let vw_c = vw.clone();
            let pid = parent.page.id;
            assert!(matches!(
                db.write(move |tx| delete_page(tx, &vw_c, "eng", pid, &Client::web(None), 100))
                    .await,
                Err(Error::RoleTooLow)
            ));
            let nb_c = nobody.clone();
            assert!(matches!(
                db.write(move |tx| delete_page(tx, &nb_c, "eng", pid, &Client::web(None), 100))
                    .await,
                Err(Error::NotFound)
            ));
            let ed_c = ed.clone();
            assert!(matches!(
                db.write(move |tx| delete_page(tx, &ed_c, "hr", pid, &Client::web(None), 100))
                    .await,
                Err(Error::NotFound)
            ));

            // Editor deletes parent -> moves Guides, Deploy, Rollback together.
            let ed_c = ed.clone();
            let del = db
                .write(move |tx| delete_page(tx, &ed_c, "eng", pid, &Client::web(None), 200))
                .await
                .unwrap();
            assert_eq!(del.id, parent.page.id);
            assert_eq!(del.title, "Guides");
            assert_eq!(del.child_count, 2);

            // Disappears from tree, search, backlinks, and wiki links render as missing.
            let tree = db
                .read({
                    let v = vw.clone();
                    move |tx| get_tree(tx, &v, "eng")
                })
                .await
                .unwrap();
            assert_eq!(tree.len(), 1);
            assert_eq!(tree[0].id, keep.page.id);

            let hits = db
                .read({
                    let v = vw.clone();
                    move |tx| crate::domain::search::search(tx, &v, "rollback", None, None, None)
                })
                .await
                .unwrap();
            assert!(hits.results.is_empty());

            let keep_id = keep.page.id;
            assert!(
                db.read(move |tx| tx.linked_from(keep_id))
                    .await
                    .unwrap()
                    .is_empty()
            );
            let keep_view = get(&db, &vw, "eng", keep_id).await.unwrap();
            assert!(keep_view.html.contains("wikilink-missing"));

            // Trash lists one root (Guides) with 2 children, visible to space admin only.
            assert!(matches!(
                db.read({
                    let e = ed.clone();
                    move |tx| list_trash(tx, &e, "eng")
                })
                .await,
                Err(Error::RoleTooLow)
            ));
            let trash = db
                .read({
                    let a = adm.clone();
                    move |tx| list_trash(tx, &a, "eng")
                })
                .await
                .unwrap();
            assert_eq!(trash.len(), 1);
            assert_eq!(trash[0].id, parent.page.id);
            assert_eq!(trash[0].child_count, 2);
            assert_eq!(trash[0].deleted_by_name.as_deref(), Some("ed"));

            // Audit recorded page.deleted with space_id.
            let events = db.read(|tx| tx.audit_events(20)).await.unwrap();
            let ev = events
                .iter()
                .find(|e| e.event.action == "page.deleted")
                .unwrap();
            assert_eq!(ev.event.space_id, Some(parent.page.space_id));
            assert_eq!(ev.event.target_id, Some(parent.page.id.0));
            let _ = grand;
        });
    }

    #[test]
    fn restore_puts_subtree_under_old_parent_or_top_level_when_parent_gone_and_reindexes_search() {
        block_on(async {
            let (db, ed, vw, _) = world().await;
            let adm = user(&db, "adm", false).await;
            let adm_id = adm.id;
            db.write(move |tx| {
                let eng = tx.space_id_by_key("eng")?.unwrap();
                tx.set_user_role(eng, adm_id, Role::Admin)
            })
            .await
            .unwrap();

            let p_a = make(&db, &ed, "eng", None, "Parent A", "alpha")
                .await
                .unwrap();
            let p_b = make(
                &db,
                &ed,
                "eng",
                Some(p_a.page.id),
                "Child B",
                "bravo unique",
            )
            .await
            .unwrap();
            let p_c = make(&db, &ed, "eng", Some(p_b.page.id), "Grand C", "charlie")
                .await
                .unwrap();
            let p_other = make(&db, &ed, "eng", None, "Other", "other").await.unwrap();

            // Delete B (with C), then restore while A is live -> back under A at end of siblings.
            let b_id = p_b.page.id;
            db.write({
                let e = ed.clone();
                move |tx| delete_page(tx, &e, "eng", b_id, &Client::web(None), 100)
            })
            .await
            .unwrap();

            // Editor cannot restore (RoleTooLow).
            assert!(matches!(
                db.write({
                    let e = ed.clone();
                    move |tx| restore_page(tx, &e, "eng", b_id, &Client::web(None), 110)
                })
                .await,
                Err(Error::RoleTooLow)
            ));

            let restored1 = db
                .write({
                    let a = adm.clone();
                    move |tx| restore_page(tx, &a, "eng", b_id, &Client::web(None), 120)
                })
                .await
                .unwrap();
            assert_eq!(restored1.page.page.parent_id, Some(p_a.page.id));
            assert!(!restored1.restored_to_top_level);

            // Search finds bravo again.
            let hits = db
                .read({
                    let v = vw.clone();
                    move |tx| crate::domain::search::search(tx, &v, "bravo", None, None, None)
                })
                .await
                .unwrap();
            assert_eq!(hits.results.len(), 1);
            assert_eq!(hits.results[0].id, b_id);

            // Now delete B, then delete A -> restore B while A is deleted -> goes to top level at end of siblings!
            db.write({
                let e = ed.clone();
                move |tx| delete_page(tx, &e, "eng", b_id, &Client::web(None), 130)
            })
            .await
            .unwrap();
            let a_id = p_a.page.id;
            db.write({
                let e = ed.clone();
                move |tx| delete_page(tx, &e, "eng", a_id, &Client::web(None), 140)
            })
            .await
            .unwrap();

            let restored2 = db
                .write({
                    let a = adm.clone();
                    move |tx| restore_page(tx, &a, "eng", b_id, &Client::web(None), 150)
                })
                .await
                .unwrap();
            assert_eq!(restored2.page.page.parent_id, None);
            assert!(restored2.restored_to_top_level);
            assert_eq!(restored2.page.page.position, 1); // after Other (position 0)

            let tree = db
                .read({
                    let v = vw.clone();
                    move |tx| get_tree(tx, &v, "eng")
                })
                .await
                .unwrap();
            assert_eq!(
                tree.iter().map(|n| n.id).collect::<Vec<_>>(),
                vec![p_other.page.id, b_id, p_c.page.id]
            );

            // Audit recorded page.restored with space_id.
            let events = db.read(|tx| tx.audit_events(20)).await.unwrap();
            let ev = events
                .iter()
                .find(|e| e.event.action == "page.restored")
                .unwrap();
            assert_eq!(ev.event.space_id, Some(p_a.page.space_id));
            assert_eq!(ev.event.target_id, Some(b_id.0));
        });
    }

    #[test]
    fn purge_removes_subtree_versions_and_links_but_preserves_audit_rows() {
        block_on(async {
            let (db, ed, _, _) = world().await;
            let adm = user(&db, "adm", false).await;
            let adm_id = adm.id;
            db.write(move |tx| {
                let eng = tx.space_id_by_key("eng")?.unwrap();
                tx.set_user_role(eng, adm_id, Role::Admin)
            })
            .await
            .unwrap();

            let p = make(&db, &ed, "eng", None, "Ephemeral", "body")
                .await
                .unwrap();
            let c = make(&db, &ed, "eng", Some(p.page.id), "Sub", "sub")
                .await
                .unwrap();
            let p_id = p.page.id;
            let c_id = c.page.id;

            db.write({
                let e = ed.clone();
                move |tx| delete_page(tx, &e, "eng", p_id, &Client::web(None), 100)
            })
            .await
            .unwrap();

            // Editor cannot purge.
            assert!(matches!(
                db.write({
                    let e = ed.clone();
                    move |tx| purge_page(tx, &e, "eng", p_id, &Client::web(None), 110)
                })
                .await,
                Err(Error::RoleTooLow)
            ));

            let purged = db
                .write({
                    let a = adm.clone();
                    move |tx| purge_page(tx, &a, "eng", p_id, &Client::web(None), 120)
                })
                .await
                .unwrap();
            assert_eq!(purged.id, p_id);
            assert_eq!(purged.title, "Ephemeral");
            assert_eq!(purged.child_count, 1);

            // Versions are gone and trash is empty, but audit rows (created, deleted, purged) remain with title in detail.
            assert!(
                db.read(move |tx| tx.page_version(p_id, 1))
                    .await
                    .unwrap()
                    .is_none()
            );
            assert!(
                db.read(move |tx| tx.page_version(c_id, 1))
                    .await
                    .unwrap()
                    .is_none()
            );
            assert!(
                db.read({
                    let a = adm.clone();
                    move |tx| list_trash(tx, &a, "eng")
                })
                .await
                .unwrap()
                .is_empty()
            );
            let events = db.read(|tx| tx.audit_events(20)).await.unwrap();
            let purged_ev = events
                .iter()
                .find(|e| e.event.action == "page.purged")
                .unwrap();
            assert_eq!(purged_ev.event.space_id, Some(p.page.space_id));
            assert!(purged_ev.event.detail.contains("\"Ephemeral\""));
            assert!(events.iter().any(|e| e.event.action == "page.deleted"));
            assert!(events.iter().any(|e| e.event.action == "page.created"));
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

    #[test]
    fn get_page_returns_headings_visible_backlinks_and_hides_inaccessible_spaces() {
        block_on(async {
            let (db, ed, vw, _) = world().await;
            let sa = user(&db, "sa", true).await;
            let hr_viewer = user(&db, "hrv", false).await;
            let hv_id = hr_viewer.id;
            db.write(move |tx| {
                let hr = tx.space_id_by_key("hr")?.unwrap();
                tx.set_user_role(hr, hv_id, Role::Viewer)
            })
            .await
            .unwrap();

            // Target in eng with headings (h2, h3, duplicate) and a block id.
            let target = make(
                &db,
                &ed,
                "eng",
                None,
                "Deploy guide",
                "# Top\n\n## Rollback plan\n\n### Step one\n\n## Rollback plan\n\nNote ^b1\n",
            )
            .await
            .unwrap();

            // Secret page in hr.
            let secret = make(&db, &sa, "hr", None, "Secret", "## Secret heading\n")
                .await
                .unwrap();

            // Page in eng created by sa (who can see both eng and hr) linking in every form,
            // plus a link into hr:Secret and a missing space/page.
            let linker = make(
                &db,
                &sa,
                "eng",
                None,
                "Runbook",
                "[[Deploy guide]] [[Deploy guide#Rollback plan]] [[Deploy guide#^b1]] [[Deploy guide|label]] [[hr:Secret]] [[nosuch:Secret]] [[Missing]]",
            )
            .await
            .unwrap();

            // Page in hr linking to eng:Deploy guide (hidden from vw who has no role in hr).
            let hr_linker = make(
                &db,
                &sa,
                "hr",
                None,
                "HR Audit",
                "See [[eng:Deploy guide]].",
            )
            .await
            .unwrap();

            // Deleted page in eng linking to Deploy guide (must not appear in linked_from).
            let gone = make(&db, &ed, "eng", None, "Old Linker", "[[Deploy guide]]")
                .await
                .unwrap();
            let gone_id = gone.page.id;
            let ed_id = ed.id;
            db.write(move |tx| tx.set_deleted(gone_id, Some(ed_id), 120))
                .await
                .unwrap();

            // Viewer in eng reads target: sees headings and ONLY visible live backlink (Runbook), never HR Audit or Old Linker.
            let t_vw = get(&db, &vw, "eng", target.page.id).await.unwrap();
            let heading_tuples: Vec<_> = t_vw
                .headings
                .iter()
                .map(|h| (h.level, h.text.as_str(), h.anchor.as_str()))
                .collect();
            assert_eq!(
                heading_tuples,
                vec![
                    (1, "Top", "top"),
                    (2, "Rollback plan", "rollback-plan"),
                    (3, "Step one", "step-one"),
                    (2, "Rollback plan", "rollback-plan-1"),
                ]
            );
            assert_eq!(
                t_vw.linked_from,
                vec![crate::store::PageRef {
                    id: linker.page.id,
                    space_key: "eng".into(),
                    title: "Runbook".into(),
                    slug: "runbook".into(),
                }]
            );

            // Site admin sees both Runbook (eng) and HR Audit (hr) in linked_from.
            let t_sa = get(&db, &sa, "eng", target.page.id).await.unwrap();
            assert_eq!(
                t_sa.linked_from.iter().map(|p| p.id).collect::<Vec<_>>(),
                vec![hr_linker.page.id, linker.page.id]
            );

            // Viewer in eng reads Runbook: every form resolves with matching anchors,
            // Missing renders as wikilink-missing, and hr:Secret is byte-identical to nosuch:Secret.
            let l_vw = get(&db, &vw, "eng", linker.page.id).await.unwrap();
            let base = page_path("eng", target.page.id, &target.page.slug);
            assert!(
                l_vw.html
                    .contains(&format!("href=\"{base}\">Deploy guide</a>")),
                "{}",
                l_vw.html
            );
            assert!(
                l_vw.html.contains(&format!(
                    "href=\"{base}#rollback-plan\">Deploy guide &gt; Rollback plan</a>"
                )),
                "{}",
                l_vw.html
            );
            assert!(
                l_vw.html
                    .contains(&format!("href=\"{base}#%5Eb1\">Deploy guide</a>")),
                "{}",
                l_vw.html
            );
            assert!(
                l_vw.html.contains(&format!("href=\"{base}\">label</a>")),
                "{}",
                l_vw.html
            );
            assert!(l_vw.html.contains("data-title=\"Missing\">Missing</span>"));
            assert!(!l_vw.html.contains(&format!("/s/hr/p/{}", secret.page.id.0)));
            let hidden_span = "<span class=\"wikilink wikilink-missing\" data-title=\"Secret\" data-space=\"hr\">Secret</span>";
            let missing_span = "<span class=\"wikilink wikilink-missing\" data-title=\"Secret\" data-space=\"nosuch\">Secret</span>";
            assert!(l_vw.html.contains(hidden_span), "{}", l_vw.html);
            assert!(l_vw.html.contains(missing_span), "{}", l_vw.html);
            assert_eq!(
                hidden_span.replace("hr", "X"),
                missing_span.replace("nosuch", "X")
            );

            // HR viewer reading Secret sees no backlinks from eng (invisible space).
            let s_hr = get(&db, &hr_viewer, "hr", secret.page.id).await.unwrap();
            assert!(s_hr.linked_from.is_empty());

            // Updating Runbook removes its backlink from Deploy guide.
            edit(&db, &ed, linker.page.id, None, "no links anymore", 1)
                .await
                .unwrap();
            let t_after = get(&db, &vw, "eng", target.page.id).await.unwrap();
            assert!(t_after.linked_from.is_empty());
        });
    }

    #[test]
    fn get_page_returns_visible_mentioned_in_and_link_mention_converts_first_mention() {
        block_on(async {
            let (db, ed, vw, nobody) = world().await;
            let sa = user(&db, "sa", true).await;

            let target = make(
                &db,
                &ed,
                "eng",
                None,
                "Deploy Guide",
                "Deploy Guide describes itself.",
            )
            .await
            .unwrap();
            let mentioning = make(
                &db,
                &ed,
                "eng",
                None,
                "Checklist",
                "Skip `Deploy Guide`.\n\nRead the deploy guide first, then Deploy Guide again.",
            )
            .await
            .unwrap();
            let hr_mention = make(&db, &sa, "hr", None, "HR Memo", "See Deploy Guide.")
                .await
                .unwrap();

            // Viewer in eng sees only Checklist (never HR Memo or target itself).
            let view_vw = get(&db, &vw, "eng", target.page.id).await.unwrap();
            assert_eq!(
                view_vw.mentioned_in,
                vec![crate::store::PageRef {
                    id: mentioning.page.id,
                    space_key: "eng".into(),
                    title: "Checklist".into(),
                    slug: "checklist".into(),
                }]
            );

            // Site admin sees both eng and hr mentions.
            let view_sa = get(&db, &sa, "eng", target.page.id).await.unwrap();
            assert_eq!(
                view_sa
                    .mentioned_in
                    .iter()
                    .map(|p| p.id)
                    .collect::<Vec<_>>(),
                vec![mentioning.page.id, hr_mention.page.id]
            );

            // Viewer gets RoleTooLow; nobody gets NotFound; target in invisible space gets NotFound.
            let m_id = mentioning.page.id;
            let t_id = target.page.id;
            let hr_id = hr_mention.page.id;
            assert!(matches!(
                db.write({
                    let vw = vw.clone();
                    move |tx| link_mention(tx, &vw, "eng", m_id, t_id, 1, &Client::web(None), 100)
                })
                .await,
                Err(Error::RoleTooLow)
            ));
            assert!(matches!(
                db.write({
                    let nobody = nobody.clone();
                    move |tx| {
                        link_mention(tx, &nobody, "eng", m_id, t_id, 1, &Client::web(None), 100)
                    }
                })
                .await,
                Err(Error::NotFound)
            ));
            assert!(matches!(
                db.write({
                    let ed = ed.clone();
                    move |tx| link_mention(tx, &ed, "eng", m_id, hr_id, 1, &Client::web(None), 100)
                })
                .await,
                Err(Error::NotFound)
            ));

            // Stale base_version returns Conflict without modifying the page.
            assert!(matches!(
                db.write({
                    let ed = ed.clone();
                    move |tx| link_mention(tx, &ed, "eng", m_id, t_id, 99, &Client::web(None), 100)
                })
                .await,
                Err(Error::Conflict { current: 1 })
            ));

            // Editor links the first plain mention: keeps casing label, leaves second mention plain,
            // skips code span, records summary "Linked to Deploy Guide", updates backlinks/mentioned_in.
            let saved = db
                .write({
                    let ed = ed.clone();
                    move |tx| link_mention(tx, &ed, "eng", m_id, t_id, 1, &Client::web(None), 110)
                })
                .await
                .unwrap();
            assert_eq!(saved.page.version, 2);
            assert_eq!(
                saved.page.body,
                "Skip `Deploy Guide`.\n\nRead the [[Deploy Guide|deploy guide]] first, then Deploy Guide again.\n"
            );

            let versions = db
                .read({
                    let vw = vw.clone();
                    move |tx| list_versions(tx, &vw, "eng", m_id, None, None)
                })
                .await
                .unwrap();
            assert_eq!(versions.versions[0].version, 2);
            assert_eq!(versions.versions[0].summary, "Linked to Deploy Guide");

            let target_after = get(&db, &vw, "eng", t_id).await.unwrap();
            assert!(target_after.mentioned_in.is_empty());
            assert_eq!(
                target_after
                    .linked_from
                    .iter()
                    .map(|p| p.id)
                    .collect::<Vec<_>>(),
                vec![m_id]
            );
        });
    }

    #[test]
    fn page_id_read_helpers_enforce_visibility_and_read_versions_and_backlinks() {
        block_on(async {
            let (db, ed, vw, nobody) = world().await;
            let sa = user(&db, "sa", true).await;

            let target = make(&db, &ed, "eng", None, "Target", "v1 body")
                .await
                .unwrap();
            let tid = target.page.id;
            edit(&db, &ed, tid, None, "v2 body", 1).await.unwrap();

            let linker = make(&db, &ed, "eng", None, "Linker", "see [[Target]]")
                .await
                .unwrap();
            let hr_page = make(&db, &sa, "hr", None, "HR Secret", "see [[eng:Target]]")
                .await
                .unwrap();

            // By id and by space+title both resolve for viewer.
            let by_id = db
                .read({
                    let vw = vw.clone();
                    move |tx| get_page_by_id(tx, &vw, tid)
                })
                .await
                .unwrap();
            assert_eq!(by_id.page.id, tid);
            assert_eq!(by_id.page.body, "v2 body\n");

            let by_title = db
                .read({
                    let vw = vw.clone();
                    move |tx| get_page_by_title(tx, &vw, "eng", "Target")
                })
                .await
                .unwrap();
            assert_eq!(by_title.page.id, tid);

            // Backlinks filter out invisible hr page for viewer, include it for site admin.
            let bl_vw = db
                .read({
                    let vw = vw.clone();
                    move |tx| backlinks(tx, &vw, tid)
                })
                .await
                .unwrap();
            assert_eq!(
                bl_vw.iter().map(|p| p.id).collect::<Vec<_>>(),
                vec![linker.page.id]
            );
            let bl_sa = db
                .read({
                    let sa = sa.clone();
                    move |tx| backlinks(tx, &sa, tid)
                })
                .await
                .unwrap();
            assert_eq!(
                bl_sa.iter().map(|p| p.id).collect::<Vec<_>>(),
                vec![hr_page.page.id, linker.page.id]
            );

            // list_versions_by_id & read_version for old version.
            let hist = db
                .read({
                    let vw = vw.clone();
                    move |tx| list_versions_by_id(tx, &vw, tid, None, None)
                })
                .await
                .unwrap();
            assert_eq!(hist.versions.len(), 2);
            let v1 = db
                .read({
                    let vw = vw.clone();
                    move |tx| read_version(tx, &vw, tid, 1)
                })
                .await
                .unwrap();
            assert_eq!(v1.version, 1);
            assert_eq!(v1.body, "v1 body\n");

            // Version 0 is Invalid on visible page; hidden page returns NotFound even for version 0.
            assert!(matches!(
                db.read({
                    let vw = vw.clone();
                    move |tx| read_version(tx, &vw, tid, 0)
                })
                .await,
                Err(Error::Invalid(_))
            ));
            let hr_id = hr_page.page.id;
            for u in [&nobody, &vw] {
                assert!(matches!(
                    db.read({
                        let u = u.clone();
                        move |tx| get_page_by_id(tx, &u, hr_id)
                    })
                    .await,
                    Err(Error::NotFound)
                ));
                assert!(matches!(
                    db.read({
                        let u = u.clone();
                        move |tx| backlinks(tx, &u, hr_id)
                    })
                    .await,
                    Err(Error::NotFound)
                ));
                assert!(matches!(
                    db.read({
                        let u = u.clone();
                        move |tx| list_versions_by_id(tx, &u, hr_id, None, None)
                    })
                    .await,
                    Err(Error::NotFound)
                ));
                assert!(matches!(
                    db.read({
                        let u = u.clone();
                        move |tx| read_version(tx, &u, hr_id, 0)
                    })
                    .await,
                    Err(Error::NotFound)
                ));
            }
            assert!(matches!(
                db.read({
                    let vw = vw.clone();
                    move |tx| get_page_by_title(tx, &vw, "hr", "HR Secret")
                })
                .await,
                Err(Error::NotFound)
            ));

            // Deleted page and deleted space both return NotFound.
            let ed_c = ed.clone();
            db.write(move |tx| delete_page(tx, &ed_c, "eng", tid, &Client::web(None), 150))
                .await
                .unwrap();
            assert!(matches!(
                db.read({
                    let vw = vw.clone();
                    move |tx| get_page_by_id(tx, &vw, tid)
                })
                .await,
                Err(Error::NotFound)
            ));
            assert!(matches!(
                db.read({
                    let vw = vw.clone();
                    move |tx| get_page_by_title(tx, &vw, "eng", "Target")
                })
                .await,
                Err(Error::NotFound)
            ));
            assert!(matches!(
                db.read({
                    let vw = vw.clone();
                    move |tx| read_version(tx, &vw, tid, 1)
                })
                .await,
                Err(Error::NotFound)
            ));

            // Soft-deleted space hides its pages even from site admin.
            let sa_c = sa.clone();
            db.write(move |tx| {
                crate::domain::spaces::delete_space(tx, &sa_c, "hr", &Client::web(None), 160)
            })
            .await
            .unwrap();
            assert!(matches!(
                db.read({
                    let sa = sa.clone();
                    move |tx| get_page_by_id(tx, &sa, hr_id)
                })
                .await,
                Err(Error::NotFound)
            ));
        });
    }

    #[test]
    fn recent_changes_filtered_filters_by_space_and_since() {
        block_on(async {
            let (db, ed, vw, _) = world().await;
            let sa = user(&db, "sa", true).await;
            let p1 = make(&db, &ed, "eng", None, "Old Eng", "a").await.unwrap();
            let p2 = make(&db, &ed, "eng", None, "New Eng", "b").await.unwrap();
            edit(&db, &ed, p2.page.id, None, "b2", 1).await.unwrap(); // at=99
            make(&db, &sa, "hr", None, "HR Page", "c").await.unwrap(); // at=50

            let eng_recent = db
                .read({
                    let sa = sa.clone();
                    move |tx| recent_changes_filtered(tx, &sa, Some("eng"), Some(80), None, None)
                })
                .await
                .unwrap();
            assert_eq!(
                eng_recent
                    .changes
                    .iter()
                    .map(|c| c.page_id)
                    .collect::<Vec<_>>(),
                vec![p2.page.id]
            );

            // Viewer filtering to hr sees nothing.
            let hr_for_vw = db
                .read(move |tx| recent_changes_filtered(tx, &vw, Some("hr"), None, None, None))
                .await
                .unwrap();
            assert!(hr_for_vw.changes.is_empty());
            let _ = p1;
        });
    }
}
