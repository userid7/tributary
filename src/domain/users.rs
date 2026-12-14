//! Site admin user management: list, create with temporary password, and detail
//! (SPEC sections 6, 8 and 13). Sync and I/O free: the caller passes `now`.

use serde_json::json;

use crate::domain::auth::{self, Client};
use crate::domain::{Error, Result};
use crate::store::{
    NewAuditEvent, NewUser, SpaceView, Tx, User, UserGroup, UserQuery, UserStatusFilter,
    UserSummary,
};

pub const DISPLAY_NAME_MAX_CHARS: usize = 80;
pub const DEFAULT_PAGE_SIZE: u32 = 50;
pub const MAX_PAGE_SIZE: u32 = 100;

const CURSOR_PREFIX: &str = "u1_";
const TEMP_PASSWORD_ALPHABET: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserPage {
    pub users: Vec<UserSummary>,
    pub next_cursor: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedUser {
    pub user: UserSummary,
    pub temporary_password: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserDetail {
    pub user: UserSummary,
    pub spaces: Vec<SpaceView>,
    pub groups: Vec<UserGroup>,
}

fn encode_cursor(username: &str) -> String {
    let mut out = String::with_capacity(CURSOR_PREFIX.len() + username.len() * 2);
    out.push_str(CURSOR_PREFIX);
    for b in username.as_bytes() {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn decode_cursor(cursor: &str) -> Result<String> {
    let hex = cursor
        .strip_prefix(CURSOR_PREFIX)
        .ok_or(Error::Invalid("Invalid cursor."))?;
    if hex.is_empty() || !hex.len().is_multiple_of(2) {
        return Err(Error::Invalid("Invalid cursor."));
    }
    let mut bytes = Vec::with_capacity(hex.len() / 2);
    let (pairs, _) = hex.as_bytes().as_chunks::<2>();
    for pair in pairs {
        let s = std::str::from_utf8(pair).map_err(|_| Error::Invalid("Invalid cursor."))?;
        let b = u8::from_str_radix(s, 16).map_err(|_| Error::Invalid("Invalid cursor."))?;
        bytes.push(b);
    }
    String::from_utf8(bytes).map_err(|_| Error::Invalid("Invalid cursor."))
}

fn generate_temp_password() -> Result<String> {
    // 15 random bytes = 120 bits of entropy, mapped cleanly 5 bits per char (24 chars >= 12).
    let mut bytes = [0u8; 15];
    getrandom::fill(&mut bytes).map_err(|e| Error::Storage(e.to_string().into()))?;
    let mut out = String::with_capacity(24);
    let mut acc: u32 = 0;
    let mut bits: u8 = 0;
    for b in bytes {
        acc = (acc << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            let idx = ((acc >> bits) & 0x1f) as usize;
            out.push(TEMP_PASSWORD_ALPHABET[idx] as char);
        }
    }
    Ok(out)
}

fn parse_status(status: Option<&str>) -> Result<UserStatusFilter> {
    match status.map(str::trim) {
        None | Some("") | Some("all") => Ok(UserStatusFilter::All),
        Some("active") => Ok(UserStatusFilter::Active),
        Some("deactivated") => Ok(UserStatusFilter::Deactivated),
        Some(_) => Err(Error::Invalid(
            "Status filter must be active, deactivated, or all.",
        )),
    }
}

/// Site admins only. Lists users ordered by username with optional search, status filter and cursor.
#[allow(dead_code)]
pub fn list_users(
    tx: &mut dyn Tx,
    actor: &User,
    query: Option<&str>,
    status: Option<&str>,
    cursor: Option<&str>,
    limit: Option<u32>,
) -> Result<UserPage> {
    if !actor.is_site_admin {
        return Err(Error::Forbidden);
    }
    let status = parse_status(status)?;
    let after_username = match cursor.map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => Some(decode_cursor(c)?),
        None => None,
    };
    let page_size = limit.unwrap_or(DEFAULT_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE);
    let mut users = tx.list_users(&UserQuery {
        search: query.map(String::from),
        status,
        after_username,
        limit: page_size + 1,
    })?;
    let next_cursor = if users.len() > page_size as usize {
        users.truncate(page_size as usize);
        users.last().map(|u| encode_cursor(&u.username))
    } else {
        None
    };
    Ok(UserPage { users, next_cursor })
}

/// Site admins only. Creates a user with a one-time generated temporary password and audits `user.created`.
#[allow(dead_code)]
pub fn create_user_as_admin(
    tx: &mut dyn Tx,
    actor: &User,
    username: &str,
    display_name: &str,
    is_site_admin: bool,
    client: &Client,
    now: i64,
) -> Result<CreatedUser> {
    if !actor.is_site_admin {
        return Err(Error::Forbidden);
    }
    auth::check_username(username)?;
    let name = display_name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("Enter a display name."));
    }
    if name.chars().count() > DISPLAY_NAME_MAX_CHARS {
        return Err(Error::Invalid("Display name can be at most 80 characters."));
    }
    if tx.user_by_name(username)?.is_some() {
        return Err(Error::Invalid(
            "That username is already taken. Choose another.",
        ));
    }

    let temporary_password = generate_temp_password()?;
    let password_hash = auth::hash_password(&temporary_password)?;
    let id = tx.create_user(&NewUser {
        username: username.into(),
        display_name: name.into(),
        password_hash,
        is_site_admin,
        must_change_password: true,
        created_at: now,
    })?;

    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(if client.web { "web" } else { "cli" }.into()),
        action: "user.created".into(),
        target_type: Some("user".into()),
        target_id: Some(id.0),
        detail: json!({
            "username": username,
            "display_name": name,
            "site_admin": is_site_admin,
        })
        .to_string(),
        ip: client.ip.clone(),
    })?;

    let user = tx.user_summary_by_name(username)?.ok_or(Error::NotFound)?;
    Ok(CreatedUser {
        user,
        temporary_password,
    })
}

/// Site admins only. Returns profile fields plus the spaces (with role) and groups the user belongs to.
#[allow(dead_code)]
pub fn user_detail(tx: &mut dyn Tx, actor: &User, username: &str) -> Result<UserDetail> {
    if !actor.is_site_admin {
        return Err(Error::Forbidden);
    }
    let user = tx.user_summary_by_name(username)?.ok_or(Error::NotFound)?;
    let effective_site_admin = user.is_site_admin && user.deactivated_at.is_none();
    let spaces = tx.spaces_for(user.id, effective_site_admin)?;
    let groups = tx.user_groups(user.id)?;
    Ok(UserDetail {
        user,
        spaces,
        groups,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::auth::{LoginOutcome, authenticate, create_user, login};
    use crate::domain::spaces::{Role, create_space};
    use crate::store::block_on;
    use crate::store::sqlite::Db;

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
    fn only_site_admins_can_list_create_and_view_users() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = make_user(&db, "alice", true).await;
            let bob = make_user(&db, "bob", false).await;

            let b1 = bob.clone();
            assert!(matches!(
                db.read(move |tx| list_users(tx, &b1, None, None, None, None))
                    .await,
                Err(Error::Forbidden)
            ));
            let b2 = bob.clone();
            assert!(matches!(
                db.write(move |tx| create_user_as_admin(
                    tx,
                    &b2,
                    "carol",
                    "Carol",
                    false,
                    &Client::web(None),
                    10
                ))
                .await,
                Err(Error::Forbidden)
            ));
            let b3 = bob.clone();
            assert!(matches!(
                db.read(move |tx| user_detail(tx, &b3, &alice.username))
                    .await,
                Err(Error::Forbidden)
            ));
        });
    }

    #[test]
    fn every_username_rule_and_display_name_rule_has_its_own_message() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = make_user(&db, "alice", true).await;
            let create = |u: &str, d: &str| {
                let (a, u, d) = (alice.clone(), u.to_string(), d.to_string());
                let db = db.clone();
                async move {
                    db.write(move |tx| {
                        create_user_as_admin(tx, &a, &u, &d, false, &Client::web(None), 10)
                    })
                    .await
                }
            };
            let msg = |r: Result<CreatedUser>| match r {
                Err(Error::Invalid(m)) => m,
                other => panic!("expected Invalid, got {other:?}"),
            };

            let short = msg(create("a", "Short").await);
            let long = msg(create(&"a".repeat(33), "Long").await);
            let upper = msg(create("Carol", "Carol").await);
            let underscore = msg(create("ca_rol", "Carol").await);
            let space = msg(create("ca rol", "Carol").await);
            assert_eq!(short, long);
            assert_eq!(upper, underscore);
            assert_eq!(upper, space);
            assert_ne!(short, upper);

            let blank_name = msg(create("carol", "   ").await);
            let long_name = msg(create("carol", &"n".repeat(81)).await);
            assert_ne!(blank_name, long_name);
            assert_ne!(blank_name, short);

            // Boundaries succeed.
            create("ab", "Two").await.unwrap();
            create(&format!("a{}", "-".repeat(31)), "Thirty-two")
                .await
                .unwrap();
            create("r2-d2", "Digits and dashes").await.unwrap();
        });
    }

    #[test]
    fn duplicate_username_is_refused_and_writes_no_audit_event() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = make_user(&db, "alice", true).await;
            let before = db.read(|tx| tx.audit_events(50)).await.unwrap().len();

            let err = db
                .write(move |tx| {
                    create_user_as_admin(tx, &alice, "alice", "Dup", false, &Client::web(None), 10)
                })
                .await
                .unwrap_err();
            assert!(matches!(err, Error::Invalid(m) if m.contains("already taken")));
            assert_eq!(
                db.read(|tx| tx.audit_events(50)).await.unwrap().len(),
                before
            );
        });
    }

    #[test]
    fn create_generates_temp_password_forces_change_at_first_login_and_audits_without_secret() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = make_user(&db, "alice", true).await;
            let a1 = alice.clone();
            let created_bob = db
                .write(move |tx| {
                    create_user_as_admin(
                        tx,
                        &a1,
                        "bob",
                        "  Bob Builder  ",
                        false,
                        &Client::web(Some("198.51.100.2".into())),
                        200,
                    )
                })
                .await
                .unwrap();
            let created_carol = db
                .write(move |tx| {
                    create_user_as_admin(
                        tx,
                        &alice,
                        "carol",
                        "Carol",
                        true,
                        &Client::web(None),
                        201,
                    )
                })
                .await
                .unwrap();

            assert_ne!(
                created_bob.temporary_password,
                created_carol.temporary_password
            );
            assert!(created_bob.temporary_password.chars().count() >= 12);
            assert_eq!(created_bob.user.display_name, "Bob Builder");
            assert!(created_bob.user.must_change_password);
            assert!(!created_bob.user.is_site_admin);
            assert!(created_carol.user.is_site_admin);

            // Temporary password works for login and hits the forced password change guard.
            let pw = created_bob.temporary_password.clone();
            let LoginOutcome::Success { user, token } = db
                .write(move |tx| login(tx, "bob", &pw, &Client::web(None), 300))
                .await
                .unwrap()
            else {
                panic!("expected login success with temporary password");
            };
            assert!(user.must_change_password);
            assert!(matches!(
                db.read(move |tx| authenticate(tx, &token, 301)).await,
                Err(Error::PasswordChangeRequired)
            ));

            // Audit event exists without the temporary password.
            let events = db.read(|tx| tx.audit_events(20)).await.unwrap();
            let created_ev = events
                .iter()
                .find(|e| {
                    e.event.action == "user.created"
                        && e.event.target_id == Some(created_bob.user.id.0)
                })
                .expect("user.created audit event");
            assert_eq!(created_ev.event.ip.as_deref(), Some("198.51.100.2"));
            assert!(!created_ev.event.detail.contains(&created_bob.temporary_password));
            assert!(created_ev.event.detail.contains("\"username\":\"bob\""));
        });
    }

    #[test]
    fn list_users_filters_and_paginates_with_opaque_cursor() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = make_user(&db, "alice", true).await;
            let a = alice.clone();
            db.write(move |tx| {
                let c1 = create_user_as_admin(tx, &a, "bob", "Bob Smith", false, &Client::web(None), 10)?;
                create_user_as_admin(tx, &a, "carol", "Carol Smith", false, &Client::web(None), 11)?;
                create_user_as_admin(tx, &a, "dave", "Dave Jones", false, &Client::web(None), 12)?;
                tx.set_deactivated(c1.user.id, Some(50))?;
                Ok(())
            })
            .await
            .unwrap();

            // Search + status together.
            let a1 = alice.clone();
            let filtered = db
                .read(move |tx| list_users(tx, &a1, Some("smith"), Some("active"), None, None))
                .await
                .unwrap();
            let names: Vec<_> = filtered.users.iter().map(|u| u.username.as_str()).collect();
            assert_eq!(names, ["carol"]);
            assert!(filtered.next_cursor.is_none());

            // Cursor pagination across pages with no gaps or repeats.
            let a2 = alice.clone();
            let p1 = db
                .read(move |tx| list_users(tx, &a2, None, None, None, Some(2)))
                .await
                .unwrap();
            let cursor = p1.next_cursor.clone().expect("next cursor");
            assert_ne!(cursor, "bob", "cursor must be opaque");
            assert_eq!(
                p1.users.iter().map(|u| u.username.as_str()).collect::<Vec<_>>(),
                ["alice", "bob"]
            );

            let a3 = alice.clone();
            let c1 = cursor.clone();
            let p2 = db
                .read(move |tx| list_users(tx, &a3, None, None, Some(&c1), Some(2)))
                .await
                .unwrap();
            assert!(p2.next_cursor.is_none());
            assert_eq!(
                p2.users.iter().map(|u| u.username.as_str()).collect::<Vec<_>>(),
                ["carol", "dave"]
            );

            // Invalid cursor and invalid status are rejected.
            let a4 = alice.clone();
            assert!(matches!(
                db.read(move |tx| list_users(tx, &a4, None, None, Some("bad"), None))
                    .await,
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                db.read(move |tx| list_users(tx, &alice, None, Some("bogus"), None, None))
                    .await,
                Err(Error::Invalid(_))
            ));
        });
    }

    #[test]
    fn user_detail_returns_profile_spaces_with_role_and_groups() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = make_user(&db, "alice", true).await;
            let bob = make_user(&db, "bob", false).await;
            let a1 = alice.clone();
            db.write(move |tx| {
                let eng = create_space(tx, &a1, "eng", "Engineering", &Client::web(None), 10)?;
                create_space(tx, &a1, "ops", "Operations", &Client::web(None), 11)?;
                tx.set_user_role(eng.space.id, bob.id, Role::Editor)?;
                Ok(())
            })
            .await
            .unwrap();

            let a2 = alice.clone();
            let detail = db
                .read(move |tx| user_detail(tx, &a2, "bob"))
                .await
                .unwrap();
            assert_eq!(detail.user.username, "bob");
            assert_eq!(detail.spaces.len(), 1);
            assert_eq!((detail.spaces[0].space.key.as_str(), detail.spaces[0].role), ("eng", Role::Editor));
            assert!(detail.groups.is_empty());

            assert!(matches!(
                db.read(move |tx| user_detail(tx, &alice, "nobody")).await,
                Err(Error::NotFound)
            ));
        });
    }
}
