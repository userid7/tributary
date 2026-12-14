//! Spaces: who may create one, key rules, and which spaces a user can see
//! (SPEC sections 6 and 8). Sync and I/O free: the caller passes `now`.

use serde_json::json;

use crate::domain::auth::Client;
use crate::domain::{Error, Result};
use crate::store::{NewAuditEvent, NewSpace, SpaceView, Tx, User};

pub const NAME_MAX_CHARS: usize = 80;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Viewer,
    Editor,
    Admin,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Viewer => "viewer",
            Role::Editor => "editor",
            Role::Admin => "admin",
        }
    }
}

fn check_key(key: &str) -> Result<()> {
    if !(2..=32).contains(&key.len()) {
        return Err(Error::Invalid("The key must be 2 to 32 characters long."));
    }
    if !key
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(Error::Invalid(
            "The key can only use lowercase letters, numbers and dashes.",
        ));
    }
    Ok(())
}

/// Site admins only. The creator becomes the space's admin. The key is immutable.
pub fn create_space(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    name: &str,
    client: &Client,
    now: i64,
) -> Result<SpaceView> {
    if !actor.is_site_admin {
        return Err(Error::Forbidden);
    }
    check_key(key)?;
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("Enter a name for the space."));
    }
    if name.chars().count() > NAME_MAX_CHARS {
        return Err(Error::Invalid("The name can be at most 80 characters."));
    }
    if tx.space_key_taken(key)? {
        return Err(Error::Invalid("That key is already taken. Choose another."));
    }
    let id = tx.create_space(&NewSpace {
        key: key.into(),
        name: name.into(),
        created_at: now,
    })?;
    tx.set_user_role(id, actor.id, Role::Admin)?;
    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(if client.web { "web" } else { "cli" }.into()),
        action: "space.created".into(),
        target_type: Some("space".into()),
        target_id: Some(id.0),
        detail: json!({ "key": key, "name": name }).to_string(),
        ip: client.ip.clone(),
    })?;
    tx.space_for(actor.id, actor.is_site_admin, key)?
        .ok_or(Error::NotFound)
}

/// The spaces this user can see, with their role in each.
pub fn list_spaces(tx: &mut dyn Tx, user: &User) -> Result<Vec<SpaceView>> {
    tx.spaces_for(user.id, user.is_site_admin)
}

/// A space you have no role in does not exist for you: `NotFound`, never `Forbidden`.
pub fn get_space(tx: &mut dyn Tx, user: &User, key: &str) -> Result<SpaceView> {
    tx.space_for(user.id, user.is_site_admin, key)?
        .ok_or(Error::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::auth::create_user;
    use crate::store::block_on;
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";

    async fn user(db: &Db, name: &str, admin: bool) -> User {
        let n = name.to_string();
        db.write(move |tx| {
            let id = create_user(tx, &n, &n, PW, admin, 1)?;
            Ok(tx.user(id)?.unwrap())
        })
        .await
        .unwrap()
    }

    async fn create(db: &Db, actor: &User, key: &str, name: &str) -> Result<SpaceView> {
        let (actor, key, name) = (actor.clone(), key.to_string(), name.to_string());
        db.write(move |tx| create_space(tx, &actor, &key, &name, &Client::web(None), 50))
            .await
    }

    #[test]
    fn only_site_admins_create_spaces_and_nothing_is_written_otherwise() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let bob = user(&db, "bob", false).await;
            let err = create(&db, &bob, "eng", "Engineering").await.unwrap_err();
            assert!(matches!(err, Error::Forbidden));
            let spaces = db
                .read(move |tx| tx.spaces_for(bob.id, true))
                .await
                .unwrap();
            assert!(spaces.is_empty());
        });
    }

    #[test]
    fn every_key_rule_has_its_own_message() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = user(&db, "alice", true).await;
            let msg = |r: Result<SpaceView>| match r {
                Err(Error::Invalid(m)) => m,
                other => panic!("expected Invalid, got {other:?}"),
            };
            let short = msg(create(&db, &alice, "a", "A").await);
            let long = msg(create(&db, &alice, &"a".repeat(33), "A").await);
            let upper = msg(create(&db, &alice, "Eng", "E").await);
            let symbol = msg(create(&db, &alice, "e_g", "E").await);
            let space = msg(create(&db, &alice, "e g", "E").await);
            assert_eq!(short, long);
            assert_eq!(upper, symbol);
            assert_eq!(upper, space);
            assert_ne!(short, upper);

            // Boundaries are accepted.
            create(&db, &alice, "ab", "Two").await.unwrap();
            create(&db, &alice, &format!("a{}", "-".repeat(31)), "Thirty-two")
                .await
                .unwrap();
            create(&db, &alice, "r2-d2", "Digits and dashes")
                .await
                .unwrap();
        });
    }

    #[test]
    fn duplicate_key_and_blank_name_are_refused() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = user(&db, "alice", true).await;
            create(&db, &alice, "eng", "Engineering").await.unwrap();
            let dup = create(&db, &alice, "eng", "Other").await;
            assert!(matches!(dup, Err(Error::Invalid(m)) if m.contains("already taken")));
            let blank = create(&db, &alice, "ops", "   ").await;
            assert!(matches!(blank, Err(Error::Invalid(m)) if m.contains("name")));
            let long = create(&db, &alice, "ops", &"n".repeat(81)).await;
            assert!(matches!(long, Err(Error::Invalid(m)) if m.contains("80")));
        });
    }

    #[test]
    fn creator_is_space_admin_through_a_real_role_and_creation_is_audited() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = user(&db, "alice", true).await;
            let view = create(&db, &alice, "eng", "  Engineering ").await.unwrap();
            assert_eq!(view.role, Role::Admin);
            assert_eq!(view.space.name, "Engineering");

            // A direct role row exists, so it survives the site admin flag going away.
            let (id, space) = (alice.id, view.space.id);
            let direct = db.read(move |tx| tx.spaces_for(id, false)).await.unwrap();
            assert_eq!(direct.len(), 1);
            assert_eq!((direct[0].space.id, direct[0].role), (space, Role::Admin));

            let e = db
                .read(|tx| tx.audit_events(1))
                .await
                .unwrap()
                .remove(0)
                .event;
            assert_eq!(e.action, "space.created");
            assert_eq!(e.actor_id, Some(alice.id));
            assert_eq!(e.actor_via.as_deref(), Some("web"));
            assert_eq!(
                (e.target_type.as_deref(), e.target_id),
                (Some("space"), Some(space.0))
            );
            assert!(e.detail.contains("\"key\":\"eng\""));
        });
    }

    #[test]
    fn a_failed_creation_writes_no_audit_event() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = user(&db, "alice", true).await;
            let before = db.read(|tx| tx.audit_events(50)).await.unwrap().len();
            create(&db, &alice, "A", "x").await.unwrap_err();
            assert_eq!(
                db.read(|tx| tx.audit_events(50)).await.unwrap().len(),
                before
            );
        });
    }

    #[test]
    fn a_user_sees_only_spaces_they_have_a_role_in_and_hidden_ones_are_not_found() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = user(&db, "alice", true).await;
            let bob = user(&db, "bob", false).await;
            let eng = create(&db, &alice, "eng", "Engineering").await.unwrap();
            create(&db, &alice, "ops", "Operations").await.unwrap();
            let (b, s) = (bob.id, eng.space.id);
            db.write(move |tx| tx.set_user_role(s, b, Role::Viewer))
                .await
                .unwrap();

            let (a2, b2) = (alice.clone(), bob.clone());
            let (alice_sees, bob_sees) = db
                .read(move |tx| Ok((list_spaces(tx, &a2)?, list_spaces(tx, &b2)?)))
                .await
                .unwrap();
            let pairs = |v: &[SpaceView]| {
                v.iter()
                    .map(|s| (s.space.key.clone(), s.role))
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                pairs(&alice_sees),
                [("eng".into(), Role::Admin), ("ops".into(), Role::Admin)]
            );
            assert_eq!(pairs(&bob_sees), [("eng".into(), Role::Viewer)]);

            let b3 = bob.clone();
            let (seen, hidden) = db
                .read(move |tx| Ok((get_space(tx, &b3, "eng"), get_space(tx, &b3, "ops"))))
                .await
                .unwrap();
            assert_eq!(seen.unwrap().role, Role::Viewer);
            assert!(matches!(hidden, Err(Error::NotFound)));
            let missing = db
                .read(move |tx| Ok(get_space(tx, &bob, "nope")))
                .await
                .unwrap();
            assert!(matches!(missing, Err(Error::NotFound)));
        });
    }
}
