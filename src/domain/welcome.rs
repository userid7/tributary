//! One-time sign-in links (SPEC section 13, Sign-in links): a site admin gives someone a link to choose
//! their own password, so nobody reads a temporary password aloud. Only the sha256 of the token is
//! stored. Sync and I/O free: the caller passes `now`.

use serde_json::json;

use crate::domain::auth::{self, Client, SESSION_SECS, new_token, token_hash};
use crate::domain::users::{self, Actor, audit_user_action};
use crate::domain::{Error, Result, UserId};
use crate::store::{Session, Tx, User, UserSummary};

/// A link works once and for seven days.
pub const LINK_SECS: i64 = 7 * 24 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInLink {
    /// Shown once; the store only has its hash.
    pub token: String,
    pub expires_at: i64,
}

/// The address to hand over: `<TRIB_BASE_URL>/welcome/<token>`.
pub fn link_url(base_url: &str, token: &str) -> String {
    format!("{}/welcome/{token}", base_url.trim_end_matches('/'))
}

/// A new link for `target`; the user's older unused links stop working.
fn issue(tx: &mut dyn Tx, target: UserId, now: i64) -> Result<SignInLink> {
    let token = new_token()?;
    let expires_at = now + LINK_SECS;
    tx.replace_welcome_link(target, &token_hash(&token), now, expires_at)?;
    Ok(SignInLink { token, expires_at })
}

fn audit_made(
    tx: &mut dyn Tx,
    info: (Option<UserId>, String, Option<String>),
    target: &UserSummary,
    link: &SignInLink,
    now: i64,
) -> Result<()> {
    // The detail names the user and the end time, never the token.
    let detail = json!({ "username": target.username, "expires_at": link.expires_at });
    audit_user_action(tx, info, target.id, "user.signin_link_created", detail, now)
}

/// Site admins or CLI. Makes a sign-in link for an existing, active user (a forgotten password) and
/// ends their older links. The current password keeps working until the link is used.
pub fn make_link(
    tx: &mut dyn Tx,
    actor: Actor<'_>,
    username: &str,
    client: &Client,
    now: i64,
) -> Result<(UserSummary, SignInLink)> {
    let info = users::check_actor(actor, client)?;
    let target = tx.user_by_name(username)?.ok_or(Error::NotFound)?;
    if target.deactivated_at.is_some() {
        return Err(Error::Invalid(
            "Turn this account back on before making a sign-in link.",
        ));
    }
    let link = issue(tx, target.id, now)?;
    let user = tx.user_summary_by_name(username)?.ok_or(Error::NotFound)?;
    audit_made(tx, info, &user, &link, now)?;
    Ok((user, link))
}

/// Site admins only. Creates a user whose first password is chosen through a sign-in link. Until then
/// the account has a random password nobody knows and `must_change_password` set.
pub fn create_user_with_link(
    tx: &mut dyn Tx,
    actor: &User,
    username: &str,
    display_name: &str,
    is_site_admin: bool,
    client: &Client,
    now: i64,
) -> Result<(UserSummary, SignInLink)> {
    let unknown_password = users::generate_temp_password()?;
    let user = users::insert_user(
        tx,
        actor,
        username,
        display_name,
        is_site_admin,
        &unknown_password,
        client,
        now,
    )?;
    let link = issue(tx, user.id, now)?;
    let info = users::check_actor(Actor::User(actor), client)?;
    audit_made(tx, info, &user, &link, now)?;
    Ok((user, link))
}

/// The link and its user, when the link is unused, not expired, and the user is active.
fn live(tx: &mut dyn Tx, token: &str, now: i64) -> Result<Option<(i64, User)>> {
    let Some(link) = tx.welcome_link(&token_hash(token))? else {
        return Ok(None);
    };
    if link.used_at.is_some() || link.expires_at <= now {
        return Ok(None);
    }
    let user = tx
        .user(link.user_id)?
        .filter(|u| u.deactivated_at.is_none());
    Ok(user.map(|u| (link.id, u)))
}

/// The display name and username to welcome, or `None` for any link that cannot be used. The caller
/// must not say which of unknown, used, expired or deactivated it was.
pub fn peek(tx: &mut dyn Tx, token: &str, now: i64) -> Result<Option<(String, String)>> {
    Ok(live(tx, token, now)?.map(|(_, u)| (u.display_name, u.username)))
}

#[derive(Debug)]
pub struct Welcomed {
    pub user: User,
    /// The new session's cookie value. Only its hash is stored.
    pub session: String,
}

/// Sets the person's chosen password, uses the link up, ends their other sessions and signs them in.
/// `None` for a link that cannot be used. A password that breaks the rules is `Invalid` and the link
/// stays usable, because the whole write rolls back.
pub fn use_link(
    tx: &mut dyn Tx,
    token: &str,
    new_password: &str,
    client: &Client,
    now: i64,
) -> Result<Option<Welcomed>> {
    let Some((link_id, user)) = live(tx, token, now)? else {
        return Ok(None);
    };
    let password_hash = auth::hash_password(new_password)?;
    if !tx.use_welcome_link(link_id, now)? {
        return Ok(None);
    }
    tx.set_password(user.id, &password_hash, false)?;
    tx.set_login_state(user.id, 0, None)?;
    let ended = tx.delete_sessions(user.id)?;
    let session = new_token()?;
    tx.create_session(&Session {
        id_hash: token_hash(&session),
        user_id: user.id,
        created_at: now,
        expires_at: now + SESSION_SECS,
    })?;
    let info = || (Some(user.id), client.label(), client.ip.clone());
    let detail = json!({ "username": user.username, "sessions_ended": ended });
    audit_user_action(tx, info(), user.id, "user.signin_link_used", detail, now)?;
    // Last sign-in on the Users list reads `auth.login`, and this is a sign-in.
    audit_user_action(tx, info(), user.id, "auth.login", json!({}), now)?;
    let user = tx.user(user.id)?.ok_or(Error::NotFound)?;
    Ok(Some(Welcomed { user, session }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::auth::{LoginOutcome, authenticate, create_user, login};
    use crate::store::block_on;
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";
    const NEW_PW: &str = "a brand new passphrase";

    async fn admin_and_bob(db: &Db) -> User {
        db.write(|tx| {
            let a = create_user(tx, "alice", "Alice", PW, true, 1)?;
            create_user(tx, "bob", "Bob Builder", PW, false, 1)?;
            Ok(tx.user(a)?.unwrap())
        })
        .await
        .unwrap()
    }

    fn cli() -> Client {
        Client::default()
    }

    #[test]
    fn a_link_works_once_sets_the_password_and_signs_the_person_in() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = admin_and_bob(&db).await;
            let a = alice.clone();
            let (user, link) = db
                .write(move |tx| {
                    create_user_with_link(
                        tx,
                        &a,
                        "dana",
                        "Dana Whitfield",
                        false,
                        &Client::web(None),
                        100,
                    )
                })
                .await
                .unwrap();
            assert!(user.must_change_password);
            assert_eq!(link.expires_at, 100 + LINK_SECS);
            assert_eq!(link.token.len(), 64);
            assert!(
                link_url("https://wiki.example.com/", &link.token)
                    .ends_with(&format!("/welcome/{}", link.token))
            );
            assert!(
                link_url("https://wiki.example.com/", "t")
                    .starts_with("https://wiki.example.com/welcome/")
            );

            // Peeking changes nothing and names the person.
            let t = link.token.clone();
            let who = db.read(move |tx| peek(tx, &t, 200)).await.unwrap();
            assert_eq!(who.as_ref().map(|w| w.0.as_str()), Some("Dana Whitfield"));
            assert_eq!(who.as_ref().map(|w| w.1.as_str()), Some("dana"));

            // A password that breaks the rule leaves the link usable.
            let t = link.token.clone();
            let short = db
                .write(move |tx| use_link(tx, &t, "short", &Client::web(None), 300))
                .await;
            assert!(matches!(short, Err(Error::Invalid(_))));

            let t = link.token.clone();
            let w = db
                .write(move |tx| {
                    use_link(
                        tx,
                        &t,
                        NEW_PW,
                        &Client::web(Some("203.0.113.5".into())),
                        400,
                    )
                })
                .await
                .unwrap()
                .expect("first use works");
            assert!(!w.user.must_change_password);
            assert_eq!(w.user.username, "dana");

            // The session works, the new password logs in, the throwaway one is gone.
            let s = w.session.clone();
            let me = db.read(move |tx| authenticate(tx, &s, 401)).await.unwrap();
            assert_eq!(me.username, "dana");
            let ok = db
                .write(move |tx| login(tx, "dana", NEW_PW, &Client::web(None), 500))
                .await
                .unwrap();
            assert!(matches!(ok, LoginOutcome::Success { .. }));

            // Second use, and the peek, now say nothing useful.
            let t = link.token.clone();
            let again = db
                .write(move |tx| use_link(tx, &t, NEW_PW, &Client::web(None), 600))
                .await
                .unwrap();
            assert!(again.is_none());
            let t = link.token.clone();
            assert!(
                db.read(move |tx| peek(tx, &t, 600))
                    .await
                    .unwrap()
                    .is_none()
            );

            // The audit log has both events, with the person as actor and no token anywhere.
            let events = db.read(|tx| tx.audit_events(30)).await.unwrap();
            let used = events
                .iter()
                .find(|e| e.event.action == "user.signin_link_used")
                .expect("used event");
            assert_eq!(used.event.ip.as_deref(), Some("203.0.113.5"));
            assert_eq!(used.event.actor_id, Some(w.user.id));
            assert!(
                events
                    .iter()
                    .any(|e| e.event.action == "user.signin_link_created")
            );
            assert!(events.iter().all(|e| !e.event.detail.contains(&link.token)));
        });
    }

    #[test]
    fn expired_wrong_and_replaced_links_are_all_the_same_nothing() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            admin_and_bob(&db).await;
            let first = db
                .write(|tx| make_link(tx, Actor::Cli, "bob", &cli(), 100))
                .await
                .unwrap()
                .1;
            // Wrong token.
            assert!(db.read(|tx| peek(tx, "nope", 101)).await.unwrap().is_none());
            let w = db
                .write(|tx| use_link(tx, "nope", NEW_PW, &Client::web(None), 101))
                .await
                .unwrap();
            assert!(w.is_none());
            // The last second it is good, the next it is not.
            let t = first.token.clone();
            let last = first.expires_at - 1;
            assert!(
                db.read(move |tx| peek(tx, &t, last))
                    .await
                    .unwrap()
                    .is_some()
            );
            let t = first.token.clone();
            let end = first.expires_at;
            assert!(
                db.read(move |tx| peek(tx, &t, end))
                    .await
                    .unwrap()
                    .is_none()
            );
            let t = first.token.clone();
            let gone = db
                .write(move |tx| use_link(tx, &t, NEW_PW, &Client::web(None), end))
                .await
                .unwrap();
            assert!(gone.is_none());

            // A newer link ends the older one.
            let second = db
                .write(|tx| make_link(tx, Actor::Cli, "bob", &cli(), 200))
                .await
                .unwrap()
                .1;
            let t = first.token.clone();
            assert!(
                db.read(move |tx| peek(tx, &t, 201))
                    .await
                    .unwrap()
                    .is_none()
            );
            let t = second.token.clone();
            assert!(
                db.read(move |tx| peek(tx, &t, 201))
                    .await
                    .unwrap()
                    .is_some()
            );
            // Bob's old password still works until the link is used.
            let ok = db
                .write(|tx| login(tx, "bob", PW, &Client::web(None), 202))
                .await
                .unwrap();
            assert!(matches!(ok, LoginOutcome::Success { .. }));
        });
    }

    #[test]
    fn a_deactivated_person_cannot_use_or_get_a_link_and_only_admins_make_them() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = admin_and_bob(&db).await;
            let link = db
                .write(|tx| make_link(tx, Actor::Cli, "bob", &cli(), 100))
                .await
                .unwrap()
                .1;
            db.write(|tx| users::deactivate(tx, Actor::Cli, "bob", &cli(), 150))
                .await
                .unwrap();
            let t = link.token.clone();
            assert!(
                db.read(move |tx| peek(tx, &t, 160))
                    .await
                    .unwrap()
                    .is_none()
            );
            let t = link.token.clone();
            let w = db
                .write(move |tx| use_link(tx, &t, NEW_PW, &Client::web(None), 160))
                .await
                .unwrap();
            assert!(w.is_none());
            let refused = db
                .write(|tx| make_link(tx, Actor::Cli, "bob", &cli(), 170))
                .await;
            assert!(matches!(refused, Err(Error::Invalid(m)) if m.contains("back on")));
            let missing = db
                .write(|tx| make_link(tx, Actor::Cli, "nobody", &cli(), 170))
                .await;
            assert!(matches!(missing, Err(Error::NotFound)));

            // A member cannot make links, and the web is not the CLI.
            let bob = db
                .read(|tx| Ok(tx.user_by_name("bob")?.unwrap()))
                .await
                .unwrap();
            let b = bob.clone();
            let denied = db
                .write(move |tx| make_link(tx, Actor::User(&b), "alice", &Client::web(None), 180))
                .await;
            assert!(matches!(denied, Err(Error::Forbidden)));
            let denied = db
                .write(move |tx| {
                    create_user_with_link(tx, &bob, "eve", "Eve", false, &Client::web(None), 180)
                })
                .await;
            assert!(matches!(denied, Err(Error::Forbidden)));
            let web_cli = db
                .write(|tx| make_link(tx, Actor::Cli, "alice", &Client::web(None), 190))
                .await;
            assert!(matches!(web_cli, Err(Error::Forbidden)));
            let a = alice.clone();
            let by_admin = db
                .write(move |tx| make_link(tx, Actor::User(&a), "alice", &Client::web(None), 190))
                .await;
            assert!(by_admin.is_ok());
        });
    }
}
