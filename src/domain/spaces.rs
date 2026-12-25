//! Spaces: who may create one, key rules, and which spaces a user can see
//! (SPEC sections 6 and 8). Sync and I/O free: the caller passes `now`.

use serde_json::json;

use crate::domain::auth::Client;
use crate::domain::{Error, GroupId, Result, SpaceId};
use crate::store::{
    DeletedSpace, GroupSummary, Member, NewAuditEvent, NewSpace, SpaceGroup, SpacePerson,
    SpaceView, Tx, User,
};

pub const NAME_MAX_CHARS: usize = 80;
pub const DESCRIPTION_MAX_CHARS: usize = 500;
pub const LAST_ADMIN: &str = "This space needs at least one admin.";
pub const PEOPLE_DEFAULT_LIMIT: u32 = 8;
pub const PEOPLE_MAX_LIMIT: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Viewer,
    Editor,
    Admin,
}

impl Role {
    pub fn parse(s: &str) -> Option<Role> {
        match s {
            "viewer" => Some(Role::Viewer),
            "editor" => Some(Role::Editor),
            "admin" => Some(Role::Admin),
            _ => None,
        }
    }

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

fn check_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("Enter a name for the space."));
    }
    if name.chars().count() > NAME_MAX_CHARS {
        return Err(Error::Invalid("The name can be at most 80 characters."));
    }
    Ok(name)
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
    let name = check_name(name)?;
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
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
        action: "space.created".into(),
        target_type: Some("space".into()),
        target_id: Some(id.0),
        space_id: Some(id),
        detail: json!({ "key": key, "name": name }).to_string(),
        ip: client.ip.clone(),
    })?;
    tx.space_for(actor.id, actor.is_site_admin, key)?
        .ok_or(Error::NotFound)
}

/// The spaces this user can see, with their role in each. A deactivated user has no role.
pub fn list_spaces(tx: &mut dyn Tx, user: &User) -> Result<Vec<SpaceView>> {
    if user.deactivated_at.is_some() {
        return Ok(Vec::new());
    }
    tx.spaces_for(user.id, user.is_site_admin)
}

/// Ticket key prefixes of the spaces the user can see, sorted.
pub fn ticket_prefixes(tx: &mut dyn Tx, user: &User) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for v in list_spaces(tx, user)? {
        out.extend(tx.ticket_settings(v.space.id)?.prefix);
    }
    out.sort();
    Ok(out)
}

/// THE effective-role check (SPEC section 8). Read from the store on every call, never
/// cached. A space you have no role in does not exist for you: `NotFound`, never `Forbidden`.
pub fn get_space(tx: &mut dyn Tx, user: &User, key: &str) -> Result<SpaceView> {
    if user.deactivated_at.is_some() {
        return Err(Error::NotFound);
    }
    tx.space_for(user.id, user.is_site_admin, key)?
        .ok_or(Error::NotFound)
}

/// Every space-scoped domain function starts here. No role: `NotFound`. A role below `min`:
/// `RoleTooLow`.
pub fn require_role(tx: &mut dyn Tx, user: &User, key: &str, min: Role) -> Result<SpaceView> {
    let view = get_space(tx, user, key)?;
    if view.role < min {
        return Err(Error::RoleTooLow);
    }
    Ok(view)
}

fn audit_space(
    tx: &mut dyn Tx,
    actor: &User,
    client: &Client,
    now: i64,
    action: &str,
    space: SpaceId,
    detail: serde_json::Value,
) -> Result<()> {
    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
        action: action.into(),
        target_type: Some("space".into()),
        target_id: Some(space.0),
        space_id: Some(space),
        detail: detail.to_string(),
        ip: client.ip.clone(),
    })
}

/// Space admins. Rename and describe; the key never changes. Audited with before and after
/// values of the fields that changed. Saving without a change writes nothing.
pub fn update_space(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    name: &str,
    description: &str,
    client: &Client,
    now: i64,
) -> Result<SpaceView> {
    let view = require_role(tx, actor, key, Role::Admin)?;
    let name = check_name(name)?;
    let description = description.trim();
    if description.chars().count() > DESCRIPTION_MAX_CHARS {
        return Err(Error::Invalid(
            "The description can be at most 500 characters.",
        ));
    }
    let (mut before, mut after) = (json!({}), json!({}));
    if name != view.space.name {
        before["name"] = json!(view.space.name);
        after["name"] = json!(name);
    }
    if description != view.space.description {
        before["description"] = json!(view.space.description);
        after["description"] = json!(description);
    }
    if after.as_object().is_some_and(|o| !o.is_empty()) {
        tx.update_space(view.space.id, name, description)?;
        let detail = json!({ "key": key, "before": before, "after": after });
        audit_space(
            tx,
            actor,
            client,
            now,
            "space.updated",
            view.space.id,
            detail,
        )?;
    }
    get_space(tx, actor, key)
}

/// Space admins. Everyone with a direct or group role.
pub fn list_members(tx: &mut dyn Tx, actor: &User, key: &str) -> Result<Vec<Member>> {
    let view = require_role(tx, actor, key, Role::Admin)?;
    tx.space_members(view.space.id)
}

/// Viewers and above. Active users matching optional case-insensitive prefix `query` on
/// `username` or `display_name`, ordered with people who can see the space first.
pub fn list_people(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    query: Option<&str>,
    limit: Option<u32>,
) -> Result<Vec<SpacePerson>> {
    let view = require_role(tx, actor, key, Role::Viewer)?;
    let q = query.map(str::trim).filter(|s| !s.is_empty());
    let limit = limit
        .unwrap_or(PEOPLE_DEFAULT_LIMIT)
        .clamp(1, PEOPLE_MAX_LIMIT);
    tx.space_people(view.space.id, q, limit)
}

/// Space admins. Gives the user a direct role, or changes it. Saving the same role writes
/// nothing. Lowering the last admin is refused and rolled back.
pub fn set_member_role(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    username: &str,
    role: Role,
    client: &Client,
    now: i64,
) -> Result<()> {
    let view = require_role(tx, actor, key, Role::Admin)?;
    let space = view.space.id;
    let target = tx
        .user_by_name(&username.trim().to_lowercase())?
        .filter(|u| u.deactivated_at.is_none())
        .ok_or(Error::Invalid("No active user has that username."))?;
    let before = tx.user_role(space, target.id)?;
    if before == Some(role) {
        return Ok(());
    }
    tx.set_user_role(space, target.id, role)?;
    if before == Some(Role::Admin) && tx.space_admin_count(space)? == 0 {
        return Err(Error::Invalid(LAST_ADMIN));
    }
    let action = if before.is_some() {
        "space.role_changed"
    } else {
        "space.role_granted"
    };
    let detail = json!({
        "user": target.username,
        "before": before.map(Role::as_str),
        "after": role.as_str(),
    });
    audit_space(tx, actor, client, now, action, space, detail)
}

/// Space admins. Removes the user's direct role. Removing the last admin is refused.
pub fn remove_member(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    username: &str,
    client: &Client,
    now: i64,
) -> Result<()> {
    let view = require_role(tx, actor, key, Role::Admin)?;
    let space = view.space.id;
    let target = tx
        .user_by_name(&username.trim().to_lowercase())?
        .ok_or(Error::NotFound)?;
    let before = tx.user_role(space, target.id)?.ok_or(Error::NotFound)?;
    tx.remove_user_role(space, target.id)?;
    if before == Role::Admin && tx.space_admin_count(space)? == 0 {
        return Err(Error::Invalid(LAST_ADMIN));
    }
    let detail = json!({
        "user": target.username,
        "before": before.as_str(),
        "after": serde_json::Value::Null,
    });
    audit_space(tx, actor, client, now, "space.role_revoked", space, detail)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceGroups {
    pub groups: Vec<SpaceGroup>,
    pub available_groups: Vec<GroupSummary>,
}

/// Space admins. Live groups with a role here, plus other live groups that can be added.
pub fn list_space_groups(tx: &mut dyn Tx, actor: &User, key: &str) -> Result<SpaceGroups> {
    let view = require_role(tx, actor, key, Role::Admin)?;
    let groups = tx.space_groups(view.space.id)?;
    let available_groups = tx
        .list_groups()?
        .into_iter()
        .filter(|g| !groups.iter().any(|sg| sg.group_id == g.group.id))
        .collect();
    Ok(SpaceGroups {
        groups,
        available_groups,
    })
}

/// Space admins. Gives a live group a role, or changes it. Lowering the last admin is refused.
pub fn set_group_role(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    group_id: GroupId,
    role: Role,
    client: &Client,
    now: i64,
) -> Result<()> {
    let view = require_role(tx, actor, key, Role::Admin)?;
    let space = view.space.id;
    let group = tx.group(group_id)?.ok_or(Error::NotFound)?;
    let before = tx.group_role(space, group_id)?;
    if before == Some(role) {
        return Ok(());
    }
    tx.set_group_role(space, group_id, role)?;
    if before == Some(Role::Admin) && tx.space_admin_count(space)? == 0 {
        return Err(Error::Invalid(LAST_ADMIN));
    }
    let action = if before.is_some() {
        "space.role_changed"
    } else {
        "space.role_granted"
    };
    let detail = json!({
        "group": group.name,
        "group_id": group_id.0,
        "before": before.map(Role::as_str),
        "after": role.as_str(),
    });
    audit_space(tx, actor, client, now, action, space, detail)
}

/// Space admins. Removes a group's role. Removing the last admin is refused.
pub fn remove_group_role(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    group_id: GroupId,
    client: &Client,
    now: i64,
) -> Result<()> {
    let view = require_role(tx, actor, key, Role::Admin)?;
    let space = view.space.id;
    let group = tx.group(group_id)?.ok_or(Error::NotFound)?;
    let before = tx.group_role(space, group_id)?.ok_or(Error::NotFound)?;
    tx.remove_group_role(space, group_id)?;
    if before == Role::Admin && tx.space_admin_count(space)? == 0 {
        return Err(Error::Invalid(LAST_ADMIN));
    }
    let detail = json!({
        "group": group.name,
        "group_id": group_id.0,
        "before": before.as_str(),
        "after": serde_json::Value::Null,
    });
    audit_space(tx, actor, client, now, "space.role_revoked", space, detail)
}

/// Space admins. Soft-deletes the space (pages, roles and page trash stay intact), hiding it
/// everywhere while keeping its key reserved. Audits `space.deleted` with `space_id`.
pub fn delete_space(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    client: &Client,
    now: i64,
) -> Result<()> {
    let view = require_role(tx, actor, key, Role::Admin)?;
    if !tx.soft_delete_space(view.space.id, actor.id, now)? {
        return Err(Error::NotFound);
    }
    audit_space(
        tx,
        actor,
        client,
        now,
        "space.deleted",
        view.space.id,
        json!({
            "key": view.space.key,
            "name": view.space.name,
            "before": { "deleted_at": serde_json::Value::Null },
            "after": { "deleted_at": now },
        }),
    )
}

/// Site admins only. Lists soft-deleted spaces, newest deleted first.
pub fn list_deleted_spaces(tx: &mut dyn Tx, actor: &User) -> Result<Vec<DeletedSpace>> {
    if !actor.is_site_admin || actor.deactivated_at.is_some() {
        return Err(Error::Forbidden);
    }
    tx.list_deleted_spaces()
}

/// Site admins only. Restores a soft-deleted space with its pages, roles and page trash intact,
/// and audits `space.restored` with `space_id`.
pub fn restore_space(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    client: &Client,
    now: i64,
) -> Result<SpaceView> {
    if !actor.is_site_admin || actor.deactivated_at.is_some() {
        return Err(Error::Forbidden);
    }
    let restored = tx.restore_space(key)?.ok_or(Error::NotFound)?;
    audit_space(
        tx,
        actor,
        client,
        now,
        "space.restored",
        restored.space.id,
        json!({
            "key": restored.space.key,
            "name": restored.space.name,
            "before": { "deleted_at": restored.deleted_at },
            "after": { "deleted_at": serde_json::Value::Null },
        }),
    )?;
    get_space(tx, actor, &restored.space.key)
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

    // ---- roles, members, details (ticket 15) ----

    async fn world(db: &Db) -> (User, User, User) {
        let alice = user(db, "alice", true).await;
        let bob = user(db, "bob", false).await;
        let cy = user(db, "cy", false).await;
        create(db, &alice, "eng", "Engineering").await.unwrap();
        (alice, bob, cy)
    }

    async fn grant(db: &Db, actor: &User, who: &str, role: Role) -> Result<()> {
        let (actor, who) = (actor.clone(), who.to_string());
        db.write(move |tx| set_member_role(tx, &actor, "eng", &who, role, &Client::web(None), 60))
            .await
    }

    async fn revoke(db: &Db, actor: &User, who: &str) -> Result<()> {
        let (actor, who) = (actor.clone(), who.to_string());
        db.write(move |tx| remove_member(tx, &actor, "eng", &who, &Client::web(None), 61))
            .await
    }

    async fn role_of(db: &Db, u: &User) -> Option<Role> {
        let u = u.clone();
        db.read(move |tx| Ok(get_space(tx, &u, "eng").ok().map(|v| v.role)))
            .await
            .unwrap()
    }

    async fn last_event(db: &Db) -> crate::store::NewAuditEvent {
        db.read(|tx| tx.audit_events(1))
            .await
            .unwrap()
            .remove(0)
            .event
    }

    #[test]
    fn a_role_change_or_removal_takes_effect_on_the_very_next_call() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let (alice, bob, _) = world(&db).await;
            assert_eq!(role_of(&db, &bob).await, None);
            grant(&db, &alice, "bob", Role::Editor).await.unwrap();
            assert_eq!(role_of(&db, &bob).await, Some(Role::Editor));
            grant(&db, &alice, "BOB", Role::Viewer).await.unwrap();
            assert_eq!(role_of(&db, &bob).await, Some(Role::Viewer));
            revoke(&db, &alice, "bob").await.unwrap();
            assert_eq!(role_of(&db, &bob).await, None);
        });
    }

    #[test]
    fn only_space_admins_manage_and_everyone_else_gets_the_right_error() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let (alice, bob, cy) = world(&db).await;
            grant(&db, &alice, "bob", Role::Editor).await.unwrap();
            // cy has no role: the space does not exist for cy.
            assert!(matches!(
                grant(&db, &cy, "cy", Role::Admin).await,
                Err(Error::NotFound)
            ));
            let c = cy.clone();
            let r = db.read(move |tx| list_members(tx, &c, "eng")).await;
            assert!(matches!(r, Err(Error::NotFound)));
            // bob is an editor: he can see the space but not manage it.
            assert!(matches!(
                grant(&db, &bob, "cy", Role::Viewer).await,
                Err(Error::RoleTooLow)
            ));
            assert!(matches!(
                revoke(&db, &bob, "alice").await,
                Err(Error::RoleTooLow)
            ));
            let b = bob.clone();
            let r = db
                .write(move |tx| update_space(tx, &b, "eng", "X", "", &Client::web(None), 70))
                .await;
            assert!(matches!(r, Err(Error::RoleTooLow)));
            // Site admins manage without a role row.
            let a = alice.clone();
            let m = db
                .read(move |tx| list_members(tx, &a, "eng"))
                .await
                .unwrap();
            assert_eq!(m.len(), 2);
        });
    }

    #[test]
    fn the_last_admin_cannot_be_removed_or_demoted_and_nothing_is_written() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let (alice, bob, _) = world(&db).await;
            let before = db.read(|tx| tx.audit_events(99)).await.unwrap().len();
            let is_last = |r: Result<()>| matches!(r, Err(Error::Invalid(m)) if m == LAST_ADMIN);
            assert!(is_last(revoke(&db, &alice, "alice").await));
            assert!(is_last(grant(&db, &alice, "alice", Role::Editor).await));
            assert_eq!(role_of(&db, &alice).await, Some(Role::Admin));
            assert_eq!(
                db.read(|tx| tx.audit_events(99)).await.unwrap().len(),
                before
            );
            let direct = {
                let a = alice.id;
                db.read(move |tx| tx.spaces_for(a, false)).await.unwrap()
            };
            assert_eq!(direct[0].role, Role::Admin);

            // A second admin frees the first.
            grant(&db, &alice, "bob", Role::Admin).await.unwrap();
            grant(&db, &alice, "alice", Role::Viewer).await.unwrap();
            assert!(is_last(revoke(&db, &bob, "bob").await));
            assert_eq!(role_of(&db, &bob).await, Some(Role::Admin));
        });
    }

    #[test]
    fn a_group_admin_counts_as_an_admin_and_stops_counting_when_removed() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let (alice, _, cy) = world(&db).await;
            let is_last = |r: Result<()>| matches!(r, Err(Error::Invalid(m)) if m == LAST_ADMIN);
            let plat = db
                .write({
                    let a = alice.clone();
                    move |tx| {
                        let g = crate::domain::groups::create_group(
                            tx,
                            &a,
                            "Platform",
                            "",
                            &Client::web(None),
                            1,
                        )?;
                        crate::domain::groups::add_member(
                            tx,
                            &a,
                            g.group.id,
                            "cy",
                            &Client::web(None),
                            2,
                        )?;
                        set_group_role(
                            tx,
                            &a,
                            "eng",
                            g.group.id,
                            Role::Admin,
                            &Client::web(None),
                            3,
                        )?;
                        Ok(g.group.id)
                    }
                })
                .await
                .unwrap();
            assert_eq!(role_of(&db, &cy).await, Some(Role::Admin));
            // alice is not the last admin while the group's admin counts.
            grant(&db, &alice, "alice", Role::Viewer).await.unwrap();
            // Lowering or removing the group's admin role is refused when it is the last admin.
            assert!(is_last(
                db.write({
                    let c = cy.clone();
                    move |tx| {
                        set_group_role(tx, &c, "eng", plat, Role::Editor, &Client::web(None), 4)
                    }
                })
                .await
            ));
            assert!(is_last(
                db.write({
                    let c = cy.clone();
                    move |tx| remove_group_role(tx, &c, "eng", plat, &Client::web(None), 4)
                })
                .await
            ));
            grant(&db, &cy, "alice", Role::Admin).await.unwrap();
            // Removing the group removes cy's role and makes alice the last admin again.
            db.write({
                let a = alice.clone();
                move |tx| crate::domain::groups::delete_group(tx, &a, plat, &Client::web(None), 9)
            })
            .await
            .unwrap();
            assert_eq!(role_of(&db, &cy).await, None);
            assert!(is_last(grant(&db, &alice, "alice", Role::Editor).await));
            assert!(is_last(revoke(&db, &alice, "alice").await));
        });
    }

    #[test]
    fn a_deactivated_user_has_no_role_anywhere() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let (alice, _, _) = world(&db).await;
            assert_eq!(role_of(&db, &alice).await, Some(Role::Admin));
            let id = alice.id;
            db.write(move |tx| tx.set_deactivated(id, Some(80)))
                .await
                .unwrap();
            let gone = db.read(move |tx| Ok(tx.user(id)?.unwrap())).await.unwrap();
            assert_eq!(role_of(&db, &gone).await, None);
            let g = gone.clone();
            let listed = db.read(move |tx| list_spaces(tx, &g)).await.unwrap();
            assert!(listed.is_empty());
            assert!(matches!(
                grant(&db, &gone, "alice", Role::Admin).await,
                Err(Error::NotFound)
            ));
        });
    }

    #[test]
    fn grants_changes_and_removals_are_audited_with_before_and_after() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let (alice, _, _) = world(&db).await;
            let json = |e: crate::store::NewAuditEvent| {
                serde_json::from_str::<serde_json::Value>(&e.detail).unwrap()
            };
            grant(&db, &alice, "bob", Role::Viewer).await.unwrap();
            let e = last_event(&db).await;
            assert_eq!(e.action, "space.role_granted");
            assert_eq!(e.actor_id, Some(alice.id));
            assert_eq!(e.target_type.as_deref(), Some("space"));
            assert!(
                e.space_id.is_some(),
                "space events carry their space for ticket 17"
            );
            assert_eq!(e.space_id.map(|s| s.0), e.target_id);
            let d = json(e);
            assert_eq!(
                (
                    d["user"].as_str(),
                    d["before"].is_null(),
                    d["after"].as_str()
                ),
                (Some("bob"), true, Some("viewer"))
            );

            grant(&db, &alice, "bob", Role::Editor).await.unwrap();
            let e = last_event(&db).await;
            assert_eq!(e.action, "space.role_changed");
            let d = json(e);
            assert_eq!(
                (d["before"].as_str(), d["after"].as_str()),
                (Some("viewer"), Some("editor"))
            );

            // Saving the same role is a no-op: no new event.
            let n = db.read(|tx| tx.audit_events(99)).await.unwrap().len();
            grant(&db, &alice, "bob", Role::Editor).await.unwrap();
            assert_eq!(db.read(|tx| tx.audit_events(99)).await.unwrap().len(), n);

            revoke(&db, &alice, "bob").await.unwrap();
            let e = last_event(&db).await;
            assert_eq!(e.action, "space.role_revoked");
            let d = json(e);
            assert_eq!(
                (d["before"].as_str(), d["after"].is_null()),
                (Some("editor"), true)
            );

            let a = alice.clone();
            db.write(move |tx| {
                update_space(
                    tx,
                    &a,
                    "eng",
                    " Platform ",
                    "Plumbing",
                    &Client::web(None),
                    90,
                )
            })
            .await
            .unwrap();
            let e = last_event(&db).await;
            assert_eq!(e.action, "space.updated");
            let d = json(e);
            assert_eq!(
                d["before"],
                serde_json::json!({ "name": "Engineering", "description": "" })
            );
            assert_eq!(
                d["after"],
                serde_json::json!({ "name": "Platform", "description": "Plumbing" })
            );
        });
    }

    #[test]
    fn details_are_validated_and_an_unchanged_save_writes_nothing() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let (alice, _, _) = world(&db).await;
            let save = |name: &'static str, desc: String| {
                let a = alice.clone();
                let db = db.clone();
                async move {
                    db.write(move |tx| {
                        update_space(tx, &a, "eng", name, &desc, &Client::web(None), 90)
                    })
                    .await
                }
            };
            assert!(
                matches!(save("  ", String::new()).await, Err(Error::Invalid(m)) if m.contains("name"))
            );
            assert!(
                matches!(save("Eng", "d".repeat(501)).await, Err(Error::Invalid(m)) if m.contains("500"))
            );
            let n = db.read(|tx| tx.audit_events(99)).await.unwrap().len();
            let v = save("Engineering", String::new()).await.unwrap();
            assert_eq!(v.space.key, "eng");
            assert_eq!(db.read(|tx| tx.audit_events(99)).await.unwrap().len(), n);
        });
    }

    #[test]
    fn unknown_and_deactivated_usernames_cannot_be_added() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let (alice, bob, _) = world(&db).await;
            assert!(matches!(
                grant(&db, &alice, "nobody", Role::Viewer).await,
                Err(Error::Invalid(_))
            ));
            let id = bob.id;
            db.write(move |tx| tx.set_deactivated(id, Some(5)))
                .await
                .unwrap();
            assert!(matches!(
                grant(&db, &alice, "bob", Role::Viewer).await,
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                revoke(&db, &alice, "bob").await,
                Err(Error::NotFound)
            ));
        });
    }

    #[test]
    fn space_group_roles_audit_with_space_id_and_list_available_groups() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let (alice, bob, _) = world(&db).await;
            let (plat, ops_g) = db
                .write({
                    let a = alice.clone();
                    move |tx| {
                        let g1 = crate::domain::groups::create_group(
                            tx,
                            &a,
                            "Platform",
                            "",
                            &Client::web(None),
                            1,
                        )?;
                        let g2 = crate::domain::groups::create_group(
                            tx,
                            &a,
                            "Ops",
                            "",
                            &Client::web(None),
                            2,
                        )?;
                        Ok((g1.group.id, g2.group.id))
                    }
                })
                .await
                .unwrap();

            // Non-member gets NotFound; viewer/editor gets RoleTooLow.
            assert!(matches!(
                db.read({
                    let b = bob.clone();
                    move |tx| list_space_groups(tx, &b, "eng")
                })
                .await,
                Err(Error::NotFound)
            ));
            grant(&db, &alice, "bob", Role::Editor).await.unwrap();
            assert!(matches!(
                db.write({
                    let b = bob.clone();
                    move |tx| {
                        set_group_role(tx, &b, "eng", plat, Role::Viewer, &Client::web(None), 10)
                    }
                })
                .await,
                Err(Error::RoleTooLow)
            ));

            db.write({
                let a = alice.clone();
                move |tx| set_group_role(tx, &a, "eng", plat, Role::Viewer, &Client::web(None), 20)
            })
            .await
            .unwrap();
            let listed = db
                .read({
                    let a = alice.clone();
                    move |tx| list_space_groups(tx, &a, "eng")
                })
                .await
                .unwrap();
            assert_eq!(listed.groups.len(), 1);
            assert_eq!(
                (listed.groups[0].group_id, listed.groups[0].role),
                (plat, Role::Viewer)
            );
            assert_eq!(listed.available_groups.len(), 1);
            assert_eq!(listed.available_groups[0].group.id, ops_g);

            // Same role is a no-op; changed role and removed role audit with space_id.
            let before = db.read(|tx| tx.audit_events(50)).await.unwrap().len();
            db.write({
                let a = alice.clone();
                move |tx| set_group_role(tx, &a, "eng", plat, Role::Viewer, &Client::web(None), 21)
            })
            .await
            .unwrap();
            assert_eq!(
                db.read(|tx| tx.audit_events(50)).await.unwrap().len(),
                before
            );

            db.write({
                let a = alice.clone();
                move |tx| set_group_role(tx, &a, "eng", plat, Role::Editor, &Client::web(None), 22)
            })
            .await
            .unwrap();
            db.write({
                let a = alice.clone();
                move |tx| remove_group_role(tx, &a, "eng", plat, &Client::web(None), 23)
            })
            .await
            .unwrap();
            let e = last_event(&db).await;
            assert_eq!(e.action, "space.role_revoked");
            assert!(e.space_id.is_some());
            assert_eq!(e.space_id.map(|s| s.0), e.target_id);
        });
    }

    #[test]
    fn delete_space_hides_everywhere_keeps_key_and_site_admin_restores_with_audit() {
        block_on(async {
            use crate::domain::{audit, pages, search};

            let db = Db::open_in_memory().unwrap();
            let (alice, bob, cy) = world(&db).await;
            let ops = create(&db, &alice, "ops", "Operations").await.unwrap();
            grant(&db, &alice, "bob", Role::Admin).await.unwrap();
            grant(&db, &alice, "cy", Role::Viewer).await.unwrap();
            let a_id = alice.id;
            let o_id = ops.space.id;
            db.write(move |tx| tx.set_user_role(o_id, a_id, Role::Admin))
                .await
                .unwrap();

            // Create live page + trashed page in eng, and a page in ops linking to [[eng:Deploy]].
            let (eng_page, ops_page) = db
                .write({
                    let a = alice.clone();
                    let b = bob.clone();
                    move |tx| {
                        let p1 = pages::create_page(
                            tx,
                            &b,
                            "eng",
                            None,
                            "Deploy",
                            "canary rollout steps",
                            "init",
                            &Client::web(None),
                            10,
                        )?;
                        let p2 = pages::create_page(
                            tx,
                            &b,
                            "eng",
                            None,
                            "Archived",
                            "archived",
                            "init",
                            &Client::web(None),
                            11,
                        )?;
                        pages::delete_page(tx, &b, "eng", p2.page.id, &Client::web(None), 12)?;
                        let op = pages::create_page(
                            tx,
                            &a,
                            "ops",
                            None,
                            "Runbook",
                            "See [[eng:Deploy]].",
                            "init",
                            &Client::web(None),
                            13,
                        )?;
                        Ok((p1.page.id, op.page.id))
                    }
                })
                .await
                .unwrap();

            // Viewer cannot delete space (RoleTooLow); non-member gets NotFound.
            let c1 = cy.clone();
            assert!(matches!(
                db.write(move |tx| delete_space(tx, &c1, "eng", &Client::web(None), 20))
                    .await,
                Err(Error::RoleTooLow)
            ));
            let b1 = bob.clone();
            assert!(matches!(
                db.write(move |tx| delete_space(tx, &b1, "ops", &Client::web(None), 20))
                    .await,
                Err(Error::NotFound)
            ));

            // Space admin (bob, non-site-admin) deletes eng.
            let b2 = bob.clone();
            db.write(move |tx| delete_space(tx, &b2, "eng", &Client::web(None), 25))
                .await
                .unwrap();

            // Audited as space.deleted with space_id set.
            let del_ev = last_event(&db).await;
            assert_eq!(del_ev.action, "space.deleted");
            assert!(del_ev.space_id.is_some());
            assert_eq!(del_ev.target_type.as_deref(), Some("space"));
            let d = serde_json::from_str::<serde_json::Value>(&del_ev.detail).unwrap();
            assert_eq!(d["key"], "eng");
            assert_eq!(d["after"]["deleted_at"], 25);

            // Space-scoped calls return NotFound even for site admins.
            let a1 = alice.clone();
            assert!(matches!(
                db.read(move |tx| get_space(tx, &a1, "eng")).await,
                Err(Error::NotFound)
            ));
            let a2 = alice.clone();
            assert!(matches!(
                db.read(move |tx| pages::get_page(tx, &a2, "eng", eng_page))
                    .await,
                Err(Error::NotFound)
            ));
            let a3 = alice.clone();
            assert!(matches!(
                db.read(move |tx| audit::list_audit(
                    tx,
                    &a3,
                    audit::AuditScope::Space("eng"),
                    &audit::AuditFilters::default(),
                    None
                ))
                .await,
                Err(Error::NotFound)
            ));

            // Home, search, recent changes, backlinks and cross-space wiki links hide eng.
            let a4 = alice.clone();
            let home_keys: Vec<_> = db
                .read(move |tx| list_spaces(tx, &a4))
                .await
                .unwrap()
                .into_iter()
                .map(|s| s.space.key)
                .collect();
            assert_eq!(home_keys, vec!["ops"]);

            let a5 = alice.clone();
            assert!(
                db.read(move |tx| search::search(tx, &a5, "canary", None, None, None))
                    .await
                    .unwrap()
                    .results
                    .is_empty()
            );
            let a6 = alice.clone();
            let recent = db
                .read(move |tx| pages::recent_changes(tx, &a6, None, None))
                .await
                .unwrap();
            assert!(recent.changes.iter().all(|c| c.space_key != "eng"));

            let a7 = alice.clone();
            let ops_view = db
                .read(move |tx| pages::get_page(tx, &a7, "ops", ops_page))
                .await
                .unwrap();
            assert!(ops_view.html.contains("wikilink-missing"));

            // Space key stays reserved while deleted.
            assert!(matches!(
                create(&db, &alice, "eng", "New Eng").await,
                Err(Error::Invalid(m)) if m.contains("already taken")
            ));

            // Non-site-admin cannot list or restore deleted spaces.
            let b3 = bob.clone();
            assert!(matches!(
                db.read(move |tx| list_deleted_spaces(tx, &b3)).await,
                Err(Error::Forbidden)
            ));
            let b4 = bob.clone();
            assert!(matches!(
                db.write(move |tx| restore_space(tx, &b4, "eng", &Client::web(None), 30))
                    .await,
                Err(Error::Forbidden)
            ));

            // Site admin lists and restores eng.
            let a8 = alice.clone();
            let listed = db
                .read(move |tx| list_deleted_spaces(tx, &a8))
                .await
                .unwrap();
            assert_eq!(listed.len(), 1);
            assert_eq!(listed[0].key, "eng");
            assert_eq!(listed[0].page_count, 1);

            let a9 = alice.clone();
            let restored = db
                .write(move |tx| restore_space(tx, &a9, "eng", &Client::web(None), 30))
                .await
                .unwrap();
            assert_eq!(restored.space.key, "eng");
            let res_ev = last_event(&db).await;
            assert_eq!(res_ev.action, "space.restored");
            assert_eq!(res_ev.space_id, Some(restored.space.id));

            // Pages, roles, page trash, and links are all back as before.
            let c2 = cy.clone();
            assert_eq!(
                db.read(move |tx| get_space(tx, &c2, "eng"))
                    .await
                    .unwrap()
                    .role,
                Role::Viewer
            );
            let b5 = bob.clone();
            assert_eq!(
                db.read(move |tx| pages::list_trash(tx, &b5, "eng"))
                    .await
                    .unwrap()
                    .len(),
                1
            );
            let a10 = alice.clone();
            let ops_after = db
                .read(move |tx| pages::get_page(tx, &a10, "ops", ops_page))
                .await
                .unwrap();
            assert!(!ops_after.html.contains("wikilink-missing"));
        });
    }
}
