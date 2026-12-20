//! Creating, reading, editing and listing tickets.

use super::*;
use crate::domain::notify::list_notifications;
use crate::store::NoticeKind;

fn new(title: &str) -> NewTicket {
    NewTicket {
        title: title.into(),
        markdown: "details".into(),
        ..NewTicket::default()
    }
}

fn patch_status(name: &str) -> TicketPatch {
    TicketPatch {
        status: Some(StatusRef::Name(name.into())),
        ..TicketPatch::default()
    }
}

#[test]
fn a_ticket_is_a_page_with_a_key_and_lands_at_the_bottom_of_its_column() {
    block_on(async {
        let w = enabled().await;
        let (a, b, c, d) = (
            w.alice.clone(),
            w.bob.clone(),
            w.carol.clone(),
            w.dave.clone(),
        );
        w.db.write(move |tx| {
            // Editors create; viewers cannot; no role is not found; off is refused.
            assert!(matches!(
                create_ticket(tx, &b, "eng", new("Nope"), &web(), 10),
                Err(Error::RoleTooLow)
            ));
            assert!(matches!(
                create_ticket(tx, &d, "eng", new("Nope"), &web(), 10),
                Err(Error::NotFound)
            ));
            assert!(matches!(
                create_ticket(tx, &a, "hr", new("Nope"), &web(), 10),
                Err(Error::Invalid(_))
            ));

            let t1 = create_ticket(tx, &c, "eng", new("Login fails"), &web(), 10)?;
            let t2 = create_ticket(tx, &c, "eng", new("Login fails"), &web(), 11)?;
            assert_eq!((t1.key.as_str(), t2.key.as_str()), ("ENG-1", "ENG-2"));
            assert_eq!(t1.status.name, "To do");
            assert_eq!(t1.row.priority, Priority::Medium);
            assert_eq!(t1.row.kind, TicketType::Task);
            assert!(t2.row.rank > t1.row.rank, "new cards go to the bottom");
            assert_eq!(t1.reporter.as_ref().unwrap().username, "carol");
            assert_eq!(t1.page.page.kind, PageKind::Ticket);
            assert_eq!(t1.page.page.version, 1);
            assert_eq!(t1.page.page.body, "details\n");
            // Two tickets share a title, a page may use it too, and none is in the tree.
            pages::create_page(tx, &c, "eng", None, "Login fails", "", "", &web(), 12)?;
            let tree = pages::get_tree(tx, &c, "eng")?;
            assert_eq!(
                tree.iter().map(|n| n.title.as_str()).collect::<Vec<_>>(),
                ["Login fails"]
            );
            assert!(tree.iter().all(|n| n.id != t1.row.page_id));
            // The creator watches it.
            assert!(t1.page.watch.you, "the creator watches the ticket");
            assert_eq!(get_ticket(tx, &b, "eng", 2)?.key, "ENG-2");
            assert!(matches!(get_ticket(tx, &b, "eng", 3), Err(Error::NotFound)));
            assert!(matches!(get_ticket(tx, &d, "eng", 1), Err(Error::NotFound)));
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn create_checks_every_field() {
    block_on(async {
        let w = enabled().await;
        let a = w.alice.clone();
        w.db.write(move |tx| {
            let bad = |n: NewTicket, tx: &mut dyn Tx| {
                matches!(
                    create_ticket(tx, &a, "eng", n, &web(), 10),
                    Err(Error::Invalid(_))
                )
            };
            assert!(bad(new(" "), tx));
            assert!(bad(
                NewTicket {
                    due: Some("2026-02-30".into()),
                    ..new("x")
                },
                tx
            ));
            assert!(bad(
                NewTicket {
                    due: Some("31/12/2026".into()),
                    ..new("x")
                },
                tx
            ));
            assert!(bad(
                NewTicket {
                    points: Some(-1.0),
                    ..new("x")
                },
                tx
            ));
            assert!(bad(
                NewTicket {
                    points: Some(2.55),
                    ..new("x")
                },
                tx
            ));
            assert!(bad(
                NewTicket {
                    points: Some(f64::NAN),
                    ..new("x")
                },
                tx
            ));
            assert!(bad(
                NewTicket {
                    labels: vec!["two words".into()],
                    ..new("x")
                },
                tx
            ));
            assert!(bad(
                NewTicket {
                    labels: vec!["a".repeat(41)],
                    ..new("x")
                },
                tx
            ));
            assert!(bad(
                NewTicket {
                    assignee: Some("nobody".into()),
                    ..new("x")
                },
                tx
            ));
            assert!(bad(
                NewTicket {
                    status: Some(StatusRef::Name("Nope".into())),
                    ..new("x")
                },
                tx
            ));
            assert!(bad(
                NewTicket {
                    status: Some(StatusRef::Id(9999)),
                    ..new("x")
                },
                tx
            ));
            assert!(bad(
                NewTicket {
                    epic: Some("ENG-9".into()),
                    ..new("x")
                },
                tx
            ));
            assert!(bad(
                NewTicket {
                    kind: Some(TicketType::Subtask),
                    ..new("x")
                },
                tx
            ));
            assert!(bad(
                NewTicket {
                    parent: Some("ENG-1".into()),
                    ..new("x")
                },
                tx
            ));

            let ok = create_ticket(
                tx,
                &a,
                "eng",
                NewTicket {
                    kind: Some(TicketType::Bug),
                    status: Some(StatusRef::Name("done".into())),
                    priority: Some(Priority::Highest),
                    labels: vec!["Backend".into(), "api".into(), "backend".into()],
                    due: Some("2028-02-29".into()),
                    points: Some(2.5),
                    assignee: Some("carol".into()),
                    ..new("Crash")
                },
                &web(),
                10,
            )?;
            assert_eq!(ok.labels, vec!["api", "backend"]);
            assert_eq!(ok.row.due.as_deref(), Some("2028-02-29"));
            assert_eq!(ok.row.points, Some(2.5));
            assert_eq!(ok.assignee.as_ref().unwrap().username, "carol");
            assert_eq!(ok.status.category, StatusCategory::Done);
            assert_eq!(
                ok.row.resolved_at,
                Some(10),
                "created in a done status is resolved"
            );
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn sub_task_and_epic_rules() {
    block_on(async {
        let w = enabled().await;
        let a = w.alice.clone();
        w.db.write(move |tx| {
            let epic = create_ticket(
                tx,
                &a,
                "eng",
                NewTicket {
                    kind: Some(TicketType::Epic),
                    ..new("Epic")
                },
                &web(),
                10,
            )?;
            let story = create_ticket(
                tx,
                &a,
                "eng",
                NewTicket {
                    kind: Some(TicketType::Story),
                    epic: Some("ENG-1".into()),
                    ..new("Story")
                },
                &web(),
                11,
            )?;
            assert_eq!(story.epic.as_ref().unwrap().key(), "ENG-1");
            let sub = create_ticket(
                tx,
                &a,
                "eng",
                NewTicket {
                    kind: Some(TicketType::Subtask),
                    parent: Some("eng-2".into()),
                    ..new("Sub")
                },
                &web(),
                12,
            )?;
            assert_eq!(sub.parent.as_ref().unwrap().key(), "ENG-2");
            assert_eq!(sub.page.page.parent_id, Some(story.row.page_id));
            assert_eq!(get_ticket(tx, &a, "eng", 2)?.subtasks[0].key(), "ENG-3");
            // Sub-tasks stay out of the page tree too.
            assert!(pages::get_tree(tx, &a, "eng")?.is_empty());

            // A sub-task has no sub-tasks; an epic has no epic; an epic is not a sub-task's parent
            // unless it is not a sub-task itself (an epic may hold sub-tasks).
            for n in [
                NewTicket {
                    kind: Some(TicketType::Subtask),
                    parent: Some("ENG-3".into()),
                    ..new("x")
                },
                NewTicket {
                    kind: Some(TicketType::Epic),
                    epic: Some("ENG-1".into()),
                    ..new("x")
                },
                NewTicket {
                    epic: Some("ENG-2".into()),
                    ..new("x")
                },
            ] {
                assert!(matches!(
                    create_ticket(tx, &a, "eng", n, &web(), 13),
                    Err(Error::Invalid(_))
                ));
            }
            // Patch: same rules.
            let set = |tx: &mut dyn Tx, number, p: TicketPatch| {
                update_ticket(tx, &a, "eng", number, p, &web(), 14)
            };
            assert!(matches!(
                set(
                    tx,
                    1,
                    TicketPatch {
                        epic: Patch::Set("ENG-1".into()),
                        ..Default::default()
                    }
                ),
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                set(
                    tx,
                    3,
                    TicketPatch {
                        kind: Some(TicketType::Task),
                        parent: Patch::Set("ENG-1".into()),
                        ..Default::default()
                    }
                ),
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                set(
                    tx,
                    3,
                    TicketPatch {
                        parent: Patch::Clear,
                        ..Default::default()
                    }
                ),
                Err(Error::Invalid(_))
            ));
            // The epic with a child cannot stop being an epic; the story with a sub-task cannot
            // become a sub-task.
            assert!(matches!(
                set(
                    tx,
                    1,
                    TicketPatch {
                        kind: Some(TicketType::Task),
                        ..Default::default()
                    }
                ),
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                set(
                    tx,
                    2,
                    TicketPatch {
                        kind: Some(TicketType::Subtask),
                        parent: Patch::Set("ENG-1".into()),
                        ..Default::default()
                    }
                ),
                Err(Error::Invalid(_))
            ));
            // A sub-task becoming a task loses its parent; moving it to another parent works.
            let moved = set(
                tx,
                3,
                TicketPatch {
                    parent: Patch::Set("ENG-1".into()),
                    ..Default::default()
                },
            )?;
            assert_eq!(moved.parent.as_ref().unwrap().key(), "ENG-1");
            let task = set(
                tx,
                3,
                TicketPatch {
                    kind: Some(TicketType::Task),
                    ..Default::default()
                },
            )?;
            assert!(task.parent.is_none() && task.page.page.parent_id.is_none());
            let fields: Vec<(String, Option<String>, Option<String>)> = task
                .events
                .iter()
                .map(|e| (e.field.clone(), e.old.clone(), e.new.clone()))
                .collect();
            assert_eq!(
                fields,
                vec![
                    (
                        "parent".to_string(),
                        Some("ENG-2".into()),
                        Some("ENG-1".into())
                    ),
                    ("type".into(), Some("subtask".into()), Some("task".into())),
                    ("parent".into(), Some("ENG-1".into()), None),
                ]
            );
            let _ = epic;
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn each_changed_field_is_one_event_and_status_sets_resolved_at() {
    block_on(async {
        let w = enabled().await;
        let (a, b, c) = (w.alice.clone(), w.bob.clone(), w.carol.clone());
        w.db.write(move |tx| {
            create_ticket(tx, &c, "eng", new("Work"), &web(), 10)?;
            create_ticket(tx, &c, "eng", new("Other"), &web(), 10)?;

            // Viewers cannot edit.
            assert!(matches!(
                update_ticket(tx, &b, "eng", 1, patch_status("Done"), &web(), 20),
                Err(Error::RoleTooLow)
            ));
            // Nothing changes: no event, no write.
            let same = update_ticket(tx, &c, "eng", 1, TicketPatch::default(), &web(), 20)?;
            assert!(same.events.is_empty());
            let same = update_ticket(tx, &c, "eng", 1, patch_status("to do"), &web(), 20)?;
            assert!(same.events.is_empty());

            let patch = TicketPatch {
                status: Some(StatusRef::Name("In progress".into())),
                assignee: Patch::Set("bob".into()),
                priority: Some(Priority::High),
                labels: Some(vec!["UI".into(), "ui".into(), "web".into()]),
                due: Patch::Set("2027-01-31".into()),
                points: Patch::Set(3.0),
                ..TicketPatch::default()
            };
            let v = update_ticket(
                tx,
                &c,
                "eng",
                1,
                patch,
                &Client::key(None, "Claude".into()),
                21,
            )?;
            let events: Vec<(&str, Option<&str>, Option<&str>)> = v
                .events
                .iter()
                .map(|e| (e.field.as_str(), e.old.as_deref(), e.new.as_deref()))
                .collect();
            assert_eq!(
                events,
                vec![
                    ("status", Some("To do"), Some("In progress")),
                    ("assignee", None, Some("bob")),
                    ("priority", Some("medium"), Some("high")),
                    ("due", None, Some("2027-01-31")),
                    ("points", None, Some("3")),
                    ("labels", None, Some("ui,web")),
                ]
            );
            assert!(
                v.events
                    .iter()
                    .all(|e| e.at == 21 && e.actor_via.as_deref() == Some("Claude"))
            );
            assert_eq!(v.events[0].actor_username.as_deref(), Some("carol"));
            assert_eq!(v.labels, vec!["ui", "web"]);
            assert_eq!(v.row.resolved_at, None);
            assert_eq!(v.page.page.version, 1, "field changes make no page version");

            // Done sets resolved_at; leaving Done clears it; the card goes to the column bottom.
            let done = update_ticket(tx, &c, "eng", 1, patch_status("Done"), &web(), 30)?;
            assert_eq!(done.row.resolved_at, Some(30));
            let other_rank = get_ticket(tx, &c, "eng", 2)?.row.rank;
            let back = update_ticket(tx, &c, "eng", 1, patch_status("To do"), &web(), 31)?;
            assert_eq!(back.row.resolved_at, None);
            assert!(back.row.rank > other_rank);

            // Clear fields.
            let cleared = update_ticket(
                tx,
                &c,
                "eng",
                1,
                TicketPatch {
                    assignee: Patch::Clear,
                    due: Patch::Clear,
                    points: Patch::Clear,
                    labels: Some(Vec::new()),
                    ..TicketPatch::default()
                },
                &web(),
                32,
            )?;
            assert!(
                cleared.assignee.is_none()
                    && cleared.row.due.is_none()
                    && cleared.row.points.is_none()
            );
            assert!(cleared.labels.is_empty());
            assert_eq!(cleared.events.len(), 6 + 2 + 4);

            // Validation: nothing is written for a bad value.
            for p in [
                TicketPatch {
                    due: Patch::Set("2026-13-01".into()),
                    ..Default::default()
                },
                TicketPatch {
                    points: Patch::Set(1.25),
                    ..Default::default()
                },
                TicketPatch {
                    assignee: Patch::Set("dave".into()),
                    ..Default::default()
                },
                TicketPatch {
                    status: Some(StatusRef::Id(777)),
                    ..Default::default()
                },
            ] {
                assert!(matches!(
                    update_ticket(tx, &a, "eng", 1, p, &web(), 33),
                    Err(Error::Invalid(_))
                ));
            }
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn assignment_and_status_notify_the_right_people() {
    block_on(async {
        let w = enabled().await;
        let (a, b, c) = (w.alice.clone(), w.bob.clone(), w.carol.clone());
        w.db.write(move |tx| {
            create_ticket(tx, &c, "eng", new("Work"), &web(), 10)?;
            // bob watches; carol (the reporter) and alice (the assignee) get it too.
            let page = get_ticket(tx, &b, "eng", 1)?.row.page_id;
            crate::domain::notify::watch_page(tx, &b, "eng", page)?;
            update_ticket(
                tx,
                &c,
                "eng",
                1,
                TicketPatch {
                    assignee: Patch::Set("alice".into()),
                    ..Default::default()
                },
                &web(),
                20,
            )?;
            let alice_inbox = list_notifications(tx, &a, false, None, None)?;
            let kinds: Vec<NoticeKind> = alice_inbox.items.iter().map(|n| n.kind).collect();
            assert_eq!(kinds, vec![NoticeKind::Assigned]);
            // The watcher is not told about the assignment.
            assert!(
                list_notifications(tx, &b, false, None, None)?
                    .items
                    .is_empty()
            );

            // Assigning yourself tells nobody.
            update_ticket(
                tx,
                &c,
                "eng",
                1,
                TicketPatch {
                    assignee: Patch::Set("me".into()),
                    ..Default::default()
                },
                &web(),
                21,
            )?;
            assert_eq!(
                list_notifications(tx, &c, false, None, None)?.items.len(),
                0
            );

            // A status change tells the watchers, collapsed while unread.
            update_ticket(tx, &c, "eng", 1, patch_status("In progress"), &web(), 22)?;
            update_ticket(tx, &c, "eng", 1, patch_status("In review"), &web(), 23)?;
            let bob_inbox = list_notifications(tx, &b, false, None, None)?;
            assert_eq!(bob_inbox.items.len(), 1);
            assert_eq!(bob_inbox.items[0].kind, NoticeKind::Status);
            assert_eq!(bob_inbox.items[0].created_at, 23);
            // alice (assignee, watching since assigned) has Assigned and Status.
            let kinds: Vec<NoticeKind> = list_notifications(tx, &a, false, None, None)?
                .items
                .iter()
                .map(|n| n.kind)
                .collect();
            assert_eq!(kinds, vec![NoticeKind::Status, NoticeKind::Assigned]);
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn the_prefix_is_fixed_once_a_ticket_exists_and_numbers_are_never_reused() {
    block_on(async {
        let w = enabled().await;
        let a = w.alice.clone();
        w.db.write(move |tx| {
            let t = create_ticket(tx, &a, "eng", new("One"), &web(), 10)?;
            assert!(matches!(
                set_settings(tx, &a, "eng", None, Some("NEW"), &web(), 11),
                Err(Error::Invalid(_))
            ));
            // The same prefix is fine (no change).
            set_settings(tx, &a, "eng", None, Some("eng"), &web(), 11)?;
            pages::delete_page(tx, &a, "eng", t.row.page_id, &web(), 12)?;
            assert!(matches!(get_ticket(tx, &a, "eng", 1), Err(Error::NotFound)));
            pages::restore_page(tx, &a, "eng", t.row.page_id, &web(), 13)?;
            assert_eq!(get_ticket(tx, &a, "eng", 1)?.key, "ENG-1");
            pages::delete_page(tx, &a, "eng", t.row.page_id, &web(), 14)?;
            pages::purge_page(tx, &a, "eng", t.row.page_id, &web(), 15)?;
            let next = create_ticket(tx, &a, "eng", new("Two"), &web(), 16)?;
            assert_eq!(
                next.key, "ENG-2",
                "a purged ticket's number is not handed out again"
            );
            assert!(matches!(
                set_settings(tx, &a, "eng", None, Some("NEW"), &web(), 17),
                Err(Error::Invalid(_))
            ));
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn deleting_a_status_moves_its_tickets() {
    block_on(async {
        let w = enabled().await;
        let a = w.alice.clone();
        w.db.write(move |tx| {
            let review = list_statuses(tx, &a, "eng")?[2].clone();
            let todo = list_statuses(tx, &a, "eng")?[0].clone();
            let done = list_statuses(tx, &a, "eng")?[3].clone();
            for t in ["A", "B"] {
                create_ticket(
                    tx,
                    &a,
                    "eng",
                    NewTicket {
                        status: Some(StatusRef::Id(review.id)),
                        ..new(t)
                    },
                    &web(),
                    10,
                )?;
            }
            create_ticket(tx, &a, "eng", new("C"), &web(), 10)?;
            // It has tickets, so it needs somewhere to move them.
            assert!(matches!(
                delete_status(tx, &a, "eng", review.id, None, &web(), 11),
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                delete_status(tx, &a, "eng", review.id, Some(review.id), &web(), 11),
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                delete_status(tx, &a, "eng", review.id, Some(99999), &web(), 11),
                Err(Error::NotFound)
            ));
            delete_status(tx, &a, "eng", review.id, Some(done.id), &web(), 12)?;
            for n in [1, 2] {
                let t = get_ticket(tx, &a, "eng", n)?;
                assert_eq!(t.status.id, done.id);
                assert_eq!(t.row.resolved_at, Some(12));
                assert_eq!(t.events.last().map(|e| e.field.as_str()), Some("status"));
            }
            let ranks: Vec<f64> = [1, 2]
                .iter()
                .map(|n| get_ticket(tx, &a, "eng", *n).unwrap().row.rank)
                .collect();
            assert!(
                ranks[0] < ranks[1],
                "the cards keep their order at the bottom"
            );
            assert_eq!(get_ticket(tx, &a, "eng", 3)?.status.id, todo.id);

            // Recategorising a status rewrites resolved_at for the tickets in it.
            let shipped =
                create_status(tx, &a, "eng", "Shipped", StatusCategory::Done, &web(), 13)?;
            update_ticket(
                tx,
                &a,
                "eng",
                3,
                TicketPatch {
                    status: Some(StatusRef::Id(shipped.id)),
                    ..Default::default()
                },
                &web(),
                14,
            )?;
            assert_eq!(get_ticket(tx, &a, "eng", 3)?.row.resolved_at, Some(14));
            update_status(
                tx,
                &a,
                "eng",
                shipped.id,
                None,
                Some(StatusCategory::InProgress),
                &web(),
                15,
            )?;
            assert_eq!(get_ticket(tx, &a, "eng", 3)?.row.resolved_at, None);
            update_status(
                tx,
                &a,
                "eng",
                shipped.id,
                None,
                Some(StatusCategory::Done),
                &web(),
                16,
            )?;
            assert_eq!(get_ticket(tx, &a, "eng", 3)?.row.resolved_at, Some(16));
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn lists_filter_sort_and_page() {
    block_on(async {
        let w = enabled().await;
        let (a, b, c, d) = (
            w.alice.clone(),
            w.bob.clone(),
            w.carol.clone(),
            w.dave.clone(),
        );
        w.db.write(move |tx| {
            let mk =
                |tx: &mut dyn Tx, n: NewTicket, t: i64| create_ticket(tx, &c, "eng", n, &web(), t);
            mk(
                tx,
                NewTicket {
                    kind: Some(TicketType::Epic),
                    ..new("Platform")
                },
                10,
            )?; // ENG-1
            mk(
                tx,
                NewTicket {
                    kind: Some(TicketType::Bug),
                    priority: Some(Priority::Highest),
                    assignee: Some("bob".into()),
                    labels: vec!["api".into()],
                    due: Some("2027-03-01".into()),
                    points: Some(5.0),
                    epic: Some("ENG-1".into()),
                    ..new("Crash on login")
                },
                11,
            )?; // ENG-2
            mk(
                tx,
                NewTicket {
                    priority: Some(Priority::Low),
                    assignee: Some("carol".into()),
                    labels: vec!["api".into(), "ui".into()],
                    due: Some("2027-01-01".into()),
                    points: Some(1.5),
                    status: Some(StatusRef::Name("Done".into())),
                    ..new("Update docs")
                },
                12,
            )?; // ENG-3
            mk(
                tx,
                NewTicket {
                    points: Some(8.0),
                    ..new("100% done_ list")
                },
                13,
            )?; // ENG-4
            mk(
                tx,
                NewTicket {
                    kind: Some(TicketType::Subtask),
                    parent: Some("ENG-2".into()),
                    ..new("Repro")
                },
                14,
            )?; // ENG-5
            let keys = |tx: &mut dyn Tx, f: TicketFilter| -> Result<Vec<String>> {
                Ok(list_tickets(tx, &b, "eng", &f)?
                    .items
                    .iter()
                    .map(TicketSummary::key)
                    .collect())
            };
            let f = TicketFilter::default;
            assert_eq!(keys(tx, f())?.len(), 5);
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        assignee: Some("bob".into()),
                        ..f()
                    }
                )?,
                ["ENG-2"]
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        assignee: Some("none".into()),
                        ..f()
                    }
                )?
                .len(),
                3
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        category: Some("done".into()),
                        ..f()
                    }
                )?,
                ["ENG-3"]
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        category: Some("open".into()),
                        ..f()
                    }
                )?
                .len(),
                4
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        status: Some("done".into()),
                        ..f()
                    }
                )?,
                ["ENG-3"]
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        kind: Some("bug,epic".into()),
                        sort: Some("key".into()),
                        order: Some("asc".into()),
                        ..f()
                    }
                )?,
                ["ENG-1", "ENG-2"]
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        label: Some("API".into()),
                        sort: Some("key".into()),
                        ..f()
                    }
                )?,
                ["ENG-3", "ENG-2"]
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        priority: Some("highest".into()),
                        ..f()
                    }
                )?,
                ["ENG-2"]
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        epic: Some("ENG-1".into()),
                        ..f()
                    }
                )?,
                ["ENG-2"]
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        parent: Some("ENG-2".into()),
                        ..f()
                    }
                )?,
                ["ENG-5"]
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        q: Some("LOGIN".into()),
                        ..f()
                    }
                )?,
                ["ENG-2"]
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        q: Some("100%".into()),
                        ..f()
                    }
                )?,
                ["ENG-4"]
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        q: Some("%".into()),
                        ..f()
                    }
                )?,
                ["ENG-4"]
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        sprint: Some("backlog".into()),
                        category: Some("todo".into()),
                        ..f()
                    }
                )?
                .len(),
                4
            );
            assert!(
                keys(
                    tx,
                    TicketFilter {
                        sprint: Some("active".into()),
                        ..f()
                    }
                )?
                .is_empty()
            );

            // Sorts: priority highest first, due soonest first with empty last, points biggest first.
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        sort: Some("priority".into()),
                        limit: Some(2),
                        ..f()
                    }
                )?,
                ["ENG-2", "ENG-1"]
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        sort: Some("due".into()),
                        ..f()
                    }
                )?[..2],
                ["ENG-3", "ENG-2"]
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        sort: Some("points".into()),
                        ..f()
                    }
                )?[..3],
                ["ENG-4", "ENG-2", "ENG-3"]
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        sort: Some("points".into()),
                        order: Some("asc".into()),
                        ..f()
                    }
                )?[..2],
                ["ENG-3", "ENG-2"]
            );
            assert_eq!(
                keys(
                    tx,
                    TicketFilter {
                        sort: Some("key".into()),
                        ..f()
                    }
                )?[0],
                "ENG-5"
            );
            assert_eq!(
                keys(tx, f())?[..2],
                ["ENG-1", "ENG-2"],
                "rank order is the default"
            );

            // Paging by cursor.
            let p1 = list_tickets(
                tx,
                &b,
                "eng",
                &TicketFilter {
                    sort: Some("key".into()),
                    order: Some("asc".into()),
                    limit: Some(2),
                    ..f()
                },
            )?;
            assert_eq!(
                p1.items.iter().map(TicketSummary::key).collect::<Vec<_>>(),
                ["ENG-1", "ENG-2"]
            );
            let p2 = list_tickets(
                tx,
                &b,
                "eng",
                &TicketFilter {
                    sort: Some("key".into()),
                    order: Some("asc".into()),
                    limit: Some(2),
                    cursor: p1.next_cursor.clone(),
                    ..f()
                },
            )?;
            assert_eq!(
                p2.items.iter().map(TicketSummary::key).collect::<Vec<_>>(),
                ["ENG-3", "ENG-4"]
            );
            let p3 = list_tickets(
                tx,
                &b,
                "eng",
                &TicketFilter {
                    sort: Some("key".into()),
                    order: Some("asc".into()),
                    limit: Some(2),
                    cursor: p2.next_cursor.clone(),
                    ..f()
                },
            )?;
            assert_eq!(p3.items.len(), 1);
            assert!(p3.next_cursor.is_none());

            // Bad input is refused, a hidden space is not found.
            for bad in [
                TicketFilter {
                    sort: Some("name".into()),
                    ..f()
                },
                TicketFilter {
                    order: Some("up".into()),
                    ..f()
                },
                TicketFilter {
                    category: Some("x".into()),
                    ..f()
                },
                TicketFilter {
                    kind: Some("chore".into()),
                    ..f()
                },
                TicketFilter {
                    priority: Some("urgent".into()),
                    ..f()
                },
                TicketFilter {
                    status: Some("Nope".into()),
                    ..f()
                },
                TicketFilter {
                    assignee: Some("ghost".into()),
                    ..f()
                },
                TicketFilter {
                    cursor: Some("bogus".into()),
                    ..f()
                },
                TicketFilter {
                    sprint: Some("soon".into()),
                    ..f()
                },
            ] {
                assert!(
                    matches!(list_tickets(tx, &b, "eng", &bad), Err(Error::Invalid(_))),
                    "{bad:?}"
                );
            }
            assert!(matches!(
                list_tickets(tx, &d, "eng", &f()),
                Err(Error::NotFound)
            ));

            // My tickets: across spaces, mine only, open or all.
            create_ticket(tx, &a, "hr", new("never"), &web(), 20).unwrap_err();
            set_settings(tx, &a, "hr", Some(true), None, &web(), 20)?;
            set_member_role(tx, &a, "hr", "carol", Role::Viewer, &web(), 20)?;
            create_ticket(
                tx,
                &a,
                "hr",
                NewTicket {
                    assignee: Some("carol".into()),
                    ..new("Hire")
                },
                &web(),
                21,
            )?;
            let mine = my_tickets(tx, &c, &f())?;
            assert_eq!(
                mine.items
                    .iter()
                    .map(TicketSummary::key)
                    .collect::<Vec<_>>(),
                ["HR-1", "ENG-3"]
            );
            let open = my_tickets(
                tx,
                &c,
                &TicketFilter {
                    category: Some("open".into()),
                    ..f()
                },
            )?;
            assert_eq!(open.items.len(), 1);
            Ok(())
        })
        .await
        .unwrap();
    });
}
