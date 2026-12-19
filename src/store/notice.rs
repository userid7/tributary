//! The port for watches, notifications and the inbox (SPEC section 11). Every read that
//! returns pages or notifications filters by visibility in SQL.

use crate::domain::{CommentId, PageId, Result, UserId};

/// What a notification says happened. The order is the precedence of SPEC section 11: when one
/// event could notify a person in several ways, the greatest kind is the one they get.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoticeKind {
    Edit,
    Comment,
    Reply,
    Mention,
}

impl NoticeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::Comment => "comment",
            Self::Reply => "reply",
            Self::Mention => "mention",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "edit" => Self::Edit,
            "comment" => Self::Comment,
            "reply" => Self::Reply,
            "mention" => Self::Mention,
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

/// One event told to every watcher of `page` except `actor`.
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

    /// Notifies the watchers of `f.page` in two set-based statements, not a loop. Recipients:
    /// active watchers other than the actor who still have a role in the live space of a live
    /// page. An `Edit` is collapsed: a recipient with an unread `edit` on the page has that row
    /// updated (version, actor, via, time) instead of getting a second one. Returns the number
    /// of rows inserted or updated.
    fn fan_out(&mut self, f: &FanOut) -> Result<u32>;
    /// The user's notifications, newest first, only for live pages in live spaces they can see.
    fn notifications(&mut self, q: &InboxQuery) -> Result<Vec<Notice>>;
    /// Unread notifications with the same visibility as `notifications`.
    fn unread_count(&mut self, user: UserId, site_admin: bool) -> Result<u32>;
    /// Marks the user's own unread notifications read: the listed ids, or all of them when
    /// `ids` is `None`. Ids that are someone else's are ignored. Returns how many changed.
    fn mark_read(&mut self, user: UserId, ids: Option<&[i64]>, now: i64) -> Result<u32>;
}
