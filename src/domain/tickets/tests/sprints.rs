//! Sprints, the backlog filters and the burndown.

use super::*;
use crate::store::SprintState;

const D0: &str = "2026-01-05";

/// A second of the given day (day 0 is 2026-01-05, a Monday).
fn at(day: i64, secs: i64) -> i64 {
    crate::domain::tickets::sprints::days_from_date(D0) * 86_400 + day * 86_400 + secs
}

fn ticket(title: &str, points: Option<f64>, sprint: Option<i64>) -> NewTicket {
    NewTicket {
        title: title.into(),
        points,
        sprint: sprint.map(SprintRef::Id),
        ..NewTicket::default()
    }
}

fn status(name: &str) -> TicketPatch {
    TicketPatch {
        status: Some(StatusRef::Name(name.into())),
        ..TicketPatch::default()
    }
}

fn make_sprint(
    tx: &mut dyn Tx,
    who: &User,
    name: &str,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<i64> {
    Ok(create_sprint(tx, who, "eng", name, "", from, to)?.sprint.id)
}

fn series(b: &Burndown) -> Vec<f64> {
    b.days.iter().map(|d| d.1).collect()
}

#[test]
fn date_arithmetic_round_trips() {
    for d in [
        "1970-01-01",
        "2000-02-29",
        "2026-12-31",
        "2024-03-01",
        "1999-12-31",
    ] {
        assert_eq!(
            crate::domain::tickets::sprints::date_from_days(
                crate::domain::tickets::sprints::days_from_date(d)
            ),
            d
        );
    }
    assert_eq!(
        crate::domain::tickets::sprints::days_from_date("1970-01-02"),
        1
    );
    assert_eq!(
        crate::domain::tickets::sprints::days_from_date("2026-01-06")
            - crate::domain::tickets::sprints::days_from_date(D0),
        1
    );
}

#[test]
fn sprints_are_created_edited_started_and_closed_by_editors() {
    block_on(async {
        let w = enabled().await;
        let (a, b, c, d) = (
            w.alice.clone(),
            w.bob.clone(),
            w.carol.clone(),
            w.dave.clone(),
        );
        w.db.write(move |tx| {
            assert!(matches!(
                create_sprint(tx, &b, "eng", "S1", "", None, None),
                Err(Error::RoleTooLow)
            ));
            assert!(matches!(
                create_sprint(tx, &d, "eng", "S1", "", None, None),
                Err(Error::NotFound)
            ));
            assert!(
                matches!(
                    create_sprint(tx, &a, "hr", "S1", "", None, None),
                    Err(Error::Invalid(_)),
                ),
                "tickets are off in hr"
            );
            for bad in [
                ("", None, None),
                ("S", Some("2026-02-30"), None),
                ("S", Some("2026-01-09"), Some("2026-01-05")),
                ("S", Some("2026-01-01"), Some("2028-01-01")),
            ] {
                assert!(
                    matches!(
                        create_sprint(tx, &c, "eng", bad.0, "", bad.1, bad.2),
                        Err(Error::Invalid(_))
                    ),
                    "{bad:?}"
                );
            }
            let s1 = make_sprint(tx, &c, "Sprint 1", Some(D0), Some("2026-01-09"))?;
            let s2 = make_sprint(tx, &c, "Sprint 2", None, None)?;
            assert!(
                matches!(
                    create_sprint(tx, &c, "eng", "sprint 1", "", None, None),
                    Err(Error::Invalid(_))
                ),
                "names are unique, ignoring case"
            );

            // Edit: rename, goal, dates; a viewer reads.
            let v = update_sprint(
                tx,
                &c,
                "eng",
                s2,
                SprintPatch {
                    name: Some("Next".into()),
                    goal: Some("Ship it".into()),
                    starts_on: Patch::Set("2026-01-12".into()),
                    ends_on: Patch::Set("2026-01-16".into()),
                },
            )?;
            assert_eq!(
                (v.sprint.name.as_str(), v.sprint.goal.as_str()),
                ("Next", "Ship it")
            );
            assert_eq!(list_sprints(tx, &b, "eng")?.len(), 2);

            // Tickets: one open with points, one done.
            let t1 = create_ticket(tx, &c, "eng", ticket("A", Some(3.0), Some(s1)), &web(), 10)?;
            create_ticket(tx, &c, "eng", ticket("B", Some(2.0), Some(s1)), &web(), 10)?;
            update_ticket(tx, &c, "eng", 2, status("Done"), &web(), 11)?;
            create_ticket(tx, &c, "eng", ticket("C", None, None), &web(), 10)?;
            assert_eq!(t1.row.sprint_id, Some(s1));
            let totals = list_sprints(tx, &b, "eng")?[0].totals;
            assert_eq!(
                (
                    totals.tickets,
                    totals.done_tickets,
                    totals.points,
                    totals.done_points
                ),
                (2, 1, 5.0, 2.0)
            );

            // Starting: needs dates, one active at a time, planned only.
            let undated = make_sprint(tx, &c, "Undated", None, None)?;
            assert!(matches!(
                start_sprint(tx, &c, "eng", undated, &web(), 20),
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                start_sprint(tx, &b, "eng", s1, &web(), 20),
                Err(Error::RoleTooLow)
            ));
            let started = start_sprint(tx, &c, "eng", s1, &web(), 20)?;
            assert_eq!(started.sprint.state, SprintState::Active);
            assert!(matches!(
                start_sprint(tx, &c, "eng", s1, &web(), 21),
                Err(Error::Invalid(_))
            ));
            assert!(
                matches!(
                    start_sprint(tx, &c, "eng", s2, &web(), 21),
                    Err(Error::Invalid(_))
                ),
                "one active sprint"
            );
            assert!(
                matches!(
                    update_sprint(
                        tx,
                        &c,
                        "eng",
                        s1,
                        SprintPatch {
                            starts_on: Patch::Clear,
                            ..SprintPatch::default()
                        }
                    ),
                    Err(Error::Invalid(_))
                ),
                "an active sprint keeps its dates"
            );

            // The filters: active, backlog (open tickets with no sprint), by name.
            let keys = |tx: &mut dyn Tx, sprint: &str| -> Result<Vec<String>> {
                let f = TicketFilter {
                    sprint: Some(sprint.into()),
                    ..TicketFilter::default()
                };
                Ok(list_tickets(tx, &a, "eng", &f)?
                    .items
                    .iter()
                    .map(TicketSummary::key)
                    .collect())
            };
            assert_eq!(keys(tx, "active")?, ["ENG-1", "ENG-2"]);
            assert_eq!(keys(tx, "backlog")?, ["ENG-3"]);
            assert_eq!(keys(tx, "sprint 1")?, ["ENG-1", "ENG-2"]);
            assert_eq!(keys(tx, &s2.to_string())?, Vec::<String>::new());

            // Patch: closed sprints are refused, others fine, clearing works.
            let p = |s: Patch<SprintRef>| TicketPatch {
                sprint: s,
                ..TicketPatch::default()
            };
            let t = update_ticket(
                tx,
                &c,
                "eng",
                3,
                p(Patch::Set(SprintRef::Id(s2))),
                &web(),
                22,
            )?;
            assert_eq!(t.sprint.as_ref().map(|s| s.name.as_str()), Some("Next"));
            assert!(matches!(
                update_ticket(
                    tx,
                    &c,
                    "eng",
                    3,
                    p(Patch::Set(SprintRef::Id(9999))),
                    &web(),
                    22
                ),
                Err(Error::Invalid(_))
            ));
            let t = update_ticket(tx, &c, "eng", 3, p(Patch::Clear), &web(), 23)?;
            assert_eq!(t.row.sprint_id, None);
            assert_eq!(t.events.iter().filter(|e| e.field == "sprint").count(), 2);

            // Closing: only the active one; unfinished tickets go where the closer says.
            assert!(matches!(
                close_sprint(tx, &c, "eng", s2, MoveTo::Backlog, &web(), 30),
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                close_sprint(tx, &c, "eng", s1, MoveTo::Sprint(s1), &web(), 30),
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                close_sprint(tx, &c, "eng", s1, MoveTo::Sprint(9999), &web(), 30),
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                close_sprint(tx, &b, "eng", s1, MoveTo::Backlog, &web(), 30),
                Err(Error::RoleTooLow)
            ));
            let closed = close_sprint(tx, &c, "eng", s1, MoveTo::Sprint(s2), &web(), 30)?;
            assert_eq!(
                (closed.sprint.state, closed.sprint.closed_at),
                (SprintState::Closed, Some(30))
            );
            assert_eq!(
                (closed.totals.tickets, closed.totals.done_tickets),
                (1, 1),
                "the done ticket stays"
            );
            assert_eq!(get_ticket(tx, &a, "eng", 1)?.row.sprint_id, Some(s2));
            assert_eq!(get_ticket(tx, &a, "eng", 2)?.row.sprint_id, Some(s1));
            assert!(
                matches!(
                    update_ticket(
                        tx,
                        &c,
                        "eng",
                        3,
                        p(Patch::Set(SprintRef::Id(s1))),
                        &web(),
                        31
                    ),
                    Err(Error::Invalid(_))
                ),
                "a closed sprint takes no tickets"
            );
            assert!(matches!(
                update_sprint(
                    tx,
                    &c,
                    "eng",
                    s1,
                    SprintPatch {
                        goal: Some("x".into()),
                        ..SprintPatch::default()
                    }
                ),
                Err(Error::Invalid(_))
            ));
            // A started sprint can now be followed by another, and back to the backlog works.
            start_sprint(tx, &c, "eng", s2, &web(), 32)?;
            close_sprint(tx, &c, "eng", s2, MoveTo::Backlog, &web(), 33)?;
            assert_eq!(get_ticket(tx, &a, "eng", 1)?.row.sprint_id, None);

            let actions: Vec<String> = audit_actions(tx)
                .into_iter()
                .filter(|a| a.starts_with("sprint."))
                .collect();
            assert_eq!(
                actions,
                [
                    "sprint.started",
                    "sprint.closed",
                    "sprint.started",
                    "sprint.closed"
                ]
            );
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn a_renamed_sprint_or_status_keeps_one_name_in_the_history() {
    block_on(async {
        let w = enabled().await;
        let (a, c) = (w.alice.clone(), w.carol.clone());
        w.db.write(move |tx| {
            let s = make_sprint(tx, &c, "Old", Some(D0), Some("2026-01-09"))?;
            create_ticket(tx, &c, "eng", ticket("A", None, Some(s)), &web(), 10)?;
            update_ticket(
                tx,
                &c,
                "eng",
                1,
                TicketPatch {
                    sprint: Patch::Clear,
                    ..TicketPatch::default()
                },
                &web(),
                11,
            )?;
            update_ticket(tx, &c, "eng", 1, status("In review"), &web(), 12)?;
            update_sprint(
                tx,
                &c,
                "eng",
                s,
                SprintPatch {
                    name: Some("New".into()),
                    ..SprintPatch::default()
                },
            )?;
            let review = list_statuses(tx, &a, "eng")?[2].id;
            update_status(tx, &a, "eng", review, Some("QA"), None, &web(), 13)?;
            let t = get_ticket(tx, &a, "eng", 1)?;
            let ev: Vec<_> = t
                .events
                .iter()
                .map(|e| (e.field.as_str(), e.old.as_deref(), e.new.as_deref()))
                .collect();
            assert_eq!(
                ev,
                [
                    ("sprint", Some("New"), None),
                    ("status", Some("To do"), Some("QA"))
                ]
            );
            Ok(())
        })
        .await
        .unwrap();
    });
}

/// Sprint 5 to 9 January: ENG-1 (3 points) and ENG-2 (5) are in it before it starts.
async fn sprint_with_two_tickets() -> (World, i64) {
    let w = enabled().await;
    let c = w.carol.clone();
    let s =
        w.db.write(move |tx| {
            let s = make_sprint(tx, &c, "Sprint 1", Some(D0), Some("2026-01-09"))?;
            create_ticket(
                tx,
                &c,
                "eng",
                ticket("One", Some(3.0), Some(s)),
                &web(),
                at(-2, 10),
            )?;
            create_ticket(
                tx,
                &c,
                "eng",
                ticket("Two", Some(5.0), Some(s)),
                &web(),
                at(-2, 10),
            )?;
            start_sprint(tx, &c, "eng", s, &web(), at(0, 100))?;
            Ok(s)
        })
        .await
        .unwrap();
    (w, s)
}

#[test]
fn the_burndown_follows_done_scope_added_mid_sprint_reopening_and_points() {
    block_on(async {
        let (w, s) = sprint_with_two_tickets().await;
        let (c, b) = (w.carol.clone(), w.bob.clone());
        w.db.write(move |tx| {
            // Day 0: a ticket added on the start day is part of the starting scope.
            create_ticket(
                tx,
                &c,
                "eng",
                ticket("Zero", Some(1.0), Some(s)),
                &web(),
                at(0, 200),
            )?;
            // Day 1: ENG-1 done. Day 2: scope added. Day 3: ENG-1 reopened, ENG-2 shrinks.
            update_ticket(tx, &c, "eng", 1, status("Done"), &web(), at(1, 50))?;
            create_ticket(
                tx,
                &c,
                "eng",
                ticket("Late", Some(2.0), Some(s)),
                &web(),
                at(2, 50),
            )?;
            update_ticket(tx, &c, "eng", 1, status("In progress"), &web(), at(3, 50))?;
            update_ticket(
                tx,
                &c,
                "eng",
                2,
                TicketPatch {
                    points: Patch::Set(3.0),
                    ..TicketPatch::default()
                },
                &web(),
                at(3, 60),
            )?;
            let bd = burndown(tx, &b, "eng", s, at(3, 5000), None)?;
            assert_eq!(bd.unit, "points");
            assert_eq!(bd.total, 9.0);
            // End of day: 9, 6 (ENG-1 done), 8 (+2), 9 (ENG-1 back: +3, ENG-2 5 to 3: -2).
            assert_eq!(series(&bd), [9.0, 6.0, 8.0, 9.0]);
            assert_eq!(bd.days[0].0, "2026-01-05");
            assert_eq!(bd.days[3].0, "2026-01-08");
            // The ideal line covers every day and ends at zero.
            let ideal: Vec<f64> = bd.ideal.iter().map(|d| d.1).collect();
            assert_eq!(ideal, [9.0, 6.8, 4.5, 2.3, 0.0]);
            assert_eq!(bd.ideal.last().unwrap().0, "2026-01-09");

            // Later: today after the end date shows only the sprint's days.
            let bd = burndown(tx, &b, "eng", s, at(30, 0), None)?;
            assert_eq!(bd.days.len(), 5);
            // Before the start: no actual days yet, the total still reads.
            let bd = burndown(tx, &b, "eng", s, at(-1, 0), None)?;
            assert!(bd.days.is_empty());
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn a_sprint_without_points_burns_down_by_count() {
    block_on(async {
        let w = enabled().await;
        let (c, b) = (w.carol.clone(), w.bob.clone());
        w.db.write(move |tx| {
            let s = make_sprint(tx, &c, "S", Some(D0), Some("2026-01-07"))?;
            for t in ["a", "b", "c"] {
                create_ticket(tx, &c, "eng", ticket(t, None, Some(s)), &web(), at(-1, 0))?;
            }
            start_sprint(tx, &c, "eng", s, &web(), at(0, 5))?;
            update_ticket(tx, &c, "eng", 1, status("Done"), &web(), at(1, 5))?;
            let bd = burndown(tx, &b, "eng", s, at(2, 9), None)?;
            assert_eq!((bd.unit, bd.total), ("count", 3.0));
            assert_eq!(series(&bd), [3.0, 2.0, 2.0]);
            // A point appearing later switches the unit; the sprint has points now.
            update_ticket(
                tx,
                &c,
                "eng",
                2,
                TicketPatch {
                    points: Patch::Set(4.0),
                    ..TicketPatch::default()
                },
                &web(),
                at(2, 1),
            )?;
            assert_eq!(burndown(tx, &b, "eng", s, at(2, 9), None)?.unit, "points");
            // An undated sprint has no burndown; another space's id is not found.
            let u = make_sprint(tx, &c, "U", None, None)?;
            assert!(matches!(
                burndown(tx, &b, "eng", u, 1, None),
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                burndown(tx, &b, "eng", 9999, 1, None),
                Err(Error::NotFound)
            ));
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn a_closed_sprint_keeps_its_unfinished_work_in_the_report() {
    block_on(async {
        let (w, s) = sprint_with_two_tickets().await;
        let (c, b) = (w.carol.clone(), w.bob.clone());
        w.db.write(move |tx| {
            update_ticket(tx, &c, "eng", 1, status("Done"), &web(), at(1, 50))?;
            close_sprint(tx, &c, "eng", s, MoveTo::Backlog, &web(), at(2, 50))?;
            // ENG-2 left for the backlog at close, yet the report still shows it open.
            let bd = burndown(tx, &b, "eng", s, at(9, 0), None)?;
            assert_eq!(series(&bd), [8.0, 5.0, 5.0], "days stop at the close day");
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn the_burndown_ends_on_the_askers_today_when_it_is_within_a_day_of_the_server() {
    block_on(async {
        let (w, s) = sprint_with_two_tickets().await;
        let (c, b) = (w.carol.clone(), w.bob.clone());
        w.db.write(move |tx| {
            // ENG-1 is done on day 1; ENG-2 shrinks from 5 to 2 points on day 3, an hour before "now".
            update_ticket(tx, &c, "eng", 1, status("Done"), &web(), at(1, 50))?;
            let shrink = TicketPatch {
                points: Patch::Set(2.0),
                ..TicketPatch::default()
            };
            update_ticket(tx, &c, "eng", 2, shrink, &web(), at(3, 60))?;
            let now = at(3, 5000); // 2026-01-08, 01:23 in UTC
            let mut on = |today: Option<&str>| burndown(tx, &b, "eng", s, now, today);

            // No date: today is the server's UTC day, as before.
            assert_eq!(series(&on(None)?), [8.0, 5.0, 5.0, 2.0]);
            assert_eq!(series(&on(Some("2026-01-08"))?), [8.0, 5.0, 5.0, 2.0]);
            // East of UTC the asker's day is already the 9th: one more day, with the state as it is now.
            let east = on(Some("2026-01-09"))?;
            assert_eq!(series(&east), [8.0, 5.0, 5.0, 2.0, 2.0]);
            assert_eq!(east.days.last().unwrap().0, "2026-01-09");
            // West of UTC it is still the 7th: the series stops there, and that day reads as of now.
            let west = on(Some("2026-01-07"))?;
            assert_eq!(series(&west), [8.0, 5.0, 2.0]);
            assert_eq!(west.days.last().unwrap().0, "2026-01-07");
            // More than a day away, or not a date: refused with a message that says why.
            for far in ["2026-01-10", "2026-01-06"] {
                let Err(Error::BadRequest(msg)) = on(Some(far)) else {
                    panic!("{far} should be refused");
                };
                assert!(
                    msg.contains("within one day") && msg.contains("2026-01-08"),
                    "{msg}"
                );
            }
            assert!(matches!(on(Some("tomorrow")), Err(Error::BadRequest(_))));
            assert!(matches!(on(Some("2026-13-40")), Err(Error::BadRequest(_))));
            Ok(())
        })
        .await
        .unwrap();
    });
}
