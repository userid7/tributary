//! Site admin group management: create, rename, soft-delete, list, detail, and membership
//! (SPEC sections 6, 8 and 13). Sync and I/O free: the caller passes `now`.

use serde_json::json;

use crate::domain::auth::Client;
use crate::domain::{Error, GroupId, Result};
use crate::store::{GroupMember, GroupSummary, NewAuditEvent, NewGroup, SpaceView, Tx, User};

pub const NAME_MAX_CHARS: usize = 80;
pub const DESCRIPTION_MAX_CHARS: usize = 500;
const NAME_TAKEN: &str = "A group with that name already exists.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupDetail {
    pub group: GroupSummary,
    pub members: Vec<GroupMember>,
    pub spaces: Vec<SpaceView>,
}

fn check_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("Enter a name for the group."));
    }
    if name.chars().count() > NAME_MAX_CHARS {
        return Err(Error::Invalid("The name can be at most 80 characters."));
    }
    Ok(name)
}

fn check_description(description: &str) -> Result<&str> {
    let description = description.trim();
    if description.chars().count() > DESCRIPTION_MAX_CHARS {
        return Err(Error::Invalid(
            "The description can be at most 500 characters.",
        ));
    }
    Ok(description)
}

fn require_site_admin(actor: &User) -> Result<()> {
    if !actor.is_site_admin || actor.deactivated_at.is_some() {
        return Err(Error::Forbidden);
    }
    Ok(())
}

fn audit_group(
    tx: &mut dyn Tx,
    actor: &User,
    client: &Client,
    now: i64,
    action: &str,
    group_id: GroupId,
    detail: serde_json::Value,
) -> Result<()> {
    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
        space_id: None,
        action: action.into(),
        target_type: Some("group".into()),
        target_id: Some(group_id.0),
        detail: detail.to_string(),
        ip: client.ip.clone(),
    })
}

/// Site admins only. Lists live groups ordered by name ignoring case.
pub fn list_groups(tx: &mut dyn Tx, actor: &User) -> Result<Vec<GroupSummary>> {
    require_site_admin(actor)?;
    tx.list_groups()
}

/// Site admins only. Creates a group with a unique name ignoring case and audits `group.created`.
pub fn create_group(
    tx: &mut dyn Tx,
    actor: &User,
    name: &str,
    description: &str,
    client: &Client,
    now: i64,
) -> Result<GroupSummary> {
    require_site_admin(actor)?;
    let name = check_name(name)?;
    let description = check_description(description)?;
    if tx.group_by_name(name)?.is_some() {
        return Err(Error::Invalid(NAME_TAKEN));
    }
    let id = tx.create_group(&NewGroup {
        name: name.into(),
        description: description.into(),
        created_at: now,
    })?;
    audit_group(
        tx,
        actor,
        client,
        now,
        "group.created",
        id,
        json!({ "name": name, "description": description }),
    )?;
    let group = tx.group(id)?.ok_or(Error::NotFound)?;
    Ok(GroupSummary {
        group,
        member_count: 0,
    })
}

/// Site admins only. Returns a live group, its members, and the live spaces where it has a role.
pub fn group_detail(tx: &mut dyn Tx, actor: &User, id: GroupId) -> Result<GroupDetail> {
    require_site_admin(actor)?;
    let group = tx.group(id)?.ok_or(Error::NotFound)?;
    let members = tx.group_members(id)?;
    let spaces = tx.group_spaces(id)?;
    let member_count = members.len() as u32;
    Ok(GroupDetail {
        group: GroupSummary {
            group,
            member_count,
        },
        members,
        spaces,
    })
}

/// Site admins only. Renames a live group, enforcing uniqueness ignoring case, and audits `group.renamed`.
pub fn rename_group(
    tx: &mut dyn Tx,
    actor: &User,
    id: GroupId,
    name: &str,
    client: &Client,
    now: i64,
) -> Result<GroupSummary> {
    require_site_admin(actor)?;
    let existing = tx.group(id)?.ok_or(Error::NotFound)?;
    let name = check_name(name)?;
    if name == existing.name {
        let member_count = tx.group_members(id)?.len() as u32;
        return Ok(GroupSummary {
            group: existing,
            member_count,
        });
    }
    if let Some(other) = tx.group_by_name(name)?
        && other.id != id
    {
        return Err(Error::Invalid(NAME_TAKEN));
    }
    tx.rename_group(id, name)?;
    audit_group(
        tx,
        actor,
        client,
        now,
        "group.renamed",
        id,
        json!({
            "before": { "name": existing.name },
            "after": { "name": name },
        }),
    )?;
    let group = tx.group(id)?.ok_or(Error::NotFound)?;
    let member_count = tx.group_members(id)?.len() as u32;
    Ok(GroupSummary {
        group,
        member_count,
    })
}

/// Site admins only. Soft-deletes a group so its space roles stop counting at once, and audits `group.deleted`.
pub fn delete_group(
    tx: &mut dyn Tx,
    actor: &User,
    id: GroupId,
    client: &Client,
    now: i64,
) -> Result<()> {
    require_site_admin(actor)?;
    let existing = tx.group(id)?.ok_or(Error::NotFound)?;
    if !tx.soft_delete_group(id, now)? {
        return Err(Error::NotFound);
    }
    audit_group(
        tx,
        actor,
        client,
        now,
        "group.deleted",
        id,
        json!({
            "name": existing.name,
            "before": { "deleted_at": serde_json::Value::Null },
            "after": { "deleted_at": now },
        }),
    )
}

/// Site admins only. Adds an active user to a live group and audits `group.member_added`.
pub fn add_member(
    tx: &mut dyn Tx,
    actor: &User,
    id: GroupId,
    username: &str,
    client: &Client,
    now: i64,
) -> Result<()> {
    require_site_admin(actor)?;
    let group = tx.group(id)?.ok_or(Error::NotFound)?;
    let target = tx
        .user_by_name(&username.trim().to_lowercase())?
        .filter(|u| u.deactivated_at.is_none())
        .ok_or(Error::Invalid("No active user has that username."))?;
    if tx.add_group_member(id, target.id)? {
        audit_group(
            tx,
            actor,
            client,
            now,
            "group.member_added",
            id,
            json!({
                "group": group.name,
                "user": target.username,
            }),
        )?;
    }
    Ok(())
}

/// Site admins only. Removes a user from a live group and audits `group.member_removed`.
pub fn remove_member(
    tx: &mut dyn Tx,
    actor: &User,
    id: GroupId,
    username: &str,
    client: &Client,
    now: i64,
) -> Result<()> {
    require_site_admin(actor)?;
    let group = tx.group(id)?.ok_or(Error::NotFound)?;
    let target = tx
        .user_by_name(&username.trim().to_lowercase())?
        .ok_or(Error::NotFound)?;
    if !tx.remove_group_member(id, target.id)? {
        return Err(Error::NotFound);
    }
    audit_group(
        tx,
        actor,
        client,
        now,
        "group.member_removed",
        id,
        json!({
            "group": group.name,
            "user": target.username,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::auth::create_user;
    use crate::domain::spaces::{Role, create_space, get_space, list_spaces, set_group_role};
    use crate::store::block_on;
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";

    async fn make_user(db: &Db, name: &str, admin: bool) -> User {
        let n = name.to_string();
        db.write(move |tx| {
            let id = create_user(tx, &n, &n, PW, admin, 1)?;
            Ok(tx.user(id)?.unwrap())
        })
        .await
        .unwrap()
    }

    #[test]
    fn only_site_admins_can_manage_groups() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = make_user(&db, "alice", true).await;
            let bob = make_user(&db, "bob", false).await;

            let g = db
                .write({
                    let a = alice.clone();
                    move |tx| create_group(tx, &a, "Platform", "", &Client::web(None), 10)
                })
                .await
                .unwrap();

            assert!(matches!(
                db.read({
                    let b = bob.clone();
                    move |tx| list_groups(tx, &b)
                })
                .await,
                Err(Error::Forbidden)
            ));
            assert!(matches!(
                db.write({
                    let b = bob.clone();
                    move |tx| create_group(tx, &b, "Ops", "", &Client::web(None), 10)
                })
                .await,
                Err(Error::Forbidden)
            ));
            assert!(matches!(
                db.read({
                    let b = bob.clone();
                    let id = g.group.id;
                    move |tx| group_detail(tx, &b, id)
                })
                .await,
                Err(Error::Forbidden)
            ));
            assert!(matches!(
                db.write({
                    let b = bob.clone();
                    let id = g.group.id;
                    move |tx| rename_group(tx, &b, id, "Ops", &Client::web(None), 10)
                })
                .await,
                Err(Error::Forbidden)
            ));
            assert!(matches!(
                db.write({
                    let b = bob.clone();
                    let id = g.group.id;
                    move |tx| delete_group(tx, &b, id, &Client::web(None), 10)
                })
                .await,
                Err(Error::Forbidden)
            ));
            assert!(matches!(
                db.write({
                    let b = bob.clone();
                    let id = g.group.id;
                    move |tx| add_member(tx, &b, id, "bob", &Client::web(None), 10)
                })
                .await,
                Err(Error::Forbidden)
            ));
            assert!(matches!(
                db.write({
                    let id = g.group.id;
                    move |tx| remove_member(tx, &bob, id, "bob", &Client::web(None), 10)
                })
                .await,
                Err(Error::Forbidden)
            ));
        });
    }

    #[test]
    fn group_name_rules_and_case_insensitive_uniqueness_have_clear_messages() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = make_user(&db, "alice", true).await;

            let create = |name: &str, desc: &str| {
                let (a, n, d) = (alice.clone(), name.to_string(), desc.to_string());
                let db = db.clone();
                async move {
                    db.write(move |tx| create_group(tx, &a, &n, &d, &Client::web(None), 10))
                        .await
                }
            };

            let blank = create("   ", "").await.unwrap_err();
            assert!(matches!(blank, Error::Invalid(m) if m.contains("name")));
            let long = create(&"g".repeat(81), "").await.unwrap_err();
            assert!(matches!(long, Error::Invalid(m) if m.contains("80")));
            let long_desc = create("Ops", &"d".repeat(501)).await.unwrap_err();
            assert!(matches!(long_desc, Error::Invalid(m) if m.contains("500")));

            let g1 = create("  Platform ", "Core team").await.unwrap();
            assert_eq!(g1.group.name, "Platform");
            assert_eq!(g1.group.description, "Core team");

            let dup = create("platform", "").await.unwrap_err();
            assert!(matches!(dup, Error::Invalid(m) if m == NAME_TAKEN));

            // Renaming to another live group's name (ignoring case) fails; case-only rename succeeds.
            let g2 = create("Readers", "").await.unwrap();
            let dup_rename = db
                .write({
                    let a = alice.clone();
                    let id = g2.group.id;
                    move |tx| rename_group(tx, &a, id, "PLATFORM", &Client::web(None), 20)
                })
                .await
                .unwrap_err();
            assert!(matches!(dup_rename, Error::Invalid(m) if m == NAME_TAKEN));

            let renamed = db
                .write({
                    let a = alice.clone();
                    let id = g1.group.id;
                    move |tx| rename_group(tx, &a, id, "platform", &Client::web(None), 21)
                })
                .await
                .unwrap();
            assert_eq!(renamed.group.name, "platform");

            // Unchanged rename writes no audit event.
            let before = db.read(|tx| tx.audit_events(50)).await.unwrap().len();
            db.write({
                let a = alice.clone();
                let id = g1.group.id;
                move |tx| rename_group(tx, &a, id, "platform", &Client::web(None), 22)
            })
            .await
            .unwrap();
            assert_eq!(
                db.read(|tx| tx.audit_events(50)).await.unwrap().len(),
                before
            );

            // Soft delete frees the name for reuse.
            db.write({
                let a = alice.clone();
                let id = g1.group.id;
                move |tx| delete_group(tx, &a, id, &Client::web(None), 30)
            })
            .await
            .unwrap();
            create("Platform", "").await.unwrap();
        });
    }

    #[test]
    fn soft_delete_stops_roles_immediately_and_all_group_changes_are_audited() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let alice = make_user(&db, "alice", true).await;
            let bob = make_user(&db, "bob", false).await;

            let (plat, eng) = db
                .write({
                    let a = alice.clone();
                    move |tx| {
                        let eng =
                            create_space(tx, &a, "eng", "Engineering", &Client::web(None), 5)?;
                        let plat = create_group(
                            tx,
                            &a,
                            "Platform",
                            "Plumbing",
                            &Client::web(Some("198.51.100.1".into())),
                            10,
                        )?;
                        add_member(tx, &a, plat.group.id, "BOB", &Client::web(None), 11)?;
                        // Duplicate add is idempotent and writes no second audit event.
                        add_member(tx, &a, plat.group.id, "bob", &Client::web(None), 12)?;
                        set_group_role(
                            tx,
                            &a,
                            "eng",
                            plat.group.id,
                            Role::Editor,
                            &Client::web(None),
                            13,
                        )?;
                        Ok((plat.group.id, eng.space.id))
                    }
                })
                .await
                .unwrap();

            // Unknown or deactivated user cannot be added.
            assert!(matches!(
                db.write({
                    let a = alice.clone();
                    move |tx| add_member(tx, &a, plat, "nobody", &Client::web(None), 14)
                })
                .await,
                Err(Error::Invalid(_))
            ));

            // Bob now sees eng as Editor through Platform.
            let b = bob.clone();
            assert_eq!(
                db.read(move |tx| get_space(tx, &b, "eng"))
                    .await
                    .unwrap()
                    .role,
                Role::Editor
            );

            let detail = db
                .read({
                    let a = alice.clone();
                    move |tx| group_detail(tx, &a, plat)
                })
                .await
                .unwrap();
            assert_eq!(detail.members.len(), 1);
            assert_eq!(detail.members[0].username, "bob");
            assert_eq!(detail.spaces.len(), 1);
            assert_eq!(
                (detail.spaces[0].space.id, detail.spaces[0].role),
                (eng, Role::Editor)
            );

            // Rename, remove member, re-add, then soft-delete: roles stop counting at once.
            db.write({
                let a = alice.clone();
                move |tx| rename_group(tx, &a, plat, "Platform Core", &Client::web(None), 20)
            })
            .await
            .unwrap();
            db.write({
                let a = alice.clone();
                move |tx| remove_member(tx, &a, plat, "bob", &Client::web(None), 21)
            })
            .await
            .unwrap();
            let b = bob.clone();
            assert!(matches!(
                db.read(move |tx| get_space(tx, &b, "eng")).await,
                Err(Error::NotFound)
            ));

            db.write({
                let a = alice.clone();
                move |tx| add_member(tx, &a, plat, "bob", &Client::web(None), 22)
            })
            .await
            .unwrap();
            let b = bob.clone();
            assert_eq!(
                db.read(move |tx| get_space(tx, &b, "eng"))
                    .await
                    .unwrap()
                    .role,
                Role::Editor
            );

            db.write({
                let a = alice.clone();
                move |tx| delete_group(tx, &a, plat, &Client::web(None), 30)
            })
            .await
            .unwrap();
            let b = bob.clone();
            assert!(matches!(
                db.read(move |tx| get_space(tx, &b, "eng")).await,
                Err(Error::NotFound)
            ));
            assert!(
                db.read(move |tx| list_spaces(tx, &bob))
                    .await
                    .unwrap()
                    .is_empty()
            );
            assert!(matches!(
                db.read(move |tx| group_detail(tx, &alice, plat)).await,
                Err(Error::NotFound)
            ));

            let events = db.read(|tx| tx.audit_events(50)).await.unwrap();
            let actions: Vec<_> = events.iter().map(|e| e.event.action.as_str()).collect();
            for expected in [
                "group.created",
                "group.member_added",
                "space.role_granted",
                "group.renamed",
                "group.member_removed",
                "group.deleted",
            ] {
                assert!(actions.contains(&expected), "missing {expected}");
            }
            assert_eq!(
                events
                    .iter()
                    .filter(|e| e.event.action == "group.member_added")
                    .count(),
                2
            );
        });
    }
}
