use super::*;
use crate::domain::auth::create_user;
use crate::domain::spaces::{create_space, set_member_role};
use crate::store::block_on;
use crate::store::sqlite::Db;

const PW: &str = "correct horse battery";

/// alice: site admin and admin of `eng` and `hr`. bob: viewer of `eng`. carol: editor of `eng`.
/// dave: no role anywhere.
struct World {
    db: Db,
    alice: User,
    bob: User,
    carol: User,
    dave: User,
}

fn web() -> Client {
    Client::web(None)
}

async fn seed() -> World {
    let db = Db::open_in_memory().unwrap();
    let (alice, bob, carol, dave) = db
        .write(|tx| {
            let mut users = Vec::new();
            for (name, admin) in [
                ("alice", true),
                ("bob", false),
                ("carol", false),
                ("dave", false),
            ] {
                let id = create_user(tx, name, name, PW, admin, 1)?;
                users.push(tx.user(id)?.unwrap());
            }
            let a = users[0].clone();
            create_space(tx, &a, "eng", "Engineering", &web(), 1)?;
            create_space(tx, &a, "hr", "HR", &web(), 1)?;
            set_member_role(tx, &a, "eng", "bob", Role::Viewer, &web(), 2)?;
            set_member_role(tx, &a, "eng", "carol", Role::Editor, &web(), 2)?;
            Ok((
                users[0].clone(),
                users[1].clone(),
                users[2].clone(),
                users[3].clone(),
            ))
        })
        .await
        .unwrap();
    World {
        db,
        alice,
        bob,
        carol,
        dave,
    }
}

/// Tickets on in `eng`, by alice.
async fn enabled() -> World {
    let w = seed().await;
    let a = w.alice.clone();
    w.db.write(move |tx| set_settings(tx, &a, "eng", Some(true), None, &web(), 3))
        .await
        .unwrap();
    w
}

fn audit_actions(tx: &mut dyn Tx) -> Vec<String> {
    tx.audit_events(1000)
        .unwrap()
        .into_iter()
        .rev()
        .map(|e| e.event.action)
        .collect()
}

#[test]
fn turning_tickets_on_creates_the_prefix_and_default_statuses() {
    block_on(async {
        let w = seed().await;
        let (a, b, c, d) = (
            w.alice.clone(),
            w.bob.clone(),
            w.carol.clone(),
            w.dave.clone(),
        );
        w.db.write(move |tx| {
            // Only a space admin may turn tickets on; a space you cannot see does not exist.
            for who in [&b, &c] {
                assert!(matches!(
                    set_settings(tx, who, "eng", Some(true), None, &web(), 3),
                    Err(Error::RoleTooLow)
                ));
            }
            assert!(matches!(
                set_settings(tx, &d, "eng", Some(true), None, &web(), 3),
                Err(Error::NotFound)
            ));
            let off = settings(tx, &b, "eng")?;
            assert!(!off.enabled && off.prefix.is_none() && off.next_number == 1);

            let on = set_settings(tx, &a, "eng", Some(true), None, &web(), 3)?;
            assert!(on.enabled);
            assert_eq!(on.prefix.as_deref(), Some("ENG"));
            let names: Vec<(String, StatusCategory)> = list_statuses(tx, &b, "eng")?
                .into_iter()
                .map(|s| (s.name, s.category))
                .collect();
            assert_eq!(
                names,
                vec![
                    ("To do".to_string(), StatusCategory::Todo),
                    ("In progress".into(), StatusCategory::InProgress),
                    ("In review".into(), StatusCategory::InProgress),
                    ("Done".into(), StatusCategory::Done),
                ]
            );
            // Turning it on again changes nothing and audits nothing.
            set_settings(tx, &a, "eng", Some(true), None, &web(), 4)?;
            assert_eq!(list_statuses(tx, &a, "eng")?.len(), 4);
            let actions: Vec<String> = audit_actions(tx)
                .into_iter()
                .filter(|a| a.starts_with("tickets."))
                .collect();
            assert_eq!(actions, vec!["tickets.prefix_set", "tickets.enabled"]);

            // Off and on again keeps the prefix and the statuses.
            let off = set_settings(tx, &a, "eng", Some(false), None, &web(), 5)?;
            assert!(!off.enabled && off.prefix.as_deref() == Some("ENG"));
            set_settings(tx, &a, "eng", Some(true), None, &web(), 6)?;
            assert_eq!(list_statuses(tx, &a, "eng")?.len(), 4);
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn the_default_prefix_is_the_space_key_made_valid_and_unique() {
    block_on(async {
        let w = seed().await;
        let a = w.alice.clone();
        w.db.write(move |tx| {
            for (key, want) in [
                ("eng", "ENG"),
                ("e-n-g", "ENG2"),
                ("2024-plan", "S202"),
                ("a-very-long-space-key", "AVE"),
                ("engineering", "ENG3"),
                ("trib", "TRIB"),
                ("x1", "X1"),
            ] {
                create_space(tx, &a, key, key, &web(), 1).or_else(|e| match e {
                    // `eng` exists from nothing here: seed made it only in `seed`.
                    Error::Invalid(_) => Ok(spaces::get_space(tx, &a, key)?),
                    e => Err(e),
                })?;
                let s = set_settings(tx, &a, key, Some(true), None, &web(), 3)?;
                assert_eq!(s.prefix.as_deref(), Some(want), "space {key}");
            }
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn prefix_rules_uniqueness_and_audit() {
    block_on(async {
        let w = seed().await;
        let a = w.alice.clone();
        w.db.write(move |tx| {
            for bad in ["", "E", "1AB", "ABCDEFGHIJK", "A-B", "ab cd"] {
                assert!(
                    matches!(
                        set_settings(tx, &a, "eng", None, Some(bad), &web(), 3),
                        Err(Error::Invalid(_))
                    ),
                    "{bad:?}"
                );
            }
            let s = set_settings(tx, &a, "eng", None, Some("plat"), &web(), 3)?;
            assert_eq!(s.prefix.as_deref(), Some("PLAT"));
            assert!(!s.enabled, "setting a prefix does not turn tickets on");
            // Another space cannot take it.
            assert!(matches!(
                set_settings(tx, &a, "hr", None, Some("PLAT"), &web(), 3),
                Err(Error::Invalid(_))
            ));
            // The prefix can still change while no ticket exists.
            let s = set_settings(tx, &a, "eng", Some(true), Some("PL2"), &web(), 4)?;
            assert_eq!(s.prefix.as_deref(), Some("PL2"));
            let actions = audit_actions(tx);
            assert_eq!(
                actions
                    .iter()
                    .filter(|a| *a == "tickets.prefix_set")
                    .count(),
                2
            );
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn statuses_can_be_created_renamed_recategorised_reordered_and_deleted() {
    block_on(async {
        let w = enabled().await;
        let (a, b, c) = (w.alice.clone(), w.bob.clone(), w.carol.clone());
        w.db.write(move |tx| {
            // Admins only; viewers can read.
            assert!(matches!(
                create_status(
                    tx,
                    &c,
                    "eng",
                    "Blocked",
                    StatusCategory::InProgress,
                    &web(),
                    5
                ),
                Err(Error::RoleTooLow)
            ));
            assert_eq!(list_statuses(tx, &b, "eng")?.len(), 4);

            let blocked = create_status(
                tx,
                &a,
                "eng",
                "  Blocked ",
                StatusCategory::InProgress,
                &web(),
                5,
            )?;
            assert_eq!((blocked.name.as_str(), blocked.position), ("Blocked", 4));
            assert!(matches!(
                create_status(tx, &a, "eng", "blocked", StatusCategory::Todo, &web(), 5),
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                create_status(tx, &a, "eng", " ", StatusCategory::Todo, &web(), 5),
                Err(Error::Invalid(_))
            ));

            let renamed =
                update_status(tx, &a, "eng", blocked.id, Some("On hold"), None, &web(), 6)?;
            assert_eq!(renamed.name, "On hold");
            let recat = update_status(
                tx,
                &a,
                "eng",
                blocked.id,
                None,
                Some(StatusCategory::Todo),
                &web(),
                7,
            )?;
            assert_eq!(recat.category, StatusCategory::Todo);

            // A second To do now exists, so the first can leave the category; the last cannot.
            let todo = list_statuses(tx, &a, "eng")?[0].clone();
            update_status(
                tx,
                &a,
                "eng",
                todo.id,
                None,
                Some(StatusCategory::InProgress),
                &web(),
                8,
            )?;
            assert!(matches!(
                update_status(
                    tx,
                    &a,
                    "eng",
                    blocked.id,
                    None,
                    Some(StatusCategory::Done),
                    &web(),
                    9
                ),
                Err(Error::Invalid(_))
            ));
            let done = list_statuses(tx, &a, "eng")?[3].clone();
            assert!(matches!(
                update_status(
                    tx,
                    &a,
                    "eng",
                    done.id,
                    None,
                    Some(StatusCategory::Todo),
                    &web(),
                    9
                ),
                Err(Error::Invalid(_))
            ));

            // Order: every id exactly once.
            let ids: Vec<i64> = list_statuses(tx, &a, "eng")?.iter().map(|s| s.id).collect();
            let mut reversed = ids.clone();
            reversed.reverse();
            let after = reorder_statuses(tx, &a, "eng", &reversed, &web(), 10)?;
            assert_eq!(after.iter().map(|s| s.id).collect::<Vec<_>>(), reversed);
            assert_eq!(
                after.iter().map(|s| s.position).collect::<Vec<_>>(),
                vec![0, 1, 2, 3, 4]
            );
            assert!(matches!(
                reorder_statuses(tx, &a, "eng", &reversed[1..], &web(), 11),
                Err(Error::Invalid(_))
            ));
            let mut dup = reversed.clone();
            dup[0] = dup[1];
            assert!(matches!(
                reorder_statuses(tx, &a, "eng", &dup, &web(), 11),
                Err(Error::Invalid(_))
            ));

            // Delete: not the only Done status, not a status of another space, others fine.
            assert!(matches!(
                delete_status(tx, &a, "eng", done.id, None, &web(), 12),
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                delete_status(tx, &c, "eng", todo.id, None, &web(), 12),
                Err(Error::RoleTooLow)
            ));
            delete_status(tx, &a, "eng", todo.id, None, &web(), 12)?;
            assert_eq!(list_statuses(tx, &a, "eng")?.len(), 4);
            assert!(matches!(
                delete_status(tx, &a, "eng", todo.id, None, &web(), 13),
                Err(Error::NotFound)
            ));

            let actions: Vec<String> = audit_actions(tx)
                .into_iter()
                .filter(|a| a.starts_with("ticket_status."))
                .collect();
            assert_eq!(
                actions,
                vec![
                    "ticket_status.created",
                    "ticket_status.updated",
                    "ticket_status.updated",
                    "ticket_status.updated",
                    "ticket_status.updated",
                    "ticket_status.deleted",
                ]
            );
            Ok(())
        })
        .await
        .unwrap();
    });
}

mod board;
mod bulk;
mod fields;
mod filters;
mod keys;
mod links;
mod reports;
mod rows;
mod sprints;
mod trash;
