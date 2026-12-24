//! Velocity and cumulative flow (SPEC section 17.9).

use super::*;
use crate::domain::tickets::reports::{FlowDay, Velocity};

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

fn sprint(tx: &mut dyn Tx, who: &User, name: &str) -> Result<i64> {
    Ok(
        create_sprint(tx, who, "eng", name, "", Some(D0), Some("2026-01-09"))?
            .sprint
            .id,
    )
}

fn rows(v: &Velocity) -> Vec<(&str, f64, f64)> {
    v.sprints
        .iter()
        .map(|r| (r.sprint.name.as_str(), r.committed, r.completed))
        .collect()
}

#[test]
fn velocity_compares_the_start_scope_with_what_was_done_at_the_close() {
    block_on(async {
        let w = enabled().await;
        let (c, b, d) = (w.carol.clone(), w.bob.clone(), w.dave.clone());
        w.db.write(move |tx| {
            let s = sprint(tx, &c, "Sprint 1")?;
            // In the sprint before it starts: 3 and 5 points.
            create_ticket(
                tx,
                &c,
                "eng",
                ticket("One", Some(3.0), Some(s)),
                &web(),
                at(-2, 1),
            )?;
            create_ticket(
                tx,
                &c,
                "eng",
                ticket("Two", Some(5.0), Some(s)),
                &web(),
                at(-2, 2),
            )?;
            start_sprint(tx, &c, "eng", s, &web(), at(0, 100))?;
            // Not closed yet: nothing to report.
            assert!(velocity(tx, &b, "eng")?.sprints.is_empty());
            // Day 1: ENG-1 done. Day 2: Late (2 points) joins. Day 3: ENG-2 leaves the sprint.
            // Day 4: Late done. ENG-3 never finishes and goes to the backlog at the close.
            update_ticket(tx, &c, "eng", 1, status("Done"), &web(), at(1, 5))?;
            create_ticket(
                tx,
                &c,
                "eng",
                ticket("Late", Some(2.0), Some(s)),
                &web(),
                at(2, 5),
            )?;
            create_ticket(
                tx,
                &c,
                "eng",
                ticket("Open", Some(4.0), Some(s)),
                &web(),
                at(2, 6),
            )?;
            update_ticket(
                tx,
                &c,
                "eng",
                2,
                TicketPatch {
                    sprint: Patch::Clear,
                    ..TicketPatch::default()
                },
                &web(),
                at(3, 5),
            )?;
            update_ticket(tx, &c, "eng", 3, status("Done"), &web(), at(4, 5))?;
            close_sprint(tx, &c, "eng", s, MoveTo::Backlog, &web(), at(5, 0))?;

            let v = velocity(tx, &b, "eng")?;
            assert_eq!(v.unit, "points");
            // Committed 3 + 5 (Late and Open came later); completed ENG-1 and Late: 3 + 2. ENG-2 left
            // the sprint, Open moved to the backlog at the close.
            assert_eq!(rows(&v), [("Sprint 1", 8.0, 5.0)]);
            assert_eq!(v.sprints[0].sprint.closed_at, Some(at(5, 0)));
            assert!(matches!(velocity(tx, &d, "eng"), Err(Error::NotFound)));
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn velocity_counts_tickets_when_no_ticket_has_points_and_keeps_the_last_seven() {
    block_on(async {
        let w = enabled().await;
        let (c, b) = (w.carol.clone(), w.bob.clone());
        w.db.write(move |tx| {
            for i in 1..=8 {
                let s = sprint(tx, &c, &format!("Sprint {i}"))?;
                create_ticket(tx, &c, "eng", ticket("A", None, Some(s)), &web(), at(-2, i))?;
                create_ticket(tx, &c, "eng", ticket("B", None, Some(s)), &web(), at(-2, i))?;
                start_sprint(tx, &c, "eng", s, &web(), at(0, i))?;
                // The first ticket of every sprint is done by the close; the second moves on.
                let first = 2 * (i - 1) + 1;
                update_ticket(tx, &c, "eng", first, status("Done"), &web(), at(1, i))?;
                close_sprint(tx, &c, "eng", s, MoveTo::Backlog, &web(), at(2, i))?;
            }
            let v = velocity(tx, &b, "eng")?;
            assert_eq!(v.unit, "count");
            let names: Vec<_> = v.sprints.iter().map(|r| r.sprint.name.as_str()).collect();
            assert_eq!(
                names,
                [
                    "Sprint 2", "Sprint 3", "Sprint 4", "Sprint 5", "Sprint 6", "Sprint 7",
                    "Sprint 8"
                ]
            );
            assert!(
                v.sprints
                    .iter()
                    .all(|r| r.committed == 2.0 && r.completed == 1.0)
            );
            // Nothing is reported for a space with no closed sprint.
            Ok(())
        })
        .await
        .unwrap();
    });
}

fn counts(days: &[FlowDay]) -> Vec<(i64, i64, i64)> {
    days.iter()
        .map(|d| (d.todo, d.in_progress, d.done))
        .collect()
}

#[test]
fn flow_counts_tickets_per_category_by_day_and_leaves_trashed_ones_out() {
    block_on(async {
        let w = enabled().await;
        let (c, b, d) = (w.carol.clone(), w.bob.clone(), w.dave.clone());
        w.db.write(move |tx| {
            // Day 0: ENG-1 created. Day 1: ENG-2 created, ENG-1 in progress. Day 2: ENG-1 done.
            // Day 3: ENG-1 reopened (In review is in progress), ENG-3 created and trashed.
            create_ticket(tx, &c, "eng", ticket("One", None, None), &web(), at(0, 10))?;
            create_ticket(tx, &c, "eng", ticket("Two", None, None), &web(), at(1, 10))?;
            update_ticket(tx, &c, "eng", 1, status("In progress"), &web(), at(1, 20))?;
            update_ticket(tx, &c, "eng", 1, status("Done"), &web(), at(2, 20))?;
            update_ticket(tx, &c, "eng", 1, status("In review"), &web(), at(3, 20))?;
            let gone = create_ticket(tx, &c, "eng", ticket("Gone", None, None), &web(), at(3, 30))?;
            crate::domain::pages::delete_page(tx, &c, "eng", gone.page.page.id, &web(), at(3, 40))?;

            let today = date_from_days_of(at(3, 100));
            let f = flow(tx, &b, "eng", Some(14), at(3, 100), Some(&today))?;
            assert_eq!(f.len(), 14);
            assert_eq!(f.last().unwrap().date, "2026-01-08");
            assert_eq!(f[0].date, "2025-12-26");
            // The last four days (Jan 5 to 8): the trashed ticket is in none of them.
            assert_eq!(
                counts(&f[10..]),
                [(1, 0, 0), (1, 1, 0), (1, 0, 1), (1, 1, 0)]
            );
            // Before the first ticket: all zero.
            assert_eq!(counts(&f[..10]), vec![(0, 0, 0); 10]);

            // The default is 30 days, and only 14, 30 and 90 are allowed.
            assert_eq!(flow(tx, &b, "eng", None, at(3, 100), None)?.len(), 30);
            assert_eq!(flow(tx, &b, "eng", Some(90), at(3, 100), None)?.len(), 90);
            for bad in [0, 7, 365] {
                assert!(matches!(
                    flow(tx, &b, "eng", Some(bad), at(3, 100), None),
                    Err(Error::BadRequest(_))
                ));
            }
            assert!(matches!(
                flow(tx, &d, "eng", None, at(3, 100), None),
                Err(Error::NotFound)
            ));
            Ok(())
        })
        .await
        .unwrap();
    });
}

fn date_from_days_of(secs: i64) -> String {
    crate::domain::tickets::sprints::date_from_days(secs.div_euclid(86_400))
}

#[test]
fn flow_ends_on_the_askers_day_and_reads_it_as_of_now() {
    block_on(async {
        let w = enabled().await;
        let (c, b) = (w.carol.clone(), w.bob.clone());
        w.db.write(move |tx| {
            create_ticket(
                tx,
                &c,
                "eng",
                ticket("One", None, None),
                &web(),
                at(0, 3600),
            )?;
            // 23:00 UTC on Jan 5: east of UTC it is already Jan 6, and the series ends there.
            let now = at(0, 23 * 3600);
            let east = flow(tx, &b, "eng", Some(14), now, Some("2026-01-06"))?;
            assert_eq!(east.last().unwrap().date, "2026-01-06");
            assert_eq!(east.last().unwrap().todo, 1);
            // A day more than one off the server's is a bad request, as for the burndown.
            assert!(matches!(
                flow(tx, &b, "eng", Some(14), now, Some("2026-01-08")),
                Err(Error::BadRequest(_))
            ));
            assert!(matches!(
                flow(tx, &b, "eng", Some(14), now, Some("soon")),
                Err(Error::BadRequest(_))
            ));
            Ok(())
        })
        .await
        .unwrap();
    });
}
