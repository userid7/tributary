//! Bulk edit (SPEC section 17.6e): the same change to many tickets, all or nothing, with the
//! events, notices and permissions of single edits.

use super::*;
use crate::domain::notify::list_notifications;
use crate::store::NoticeKind;

fn make(tx: &mut dyn Tx, who: &User, n: usize) -> Result<()> {
    for i in 1..=n {
        let new = NewTicket {
            title: format!("Ticket {i}"),
            ..NewTicket::default()
        };
        create_ticket(tx, who, "eng", new, &web(), 10)?;
    }
    Ok(())
}

fn status(name: &str) -> BulkChange {
    BulkChange::Set(BulkSet {
        status: Some(StatusRef::Name(name.into())),
        ..BulkSet::default()
    })
}

fn state(tx: &mut dyn Tx, who: &User, n: i64) -> Result<(String, Option<String>, Priority)> {
    let v = get_ticket(tx, who, "eng", n)?;
    Ok((
        v.status.name,
        v.assignee.map(|a| a.username),
        v.row.priority,
    ))
}

fn events(tx: &mut dyn Tx, who: &User, n: i64, field: &str) -> Result<usize> {
    Ok(get_ticket(tx, who, "eng", n)?
        .events
        .iter()
        .filter(|e| e.field == field)
        .count())
}

#[test]
fn one_change_goes_through_the_single_edit_path_for_each_ticket() {
    block_on(async {
        let w = enabled().await;
        let (a, c) = (w.alice.clone(), w.carol.clone());
        w.db.write(move |tx| {
            make(tx, &c, 4)?;
            // Alice watches ENG-1 and ENG-2: a status change reaches her as it would one by one.
            for n in [1, 2] {
                let id = get_ticket(tx, &c, "eng", n)?.page.page.id;
                notify::watch_page(tx, &a, "eng", id)?;
            }
            let agent = Client::key(None, "Claude".into());
            let done = bulk_update(tx, &c, "eng", &[1, 2, 3], status("In review"), &agent, 20)?;
            assert_eq!(done, [1, 2, 3]);
            for n in [1, 2, 3] {
                assert_eq!(state(tx, &c, n)?.0, "In review");
                let v = get_ticket(tx, &c, "eng", n)?;
                let ev = v.events.iter().find(|e| e.field == "status").unwrap();
                assert_eq!(
                    (ev.old.as_deref(), ev.new.as_deref(), ev.at),
                    (Some("To do"), Some("In review"), 20)
                );
                assert_eq!(ev.actor_via.as_deref(), Some("Claude"));
            }
            assert_eq!(state(tx, &c, 4)?.0, "To do");
            let kinds: Vec<NoticeKind> = list_notifications(tx, &a, false, None, None)?
                .items
                .iter()
                .map(|i| i.kind)
                .collect();
            assert_eq!(kinds.len(), 2, "one status notice per watched ticket");
            assert!(kinds.iter().all(|k| *k == NoticeKind::Status));

            // Assignee, priority and sprint go the same way; a change to the same value writes nothing.
            let set = BulkSet {
                assignee: Patch::Set("bob".into()),
                priority: Some(Priority::High),
                ..BulkSet::default()
            };
            bulk_update(
                tx,
                &c,
                "eng",
                &[1, 4],
                BulkChange::Set(set.clone()),
                &web(),
                30,
            )?;
            assert_eq!(state(tx, &c, 1)?.1.as_deref(), Some("bob"));
            assert_eq!(state(tx, &c, 4)?.2, Priority::High);
            bulk_update(tx, &c, "eng", &[1], BulkChange::Set(set), &web(), 31)?;
            assert_eq!(events(tx, &c, 1, "assignee")?, 1);
            assert_eq!(events(tx, &c, 1, "priority")?, 1);
            // bob was assigned, so he has an "assigned" notice for each ticket
            let bob = tx.user_by_name("bob")?.unwrap();
            let assigned = list_notifications(tx, &bob, false, None, None)?
                .items
                .iter()
                .filter(|i| i.kind == NoticeKind::Assigned)
                .count();
            assert_eq!(assigned, 2);

            // Clearing: no assignee, no sprint.
            let clear = BulkSet {
                assignee: Patch::Clear,
                sprint: Patch::Clear,
                ..BulkSet::default()
            };
            bulk_update(tx, &c, "eng", &[1, 4], BulkChange::Set(clear), &web(), 32)?;
            assert_eq!(state(tx, &c, 1)?.1, None);
            // The same number twice counts once.
            let done = bulk_update(tx, &c, "eng", &[2, 2], status("Done"), &web(), 33)?;
            assert_eq!(done, [2]);
            assert_eq!(events(tx, &c, 2, "status")?, 2);
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn all_or_nothing_and_the_refusal_names_the_ticket() {
    block_on(async {
        let w = enabled().await;
        let c = w.carol.clone();
        w.db.write(move |tx| {
            make(tx, &c, 3)?;
            // A ticket that does not exist refuses the whole batch.
            let err = bulk_update(tx, &c, "eng", &[1, 2, 9], status("Done"), &web(), 20).unwrap_err();
            assert!(
                matches!(&err, Error::BadRequest(m) if m.contains("ENG-9 was not found") && m.contains("Nothing was changed")),
                "{err}"
            );
            // A status the space does not have refuses at the first ticket.
            let err = bulk_update(tx, &c, "eng", &[2, 3], status("Nope"), &web(), 20).unwrap_err();
            assert!(
                matches!(&err, Error::BadRequest(m) if m.contains("ENG-2: There is no such status")),
                "{err}"
            );
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn a_refusal_in_the_middle_rolls_everything_back() {
    block_on(async {
        let w = enabled().await;
        let c = w.carol.clone();
        let db = w.db.clone();
        db.write(move |tx| make(tx, &c, 3)).await.unwrap();
        let c = w.carol.clone();
        // Make ENG-3 an epic with a child, so changing it to a sub-task-only state is not the point:
        // use a sprint the space does not have, which is refused per ticket only when it is applied.
        let result = db
            .write({
                let c = c.clone();
                move |tx| {
                    let set = BulkSet {
                        status: Some(StatusRef::Name("Done".into())),
                        sprint: Patch::Set(SprintRef::Id(99)),
                        ..BulkSet::default()
                    };
                    bulk_update(tx, &c, "eng", &[1, 2], BulkChange::Set(set), &web(), 20)
                }
            })
            .await;
        assert!(matches!(&result, Err(Error::BadRequest(m)) if m.contains("ENG-1:")));
        // Nothing stuck: no ticket changed and no event was written.
        db.read(move |tx| {
            for n in [1, 2, 3] {
                assert_eq!(state(tx, &c, n)?.0, "To do");
                assert_eq!(events(tx, &c, n, "status")?, 0);
            }
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn who_may_and_how_many() {
    block_on(async {
        let w = enabled().await;
        let (b, c, d) = (w.bob.clone(), w.carol.clone(), w.dave.clone());
        w.db.write(move |tx| {
            make(tx, &c, 2)?;
            assert!(matches!(
                bulk_update(tx, &b, "eng", &[1], status("Done"), &web(), 20),
                Err(Error::RoleTooLow)
            ));
            assert!(matches!(
                bulk_update(tx, &b, "eng", &[1], BulkChange::Trash, &web(), 20),
                Err(Error::RoleTooLow)
            ));
            assert!(matches!(
                bulk_update(tx, &d, "eng", &[1], status("Done"), &web(), 20),
                Err(Error::NotFound)
            ));
            assert!(matches!(
                bulk_update(tx, &c, "eng", &[], status("Done"), &web(), 20),
                Err(Error::Invalid(m)) if m.contains("at least one")
            ));
            assert!(matches!(
                bulk_update(tx, &c, "eng", &[1], BulkChange::Set(BulkSet::default()), &web(), 20),
                Err(Error::Invalid(m)) if m.contains("Choose what to change")
            ));
            // 101 is too many; 100 is fine.
            let too_many: Vec<i64> = (1..=101).collect();
            assert!(matches!(
                bulk_update(tx, &c, "eng", &too_many, status("Done"), &web(), 20),
                Err(Error::Invalid(m)) if m.contains("at most 100")
            ));
            make(tx, &c, 98)?;
            let hundred: Vec<i64> = (1..=100).collect();
            let done = bulk_update(tx, &c, "eng", &hundred, status("Done"), &web(), 21)?;
            assert_eq!(done.len(), 100);
            assert_eq!(state(tx, &c, 100)?.0, "Done");
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn trash_moves_the_tickets_and_their_subtasks_and_is_all_or_nothing() {
    block_on(async {
        let w = enabled().await;
        let (a, c) = (w.alice.clone(), w.carol.clone());
        w.db.write(move |tx| {
            make(tx, &c, 3)?;
            let sub = NewTicket {
                title: "Sub".into(),
                kind: Some(TicketType::Subtask),
                parent: Some("ENG-1".into()),
                ..NewTicket::default()
            };
            create_ticket(tx, &c, "eng", sub, &web(), 11)?; // ENG-4, under ENG-1

            // One missing ticket and nothing goes.
            assert!(bulk_update(tx, &c, "eng", &[1, 9], BulkChange::Trash, &web(), 20).is_err());
            let live = |tx: &mut dyn Tx| -> Result<Vec<String>> {
                Ok(list_tickets(tx, &c, "eng", &TicketFilter::default())?
                    .items
                    .iter()
                    .map(TicketSummary::key)
                    .collect())
            };
            assert_eq!(live(tx)?.len(), 4);

            // A ticket together with its own sub-task is fine.
            let done = bulk_update(tx, &c, "eng", &[1, 4, 3], BulkChange::Trash, &web(), 21)?;
            assert_eq!(done, [1, 4, 3]);
            assert_eq!(live(tx)?, ["ENG-2"]);
            let trash = pages::list_trash(tx, &a, "eng")?;
            assert_eq!(
                trash
                    .iter()
                    .filter_map(|t| t.key.clone())
                    .collect::<Vec<_>>()
                    .len(),
                2,
                "ENG-1 (with its sub-task) and ENG-3 are trash roots"
            );
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn a_rank_sent_with_a_status_change_puts_the_card_back_where_it_was() {
    block_on(async {
        let w = enabled().await;
        let c = w.carol.clone();
        w.db.write(move |tx| {
            make(tx, &c, 4)?;
            let rank =
                |tx: &mut dyn Tx, n| -> Result<f64> { Ok(get_ticket(tx, &c, "eng", n)?.row.rank) };
            let before = [rank(tx, 1)?, rank(tx, 2)?];
            bulk_update(tx, &c, "eng", &[1, 2], status("Done"), &web(), 20)?;
            // Without ranks the cards go to the bottom.
            bulk_update(tx, &c, "eng", &[2], status("To do"), &web(), 21)?;
            assert!(rank(tx, 2)? > rank(tx, 4)?);
            bulk_update(tx, &c, "eng", &[2], status("Done"), &web(), 22)?;
            let undo = |ranks: [(i64, f64); 2]| {
                BulkChange::Set(BulkSet {
                    status: Some(StatusRef::Name("To do".into())),
                    ranks: ranks.into(),
                    ..BulkSet::default()
                })
            };
            let back = undo([(1, before[0]), (2, before[1])]);
            bulk_update(tx, &c, "eng", &[1, 2], back, &web(), 23)?;
            assert_eq!([rank(tx, 1)?, rank(tx, 2)?], before);
            // A card already in the column keeps its place.
            let stray = undo([(1, 1.0), (2, 2.0)]);
            bulk_update(tx, &c, "eng", &[1, 2], stray, &web(), 24)?;
            assert_eq!([rank(tx, 1)?, rank(tx, 2)?], before);
            // Ranks go with a status change only.
            let wrong = BulkChange::Set(BulkSet {
                priority: Some(Priority::High),
                ranks: [(1, 1.0)].into(),
                ..BulkSet::default()
            });
            assert!(matches!(
                bulk_update(tx, &c, "eng", &[1], wrong, &web(), 25),
                Err(Error::Invalid(m)) if m.contains("status change")
            ));
            assert_eq!(state(tx, &c, 1)?.2, Priority::Medium);
            Ok(())
        })
        .await
        .unwrap();
    });
}
