//! Accounts, login, lockout and sessions (SPEC section 13, Auth and Audit log).
//! Sync and I/O free: the caller passes `now` and the client address.

use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::{Algorithm, Argon2, Params, Version};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::domain::{Error, Result, UserId};
use crate::store::{NewAuditEvent, NewUser, Session, Tx, User};

pub const MAX_FAILURES: i64 = 10;
pub const LOCK_SECS: i64 = 15 * 60;
pub const SESSION_SECS: i64 = 30 * 24 * 60 * 60;
pub const MIN_PASSWORD_CHARS: usize = 12;

/// Where a request came from. The default is the `trib` command line: no IP, shown as "Local".
#[derive(Debug, Clone, Default)]
pub struct Client {
    pub web: bool,
    pub ip: Option<String>,
}

impl Client {
    pub fn web(ip: Option<String>) -> Self {
        Self { web: true, ip }
    }
}

#[derive(Debug)]
pub enum LoginOutcome {
    /// `token` goes in the cookie. Only its hash is stored.
    Success {
        user: User,
        token: String,
    },
    /// Same for an unknown username and a wrong password.
    BadCredentials,
    Locked {
        until: i64,
    },
    Deactivated,
}

// Production uses argon2 0.6 defaults (19 MiB, t=2, p=1). Tests use the smallest
// legal cost so a suite of logins takes milliseconds, not seconds.
fn hasher() -> Argon2<'static> {
    #[cfg(test)]
    {
        let params = Params::new(8, 1, 1, None).expect("test params");
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
    }
    #[cfg(not(test))]
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::default())
}

pub fn hash_password(password: &str) -> Result<String> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(Error::Invalid("password too short"));
    }
    hasher()
        .hash_password(password.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| Error::Storage(e.to_string().into()))
}

fn verify(password: &str, phc: &str) -> bool {
    hasher().verify_password(password.as_bytes(), phc).is_ok()
}

/// Verified against when the username does not exist, so timing does not reveal it.
fn dummy_hash() -> &'static str {
    static HASH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HASH.get_or_init(|| hash_password("not a real password").expect("dummy hash"))
}

fn token_hash(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

fn new_token() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| Error::Storage(e.to_string().into()))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn event(
    now: i64,
    client: &Client,
    actor: Option<UserId>,
    action: &str,
    detail: serde_json::Value,
) -> NewAuditEvent {
    NewAuditEvent {
        at: now,
        actor_id: actor,
        actor_via: Some(if client.web { "web" } else { "cli" }.into()),
        action: action.into(),
        target_type: actor.map(|_| "user".into()),
        target_id: actor.map(|u| u.0),
        detail: detail.to_string(),
        ip: client.ip.clone(),
    }
}

fn valid_username(name: &str) -> bool {
    (2..=32).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The CLI path. The event has the command line as actor: no user, no IP.
pub fn create_user(
    tx: &mut dyn Tx,
    username: &str,
    display_name: &str,
    password: &str,
    is_site_admin: bool,
    now: i64,
) -> Result<UserId> {
    if !valid_username(username) {
        return Err(Error::Invalid(
            "username must be 2 to 32 lowercase letters, numbers or dashes",
        ));
    }
    let id = tx.create_user(&NewUser {
        username: username.into(),
        display_name: display_name.into(),
        password_hash: hash_password(password)?,
        is_site_admin,
        created_at: now,
    })?;
    let mut e = event(
        now,
        &Client::default(),
        None,
        "user.created",
        json!({ "username": username, "site_admin": is_site_admin }),
    );
    (e.target_type, e.target_id) = (Some("user".into()), Some(id.0));
    tx.audit(&e)?;
    Ok(id)
}

/// Failures are written here and the call still returns `Ok`, so they commit
/// ("failed logins are written in their own transaction"). Never logs the password.
pub fn login(
    tx: &mut dyn Tx,
    username: &str,
    password: &str,
    client: &Client,
    now: i64,
) -> Result<LoginOutcome> {
    let username = username.trim().to_lowercase();
    let fail = |tx: &mut dyn Tx, actor: Option<UserId>, reason: &str| {
        tx.audit(&event(
            now,
            client,
            actor,
            "auth.login_failed",
            json!({ "username": username, "reason": reason }),
        ))
    };

    let Some(user) = tx.user_by_name(&username)? else {
        verify(password, dummy_hash());
        fail(tx, None, "unknown_user")?;
        return Ok(LoginOutcome::BadCredentials);
    };

    if let Some(until) = user.locked_until.filter(|&t| t > now) {
        fail(tx, Some(user.id), "locked")?;
        return Ok(LoginOutcome::Locked { until });
    }

    if !verify(password, &user.password_hash) {
        let failures = user.failed_logins + 1;
        fail(tx, Some(user.id), "wrong_password")?;
        if failures >= MAX_FAILURES {
            let until = now + LOCK_SECS;
            tx.set_login_state(user.id, 0, Some(until))?;
            tx.audit(&event(
                now,
                client,
                Some(user.id),
                "auth.locked",
                json!({ "username": username, "until": until }),
            ))?;
            return Ok(LoginOutcome::Locked { until });
        }
        tx.set_login_state(user.id, failures, None)?;
        return Ok(LoginOutcome::BadCredentials);
    }

    // Only a correct password learns the account is deactivated, so a stranger
    // cannot probe which usernames exist.
    if user.deactivated_at.is_some() {
        fail(tx, Some(user.id), "deactivated")?;
        return Ok(LoginOutcome::Deactivated);
    }

    tx.set_login_state(user.id, 0, None)?;
    let token = new_token()?;
    tx.create_session(&Session {
        id_hash: token_hash(&token),
        user_id: user.id,
        created_at: now,
        expires_at: now + SESSION_SECS,
    })?;
    tx.audit(&event(now, client, Some(user.id), "auth.login", json!({})))?;
    Ok(LoginOutcome::Success { user, token })
}

/// The user behind a cookie token, or `Unauthenticated`.
pub fn authenticate(tx: &mut dyn Tx, token: &str, now: i64) -> Result<User> {
    let session = tx
        .session(&token_hash(token))?
        .filter(|s| s.expires_at > now)
        .ok_or(Error::Unauthenticated)?;
    tx.user(session.user_id)?
        .filter(|u| u.deactivated_at.is_none())
        .ok_or(Error::Unauthenticated)
}

/// Ends the session on the server. Unknown or expired tokens are a no-op.
pub fn logout(tx: &mut dyn Tx, token: &str, client: &Client, now: i64) -> Result<()> {
    let hash = token_hash(token);
    if let Some(session) = tx.session(&hash)? {
        tx.delete_session(&hash)?;
        tx.audit(&event(
            now,
            client,
            Some(session.user_id),
            "auth.logout",
            json!({}),
        ))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::AuditEvent;
    use crate::store::block_on;
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";
    const WEB: fn() -> Client = || Client::web(Some("203.0.113.9".into()));

    async fn db_with_alice() -> (Db, UserId) {
        let db = Db::open_in_memory().unwrap();
        let id = db
            .write(|tx| create_user(tx, "alice", "Alice", PW, true, 100))
            .await
            .unwrap();
        (db, id)
    }

    async fn try_login(db: &Db, user: &str, pw: &str, now: i64) -> LoginOutcome {
        let (user, pw) = (user.to_string(), pw.to_string());
        db.write(move |tx| login(tx, &user, &pw, &WEB(), now))
            .await
            .unwrap()
    }

    async fn events(db: &Db) -> Vec<AuditEvent> {
        db.read(|tx| tx.audit_events(100)).await.unwrap()
    }

    #[test]
    fn create_user_hashes_password_and_audits_the_cli_as_actor() {
        block_on(async {
            let (db, id) = db_with_alice().await;
            let user = db.read(move |tx| tx.user(id)).await.unwrap().unwrap();
            assert!(user.is_site_admin);
            assert!(user.password_hash.starts_with("$argon2id$"));
            assert!(!user.password_hash.contains(PW));

            let e = &events(&db).await[0].event;
            assert_eq!(e.action, "user.created");
            assert_eq!(
                (e.actor_id, e.actor_via.as_deref(), e.ip.as_deref()),
                (None, Some("cli"), None)
            );
            assert_eq!(e.target_id, Some(id.0));
            assert!(!e.detail.contains(PW));
        });
    }

    #[test]
    fn create_user_rejects_short_password_and_bad_username() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let short = db
                .write(|tx| create_user(tx, "bob", "Bob", "short", false, 1))
                .await;
            assert!(matches!(short, Err(Error::Invalid("password too short"))));
            let bad = db
                .write(|tx| create_user(tx, "Bob Smith", "Bob", PW, false, 1))
                .await;
            assert!(matches!(bad, Err(Error::Invalid(_))));
            assert!(events(&db).await.is_empty());
        });
    }

    #[test]
    fn login_succeeds_and_session_authenticates_until_it_expires() {
        block_on(async {
            let (db, id) = db_with_alice().await;
            let LoginOutcome::Success { user, token } = try_login(&db, "Alice", PW, 1000).await
            else {
                panic!("expected success");
            };
            assert_eq!(user.id, id);

            let t = token.clone();
            assert_eq!(
                db.read(move |tx| authenticate(tx, &t, 1001))
                    .await
                    .unwrap()
                    .id,
                id
            );
            let t = token.clone();
            let late = db
                .read(move |tx| authenticate(tx, &t, 1000 + SESSION_SECS))
                .await;
            assert!(matches!(late, Err(Error::Unauthenticated)));
            let bogus = db.read(|tx| authenticate(tx, "nope", 1001)).await;
            assert!(matches!(bogus, Err(Error::Unauthenticated)));

            // The token is not stored, only its hash.
            let stored = db
                .read(move |tx| tx.session(&token_hash(&token)))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(stored.expires_at, 1000 + SESSION_SECS);
        });
    }

    #[test]
    fn wrong_username_and_wrong_password_look_the_same() {
        block_on(async {
            let (db, _) = db_with_alice().await;
            assert!(matches!(
                try_login(&db, "nobody", PW, 1).await,
                LoginOutcome::BadCredentials
            ));
            assert!(matches!(
                try_login(&db, "alice", "wrong password!!", 1).await,
                LoginOutcome::BadCredentials
            ));
        });
    }

    #[test]
    fn ten_failures_lock_for_fifteen_minutes_then_clear() {
        block_on(async {
            let (db, id) = db_with_alice().await;
            for _ in 0..9 {
                assert!(matches!(
                    try_login(&db, "alice", "wrong password!!", 1000).await,
                    LoginOutcome::BadCredentials
                ));
            }
            let LoginOutcome::Locked { until } =
                try_login(&db, "alice", "wrong password!!", 1000).await
            else {
                panic!("10th failure must lock");
            };
            assert_eq!(until, 1000 + LOCK_SECS);

            // Even the right password is refused while locked, without extending the lock.
            let LoginOutcome::Locked { until: again } = try_login(&db, "alice", PW, 1500).await
            else {
                panic!("still locked");
            };
            assert_eq!(again, until);

            assert!(matches!(
                try_login(&db, "alice", PW, until).await,
                LoginOutcome::Success { .. }
            ));
            let user = db.read(move |tx| tx.user(id)).await.unwrap().unwrap();
            assert_eq!((user.failed_logins, user.locked_until), (0, None));
            assert_eq!(
                events(&db)
                    .await
                    .iter()
                    .filter(|e| e.event.action == "auth.locked")
                    .count(),
                1
            );
        });
    }

    #[test]
    fn success_resets_the_failure_count() {
        block_on(async {
            let (db, id) = db_with_alice().await;
            for _ in 0..5 {
                try_login(&db, "alice", "wrong password!!", 1).await;
            }
            assert!(matches!(
                try_login(&db, "alice", PW, 2).await,
                LoginOutcome::Success { .. }
            ));
            let user = db.read(move |tx| tx.user(id)).await.unwrap().unwrap();
            assert_eq!(user.failed_logins, 0);
        });
    }

    #[test]
    fn deactivated_account_is_refused_with_its_own_outcome() {
        block_on(async {
            let (db, id) = db_with_alice().await;
            db.write(move |tx| tx.set_deactivated(id, Some(50)))
                .await
                .unwrap();

            assert!(matches!(
                try_login(&db, "alice", PW, 60).await,
                LoginOutcome::Deactivated
            ));
            // A wrong password does not reveal the state.
            assert!(matches!(
                try_login(&db, "alice", "wrong password!!", 60).await,
                LoginOutcome::BadCredentials
            ));
            assert!(
                events(&db)
                    .await
                    .iter()
                    .all(|e| e.event.action != "auth.login")
            );
        });
    }

    #[test]
    fn deactivating_invalidates_an_existing_session() {
        block_on(async {
            let (db, id) = db_with_alice().await;
            let LoginOutcome::Success { token, .. } = try_login(&db, "alice", PW, 1).await else {
                panic!()
            };
            db.write(move |tx| tx.set_deactivated(id, Some(2)))
                .await
                .unwrap();
            let res = db.read(move |tx| authenticate(tx, &token, 3)).await;
            assert!(matches!(res, Err(Error::Unauthenticated)));
        });
    }

    #[test]
    fn logout_deletes_the_session_and_audits() {
        block_on(async {
            let (db, id) = db_with_alice().await;
            let LoginOutcome::Success { token, .. } = try_login(&db, "alice", PW, 1).await else {
                panic!()
            };
            let t = token.clone();
            db.write(move |tx| logout(tx, &t, &WEB(), 2)).await.unwrap();
            let t = token.clone();
            assert!(matches!(
                db.read(move |tx| authenticate(tx, &t, 3)).await,
                Err(Error::Unauthenticated)
            ));

            let e = &events(&db).await[0].event;
            assert_eq!((e.action.as_str(), e.actor_id), ("auth.logout", Some(id)));
            // A second logout with the dead token is a quiet no-op.
            db.write(move |tx| logout(tx, &token, &WEB(), 4))
                .await
                .unwrap();
            assert_eq!(
                events(&db)
                    .await
                    .iter()
                    .filter(|e| e.event.action == "auth.logout")
                    .count(),
                1
            );
        });
    }

    #[test]
    fn audit_events_carry_the_ip_and_never_a_password() {
        block_on(async {
            let (db, _) = db_with_alice().await;
            let secret = "hunter2 hunter2 hunter2";
            try_login(&db, "alice", secret, 1).await;
            try_login(&db, "nobody", secret, 2).await;
            try_login(&db, "alice", PW, 3).await;

            let all = events(&db).await;
            let actions: Vec<_> = all.iter().map(|e| e.event.action.as_str()).collect();
            assert_eq!(
                actions,
                [
                    "auth.login",
                    "auth.login_failed",
                    "auth.login_failed",
                    "user.created"
                ]
            );
            for e in &all[..3] {
                assert_eq!(e.event.ip.as_deref(), Some("203.0.113.9"));
                assert_eq!(e.event.actor_via.as_deref(), Some("web"));
            }
            for e in &all {
                assert!(!e.event.detail.contains(secret) && !e.event.detail.contains(PW));
            }
            // Failed logins record the username that was tried.
            assert!(all[1].event.detail.contains("nobody"));
        });
    }
}
