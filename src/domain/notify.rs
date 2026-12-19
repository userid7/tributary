//! Watches, notifications and the inbox (SPEC sections 8 and 11). Sync and I/O free: the
//! caller passes `now`. Permission checks live here; the store only does the set-based SQL.

use crate::domain::auth::Client;
use crate::domain::spaces::{self, Role};
use crate::domain::{CommentId, Error, PageId, Result, SpaceId, UserId};
use crate::store::{FanOut, InboxQuery, Notice, NoticeKind, Page, Tx, User, WatchedPage};

fn live_page(tx: &mut dyn Tx, space: SpaceId, id: PageId) -> Result<Page> {
    tx.page(id)?
        .filter(|p| p.space_id == space)
        .ok_or(Error::NotFound)
}

/// Viewers and above. Watching twice is fine. The page must be live and in space `key`.
pub fn watch_page(tx: &mut dyn Tx, actor: &User, key: &str, id: PageId) -> Result<()> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let page = live_page(tx, view.space.id, id)?;
    tx.watch(actor.id, page.id)
}

/// Viewers and above. Unwatching a page you do not watch is fine.
pub fn unwatch_page(tx: &mut dyn Tx, actor: &User, key: &str, id: PageId) -> Result<()> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let page = live_page(tx, view.space.id, id)?;
    tx.unwatch(actor.id, page.id)
}

/// Your watched pages that you can still see, by title.
pub fn watched_pages(tx: &mut dyn Tx, actor: &User) -> Result<Vec<WatchedPage>> {
    tx.watched_pages(actor.id, actor.is_site_admin)
}

/// You auto-watch a page when you create it, edit it or comment on it. Callers have already
/// checked the role that lets the actor do that.
pub(crate) fn auto_watch(tx: &mut dyn Tx, user: UserId, page: PageId) -> Result<()> {
    tx.watch(user, page)
}

/// Something that happened, which may tell people about it. This is the one place that says who
/// hears what: tickets 05 (comments, replies) and 06 (mentions) add events here, each mapped to
/// a `NoticeKind`. `NoticeKind`'s order is the precedence (mention > reply > comment > edit): an
/// event that reaches the same person two ways gives them only the greatest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// A page was saved as `version`: by hand, by an agent, or by restoring an old version.
    PageSaved { page: PageId, version: u32 },
}

impl Event {
    /// What a watcher of the page is told.
    pub fn watcher_kind(&self) -> NoticeKind {
        match self {
            Event::PageSaved { .. } => NoticeKind::Edit,
        }
    }

    fn fan_out(&self, actor: &User, client: &Client, now: i64) -> FanOut {
        let (page, version, comment): (PageId, Option<u32>, Option<CommentId>) = match *self {
            Event::PageSaved { page, version } => (page, Some(version), None),
        };
        FanOut {
            kind: self.watcher_kind(),
            page,
            comment,
            version,
            actor: actor.id,
            via: client.via.clone(),
            now,
        }
    }
}

/// Tells the people who should hear about `event`, inside the caller's transaction. Never the
/// actor, and not their own agent either: a key acts as its owner, so the owner is the actor.
/// Returns how many notifications were written or collapsed into an unread one.
pub fn notify(
    tx: &mut dyn Tx,
    actor: &User,
    client: &Client,
    event: Event,
    now: i64,
) -> Result<u32> {
    tx.fan_out(&event.fan_out(actor, client, now))
}

pub const INBOX_DEFAULT_LIMIT: u32 = 30;
pub const INBOX_MAX_LIMIT: u32 = 100;
/// Most ids one "mark read" call may carry.
pub const MAX_READ_IDS: usize = 500;
const CURSOR_PREFIX: &str = "n1_";
const BAD_CURSOR: &str = "Invalid cursor.";

/// A page of the inbox, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inbox {
    pub items: Vec<Notice>,
    pub next_cursor: Option<String>,
}

fn decode_cursor(cursor: &str) -> Result<(i64, i64)> {
    let rest = cursor
        .strip_prefix(CURSOR_PREFIX)
        .ok_or(Error::Invalid(BAD_CURSOR))?;
    let (at, id) = rest.split_once('_').ok_or(Error::Invalid(BAD_CURSOR))?;
    match (at.parse::<i64>(), id.parse::<i64>()) {
        (Ok(at), Ok(id)) if at >= 0 && id > 0 => Ok((at, id)),
        _ => Err(Error::Invalid(BAD_CURSOR)),
    }
}

/// Your notifications, newest first, only for live pages in live spaces you can still see (the
/// filter is in SQL). `limit` is 1 to 100, default 30; `cursor` is the `next_cursor` of the
/// previous page.
pub fn list_notifications(
    tx: &mut dyn Tx,
    actor: &User,
    unread_only: bool,
    cursor: Option<&str>,
    limit: Option<u32>,
) -> Result<Inbox> {
    let limit = limit.unwrap_or(INBOX_DEFAULT_LIMIT);
    if limit == 0 || limit > INBOX_MAX_LIMIT {
        return Err(Error::Invalid("limit must be 1 to 100."));
    }
    let before = cursor.map(decode_cursor).transpose()?;
    let mut items = tx.notifications(&InboxQuery {
        user: actor.id,
        site_admin: actor.is_site_admin,
        unread_only,
        before,
        limit: limit + 1,
    })?;
    let next_cursor = (items.len() > limit as usize).then(|| {
        items.truncate(limit as usize);
        let last = &items[items.len() - 1];
        format!("{CURSOR_PREFIX}{}_{}", last.created_at, last.id)
    });
    Ok(Inbox { items, next_cursor })
}

/// Your unread notifications, with the same visibility as `list_notifications`.
pub fn unread_count(tx: &mut dyn Tx, actor: &User) -> Result<u32> {
    tx.unread_count(actor.id, actor.is_site_admin)
}

/// Marks your own notifications read: `all`, or the listed `ids`. An id that is someone else's
/// or does not exist is ignored, so it can never reveal that it exists. Returns how many
/// changed. Neither `all` nor `ids` is `Invalid`.
pub fn mark_read(
    tx: &mut dyn Tx,
    actor: &User,
    ids: Option<&[i64]>,
    all: bool,
    now: i64,
) -> Result<u32> {
    let which = match (all, ids) {
        (true, _) => None,
        (false, Some(ids)) if ids.len() <= MAX_READ_IDS => Some(ids),
        (false, Some(_)) => return Err(Error::Invalid("Mark at most 500 notifications at once.")),
        (false, None) => return Err(Error::Invalid("Pass ids or all: true.")),
    };
    tx.mark_read(actor.id, which, now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::auth::{Client, create_user};
    use crate::domain::comments::create_comment;
    use crate::domain::pages::{create_page, delete_page, update_page};
    use crate::domain::spaces::{create_space, set_member_role};
    use crate::store::sqlite::Db;
    use crate::store::{InboxQuery, NoticeKind, block_on};

    const PW: &str = "correct horse battery";

    struct World {
        db: Db,
        alice: User,
        bob: User,
        carol: User,
        nobody: User,
        dave: User,
        erin: User,
        eng_page: PageId,
        hr_page: PageId,
    }

    /// alice: site admin. bob, erin: viewers in eng. carol, dave: editors in eng. nobody: no role.
    async fn world() -> World {
        let db = Db::open_in_memory().unwrap();
        let (alice, bob, carol, nobody, dave, erin, eng_page, hr_page) = db
            .write(|tx| {
                let mut u = Vec::new();
                for (name, admin) in [
                    ("alice", true),
                    ("bob", false),
                    ("carol", false),
                    ("nobody", false),
                    ("dave", false),
                    ("erin", false),
                ] {
                    let id = create_user(tx, name, name, PW, admin, 1)?;
                    u.push(tx.user(id)?.unwrap());
                }
                let c = Client::web(None);
                create_space(tx, &u[0], "eng", "Engineering", &c, 1)?;
                create_space(tx, &u[0], "hr", "HR", &c, 1)?;
                set_member_role(tx, &u[0], "eng", "bob", Role::Viewer, &c, 2)?;
                set_member_role(tx, &u[0], "eng", "carol", Role::Editor, &c, 2)?;
                set_member_role(tx, &u[0], "eng", "dave", Role::Editor, &c, 2)?;
                set_member_role(tx, &u[0], "eng", "erin", Role::Viewer, &c, 2)?;
                let eng = create_page(tx, &u[0], "eng", None, "Runbook", "one", "", &c, 3)?;
                let hr = create_page(tx, &u[0], "hr", None, "Secret", "one", "", &c, 3)?;
                Ok((
                    u[0].clone(),
                    u[1].clone(),
                    u[2].clone(),
                    u[3].clone(),
                    u[4].clone(),
                    u[5].clone(),
                    eng.page.id,
                    hr.page.id,
                ))
            })
            .await
            .unwrap();
        World {
            db,
            alice,
            bob,
            carol,
            nobody,
            dave,
            erin,
            eng_page,
            hr_page,
        }
    }

    #[test]
    fn creating_editing_and_commenting_auto_watch_the_page() {
        block_on(async {
            let w = world().await;
            let (page, bob, carol) = (w.eng_page, w.bob.clone(), w.carol.clone());
            let state = |user: UserId| {
                let db = w.db.clone();
                async move { db.read(move |tx| tx.watch_state(page, user)).await.unwrap() }
            };
            // alice created it: she watches, nobody else does.
            let s = state(w.alice.id).await;
            assert_eq!((s.count, s.you), (1, true));

            // carol edits: now watching. bob comments: now watching.
            let c = Client::web(None);
            w.db.write({
                let (carol, bob, c) = (carol.clone(), bob.clone(), c.clone());
                move |tx| {
                    update_page(tx, &carol, "eng", page, None, "two", "", 1, &c, 10)?;
                    create_comment(tx, &bob, "eng", page, None, "hello", &c, 11)?;
                    Ok(())
                }
            })
            .await
            .unwrap();
            let s = state(carol.id).await;
            assert_eq!((s.count, s.you), (3, true));
            assert!(state(bob.id).await.you);
            assert!(!state(w.nobody.id).await.you);
        });
    }

    #[test]
    fn watch_and_unwatch_are_viewer_actions_and_idempotent() {
        block_on(async {
            let w = world().await;
            let (page, hr_page) = (w.eng_page, w.hr_page);
            let (bob, nobody) = (w.bob.clone(), w.nobody.clone());
            let r =
                w.db.write(move |tx| {
                    watch_page(tx, &bob, "eng", page)?;
                    watch_page(tx, &bob, "eng", page)?;
                    let watching = tx.watch_state(page, bob.id)?;
                    unwatch_page(tx, &bob, "eng", page)?;
                    unwatch_page(tx, &bob, "eng", page)?;
                    let after = tx.watch_state(page, bob.id)?;
                    // a space with no role, and a page from another space, both look missing
                    let hidden = watch_page(tx, &nobody, "eng", page);
                    let wrong_space = watch_page(tx, &bob, "eng", hr_page);
                    Ok((watching, after, hidden, wrong_space))
                })
                .await
                .unwrap();
            assert!(r.0.you);
            assert!(!r.1.you);
            assert!(matches!(r.2, Err(Error::NotFound)));
            assert!(matches!(r.3, Err(Error::NotFound)));
        });
    }

    #[test]
    fn watched_pages_drop_pages_you_can_no_longer_see() {
        block_on(async {
            let w = world().await;
            let (page, bob, alice) = (w.eng_page, w.bob.clone(), w.alice.clone());
            w.db.write({
                let bob = bob.clone();
                move |tx| watch_page(tx, &bob, "eng", page)
            })
            .await
            .unwrap();
            let list = |u: User| {
                let db = w.db.clone();
                async move { db.read(move |tx| watched_pages(tx, &u)).await.unwrap() }
            };
            assert_eq!(list(bob.clone()).await[0].title, "Runbook");
            w.db.write(move |tx| delete_page(tx, &alice, "eng", page, &Client::web(None), 20))
                .await
                .unwrap();
            assert!(list(bob).await.is_empty());
        });
    }

    async fn inbox(db: &Db, user: &User) -> Vec<crate::store::Notice> {
        let q = InboxQuery {
            user: user.id,
            site_admin: user.is_site_admin,
            unread_only: false,
            before: None,
            limit: 50,
        };
        db.read(move |tx| tx.notifications(&q)).await.unwrap()
    }

    async fn save(
        db: &Db,
        actor: &User,
        client: Client,
        page: PageId,
        text: &str,
        base: u32,
        at: i64,
    ) {
        let (actor, text) = (actor.clone(), text.to_string());
        db.write(move |tx| {
            update_page(tx, &actor, "eng", page, None, &text, "", base, &client, at)
        })
        .await
        .unwrap();
    }

    #[test]
    fn a_save_notifies_watchers_except_the_actor_and_their_own_agent() {
        block_on(async {
            let w = world().await;
            let page = w.eng_page;
            // alice (creator), bob and erin watch; carol and nobody do not.
            w.db.write({
                let (bob, erin) = (w.bob.clone(), w.erin.clone());
                move |tx| {
                    watch_page(tx, &bob, "eng", page)?;
                    watch_page(tx, &erin, "eng", page)
                }
            })
            .await
            .unwrap();

            // carol saves from the browser: alice, bob and erin hear; carol does not (she now watches).
            save(&w.db, &w.carol, Client::web(None), page, "two", 1, 10).await;
            for u in [&w.alice, &w.bob, &w.erin] {
                let n = inbox(&w.db, u).await;
                assert_eq!(n.len(), 1, "{}", u.username);
                assert_eq!(n[0].kind, NoticeKind::Edit);
                assert_eq!(n[0].version, Some(2));
                assert_eq!(n[0].actor_username, "carol");
                assert_eq!(n[0].via, None);
            }
            assert!(inbox(&w.db, &w.carol).await.is_empty());
            assert!(inbox(&w.db, &w.nobody).await.is_empty());

            // carol's own agent saves next: still not notified. Alice hears, with the key name.
            let agent = Client::key(None, "Claude Code".into());
            save(&w.db, &w.carol, agent, page, "three", 2, 20).await;
            assert!(inbox(&w.db, &w.carol).await.is_empty());
            let n = inbox(&w.db, &w.alice).await;
            assert_eq!(n[0].via.as_deref(), Some("Claude Code"));
        });
    }

    #[test]
    fn watchers_who_lost_access_or_were_deactivated_hear_nothing() {
        block_on(async {
            let w = world().await;
            let (page, eng) = (w.eng_page, SpaceId(1));
            w.db.write({
                let (bob, dave, erin) = (w.bob.clone(), w.dave.clone(), w.erin.clone());
                move |tx| {
                    watch_page(tx, &bob, "eng", page)?;
                    watch_page(tx, &dave, "eng", page)?;
                    watch_page(tx, &erin, "eng", page)?;
                    // erin loses her role, dave is deactivated
                    tx.remove_user_role(eng, erin.id)?;
                    tx.set_deactivated(dave.id, Some(5))
                }
            })
            .await
            .unwrap();
            save(&w.db, &w.carol, Client::web(None), page, "two", 1, 10).await;
            assert_eq!(inbox(&w.db, &w.bob).await.len(), 1);
            assert_eq!(inbox(&w.db, &w.alice).await.len(), 1);
            // Give them access back: nothing was stored while they were out.
            w.db.write({
                let (dave, erin) = (w.dave.clone(), w.erin.clone());
                move |tx| {
                    tx.set_deactivated(dave.id, None)?;
                    tx.set_user_role(eng, erin.id, Role::Viewer)
                }
            })
            .await
            .unwrap();
            assert!(inbox(&w.db, &w.erin).await.is_empty());
            assert!(inbox(&w.db, &w.dave).await.is_empty());
        });
    }

    #[test]
    fn edits_collapse_into_one_unread_row_until_it_is_read() {
        block_on(async {
            let w = world().await;
            let page = w.eng_page;
            save(&w.db, &w.carol, Client::web(None), page, "two", 1, 10).await;
            let agent = Client::key(None, "Claude Code".into());
            save(&w.db, &w.carol, agent, page, "three", 2, 20).await;
            save(&w.db, &w.dave, Client::web(None), page, "four", 3, 30).await;

            // one row for alice, showing the newest version, actor and time
            let n = inbox(&w.db, &w.alice).await;
            assert_eq!(n.len(), 1);
            assert_eq!(
                (
                    n[0].version,
                    n[0].actor_username.as_str(),
                    n[0].via.as_deref(),
                    n[0].created_at
                ),
                (Some(4), "dave", None, 30)
            );
            // carol (who edited, so watches) hears about dave's edit; and only the newest one
            let n = inbox(&w.db, &w.carol).await;
            assert_eq!(n.len(), 1);
            assert_eq!(n[0].version, Some(4));

            // after alice reads it, the next save inserts a new row
            let alice = w.alice.clone();
            let read =
                w.db.write(move |tx| tx.mark_read(alice.id, None, 40))
                    .await
                    .unwrap();
            assert_eq!(read, 1);
            save(&w.db, &w.carol, Client::web(None), page, "five", 4, 50).await;
            let n = inbox(&w.db, &w.alice).await;
            assert_eq!(n.len(), 2);
            assert_eq!((n[0].version, n[0].read_at), (Some(5), None));
            assert_eq!((n[1].version, n[1].read_at), (Some(4), Some(40)));
        });
    }

    #[test]
    fn restoring_an_old_version_and_creating_a_page_notify_like_a_save() {
        block_on(async {
            let w = world().await;
            let page = w.eng_page;
            save(&w.db, &w.carol, Client::web(None), page, "two", 1, 10).await;
            let alice = w.alice.clone();
            w.db.write(move |tx| tx.mark_read(alice.id, None, 11))
                .await
                .unwrap();
            let carol = w.carol.clone();
            w.db.write(move |tx| {
                crate::domain::pages::restore_version(
                    tx,
                    &carol,
                    "eng",
                    page,
                    1,
                    &Client::web(None),
                    20,
                )
            })
            .await
            .unwrap();
            let n = inbox(&w.db, &w.alice).await;
            assert_eq!((n.len(), n[0].version, n[0].read_at), (2, Some(3), None));

            // creating a page tells nobody (it has no watchers yet): not even its creator
            let carol = w.carol.clone();
            w.db.write(move |tx| {
                create_page(
                    tx,
                    &carol,
                    "eng",
                    None,
                    "New",
                    "x",
                    "",
                    &Client::web(None),
                    30,
                )
            })
            .await
            .unwrap();
            assert_eq!(inbox(&w.db, &w.alice).await.len(), 2);
        });
    }

    #[test]
    fn precedence_is_mention_then_reply_then_comment_then_edit() {
        assert!(NoticeKind::Mention > NoticeKind::Reply);
        assert!(NoticeKind::Reply > NoticeKind::Comment);
        assert!(NoticeKind::Comment > NoticeKind::Edit);
        assert_eq!(
            Event::PageSaved {
                page: PageId(1),
                version: 2
            }
            .watcher_kind(),
            NoticeKind::Edit
        );
    }
}
