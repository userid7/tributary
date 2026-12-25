//! Audit log queries and permission scoping (SPEC sections 8 and 13).
//! Sync and I/O free.

use crate::domain::spaces::{self, Role};
use crate::domain::{Error, Result};
use crate::store::{AuditEntry, AuditQuery, NewAuditEvent, Tx, User};

pub const DEFAULT_PAGE_SIZE: u32 = 50;
pub const MAX_PAGE_SIZE: u32 = 100;

const CURSOR_PREFIX: &str = "a1_";

pub const SITE_BACKED_UP: &str = "site.backed_up";
pub const SITE_RESTORED: &str = "site.restored";

/// `trib backup` or `trib restore` ran: a site event (no space, no user, the command line as the
/// source) naming the folder. `action` is `SITE_BACKED_UP` or `SITE_RESTORED`.
pub fn record_site_event(tx: &mut dyn Tx, action: &str, dir: &str, now: i64) -> Result<()> {
    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: None,
        actor_via: Some("cli".into()),
        actor_client: None,
        space_id: None,
        action: action.into(),
        target_type: None,
        target_id: None,
        detail: serde_json::json!({ "dir": dir }).to_string(),
        ip: None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditScope<'a> {
    All,
    Space(&'a str),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuditFilters {
    pub action: Option<String>,
    pub actor: Option<String>,
    pub space: Option<String>,
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditPage {
    pub events: Vec<AuditEntry>,
    pub next_cursor: Option<String>,
}

pub fn parse_time(raw: Option<&str>) -> Result<Option<i64>> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(s) => s
            .parse::<i64>()
            .map(Some)
            .map_err(|_| Error::Invalid("Invalid time filter.")),
    }
}

fn encode_cursor(id: i64) -> String {
    let mut out = String::with_capacity(CURSOR_PREFIX.len() + 16);
    out.push_str(CURSOR_PREFIX);
    for b in id.to_be_bytes() {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn decode_cursor(cursor: &str) -> Result<i64> {
    let hex = cursor
        .strip_prefix(CURSOR_PREFIX)
        .ok_or(Error::Invalid("Invalid cursor."))?;
    if hex.len() != 16 {
        return Err(Error::Invalid("Invalid cursor."));
    }
    let mut bytes = [0u8; 8];
    let (pairs, _) = hex.as_bytes().as_chunks::<2>();
    for (i, pair) in pairs.iter().enumerate() {
        let s = std::str::from_utf8(pair).map_err(|_| Error::Invalid("Invalid cursor."))?;
        bytes[i] = u8::from_str_radix(s, 16).map_err(|_| Error::Invalid("Invalid cursor."))?;
    }
    let id = i64::from_be_bytes(bytes);
    if id <= 0 {
        return Err(Error::Invalid("Invalid cursor."));
    }
    Ok(id)
}

fn empty_page() -> AuditPage {
    AuditPage {
        events: Vec::new(),
        next_cursor: None,
    }
}

/// Site admins see every event; space admins see only events whose `space_id` is a space they
/// are admin of (checked via `require_role`, so no role is `NotFound` and a lower role is
/// `RoleTooLow`); everyone else gets `Forbidden` (404).
pub fn list_audit(
    tx: &mut dyn Tx,
    actor: &User,
    scope: AuditScope<'_>,
    filters: &AuditFilters,
    cursor: Option<&str>,
) -> Result<AuditPage> {
    let before_id = match cursor.map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => Some(decode_cursor(c)?),
        None => None,
    };

    let space_id = match scope {
        AuditScope::All => {
            if !actor.is_site_admin || actor.deactivated_at.is_some() {
                return Err(Error::Forbidden);
            }
            match filters
                .space
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                Some(key) => match tx.space_id_by_key(&key.to_lowercase())? {
                    Some(id) => Some(id),
                    None => return Ok(empty_page()),
                },
                None => None,
            }
        }
        AuditScope::Space(key) => {
            let view = spaces::require_role(tx, actor, key, Role::Admin)?;
            if let Some(filter_key) = filters
                .space
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                && filter_key.to_lowercase() != view.space.key
            {
                return Ok(empty_page());
            }
            Some(view.space.id)
        }
    };

    let (actor_id, actor_via) = match filters
        .actor
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => {
            let lowered = raw.to_lowercase();
            match tx.user_by_name(&lowered)? {
                Some(u) => (Some(u.id), None),
                None if lowered == "cli" || lowered == "command line" => {
                    (None, Some("cli".to_string()))
                }
                None => return Ok(empty_page()),
            }
        }
        None => (None, None),
    };

    let action = filters
        .action
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);

    let page_size = filters
        .limit
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);
    let mut events = tx.query_audit(&AuditQuery {
        action,
        actor_id,
        actor_via,
        space_id,
        from: filters.from,
        to: filters.to,
        before_id,
        limit: page_size + 1,
    })?;

    let next_cursor = if events.len() > page_size as usize {
        events.truncate(page_size as usize);
        events.last().map(|e| encode_cursor(e.event.id))
    } else {
        None
    };

    Ok(AuditPage {
        events,
        next_cursor,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::auth::{Client, create_user, login};
    use crate::domain::spaces::{
        LAST_ADMIN, create_space, remove_member, set_member_role, update_space,
    };
    use crate::store::sqlite::Db;
    use crate::store::{NewAuditEvent, block_on};

    const PW: &str = "correct horse battery";

    async fn make_user(db: &Db, username: &str, admin: bool) -> User {
        let u = username.to_string();
        db.write(move |tx| {
            let id = create_user(tx, &u, &u, PW, admin, 1)?;
            Ok(tx.user(id)?.unwrap())
        })
        .await
        .unwrap()
    }

    #[test]
    fn site_admins_see_everything_space_admins_see_only_their_space_and_others_get_error() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = make_user(&db, "alice", true).await;
            let bob = make_user(&db, "bob", false).await;
            let cy = make_user(&db, "cy", false).await;
            let dana = make_user(&db, "dana", false).await;

            let (a1, b1, c1) = (alice.clone(), bob.clone(), cy.clone());
            db.write(move |tx| {
                create_space(tx, &a1, "eng", "Engineering", &Client::web(None), 10)?;
                create_space(tx, &a1, "ops", "Operations", &Client::web(None), 11)?;
                set_member_role(tx, &a1, "eng", "bob", Role::Admin, &Client::web(None), 12)?;
                set_member_role(tx, &a1, "eng", "cy", Role::Editor, &Client::web(None), 13)?;
                login(tx, "bob", PW, &Client::web(Some("198.51.100.1".into())), 14)?;
                let _ = (b1, c1);
                Ok(())
            })
            .await
            .unwrap();

            // Site admin sees all events across spaces and global auth/user events.
            let a2 = alice.clone();
            let all = db
                .read(move |tx| {
                    list_audit(tx, &a2, AuditScope::All, &AuditFilters::default(), None)
                })
                .await
                .unwrap();
            assert!(
                all.events
                    .iter()
                    .any(|e| e.event.event.action == "auth.login")
            );
            assert!(
                all.events
                    .iter()
                    .any(|e| e.space_key.as_deref() == Some("eng"))
            );
            assert!(
                all.events
                    .iter()
                    .any(|e| e.space_key.as_deref() == Some("ops"))
            );

            // Space admin sees only eng events, never ops or auth.login.
            let b2 = bob.clone();
            let eng_only = db
                .read(move |tx| {
                    list_audit(
                        tx,
                        &b2,
                        AuditScope::Space("eng"),
                        &AuditFilters::default(),
                        None,
                    )
                })
                .await
                .unwrap();
            assert!(!eng_only.events.is_empty());
            assert!(
                eng_only
                    .events
                    .iter()
                    .all(|e| e.space_key.as_deref() == Some("eng"))
            );

            // Space admin cannot view site-wide audit or another space.
            let b3 = bob.clone();
            assert!(matches!(
                db.read(move |tx| list_audit(
                    tx,
                    &b3,
                    AuditScope::All,
                    &AuditFilters::default(),
                    None
                ))
                .await,
                Err(Error::Forbidden)
            ));
            let b4 = bob.clone();
            assert!(matches!(
                db.read(move |tx| list_audit(
                    tx,
                    &b4,
                    AuditScope::Space("ops"),
                    &AuditFilters::default(),
                    None
                ))
                .await,
                Err(Error::NotFound)
            ));

            // Editor gets RoleTooLow (403); user with no role gets NotFound (404).
            let c2 = cy.clone();
            assert!(matches!(
                db.read(move |tx| list_audit(
                    tx,
                    &c2,
                    AuditScope::Space("eng"),
                    &AuditFilters::default(),
                    None
                ))
                .await,
                Err(Error::RoleTooLow)
            ));
            let d2 = dana.clone();
            assert!(matches!(
                db.read(move |tx| list_audit(
                    tx,
                    &d2,
                    AuditScope::Space("eng"),
                    &AuditFilters::default(),
                    None
                ))
                .await,
                Err(Error::NotFound)
            ));
        });
    }

    #[test]
    fn filters_and_opaque_cursor_paginate_without_gaps() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = make_user(&db, "alice", true).await;
            let bob = make_user(&db, "bob", false).await;

            let (a1, b1) = (alice.clone(), bob.clone());
            db.write(move |tx| {
                create_space(tx, &a1, "eng", "Engineering", &Client::web(None), 100)?;
                set_member_role(tx, &a1, "eng", "bob", Role::Admin, &Client::web(None), 200)?;
                update_space(tx, &b1, "eng", "Eng 2", "d1", &Client::web(None), 300)?;
                update_space(tx, &b1, "eng", "Eng 3", "d2", &Client::web(None), 400)?;
                Ok(())
            })
            .await
            .unwrap();

            // Paginate all events 2 at a time.
            let mut ids = Vec::new();
            let mut cursor: Option<String> = None;
            loop {
                let a = alice.clone();
                let c = cursor.clone();
                let page = db
                    .read(move |tx| {
                        list_audit(
                            tx,
                            &a,
                            AuditScope::All,
                            &AuditFilters {
                                limit: Some(2),
                                ..Default::default()
                            },
                            c.as_deref(),
                        )
                    })
                    .await
                    .unwrap();
                for ev in &page.events {
                    ids.push(ev.event.id);
                }
                if page.next_cursor.is_none() {
                    break;
                }
                cursor = page.next_cursor;
            }
            assert_eq!(ids.len(), 6);
            assert!(ids.windows(2).all(|w| w[0] > w[1]));

            // Combined filters: action prefix + actor + space + date range.
            let a = alice.clone();
            let filtered = db
                .read(move |tx| {
                    list_audit(
                        tx,
                        &a,
                        AuditScope::All,
                        &AuditFilters {
                            action: Some("space.".into()),
                            actor: Some("bob".into()),
                            space: Some("eng".into()),
                            from: Some(250),
                            to: Some(350),
                            limit: None,
                        },
                        None,
                    )
                })
                .await
                .unwrap();
            assert_eq!(filtered.events.len(), 1);
            assert_eq!(filtered.events[0].event.event.at, 300);

            // Invalid cursor is rejected.
            let a = alice.clone();
            assert!(matches!(
                db.read(move |tx| list_audit(
                    tx,
                    &a,
                    AuditScope::All,
                    &AuditFilters::default(),
                    Some("bad-cursor")
                ))
                .await,
                Err(Error::Invalid(_))
            ));
        });
    }

    #[test]
    fn event_exists_iff_change_committed_and_rolled_back_change_leaves_none() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = make_user(&db, "alice", true).await;
            let _bob = make_user(&db, "bob", false).await;
            let a1 = alice.clone();
            db.write(move |tx| create_space(tx, &a1, "eng", "Engineering", &Client::web(None), 10))
                .await
                .unwrap();

            let count_events = |db: Db, a: User| async move {
                db.read(move |tx| {
                    list_audit(tx, &a, AuditScope::All, &AuditFilters::default(), None)
                })
                .await
                .unwrap()
                .events
                .len()
            };
            let baseline = count_events(db.clone(), alice.clone()).await;

            // 1. Domain call that fails after writing an event inside a transaction rolls back completely.
            let a2 = alice.clone();
            let rolled_back = db
                .write(move |tx| {
                    set_member_role(tx, &a2, "eng", "bob", Role::Editor, &Client::web(None), 20)?;
                    // Also write an explicit audit event before failing to prove rollback removes it too.
                    tx.audit(&NewAuditEvent {
                        at: 21,
                        actor_id: Some(a2.id),
                        actor_via: Some("web".into()),
                        actor_client: None,
                        space_id: None,
                        action: "user.updated".into(),
                        target_type: Some("user".into()),
                        target_id: Some(a2.id.0),
                        detail: "{}".into(),
                        ip: None,
                    })?;
                    Err::<(), _>(Error::Invalid("forced rollback"))
                })
                .await;
            assert!(matches!(
                rolled_back,
                Err(Error::Invalid("forced rollback"))
            ));
            assert_eq!(count_events(db.clone(), alice.clone()).await, baseline);
            // Bob also did not get the role.
            let b_role = db
                .read(move |tx| {
                    let b = tx.user_by_name("bob")?.unwrap();
                    Ok(spaces::get_space(tx, &b, "eng"))
                })
                .await
                .unwrap();
            assert!(matches!(b_role, Err(Error::NotFound)));

            // 2. Last-admin refusal leaves no event.
            let a3 = alice.clone();
            let refused = db
                .write(move |tx| remove_member(tx, &a3, "eng", "alice", &Client::web(None), 30))
                .await;
            assert!(matches!(refused, Err(Error::Invalid(LAST_ADMIN))));
            assert_eq!(count_events(db.clone(), alice.clone()).await, baseline);

            // 3. Successful change writes exactly one event.
            let a4 = alice.clone();
            db.write(move |tx| {
                set_member_role(tx, &a4, "eng", "bob", Role::Editor, &Client::web(None), 40)
            })
            .await
            .unwrap();
            assert_eq!(count_events(db.clone(), alice.clone()).await, baseline + 1);
        });
    }
}
