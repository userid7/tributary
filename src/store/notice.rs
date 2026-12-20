//! The port for watches, notifications and the inbox (SPEC section 11). Every read that
//! returns pages or notifications filters by visibility in SQL.

use crate::domain::{CommentId, PageId, Result, UserId};

/// What a notification says happened. The order is the precedence of SPEC section 11: when one
/// event could notify a person in several ways, the greatest kind is the one they get.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoticeKind {
    Edit,
    /// A ticket changed status (SPEC section 17.4). Collapses per ticket while unread, like edits.
    Status,
    Comment,
    Reply,
    Mention,
    /// A ticket was assigned to you. Goes to the assignee only, never to other watchers.
    Assigned,
}

impl NoticeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::Status => "status",
            Self::Comment => "comment",
            Self::Reply => "reply",
            Self::Mention => "mention",
            Self::Assigned => "assigned",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "edit" => Self::Edit,
            "status" => Self::Status,
            "comment" => Self::Comment,
            "reply" => Self::Reply,
            "mention" => Self::Mention,
            "assigned" => Self::Assigned,
            _ => return None,
        })
    }
}

/// Watchers of a page: how many active people, and whether the reader is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchState {
    pub count: u32,
    pub you: bool,
}

/// A page the user watches and can still see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchedPage {
    pub id: PageId,
    pub space_key: String,
    pub title: String,
    pub slug: String,
}

/// One event told to every watcher of `page` (with `kind`) and any explicit recipients in
/// `direct`, never `actor`. When a person is reached both as a watcher and via `direct` (or
/// listed more than once in `direct`), they receive at most one row with the greatest `NoticeKind`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FanOut {
    pub kind: NoticeKind,
    pub page: PageId,
    pub comment: Option<CommentId>,
    pub version: Option<u32>,
    pub actor: UserId,
    /// The key name when an agent acted, `None` for the browser.
    pub via: Option<String>,
    pub now: i64,
    /// Explicit recipients with their own kind (e.g. parent comment author with `Reply`,
    /// or mentioned users with `Mention`). Filtered by the same SQL visibility check as watchers.
    pub direct: Vec<(UserId, NoticeKind)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxQuery {
    pub user: UserId,
    pub site_admin: bool,
    pub unread_only: bool,
    /// Keyset cursor: only rows older than `(created_at, id)`.
    pub before: Option<(i64, i64)>,
    pub limit: u32,
}

/// An inbox row with the page it is about and who caused it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub id: i64,
    pub kind: NoticeKind,
    pub page: PageId,
    pub space_key: String,
    pub title: String,
    pub slug: String,
    pub version: Option<u32>,
    pub comment: Option<CommentId>,
    pub actor_username: String,
    pub actor_display_name: String,
    pub via: Option<String>,
    pub created_at: i64,
    pub read_at: Option<i64>,
    /// How many saves an `edit` row covers (1 for every other kind).
    pub edit_count: u32,
    /// The first version an `edit` row covers; equals `version` until edits collapse.
    pub from_version: Option<u32>,
    /// Distinct actors other than the shown actor across versions `from_version..=version`
    /// (`0` for non-edit rows).
    pub others_count: u32,
    /// First 140 characters of the comment's Markdown with line breaks turned into spaces
    /// (`None` for edits, page mentions and deleted comments).
    pub snippet: Option<String>,
}

pub trait NoticeStore {
    /// Idempotent: watching twice is one row.
    fn watch(&mut self, user: UserId, page: PageId) -> Result<()>;
    /// Idempotent: unwatching a page you do not watch is fine.
    fn unwatch(&mut self, user: UserId, page: PageId) -> Result<()>;
    /// One indexed query: active watchers of the page and whether `user` is one.
    fn watch_state(&mut self, page: PageId, user: UserId) -> Result<WatchState>;
    /// Live pages in live spaces where the user still has a role, by title.
    fn watched_pages(&mut self, user: UserId, site_admin: bool) -> Result<Vec<WatchedPage>>;

    /// Notifies the watchers of `f.page` (set-based) plus any explicit recipients in `f.direct`.
    /// Recipients: active users other than `f.actor` who still have a role in the live space of a
    /// live page. Each recipient gets at most one row with the greatest `NoticeKind` across
    /// `f.kind` (for watchers) and `f.direct`. An `Edit` is collapsed: a watcher with an unread
    /// `edit` on the page (who is not overridden by a greater kind in `f.direct`) has that row
    /// updated (version, actor, via, time) instead of getting a second one. Returns the number of
    /// rows inserted or updated.
    fn fan_out(&mut self, f: &FanOut) -> Result<u32>;
    /// The user's notifications, newest first, only for live pages in live spaces they can see.
    fn notifications(&mut self, q: &InboxQuery) -> Result<Vec<Notice>>;
    /// Unread notifications with the same visibility as `notifications`.
    fn unread_count(&mut self, user: UserId, site_admin: bool) -> Result<u32>;
    /// Marks the user's own unread notifications read: the listed ids, or all of them when
    /// `ids` is `None`. Ids that are someone else's are ignored. Returns how many changed.
    fn mark_read(&mut self, user: UserId, ids: Option<&[i64]>, now: i64) -> Result<u32>;
}
