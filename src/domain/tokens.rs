//! API keys (SPEC sections 6, 12, 13). A key acts as its owner, with the key's name as the
//! `via` label. Only the sha256 of the secret is stored. Sync and I/O free: the caller passes `now`.

use serde_json::json;

use crate::domain::auth::{Client, new_token, token_hash};
use crate::domain::{Error, Result};
use crate::store::{ApiToken, NewAuditEvent, Tx, User};

pub const NAME_MAX_CHARS: usize = 60;
/// `last_used_at` is written at most this often per key, so reads stay cheap.
pub const TOUCH_EVERY_SECS: i64 = 60;
const NAME_TAKEN: &str = "You already have a key with that name. Choose another name.";

fn check_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("Enter a name for the key."));
    }
    if name.chars().count() > NAME_MAX_CHARS {
        return Err(Error::Invalid("The name can be at most 60 characters."));
    }
    Ok(name)
}

fn audit(
    tx: &mut dyn Tx,
    actor: &User,
    token: &ApiToken,
    action: &str,
    client: &Client,
    detail: serde_json::Value,
    now: i64,
) -> Result<()> {
    tx.audit(&NewAuditEvent {
        space_id: None,
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
        action: action.into(),
        target_type: Some("token".into()),
        target_id: Some(token.id),
        // The name only. The secret is shown once and never written anywhere.
        detail: detail.to_string(),
        ip: client.ip.clone(),
    })
}

/// Makes a key for `actor`. The secret (`trib_` + 64 hex) is returned here and nowhere else.
pub fn create_token(
    tx: &mut dyn Tx,
    actor: &User,
    name: &str,
    client: &Client,
    now: i64,
) -> Result<(ApiToken, String)> {
    let name = check_name(name)?;
    let lower = name.to_lowercase();
    if tx
        .live_tokens(actor.id)?
        .iter()
        .any(|t| t.name.to_lowercase() == lower)
    {
        return Err(Error::Invalid(NAME_TAKEN));
    }
    let secret = format!("trib_{}", new_token()?);
    let token = tx.create_token(actor.id, name, &token_hash(&secret), now)?;
    audit(
        tx,
        actor,
        &token,
        "token.created",
        client,
        json!({ "name": token.name }),
        now,
    )?;
    Ok((token, secret))
}

/// `trib user create-key`: a key for a named, active user, made on the server itself (the audit
/// log records it as made from the command line). A missing or deactivated user is `NotFound`.
pub fn create_token_for(
    tx: &mut dyn Tx,
    username: &str,
    name: &str,
    now: i64,
) -> Result<(ApiToken, String)> {
    let user = tx
        .user_by_name(username)?
        .filter(|u| u.deactivated_at.is_none())
        .ok_or(Error::NotFound)?;
    create_token(tx, &user, name, &Client::default(), now)
}

/// The caller's own live keys, newest first.
pub fn list_tokens(tx: &mut dyn Tx, actor: &User) -> Result<Vec<ApiToken>> {
    tx.live_tokens(actor.id)
}

/// Own keys only: someone else's key, or one already revoked, is `NotFound`.
pub fn revoke_token(
    tx: &mut dyn Tx,
    actor: &User,
    id: i64,
    client: &Client,
    now: i64,
) -> Result<()> {
    let token = tx
        .token(id)?
        .filter(|t| t.user_id == actor.id && t.revoked_at.is_none())
        .ok_or(Error::NotFound)?;
    tx.revoke_token(id, now)?;
    audit(
        tx,
        actor,
        &token,
        "token.revoked",
        client,
        json!({ "name": token.name }),
        now,
    )
}

/// The owner and key behind a secret, read-only. A revoked key, a deactivated owner and an
/// owner who still holds a temporary password all fail, so a key never outlives its owner.
pub fn lookup_token(tx: &mut dyn Tx, secret: &str) -> Result<(User, ApiToken)> {
    let token = tx
        .token_by_hash(&token_hash(secret))?
        .filter(|t| t.revoked_at.is_none())
        .ok_or(Error::Unauthenticated)?;
    let user = tx
        .user(token.user_id)?
        .filter(|u| u.deactivated_at.is_none())
        .ok_or(Error::Unauthenticated)?;
    if user.must_change_password {
        return Err(Error::PasswordChangeRequired);
    }
    Ok((user, token))
}

pub fn needs_touch(token: &ApiToken, now: i64) -> bool {
    token
        .last_used_at
        .is_none_or(|t| now - t >= TOUCH_EVERY_SECS)
}

/// `lookup_token`, then records the use (throttled). Needs a write transaction; the API
/// looks up on a reader and only writes when `needs_touch`.
#[allow(dead_code)] // the servers split it into a read plus a throttled write (api::auth)
pub fn authenticate_token(tx: &mut dyn Tx, secret: &str, now: i64) -> Result<(User, ApiToken)> {
    let (user, mut token) = lookup_token(tx, secret)?;
    if needs_touch(&token, now) {
        tx.touch_token(token.id, now)?;
        token.last_used_at = Some(now);
    }
    Ok((user, token))
}

/// An MCP client announced `name` on this key. The first time a key sees a name it has not
/// used before (version ignored), `token.client_seen` is written and `client_last_seen`
/// updated, so a key named "Claude Code" used from Cursor shows up. Returns whether it was new.
/// Self-reported: a signal, not proof (SPEC section 12).
pub fn note_client(
    tx: &mut dyn Tx,
    actor: &User,
    token: &ApiToken,
    client: &Client,
    name: &str,
    now: i64,
) -> Result<bool> {
    if name.is_empty() || token.client_last_seen.as_deref() == Some(name) {
        return Ok(false);
    }
    tx.set_token_client(token.id, name)?;
    let detail = json!({ "name": token.name, "client": name });
    audit(tx, actor, token, "token.client_seen", client, detail, now)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::auth::create_user;
    use crate::store::block_on;
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";

    async fn user(db: &Db, name: &str) -> User {
        let n = name.to_string();
        db.write(move |tx| {
            let id = create_user(tx, &n, &n, PW, false, 1)?;
            Ok(tx.user(id)?.unwrap())
        })
        .await
        .unwrap()
    }

    fn invalid(r: Result<(ApiToken, String)>) -> &'static str {
        match r {
            Err(Error::Invalid(m)) => m,
            other => panic!("expected Invalid, got {other:?}"),
        }
    }

    #[test]
    fn the_command_line_makes_a_key_for_an_active_user_only() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let bob = user(&db, "bob").await;
            let (token, secret) = db
                .write(|tx| create_token_for(tx, "bob", "Claude Code", 10))
                .await
                .unwrap();
            assert!(secret.starts_with("trib_"));
            let id = token.id;
            let (owner, via) = db
                .read(move |tx| {
                    let owner = tx.live_tokens(bob.id)?.iter().any(|t| t.id == id);
                    let ev = tx.audit_events(10)?;
                    let via = ev
                        .iter()
                        .map(|e| &e.event)
                        .find(|e| e.action == "token.created");
                    Ok((owner, via.and_then(|e| e.actor_via.clone())))
                })
                .await
                .unwrap();
            assert!(owner);
            assert_eq!(via.as_deref(), Some("cli"));
            let missing = db.write(|tx| create_token_for(tx, "nobody", "k", 11)).await;
            assert!(matches!(missing, Err(Error::NotFound)));
            db.write(|tx| {
                let id = tx.user_by_name("bob")?.unwrap().id;
                tx.set_deactivated(id, Some(12))
            })
            .await
            .unwrap();
            let off = db
                .write(|tx| create_token_for(tx, "bob", "Other", 13))
                .await;
            assert!(matches!(off, Err(Error::NotFound)));
        })
    }

    #[test]
    fn the_secret_is_shown_once_and_only_its_hash_is_stored() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = user(&db, "alice").await;
            let a = alice.clone();
            let (token, secret) = db
                .write(move |tx| create_token(tx, &a, "  Claude Code ", &Client::web(None), 10))
                .await
                .unwrap();
            assert_eq!(token.name, "Claude Code");
            assert!(secret.starts_with("trib_") && secret.len() == 5 + 64);
            assert!(secret[5..].bytes().all(|b| b.is_ascii_hexdigit()));
            assert_eq!(
                db.read(move |tx| tx.token_by_hash(&token_hash(&secret)))
                    .await
                    .unwrap(),
                Some(token)
            );
            let events = db.read(|tx| tx.audit_events(10)).await.unwrap();
            let created = events
                .iter()
                .find(|e| e.event.action == "token.created")
                .unwrap();
            assert_eq!(created.event.detail, r#"{"name":"Claude Code"}"#);
            assert_eq!(created.event.target_type.as_deref(), Some("token"));
        });
    }

    #[test]
    fn names_are_trimmed_bounded_and_unique_per_person_ignoring_case() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let (alice, bob) = (user(&db, "alice").await, user(&db, "bob").await);
            let (a, b) = (alice.clone(), bob.clone());
            let long = "x".repeat(61);
            let msgs = db
                .write(move |tx| {
                    let c = Client::web(None);
                    let first = create_token(tx, &a, "Claude Code", &c, 1)?;
                    let msgs = [
                        invalid(create_token(tx, &a, "   ", &c, 2)),
                        invalid(create_token(tx, &a, &long, &c, 2)),
                        invalid(create_token(tx, &a, " claude CODE ", &c, 2)),
                    ];
                    // Another person may reuse the name; 60 characters is fine.
                    create_token(tx, &b, "claude code", &c, 3)?;
                    create_token(tx, &a, &"y".repeat(60), &c, 3)?;
                    // A revoked key frees its name.
                    revoke_token(tx, &a, first.0.id, &c, 4)?;
                    create_token(tx, &a, "CLAUDE CODE", &c, 5)?;
                    Ok(msgs)
                })
                .await
                .unwrap();
            assert_eq!(msgs[0], "Enter a name for the key.");
            assert_eq!(msgs[1], "The name can be at most 60 characters.");
            assert_eq!(msgs[2], NAME_TAKEN);
        });
    }

    #[test]
    fn list_is_own_live_keys_newest_first_and_revoke_is_own_only_and_audited() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let (alice, bob) = (user(&db, "alice").await, user(&db, "bob").await);
            let (a, b) = (alice.clone(), bob.clone());
            db.write(move |tx| {
                let c = Client::web(None);
                let one = create_token(tx, &a, "One", &c, 1)?.0;
                create_token(tx, &a, "Two", &c, 2)?;
                let theirs = create_token(tx, &b, "Theirs", &c, 3)?.0;
                assert!(matches!(
                    revoke_token(tx, &a, theirs.id, &c, 4),
                    Err(Error::NotFound)
                ));
                assert!(matches!(
                    revoke_token(tx, &a, 999, &c, 4),
                    Err(Error::NotFound)
                ));
                revoke_token(tx, &a, one.id, &c, 5)?;
                assert!(matches!(
                    revoke_token(tx, &a, one.id, &c, 6),
                    Err(Error::NotFound)
                ));
                let names: Vec<_> = list_tokens(tx, &a)?.into_iter().map(|t| t.name).collect();
                assert_eq!(names, ["Two"]);
                assert_eq!(list_tokens(tx, &b)?.len(), 1);
                Ok(())
            })
            .await
            .unwrap();
            let events = db.read(|tx| tx.audit_events(20)).await.unwrap();
            let revoked: Vec<_> = events
                .iter()
                .filter(|e| e.event.action == "token.revoked")
                .collect();
            assert_eq!(revoked.len(), 1);
            assert_eq!(revoked[0].event.detail, r#"{"name":"One"}"#);
        });
    }

    #[test]
    fn a_key_works_until_revoked_or_its_owner_is_deactivated_and_use_is_throttled() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = user(&db, "alice").await;
            let a = alice.clone();
            let (token, secret) = db
                .write(move |tx| create_token(tx, &a, "Codex", &Client::web(None), 10))
                .await
                .unwrap();
            let s = secret.clone();
            let used = |at: i64| {
                let s = s.clone();
                let db = db.clone();
                async move {
                    db.write(move |tx| authenticate_token(tx, &s, at).map(|(_, t)| t.last_used_at))
                        .await
                }
            };
            // First use writes; inside 60 s nothing is written; after it, written again.
            assert_eq!(used(100).await.unwrap(), Some(100));
            assert_eq!(used(159).await.unwrap(), Some(100));
            assert_eq!(used(160).await.unwrap(), Some(160));
            assert!(matches!(
                db.read(|tx| authenticate_token_ro(tx, "trib_nope")).await,
                Err(Error::Unauthenticated)
            ));

            let id = alice.id;
            db.write(move |tx| tx.set_deactivated(id, Some(200)))
                .await
                .unwrap();
            assert!(matches!(used(210).await, Err(Error::Unauthenticated)));
            db.write(move |tx| tx.set_deactivated(id, None))
                .await
                .unwrap();
            assert!(used(220).await.is_ok());

            db.write(move |tx| tx.set_password(id, "x", true))
                .await
                .unwrap();
            assert!(matches!(
                used(230).await,
                Err(Error::PasswordChangeRequired)
            ));
            db.write(move |tx| tx.set_password(id, "x", false))
                .await
                .unwrap();

            let (a, tid) = (alice.clone(), token.id);
            db.write(move |tx| revoke_token(tx, &a, tid, &Client::web(None), 300))
                .await
                .unwrap();
            assert!(matches!(used(310).await, Err(Error::Unauthenticated)));
        });
    }

    fn authenticate_token_ro(tx: &mut dyn Tx, secret: &str) -> Result<()> {
        lookup_token(tx, secret).map(|_| ())
    }

    #[test]
    fn a_key_client_carries_its_name_as_the_via_label() {
        let c = Client::key(Some("1.2.3.4".into()), "Claude Code".into());
        assert_eq!(
            (c.label().as_str(), c.via.as_deref()),
            ("Claude Code", Some("Claude Code"))
        );
        assert_eq!(Client::web(None).label(), "web");
        assert_eq!(Client::default().label(), "cli");
    }
}
