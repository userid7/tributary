//! Site admin user management: list, create with temporary password, detail,
//! password reset, deactivation, reactivation and site admin flag
//! (SPEC sections 6, 8 and 13). Sync and I/O free: the caller passes `now`.

use serde_json::json;

use crate::domain::auth::{self, Client};
use crate::domain::{Error, Result, UserId};
use crate::store::{
    NewAuditEvent, NewUser, Person, SpaceView, Tx, User, UserGroup, UserQuery, UserStatusFilter,
    UserSummary,
};

pub const DISPLAY_NAME_MAX_CHARS: usize = 80;
pub const DEFAULT_PAGE_SIZE: u32 = 50;
pub const MAX_PAGE_SIZE: u32 = 100;
pub const PEOPLE_DEFAULT_LIMIT: u32 = 10;
pub const PEOPLE_MAX_LIMIT: u32 = 25;

const CURSOR_PREFIX: &str = "u1_";
const TEMP_PASSWORD_ALPHABET: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";

/// Every active user. A team has a few hundred at most.
fn active_users(tx: &mut dyn Tx) -> Result<Vec<UserSummary>> {
    tx.list_users(&UserQuery {
        search: None,
        status: UserStatusFilter::Active,
        after_username: None,
        limit: u32::MAX,
    })
}

pub fn active_user_count(tx: &mut dyn Tx) -> Result<usize> {
    Ok(active_users(tx)?.len())
}

pub fn oldest_site_admin(tx: &mut dyn Tx) -> Result<Option<User>> {
    let admins = active_users(tx)?.into_iter().filter(|u| u.is_site_admin);
    match admins.min_by_key(|u| (u.created_at, u.id.0)) {
        Some(u) => tx.user(u.id),
        None => Ok(None),
    }
}

/// The person a request without sign-in acts as (SPEC section 13): the oldest active site admin.
/// A temporary password never blocks them, since nothing asks for a password.
pub fn owner(tx: &mut dyn Tx) -> Result<User> {
    let mut user = oldest_site_admin(tx)?.ok_or(Error::Unauthenticated)?;
    user.must_change_password = false;
    Ok(user)
}

/// On an instance with no users at all, makes `owner`, with a password nobody knows.
pub fn create_owner_if_empty(tx: &mut dyn Tx, now: i64) -> Result<()> {
    let anyone = tx.list_users(&UserQuery {
        search: None,
        status: UserStatusFilter::All,
        after_username: None,
        limit: 1,
    })?;
    if anyone.is_empty() {
        auth::create_user(tx, "owner", "Owner", &auth::new_token()?, true, now)?;
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserPage {
    pub users: Vec<UserSummary>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedUser {
    pub user: UserSummary,
    pub temporary_password: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetPassword {
    pub user: UserSummary,
    pub temporary_password: String,
}

#[derive(Debug, Clone, Copy)]
pub enum Actor<'a> {
    User(&'a User),
    Cli,
}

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

pub(crate) fn generate_temp_password() -> Result<String> {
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

/// Any signed-in user (the session guard is the check). Active users whose username or display
/// name contains `query`, for the people picker. A blank query lists the first few.
pub fn search_people(
    tx: &mut dyn Tx,
    query: Option<&str>,
    limit: Option<u32>,
) -> Result<Vec<Person>> {
    let limit = limit
        .unwrap_or(PEOPLE_DEFAULT_LIMIT)
        .clamp(1, PEOPLE_MAX_LIMIT);
    tx.search_people(query, limit)
}

/// Site admins only. Lists users ordered by username with optional search, status filter and cursor.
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
pub fn create_user_as_admin(
    tx: &mut dyn Tx,
    actor: &User,
    username: &str,
    display_name: &str,
    is_site_admin: bool,
    client: &Client,
    now: i64,
) -> Result<CreatedUser> {
    let temporary_password = generate_temp_password()?;
    let user = insert_user(
        tx,
        actor,
        username,
        display_name,
        is_site_admin,
        &temporary_password,
        client,
        now,
    )?;
    Ok(CreatedUser {
        user,
        temporary_password,
    })
}

/// The checks and the row behind both ways of creating a user (a temporary password, or a
/// sign-in link with a password nobody knows). The new user must change the password at first use.
#[allow(clippy::too_many_arguments)]
pub(crate) fn insert_user(
    tx: &mut dyn Tx,
    actor: &User,
    username: &str,
    display_name: &str,
    is_site_admin: bool,
    password: &str,
    client: &Client,
    now: i64,
) -> Result<UserSummary> {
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

    let password_hash = auth::hash_password(password)?;
    let id = tx.create_user(&NewUser {
        username: username.into(),
        display_name: name.into(),
        password_hash,
        is_site_admin,
        must_change_password: true,
        created_at: now,
    })?;

    tx.audit(&NewAuditEvent {
        space_id: None,
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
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

    tx.user_summary_by_name(username)?.ok_or(Error::NotFound)
}

/// Site admins only. Returns profile fields plus the spaces (with role) and groups the user belongs to.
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

pub(crate) fn check_actor(
    actor: Actor<'_>,
    client: &Client,
) -> Result<(Option<UserId>, String, Option<String>)> {
    match actor {
        Actor::User(u) => {
            if !u.is_site_admin || u.deactivated_at.is_some() {
                return Err(Error::Forbidden);
            }
            Ok((Some(u.id), client.label(), client.ip.clone()))
        }
        Actor::Cli => {
            if client.web {
                return Err(Error::Forbidden);
            }
            Ok((None, "cli".into(), None))
        }
    }
}

pub(crate) fn audit_user_action(
    tx: &mut dyn Tx,
    actor_info: (Option<UserId>, String, Option<String>),
    target_id: UserId,
    action: &str,
    detail: serde_json::Value,
    now: i64,
) -> Result<()> {
    tx.audit(&NewAuditEvent {
        space_id: None,
        at: now,
        actor_id: actor_info.0,
        actor_via: Some(actor_info.1),
        actor_client: None,
        action: action.into(),
        target_type: Some("user".into()),
        target_id: Some(target_id.0),
        detail: detail.to_string(),
        ip: actor_info.2,
    })
}

/// Site admins or CLI. Generates a new one-time temporary password, sets `must_change_password`,
/// clears login lockout, ends all sessions for the user, and audits `user.password_reset`.
pub fn reset_password(
    tx: &mut dyn Tx,
    actor: Actor<'_>,
    username: &str,
    client: &Client,
    now: i64,
) -> Result<ResetPassword> {
    let actor_info = check_actor(actor, client)?;
    let target = tx.user_by_name(username)?.ok_or(Error::NotFound)?;
    let temporary_password = generate_temp_password()?;
    let password_hash = auth::hash_password(&temporary_password)?;
    tx.set_password(target.id, &password_hash, true)?;
    tx.set_login_state(target.id, 0, None)?;
    let sessions_ended = tx.delete_sessions(target.id)?;
    audit_user_action(
        tx,
        actor_info,
        target.id,
        "user.password_reset",
        json!({
            "username": target.username,
            "before": { "must_change_password": target.must_change_password },
            "after": { "must_change_password": true },
            "sessions_ended": sessions_ended,
        }),
        now,
    )?;
    let user = tx.user_summary_by_name(username)?.ok_or(Error::NotFound)?;
    Ok(ResetPassword {
        user,
        temporary_password,
    })
}

/// Site admins or CLI. Deactivates the user, ends all their sessions in the same transaction,
/// and audits `user.deactivated`. Refuses self-deactivation and leaving zero active site admins.
pub fn deactivate(
    tx: &mut dyn Tx,
    actor: Actor<'_>,
    username: &str,
    client: &Client,
    now: i64,
) -> Result<UserSummary> {
    let actor_info = check_actor(actor, client)?;
    let target = tx.user_by_name(username)?.ok_or(Error::NotFound)?;
    if let Actor::User(u) = actor
        && u.id == target.id
    {
        return Err(Error::Invalid("You cannot deactivate your own account."));
    }
    if target.deactivated_at.is_some() {
        return tx.user_summary_by_name(username)?.ok_or(Error::NotFound);
    }
    if target.is_site_admin && tx.active_site_admin_count()? <= 1 {
        return Err(Error::Invalid(
            "The site needs at least one active site admin.",
        ));
    }
    tx.set_deactivated(target.id, Some(now))?;
    let sessions_ended = tx.delete_sessions(target.id)?;
    audit_user_action(
        tx,
        actor_info,
        target.id,
        "user.deactivated",
        json!({
            "username": target.username,
            "before": { "status": "active", "deactivated_at": serde_json::Value::Null },
            "after": { "status": "deactivated", "deactivated_at": now },
            "sessions_ended": sessions_ended,
        }),
        now,
    )?;
    tx.user_summary_by_name(username)?.ok_or(Error::NotFound)
}

/// Site admins or CLI. Clears deactivation so the same account regains access, and audits `user.reactivated`.
pub fn reactivate(
    tx: &mut dyn Tx,
    actor: Actor<'_>,
    username: &str,
    client: &Client,
    now: i64,
) -> Result<UserSummary> {
    let actor_info = check_actor(actor, client)?;
    let target = tx.user_by_name(username)?.ok_or(Error::NotFound)?;
    let Some(prev_deactivated_at) = target.deactivated_at else {
        return tx.user_summary_by_name(username)?.ok_or(Error::NotFound);
    };
    tx.set_deactivated(target.id, None)?;
    audit_user_action(
        tx,
        actor_info,
        target.id,
        "user.reactivated",
        json!({
            "username": target.username,
            "before": { "status": "deactivated", "deactivated_at": prev_deactivated_at },
            "after": { "status": "active", "deactivated_at": serde_json::Value::Null },
        }),
        now,
    )?;
    tx.user_summary_by_name(username)?.ok_or(Error::NotFound)
}

/// Site admins or CLI. Grants or revokes the site admin flag, and audits `user.site_admin_granted`
/// or `user.site_admin_revoked`. Refuses self-revocation and leaving zero active site admins.
pub fn set_site_admin(
    tx: &mut dyn Tx,
    actor: Actor<'_>,
    username: &str,
    site_admin: bool,
    client: &Client,
    now: i64,
) -> Result<UserSummary> {
    let actor_info = check_actor(actor, client)?;
    let target = tx.user_by_name(username)?.ok_or(Error::NotFound)?;
    if !site_admin
        && let Actor::User(u) = actor
        && u.id == target.id
    {
        return Err(Error::Invalid(
            "You cannot remove your own site admin access.",
        ));
    }
    if target.is_site_admin == site_admin {
        return tx.user_summary_by_name(username)?.ok_or(Error::NotFound);
    }
    if !site_admin
        && target.is_site_admin
        && target.deactivated_at.is_none()
        && tx.active_site_admin_count()? <= 1
    {
        return Err(Error::Invalid(
            "The site needs at least one active site admin.",
        ));
    }
    tx.set_site_admin(target.id, site_admin)?;
    let action = if site_admin {
        "user.site_admin_granted"
    } else {
        "user.site_admin_revoked"
    };
    audit_user_action(
        tx,
        actor_info,
        target.id,
        action,
        json!({
            "username": target.username,
            "before": { "is_site_admin": target.is_site_admin },
            "after": { "is_site_admin": site_admin },
        }),
        now,
    )?;
    tx.user_summary_by_name(username)?.ok_or(Error::NotFound)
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
            assert!(
                !created_ev
                    .event
                    .detail
                    .contains(&created_bob.temporary_password)
            );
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
                let c1 = create_user_as_admin(
                    tx,
                    &a,
                    "bob",
                    "Bob Smith",
                    false,
                    &Client::web(None),
                    10,
                )?;
                create_user_as_admin(
                    tx,
                    &a,
                    "carol",
                    "Carol Smith",
                    false,
                    &Client::web(None),
                    11,
                )?;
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
                p1.users
                    .iter()
                    .map(|u| u.username.as_str())
                    .collect::<Vec<_>>(),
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
                p2.users
                    .iter()
                    .map(|u| u.username.as_str())
                    .collect::<Vec<_>>(),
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
            assert_eq!(
                (detail.spaces[0].space.key.as_str(), detail.spaces[0].role),
                ("eng", Role::Editor)
            );
            assert!(detail.groups.is_empty());

            assert!(matches!(
                db.read(move |tx| user_detail(tx, &alice, "nobody")).await,
                Err(Error::NotFound)
            ));
        });
    }

    #[test]
    fn non_admins_cannot_run_user_actions() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let _alice = make_user(&db, "alice", true).await;
            let bob = make_user(&db, "bob", false).await;

            for res in [
                db.write({
                    let b = bob.clone();
                    move |tx| {
                        reset_password(tx, Actor::User(&b), "alice", &Client::web(None), 10)
                            .map(|_| ())
                    }
                })
                .await,
                db.write({
                    let b = bob.clone();
                    move |tx| {
                        deactivate(tx, Actor::User(&b), "alice", &Client::web(None), 10).map(|_| ())
                    }
                })
                .await,
                db.write({
                    let b = bob.clone();
                    move |tx| {
                        reactivate(tx, Actor::User(&b), "alice", &Client::web(None), 10).map(|_| ())
                    }
                })
                .await,
                db.write({
                    let b = bob.clone();
                    move |tx| {
                        set_site_admin(tx, Actor::User(&b), "alice", false, &Client::web(None), 10)
                            .map(|_| ())
                    }
                })
                .await,
            ] {
                assert!(matches!(res, Err(Error::Forbidden)));
            }
        });
    }

    #[test]
    fn reset_password_returns_temp_once_ends_sessions_and_audits_before_after() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = make_user(&db, "alice", true).await;
            let _bob = make_user(&db, "bob", false).await;

            let LoginOutcome::Success { token, .. } = db
                .write(|tx| login(tx, "bob", PW, &Client::web(None), 10))
                .await
                .unwrap()
            else {
                panic!("bob login");
            };

            let reset = db
                .write(move |tx| {
                    reset_password(
                        tx,
                        Actor::User(&alice),
                        "bob",
                        &Client::web(Some("198.51.100.3".into())),
                        20,
                    )
                })
                .await
                .unwrap();
            assert!(reset.temporary_password.chars().count() >= 12);
            assert!(reset.user.must_change_password);

            // Existing session ended and old password stopped working.
            let t = token.clone();
            assert!(matches!(
                db.read(move |tx| authenticate(tx, &t, 21)).await,
                Err(Error::Unauthenticated)
            ));
            assert!(matches!(
                db.write(|tx| login(tx, "bob", PW, &Client::web(None), 22))
                    .await
                    .unwrap(),
                LoginOutcome::BadCredentials
            ));

            // New temporary password works and forces a password change.
            let temp = reset.temporary_password.clone();
            let LoginOutcome::Success {
                user,
                token: new_tok,
            } = db
                .write(move |tx| login(tx, "bob", &temp, &Client::web(None), 23))
                .await
                .unwrap()
            else {
                panic!("login with reset password");
            };
            assert!(user.must_change_password);
            assert!(matches!(
                db.read(move |tx| authenticate(tx, &new_tok, 24)).await,
                Err(Error::PasswordChangeRequired)
            ));

            // Audit carries before/after and never the temporary password.
            let events = db.read(|tx| tx.audit_events(10)).await.unwrap();
            let ev = events
                .iter()
                .find(|e| e.event.action == "user.password_reset")
                .expect("user.password_reset event");
            assert_eq!(ev.event.ip.as_deref(), Some("198.51.100.3"));
            assert!(!ev.event.detail.contains(&reset.temporary_password));
            let detail: serde_json::Value = serde_json::from_str(&ev.event.detail).unwrap();
            assert_eq!(detail["before"]["must_change_password"], false);
            assert_eq!(detail["after"]["must_change_password"], true);
            assert_eq!(detail["sessions_ended"], 1);
        });
    }

    #[test]
    fn deactivate_and_reactivate_preserve_account_history_and_display_name() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = make_user(&db, "alice", true).await;
            let bob = db
                .write(|tx| {
                    let id = create_user(tx, "bob", "Bob Author", PW, false, 1)?;
                    Ok(tx.user(id)?.unwrap())
                })
                .await
                .unwrap();

            let bob_id = bob.id;
            let page_id = db
                .write(move |tx| {
                    let eng =
                        create_space(tx, &alice, "eng", "Engineering", &Client::web(None), 5)?;
                    tx.set_user_role(eng.space.id, bob_id, Role::Editor)?;
                    let saved = tx.save_page(&crate::store::PageWrite {
                        id: None,
                        space_id: eng.space.id,
                        parent_id: None,
                        position: 0,
                        slug: "notes".into(),
                        title: "Notes".into(),
                        body: "Written by Bob".into(),
                        base_version: None,
                        actor_id: bob_id,
                        via: None,
                        summary: "initial".into(),
                        now: 6,
                    })?;
                    Ok(saved.id)
                })
                .await
                .unwrap();

            let LoginOutcome::Success { token, .. } = db
                .write(|tx| login(tx, "bob", PW, &Client::web(None), 10))
                .await
                .unwrap()
            else {
                panic!("bob login");
            };

            let alice = db
                .read(|tx| tx.user_by_name("alice"))
                .await
                .unwrap()
                .unwrap();
            let deactivated = db
                .write({
                    let a = alice.clone();
                    move |tx| deactivate(tx, Actor::User(&a), "bob", &Client::web(None), 30)
                })
                .await
                .unwrap();
            assert_eq!(deactivated.deactivated_at, Some(30));

            // Session ended and login blocked with Deactivated.
            let t = token.clone();
            assert!(matches!(
                db.read(move |tx| authenticate(tx, &t, 31)).await,
                Err(Error::Unauthenticated)
            ));
            assert!(matches!(
                db.write(|tx| login(tx, "bob", PW, &Client::web(None), 32))
                    .await
                    .unwrap(),
                LoginOutcome::Deactivated
            ));

            // Name stays readable on pages and audit events after deactivation.
            let (page, author, detail, events) = db
                .read({
                    let a = alice.clone();
                    move |tx| {
                        let page = tx.page(page_id)?.unwrap();
                        let author = tx.user(page.created_by)?.unwrap();
                        let detail = user_detail(tx, &a, "bob")?;
                        let events = tx.audit_events(20)?;
                        Ok((page, author, detail, events))
                    }
                })
                .await
                .unwrap();
            assert_eq!(page.created_by, bob_id);
            assert_eq!(author.display_name, "Bob Author");
            assert_eq!(detail.user.display_name, "Bob Author");
            assert_eq!(detail.spaces.len(), 1);
            assert!(
                events
                    .iter()
                    .any(|e| e.event.action == "auth.login" && e.event.actor_id == Some(bob_id))
            );
            let deact_ev = events
                .iter()
                .find(|e| e.event.action == "user.deactivated")
                .expect("user.deactivated event");
            let deact_detail: serde_json::Value =
                serde_json::from_str(&deact_ev.event.detail).unwrap();
            assert_eq!(deact_detail["before"]["status"], "active");
            assert_eq!(deact_detail["after"]["status"], "deactivated");
            assert_eq!(deact_detail["after"]["deactivated_at"], 30);

            // Reactivating restores access with the same account.
            let reactivated = db
                .write(move |tx| reactivate(tx, Actor::User(&alice), "bob", &Client::web(None), 40))
                .await
                .unwrap();
            assert_eq!(reactivated.deactivated_at, None);
            assert_eq!(reactivated.id, bob_id);
            assert!(matches!(
                db.write(|tx| login(tx, "bob", PW, &Client::web(None), 41))
                    .await
                    .unwrap(),
                LoginOutcome::Success { .. }
            ));
            let events = db.read(|tx| tx.audit_events(5)).await.unwrap();
            let react_ev = events
                .iter()
                .find(|e| e.event.action == "user.reactivated")
                .expect("user.reactivated event");
            let react_detail: serde_json::Value =
                serde_json::from_str(&react_ev.event.detail).unwrap();
            assert_eq!(react_detail["before"]["status"], "deactivated");
            assert_eq!(react_detail["before"]["deactivated_at"], 30);
            assert_eq!(react_detail["after"]["status"], "active");
        });
    }

    #[test]
    fn site_admin_flag_guards_against_self_and_last_active_admin() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = make_user(&db, "alice", true).await;
            let _bob = make_user(&db, "bob", false).await;

            // Cannot demote or deactivate yourself even when another admin exists.
            let a1 = alice.clone();
            db.write(move |tx| {
                set_site_admin(tx, Actor::User(&a1), "bob", true, &Client::web(None), 10)
            })
            .await
            .unwrap();

            let self_revoke = db
                .write({
                    let a = alice.clone();
                    move |tx| {
                        set_site_admin(tx, Actor::User(&a), "alice", false, &Client::web(None), 11)
                    }
                })
                .await
                .unwrap_err();
            assert!(matches!(
                self_revoke,
                Error::Invalid("You cannot remove your own site admin access.")
            ));

            let self_deact = db
                .write({
                    let a = alice.clone();
                    move |tx| deactivate(tx, Actor::User(&a), "alice", &Client::web(None), 12)
                })
                .await
                .unwrap_err();
            assert!(matches!(
                self_deact,
                Error::Invalid("You cannot deactivate your own account.")
            ));

            // Demoting bob succeeds and audits before/after.
            db.write({
                let a = alice.clone();
                move |tx| set_site_admin(tx, Actor::User(&a), "bob", false, &Client::web(None), 13)
            })
            .await
            .unwrap();

            let events = db.read(|tx| tx.audit_events(10)).await.unwrap();
            let grant = events
                .iter()
                .find(|e| e.event.action == "user.site_admin_granted")
                .unwrap();
            let g_detail: serde_json::Value = serde_json::from_str(&grant.event.detail).unwrap();
            assert_eq!(g_detail["before"]["is_site_admin"], false);
            assert_eq!(g_detail["after"]["is_site_admin"], true);
            let revoke = events
                .iter()
                .find(|e| e.event.action == "user.site_admin_revoked")
                .unwrap();
            let r_detail: serde_json::Value = serde_json::from_str(&revoke.event.detail).unwrap();
            assert_eq!(r_detail["before"]["is_site_admin"], true);
            assert_eq!(r_detail["after"]["is_site_admin"], false);

            // Last active site admin cannot be deactivated or demoted via CLI either.
            let last_deact = db
                .write(|tx| deactivate(tx, Actor::Cli, "alice", &Client::default(), 20))
                .await
                .unwrap_err();
            assert!(matches!(
                last_deact,
                Error::Invalid("The site needs at least one active site admin.")
            ));
            let last_revoke = db
                .write(|tx| set_site_admin(tx, Actor::Cli, "alice", false, &Client::default(), 21))
                .await
                .unwrap_err();
            assert!(matches!(
                last_revoke,
                Error::Invalid("The site needs at least one active site admin.")
            ));
        });
    }
}
