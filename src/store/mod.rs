pub mod backup;
pub mod blobs;
mod notice;
mod tickets;
pub use notice::{FanOut, InboxQuery, Notice, NoticeKind, NoticeStore, WatchState, WatchedPage};
pub use tickets::{
    BurnEvent, BurnTicket, CategoryFilter, EpicFilter, EpicProgress, ExternalKey, FieldKind,
    FlowTicket, LinkKind, NewTicketEvent, Priority, SavedFilter, Sprint, SprintFilter, SprintState,
    SprintTotals, StatusCategory, TicketEvent, TicketField, TicketLinkRow, TicketQuery, TicketRow,
    TicketSettings, TicketSort, TicketStatus, TicketStore, TicketSummary, TicketType,
};
#[cfg(test)]
pub mod contract;
#[cfg(test)]
mod contract_people;
#[cfg(test)]
mod contract_tickets;
pub mod sqlite;

/// Lets sync domain tests drive the async `Db` without naming the runtime crate.
#[cfg(test)]
pub fn block_on<F: std::future::Future>(f: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
        .block_on(f)
}

use crate::domain::spaces::Role;
use crate::domain::{CommentId, GroupId, PageId, Result, SpaceId, UserId};

#[allow(dead_code)]
pub trait Tx:
    PageStore
    + PeopleStore
    + SpaceStore
    + GroupStore
    + TalkStore
    + FileStore
    + NoticeStore
    + TicketStore
{
}

/// What a row of `pages` is: an ordinary wiki page, or the text of a ticket (SPEC section 17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PageKind {
    #[default]
    Page,
    Ticket,
}

impl PageKind {
    pub fn as_str(self) -> &'static str {
        match self {
            PageKind::Page => "page",
            PageKind::Ticket => "ticket",
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub id: PageId,
    pub kind: PageKind,
    pub space_id: SpaceId,
    pub parent_id: Option<PageId>,
    pub position: i64,
    pub slug: String,
    pub title: String,
    pub body: String,
    pub version: u32,
    pub created_by: UserId,
    pub created_at: i64,
    pub updated_by: UserId,
    pub updated_via: Option<String>,
    pub updated_at: i64,
    /// Offered under "Start from" on New page (migration 0015).
    pub template: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct PageWrite {
    pub id: Option<PageId>,
    pub space_id: SpaceId,
    pub parent_id: Option<PageId>,
    pub position: i64,
    pub slug: String,
    pub title: String,
    pub body: String,
    pub base_version: Option<u32>,
    pub actor_id: UserId,
    pub via: Option<String>,
    pub summary: String,
    pub now: i64,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Saved {
    pub id: PageId,
    pub version: u32,
}

/// Metadata for one saved version of a page (without decompressing the body).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionMeta {
    pub version: u32,
    pub title: String,
    pub author_id: UserId,
    pub author_name: String,
    pub via: Option<String>,
    pub summary: String,
    pub created_at: i64,
}

/// One saved version of a page, body decompressed.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageVersion {
    pub version: u32,
    pub title: String,
    pub body: String,
    pub author_id: UserId,
    pub author_name: String,
    pub via: Option<String>,
    pub summary: String,
    pub created_at: i64,
}

impl PageVersion {
    pub fn meta(&self) -> VersionMeta {
        VersionMeta {
            version: self.version,
            title: self.title.clone(),
            author_id: self.author_id,
            author_name: self.author_name.clone(),
            via: self.via.clone(),
            summary: self.summary.clone(),
            created_at: self.created_at,
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode {
    pub id: PageId,
    pub parent_id: Option<PageId>,
    pub position: i64,
    pub slug: String,
    pub title: String,
    pub template: bool,
}

/// A template page: what New page offers under "Start from".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplatePage {
    pub id: PageId,
    pub title: String,
    pub body: String,
}

/// Minimal live-page reference used for backlinks and link lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRef {
    pub id: PageId,
    pub space_key: String,
    pub title: String,
    pub slug: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashEntry {
    pub id: PageId,
    pub title: String,
    pub deleted_by: Option<UserId>,
    pub deleted_by_name: Option<String>,
    pub deleted_at: i64,
    pub child_count: u32,
    /// The ticket key (`ENG-3`) when the trashed page is a ticket.
    pub key: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedSubtree {
    pub id: PageId,
    pub title: String,
    pub deleted_ids: Vec<PageId>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredSubtree {
    pub id: PageId,
    pub title: String,
    pub parent_id: Option<PageId>,
    pub restored_to_top_level: bool,
    pub restored_ids: Vec<PageId>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurgedSubtree {
    pub id: PageId,
    pub title: String,
    pub child_count: u32,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct NewUser {
    pub username: String,
    pub display_name: String,
    pub password_hash: String,
    pub is_site_admin: bool,
    pub must_change_password: bool,
    pub created_at: i64,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct NewSpace {
    pub key: String,
    pub name: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub id: UserId,
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub password_hash: String,
    pub is_site_admin: bool,
    pub failed_logins: i64,
    pub locked_until: Option<i64>,
    pub must_change_password: bool,
    pub deactivated_at: Option<i64>,
}

/// Sessions are keyed by the sha256 of the cookie token, never the token itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id_hash: [u8; 32],
    pub user_id: UserId,
    pub created_at: i64,
    pub expires_at: i64,
}

/// An API key. Only the sha256 of the secret is stored (SPEC section 6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiToken {
    pub id: i64,
    pub user_id: UserId,
    pub name: String,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
    pub revoked_at: Option<i64>,
    /// MCP client name the agent announced, without version. Self-reported.
    pub client_last_seen: Option<String>,
}

/// A one-time sign-in link. Only the sha256 of its token is stored (SPEC section 13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WelcomeLink {
    pub id: i64,
    pub user_id: UserId,
    pub created_at: i64,
    pub expires_at: i64,
    pub used_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAuditEvent {
    pub at: i64,
    pub actor_id: Option<UserId>,
    /// `cli` for the command line, `web` for the browser. None until the source is known.
    pub actor_via: Option<String>,
    /// MCP client name and version an agent announced (`claude-code 2.1`), self-reported.
    pub actor_client: Option<String>,
    /// The space the event belongs to, so space admins can read their space's log (ticket 17).
    pub space_id: Option<SpaceId>,
    pub action: String,
    pub target_type: Option<String>,
    pub target_id: Option<i64>,
    /// JSON text. Never holds a secret (SPEC section 13, Audit log).
    pub detail: String,
    pub ip: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub id: i64,
    pub event: NewAuditEvent,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AuditQuery {
    /// Exact action (`auth.login`) or prefix (`auth` / `auth.`).
    pub action: Option<String>,
    pub actor_id: Option<UserId>,
    pub actor_via: Option<String>,
    pub space_id: Option<SpaceId>,
    pub from: Option<i64>,
    pub to: Option<i64>,
    /// Stable cursor: strictly `id < before_id`, newest first.
    pub before_id: Option<i64>,
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub event: AuditEvent,
    pub actor_username: Option<String>,
    pub actor_display_name: Option<String>,
    pub space_key: Option<String>,
    pub space_name: Option<String>,
    pub target_label: Option<String>,
}

/// Most words one spelling-correction lookup returns (keeps the lookup fast on a big index).
pub const VOCAB_LIMIT: usize = 4000;

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQuery {
    pub user_id: UserId,
    pub site_admin: bool,
    /// Sanitised FTS5 MATCH expression.
    pub fts_expr: String,
    pub space_key: Option<String>,
    pub limit: u32,
    pub offset: u32,
    /// Partial-match fallback: one sanitised single-word expression per word. Pages that match more of
    /// them rank first, so `fts_expr` is their OR. Empty for a normal search.
    pub partial_terms: Vec<String>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub page_id: PageId,
    pub slug: String,
    pub title: String,
    pub space_key: String,
    pub space_name: String,
    /// Body snippet with `\u{E000}` / `\u{E001}` match markers.
    pub snippet: String,
    /// Title with `\u{E000}` / `\u{E001}` match markers.
    pub title_marked: String,
    pub version: u32,
    pub updated_by_name: String,
    pub updated_via: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleQuery {
    pub user_id: UserId,
    pub site_admin: bool,
    /// Trimmed raw query string for exact and prefix title ranking.
    pub query: String,
    /// Sanitised FTS5 terms expression (wrapped in `{title} : (...)` by the adapter).
    pub fts_expr: String,
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleHit {
    pub page_id: PageId,
    pub space_key: String,
    pub space_name: String,
    pub title: String,
    pub slug: String,
    /// Ancestor titles, top-most first.
    pub parent_path: Vec<String>,
    /// Filled by the domain (`search::find_titles`) when the page is a ticket; the store leaves it `None`.
    pub ticket: Option<crate::domain::tickets::TicketRef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentQuery {
    pub user_id: UserId,
    pub site_admin: bool,
    /// Stable keyset cursor: strictly older than `(updated_at, page_id)`.
    pub before: Option<(i64, PageId)>,
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentChange {
    pub page_id: PageId,
    pub slug: String,
    pub title: String,
    pub space_key: String,
    pub space_name: String,
    pub version: u32,
    pub actor_display_name: String,
    pub via: Option<String>,
    pub at: i64,
    pub summary: String,
}

#[allow(dead_code)]
pub trait PageStore {
    fn page(&mut self, id: PageId) -> Result<Option<Page>>;
    /// Saves an ordinary page (a new one when `w.base_version` is `None`).
    fn save_page(&mut self, w: &PageWrite) -> Result<Saved> {
        self.save_page_kind(w, PageKind::Page)
    }
    /// Like `save_page`; `kind` matters only when the page is created. Ticket pages stay out of
    /// the tree, the tree cache and the unique title rule (SPEC section 17.1).
    fn save_page_kind(&mut self, w: &PageWrite, kind: PageKind) -> Result<Saved>;
    /// One historical version of a page (live or deleted), or None if it does not exist.
    fn page_version(&mut self, id: PageId, version: u32) -> Result<Option<PageVersion>>;
    /// Saved versions of a page newest first, strictly below `before_version` when `Some`, up to `limit`.
    fn list_versions(
        &mut self,
        id: PageId,
        before_version: Option<u32>,
        limit: u32,
    ) -> Result<Vec<VersionMeta>>;
    fn set_deleted(&mut self, id: PageId, by: Option<UserId>, at: i64) -> Result<()>;
    /// Marks or unmarks a live page as a template. Writes no version. False when the page is missing,
    /// deleted or a ticket.
    fn set_template(&mut self, id: PageId, on: bool) -> Result<bool>;
    /// Live template pages of a space, by title.
    fn template_pages(&mut self, space: SpaceId) -> Result<Vec<TemplatePage>>;
    fn tree(&mut self, space: SpaceId) -> Result<Vec<TreeNode>>;
    /// A live page by exact title in one space.
    fn page_by_title(&mut self, space: SpaceId, title: &str) -> Result<Option<TreeNode>>;
    /// Live ancestors of the page, top-most first (the page itself is not included).
    fn ancestors(&mut self, id: PageId) -> Result<Vec<TreeNode>>;
    /// Replaces every `page_links` row that starts at `from` (SPEC section 7, step 3).
    fn set_links(&mut self, from: PageId, to: &[PageId]) -> Result<()>;
    /// Pages that link to `to`, live only, as written by the last save.
    fn linked_from(&mut self, to: PageId) -> Result<Vec<PageId>>;
    /// Live pages in live spaces visible to `user_id` that link to `to`, ordered by title then id.
    fn backlinks(&mut self, to: PageId, user_id: UserId, site_admin: bool) -> Result<Vec<PageRef>>;
    /// Live pages in live spaces visible to `user_id` whose body contains `title` as a phrase
    /// without linking to `page`, excluding `page` itself, up to 20 ordered by title then id.
    fn mentioned_in(
        &mut self,
        page: PageId,
        title: &str,
        user_id: UserId,
        site_admin: bool,
    ) -> Result<Vec<PageRef>>;
    /// Keeps the full-text search index current for a page (live pages only; deleted pages leave it).
    fn sync_search_index(&mut self, id: PageId) -> Result<()>;
    /// Full-text search across live pages in spaces visible to `q.user_id`, title matches first.
    fn search(&mut self, q: &SearchQuery) -> Result<Vec<SearchHit>>;
    /// True when some indexed word starts with `prefix` (a lowercase search word). Sees every space,
    /// so callers must never show its words to a reader; it only says whether a word exists.
    fn vocab_has_prefix(&mut self, prefix: &str) -> Result<bool>;
    /// Indexed words that start with `first` and are `min_len..=max_len` characters long, with the
    /// number of pages each is in, at most `VOCAB_LIMIT`. Same warning as `vocab_has_prefix`.
    fn vocab_candidates(
        &mut self,
        first: char,
        min_len: usize,
        max_len: usize,
    ) -> Result<Vec<(String, u32)>>;
    /// Title-only FTS5 match across live pages in live spaces visible to `q.user_id`,
    /// ordered by exact match, prefix match, bm25 on title, shorter title, then updated_at desc.
    fn find_titles(&mut self, q: &TitleQuery) -> Result<Vec<TitleHit>>;
    /// Newest version of each live page across spaces the user can see, ordered by
    /// `updated_at` descending then `page_id` descending.
    fn recent_changes(&mut self, q: &RecentQuery) -> Result<Vec<RecentChange>>;
    /// Same as `recent_changes`, optionally filtered to one space key and `updated_at >= since`.
    fn recent_changes_filtered(
        &mut self,
        q: &RecentQuery,
        space_key: Option<&str>,
        since: Option<i64>,
    ) -> Result<Vec<RecentChange>>;
    /// Moves a live page to `parent` (`None` for top level) at 0-based `position` among the
    /// target parent's other live children, keeping old and new sibling positions dense `0..n`.
    /// Does not create a `page_versions` row.
    fn move_page(&mut self, id: PageId, parent: Option<PageId>, position: i64) -> Result<()>;
    /// Soft-deletes a live page and its whole live subtree under one `trash_root_id`,
    /// renumbering remaining live siblings densely `0..n`.
    fn delete_subtree(
        &mut self,
        space: SpaceId,
        id: PageId,
        by: UserId,
        at: i64,
    ) -> Result<DeletedSubtree>;
    /// Deleted roots in one space, newest deleted first.
    fn list_trash(&mut self, space: SpaceId) -> Result<Vec<TrashEntry>>;
    /// Restores a deleted root and its subtree under its old parent if live in the same space,
    /// or at the top level otherwise, at the end of siblings.
    fn restore_subtree(&mut self, space: SpaceId, id: PageId) -> Result<RestoredSubtree>;
    /// Permanently removes a deleted root, its subtree, versions and links.
    fn purge_subtree(&mut self, space: SpaceId, id: PageId) -> Result<PurgedSubtree>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserStatusFilter {
    All,
    Active,
    Deactivated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserQuery {
    pub search: Option<String>,
    pub status: UserStatusFilter,
    pub after_username: Option<String>,
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserSummary {
    pub id: UserId,
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub is_site_admin: bool,
    pub must_change_password: bool,
    pub created_at: i64,
    pub deactivated_at: Option<i64>,
    pub last_login_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserGroup {
    pub id: i64,
    pub name: String,
}

/// Result of resolving a candidate `@username` against a space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MentionTarget {
    pub user_id: UserId,
    pub username: String,
    /// True when the user is active and has a role in the space (direct, live group, or site admin).
    pub can_see: bool,
}

/// Active user entry for the people picker (`GET /api/people`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub username: String,
    pub display_name: String,
}

/// Active user entry for the space `@mention` picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpacePerson {
    pub username: String,
    pub display_name: String,
    pub can_see: bool,
}

#[allow(dead_code)]
pub trait PeopleStore {
    fn create_user(&mut self, u: &NewUser) -> Result<UserId>;
    fn create_space(&mut self, s: &NewSpace) -> Result<SpaceId>;
    fn user(&mut self, id: UserId) -> Result<Option<User>>;
    /// Exact match on the stored (lowercase) username.
    fn user_by_name(&mut self, username: &str) -> Result<Option<User>>;
    /// Existing users (active or deactivated) matching any lowercase name in `usernames`.
    fn users_by_names(&mut self, usernames: &[String]) -> Result<Vec<User>>;
    /// Ordered by username ascending, filtered by search and status, strictly after `after_username`.
    fn list_users(&mut self, q: &UserQuery) -> Result<Vec<UserSummary>>;
    /// Active users whose username or display name contains `query` (case-insensitive),
    /// names that start with it first, then by username. `None` lists everyone.
    fn search_people(&mut self, query: Option<&str>, limit: u32) -> Result<Vec<Person>>;
    /// Profile fields plus last login timestamp for one user by exact username.
    fn user_summary_by_name(&mut self, username: &str) -> Result<Option<UserSummary>>;
    /// Live groups the user belongs to, ordered by name.
    fn user_groups(&mut self, user: UserId) -> Result<Vec<UserGroup>>;
    fn set_login_state(
        &mut self,
        id: UserId,
        failed_logins: i64,
        locked_until: Option<i64>,
    ) -> Result<()>;
    fn set_deactivated(&mut self, id: UserId, at: Option<i64>) -> Result<()>;
    fn set_site_admin(&mut self, id: UserId, is_site_admin: bool) -> Result<()>;
    /// Number of active (not deactivated) site admins.
    fn active_site_admin_count(&mut self) -> Result<u64>;
    fn set_profile(&mut self, id: UserId, display_name: &str, email: Option<&str>) -> Result<()>;
    /// Stores a new hash and sets or clears `must_change_password`.
    fn set_password(&mut self, id: UserId, password_hash: &str, must_change: bool) -> Result<()>;
    /// Ends every session of the user. Returns how many ended.
    fn delete_sessions(&mut self, user: UserId) -> Result<u64>;
    /// Ends every session of the user except `keep`. Returns how many ended.
    fn delete_other_sessions(&mut self, user: UserId, keep: &[u8; 32]) -> Result<u64>;
    fn create_session(&mut self, s: &Session) -> Result<()>;
    fn session(&mut self, id_hash: &[u8; 32]) -> Result<Option<Session>>;
    fn delete_session(&mut self, id_hash: &[u8; 32]) -> Result<()>;
    fn create_token(
        &mut self,
        user: UserId,
        name: &str,
        hash: &[u8; 32],
        now: i64,
    ) -> Result<ApiToken>;
    /// The user's keys that are not revoked, newest first.
    fn live_tokens(&mut self, user: UserId) -> Result<Vec<ApiToken>>;
    /// Revoked keys included.
    fn token_by_hash(&mut self, hash: &[u8; 32]) -> Result<Option<ApiToken>>;
    fn token(&mut self, id: i64) -> Result<Option<ApiToken>>;
    fn revoke_token(&mut self, id: i64, now: i64) -> Result<()>;
    fn touch_token(&mut self, id: i64, now: i64) -> Result<()>;
    fn set_token_client(&mut self, id: i64, client: &str) -> Result<()>;
    /// Stores a sign-in link and deletes the user's other unused ones.
    fn replace_welcome_link(
        &mut self,
        user: UserId,
        hash: &[u8; 32],
        now: i64,
        expires_at: i64,
    ) -> Result<()>;
    /// Used and expired links included.
    fn welcome_link(&mut self, hash: &[u8; 32]) -> Result<Option<WelcomeLink>>;
    /// Marks the link used. False when it was already used.
    fn use_welcome_link(&mut self, id: i64, now: i64) -> Result<bool>;
    /// Append-only (SPEC section 13, Audit log).
    fn audit(&mut self, e: &NewAuditEvent) -> Result<()>;
    /// Newest first.
    fn audit_events(&mut self, limit: u32) -> Result<Vec<AuditEvent>>;
    /// Filtered audit log, newest first by `id`, strictly before `before_id`.
    fn query_audit(&mut self, q: &AuditQuery) -> Result<Vec<AuditEntry>>;
    /// Lookup a space id by key (including deleted spaces, for audit filtering).
    fn space_id_by_key(&mut self, key: &str) -> Result<Option<SpaceId>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Space {
    pub id: SpaceId,
    pub key: String,
    pub name: String,
    pub description: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedSpace {
    pub id: SpaceId,
    pub key: String,
    pub name: String,
    pub description: String,
    pub created_at: i64,
    pub deleted_at: i64,
    pub deleted_by: Option<UserId>,
    pub deleted_by_name: Option<String>,
    pub page_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredSpace {
    pub space: Space,
    pub deleted_at: i64,
}

/// A space and the caller's effective role in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceView {
    pub space: Space,
    pub role: Role,
}

/// One person with access to a space, as the members list shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub user_id: UserId,
    pub username: String,
    pub display_name: String,
    /// Their own role row, if any.
    pub direct: Option<Role>,
    /// Live groups that give them a role here: (group name, role).
    pub groups: Vec<(String, Role)>,
    /// The highest of `direct` and `groups`.
    pub role: Role,
}

pub trait SpaceStore {
    /// Includes deleted spaces: the key stays taken until it is purged.
    fn space_key_taken(&mut self, key: &str) -> Result<bool>;
    /// Sets or replaces the user's direct role.
    fn set_user_role(&mut self, space: SpaceId, user: UserId, role: Role) -> Result<()>;
    /// Live spaces the user has a role in, by name. The effective role is the highest of the
    /// direct role and the roles of the user's live groups; a site admin is admin everywhere.
    /// Filtering happens in SQL so a hidden space is never read.
    fn spaces_for(&mut self, user: UserId, site_admin: bool) -> Result<Vec<SpaceView>>;
    /// None when the space does not exist or the user has no role in it.
    fn space_for(&mut self, user: UserId, site_admin: bool, key: &str)
    -> Result<Option<SpaceView>>;
    /// The user's own role row in the space (not group roles, not the site admin flag).
    fn user_role(&mut self, space: SpaceId, user: UserId) -> Result<Option<Role>>;
    /// Deletes the user's own role row. False when there was none.
    fn remove_user_role(&mut self, space: SpaceId, user: UserId) -> Result<bool>;
    fn update_space(&mut self, space: SpaceId, name: &str, description: &str) -> Result<()>;
    /// Active users who are admin here through a direct role or a live group. The site admin
    /// flag does not count: the last-admin rule is about role rows (SPEC section 8).
    fn space_admin_count(&mut self, space: SpaceId) -> Result<u32>;
    /// Active users with a direct or group role, by username.
    fn space_members(&mut self, space: SpaceId) -> Result<Vec<Member>>;
    /// Sets or replaces a group's role in the space.
    fn set_group_role(&mut self, space: SpaceId, group: GroupId, role: Role) -> Result<()>;
    /// The group's role row in the space, if any.
    fn group_role(&mut self, space: SpaceId, group: GroupId) -> Result<Option<Role>>;
    /// Deletes the group's role row. False when there was none.
    fn remove_group_role(&mut self, space: SpaceId, group: GroupId) -> Result<bool>;
    /// Live groups with a role in the space, ordered by name.
    fn space_groups(&mut self, space: SpaceId) -> Result<Vec<SpaceGroup>>;
    /// Soft-deletes a live space, setting `deleted_at` and `deleted_by`.
    fn soft_delete_space(&mut self, space: SpaceId, by: UserId, at: i64) -> Result<bool>;
    /// Soft-deleted spaces, newest deleted first.
    fn list_deleted_spaces(&mut self) -> Result<Vec<DeletedSpace>>;
    /// Restores a soft-deleted space by key, returning its previous `deleted_at`.
    fn restore_space(&mut self, key: &str) -> Result<Option<RestoredSpace>>;
    /// Resolves candidate lowercase `usernames` against `space` in one query, returning each
    /// existing user (active or deactivated) and whether they can currently see `space`.
    fn space_mention_targets(
        &mut self,
        space: SpaceId,
        usernames: &[String],
    ) -> Result<Vec<MentionTarget>>;
    /// Active users matching an optional case-insensitive prefix on `username` or `display_name`,
    /// ordered with people who can see `space` first, then by `username`.
    fn space_people(
        &mut self,
        space: SpaceId,
        query: Option<&str>,
        limit: u32,
    ) -> Result<Vec<SpacePerson>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewGroup {
    pub name: String,
    pub description: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub id: GroupId,
    pub name: String,
    pub description: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupSummary {
    pub group: Group,
    pub member_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMember {
    pub user_id: UserId,
    pub username: String,
    pub display_name: String,
    pub deactivated_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceGroup {
    pub group_id: GroupId,
    pub name: String,
    pub description: String,
    pub role: Role,
    pub member_count: u32,
}

pub trait GroupStore {
    fn create_group(&mut self, g: &NewGroup) -> Result<GroupId>;
    fn group(&mut self, id: GroupId) -> Result<Option<Group>>;
    /// Live group matching `name` ignoring case.
    fn group_by_name(&mut self, name: &str) -> Result<Option<Group>>;
    /// Live groups ordered by name ignoring case, with member counts.
    fn list_groups(&mut self) -> Result<Vec<GroupSummary>>;
    fn rename_group(&mut self, id: GroupId, name: &str) -> Result<bool>;
    fn soft_delete_group(&mut self, id: GroupId, at: i64) -> Result<bool>;
    /// Returns true if added, false if already a member.
    fn add_group_member(&mut self, group: GroupId, user: UserId) -> Result<bool>;
    /// Returns true if removed, false if not a member.
    fn remove_group_member(&mut self, group: GroupId, user: UserId) -> Result<bool>;
    /// Members of the group ordered by username.
    fn group_members(&mut self, group: GroupId) -> Result<Vec<GroupMember>>;
    /// Live spaces where this group has a role, ordered by space name.
    fn group_spaces(&mut self, group: GroupId) -> Result<Vec<SpaceView>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub id: CommentId,
    pub page_id: PageId,
    pub parent_id: Option<CommentId>,
    pub author_id: UserId,
    pub author_username: String,
    pub author_display_name: String,
    pub via: Option<String>,
    pub body: String,
    pub created_at: i64,
    pub edited_at: Option<i64>,
    pub deleted_at: Option<i64>,
    /// A comment on selected text: JSON `{quote, prefix, suffix}`, kept as the domain wrote it.
    pub anchor: Option<String>,
    /// Set when an anchored comment was resolved: when, and by whom.
    pub resolved_at: Option<i64>,
    pub resolved_by: Option<UserId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewComment {
    pub page_id: PageId,
    pub parent_id: Option<CommentId>,
    pub author_id: UserId,
    pub via: Option<String>,
    pub body: String,
    pub anchor: Option<String>,
    pub now: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentSearchQuery {
    pub user_id: UserId,
    pub site_admin: bool,
    /// Sanitised FTS5 MATCH expression.
    pub fts_expr: String,
    pub space_key: Option<String>,
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentSearchHit {
    pub comment_id: CommentId,
    pub page_id: PageId,
    pub space_key: String,
    pub page_title: String,
    pub slug: String,
    /// Body snippet with `\u{E000}` / `\u{E001}` match markers.
    pub snippet: String,
}

pub trait TalkStore {
    /// All comments on a page (including soft-deleted rows so parents of live replies remain),
    /// ordered oldest first (`created_at ASC, id ASC`).
    fn comments(&mut self, page: PageId) -> Result<Vec<Comment>>;
    /// A single live comment by id (`deleted_at IS NULL`).
    fn comment(&mut self, id: CommentId) -> Result<Option<Comment>>;
    /// Inserts a new comment and returns its id.
    fn add_comment(&mut self, c: &NewComment) -> Result<CommentId>;
    /// Updates a live comment's body and sets `edited_at`. Returns false when missing or deleted.
    fn update_comment(&mut self, id: CommentId, body: &str, edited_at: i64) -> Result<bool>;
    /// Soft-deletes a live comment by setting `deleted_at`. Returns false when missing or deleted.
    fn delete_comment(&mut self, id: CommentId, deleted_at: i64) -> Result<bool>;
    /// Marks a live comment resolved by `by` at `at` (`Some`), or open again (`None`). False when missing or deleted.
    fn set_comment_resolved(
        &mut self,
        id: CommentId,
        resolved: Option<(UserId, i64)>,
    ) -> Result<bool>;
    /// Full-text search across live comments on live pages in live spaces visible to `q.user_id`.
    fn search_comments(&mut self, q: &CommentSearchQuery) -> Result<Vec<CommentSearchHit>>;
}

/// A file attached to a page. The bytes live in `blobs` under `sha256`; rows may share one blob.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    pub id: i64,
    pub page_id: PageId,
    pub sha256: String,
    pub filename: String,
    pub mime: String,
    pub size: i64,
    pub uploaded_by: UserId,
    pub uploader_username: String,
    pub uploader_display_name: String,
    pub uploaded_via: Option<String>,
    pub created_at: i64,
    pub deleted_at: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct NewAttachment {
    pub page_id: PageId,
    pub sha256: String,
    pub filename: String,
    pub mime: String,
    pub size: i64,
    pub uploaded_by: UserId,
    pub uploaded_via: Option<String>,
    pub created_at: i64,
}

pub trait FileStore {
    fn add_attachment(&mut self, a: &NewAttachment) -> Result<i64>;
    /// One attachment of `page`, live or in the trash.
    fn attachment(&mut self, page: PageId, id: i64) -> Result<Option<Attachment>>;
    /// Attachments of `page`, newest first: the live ones, or only the deleted ones when `trashed`.
    fn attachments(&mut self, page: PageId, trashed: bool) -> Result<Vec<Attachment>>;
    /// Sets or clears `deleted_at`. False when the attachment is not on `page` or already in that state.
    fn set_attachment_deleted(&mut self, page: PageId, id: i64, at: Option<i64>) -> Result<bool>;
    /// The newest live attachment with this hash on a live page in a live space where the user
    /// has a role (site admins see every live space). The one query behind `GET /files/...`.
    fn visible_attachment(
        &mut self,
        sha256: &str,
        user_id: UserId,
        site_admin: bool,
    ) -> Result<Option<Attachment>>;
}
