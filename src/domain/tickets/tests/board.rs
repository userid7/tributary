//! Moving cards and ranking them (SPEC section 17.1, board order).

use super::*;
use crate::domain::notify::list_notifications;
use crate::store::NoticeKind;

fn todo() -> StatusRef {
    StatusRef::Name("To do".into())
}

/// `n` tickets in To do, numbered 1..=n, ranks 1024, 2048, ...
fn make(tx: &mut dyn Tx, who: &User, space: &str, n: usize) -> Result<()> {
    for i in 1..=n {
        create_ticket(
            tx,
            who,
            space,
            NewTicket {
                title: format!("Card {i}"),
                ..NewTicket::default()
            },
            &web(),
            10,
        )?;
    }
    Ok(())
}

fn column(tx: &mut dyn Tx, who: &User, status: &str) -> Result<Vec<String>> {
    let f = TicketFilter {
        status: Some(status.into()),
        ..TicketFilter::default()
    };
    Ok(list_tickets(tx, who, "eng", &f)?
        .items
        .iter()
        .map(TicketSummary::key)
        .collect())
}

fn rank(tx: &mut dyn Tx, number: i64) -> Result<f64> {
    Ok(tx.ticket_by_number(SpaceId(1), number)?.unwrap().rank)
}

#[test]
fn a_card_goes_between_two_others_to_the_top_the_bottom_and_into_an_empty_column() {
    block_on(async {
        let w = enabled().await;
        let (a, b, c) = (w.alice.clone(), w.bob.clone(), w.carol.clone());
        w.db.write(move |tx| {
            make(tx, &c, "eng", 4)?;
            let mv = |tx: &mut dyn Tx, n, to: &StatusRef, before, after| {
                move_ticket(tx, &c, "eng", n, to, before, after, &web(), 20)
            };
            // Between ENG-1 and ENG-2: the midpoint rank.
            mv(tx, 4, &todo(), Some("ENG-2"), Some("ENG-1"))?;
            assert_eq!(rank(tx, 4)?, 1536.0);
            assert_eq!(
                column(tx, &c, "To do")?,
                ["ENG-1", "ENG-4", "ENG-2", "ENG-3"]
            );
            // Only `after`: right below it, ahead of the next card.
            mv(tx, 3, &todo(), None, Some("ENG-1"))?;
            assert_eq!(rank(tx, 3)?, (1024.0 + 1536.0) / 2.0);
            assert_eq!(
                column(tx, &c, "To do")?,
                ["ENG-1", "ENG-3", "ENG-4", "ENG-2"]
            );
            // Only `before` the first card: the top.
            mv(tx, 2, &todo(), Some("ENG-1"), None)?;
            assert!(rank(tx, 2)? < rank(tx, 1)?);
            assert_eq!(
                column(tx, &c, "To do")?,
                ["ENG-2", "ENG-1", "ENG-3", "ENG-4"]
            );
            // Only `before` a middle card: between its upper neighbour and it.
            mv(tx, 4, &todo(), Some("ENG-1"), None)?;
            assert_eq!(
                column(tx, &c, "To do")?,
                ["ENG-2", "ENG-4", "ENG-1", "ENG-3"]
            );
            // After the last card, and with no neighbour at all: the bottom.
            mv(tx, 2, &todo(), None, Some("ENG-3"))?;
            assert_eq!(
                column(tx, &c, "To do")?,
                ["ENG-4", "ENG-1", "ENG-3", "ENG-2"]
            );
            mv(tx, 4, &todo(), None, None)?;
            assert_eq!(
                column(tx, &c, "To do")?,
                ["ENG-1", "ENG-3", "ENG-2", "ENG-4"]
            );
            // Into an empty column, with a status by id too.
            let review = list_statuses(tx, &c, "eng")?[2].clone();
            let t = mv(tx, 1, &StatusRef::Id(review.id), None, None)?;
            assert_eq!(t.status.name, "In review");
            assert_eq!(column(tx, &c, "In review")?, ["ENG-1"]);
            assert_eq!(column(tx, &c, "To do")?, ["ENG-3", "ENG-2", "ENG-4"]);
            // Roles: editors move, viewers do not, and the card must exist.
            assert!(matches!(
                move_ticket(tx, &b, "eng", 1, &todo(), None, None, &web(), 21),
                Err(Error::RoleTooLow)
            ));
            assert!(matches!(
                move_ticket(tx, &a, "eng", 99, &todo(), None, None, &web(), 21),
                Err(Error::NotFound)
            ));
            assert!(matches!(
                move_ticket(
                    tx,
                    &a,
                    "eng",
                    1,
                    &StatusRef::Id(9999),
                    None,
                    None,
                    &web(),
                    21
                ),
                Err(Error::Invalid(_))
            ));
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn a_gap_under_a_billionth_renumbers_the_column() {
    block_on(async {
        let w = enabled().await;
        let c = w.carol.clone();
        w.db.write(move |tx| {
            make(tx, &c, "eng", 3)?;
            // Squeeze ENG-3 between ENG-1 and ENG-2 by setting ranks that are 1e-10 apart.
            for (n, r) in [(1, 5.0), (2, 5.0 + 1e-10), (3, 9000.0)] {
                let mut row = tx.ticket_by_number(SpaceId(1), n)?.unwrap();
                row.rank = r;
                tx.save_ticket(&row)?;
            }
            move_ticket(
                tx,
                &c,
                "eng",
                3,
                &todo(),
                Some("ENG-2"),
                Some("ENG-1"),
                &web(),
                20,
            )?;
            assert_eq!(column(tx, &c, "To do")?, ["ENG-1", "ENG-3", "ENG-2"]);
            let ranks = [rank(tx, 1)?, rank(tx, 3)?, rank(tx, 2)?];
            assert_eq!(ranks, [1024.0, 1536.0, 2048.0]);
            // A drop in the wrong order is refused, not guessed at.
            assert!(matches!(
                move_ticket(
                    tx,
                    &c,
                    "eng",
                    3,
                    &todo(),
                    Some("ENG-1"),
                    Some("ENG-2"),
                    &web(),
                    21
                ),
                Err(Error::Invalid(_))
            ));
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn neighbours_must_be_in_this_space_in_the_target_column_and_not_the_card_itself() {
    block_on(async {
        let w = enabled().await;
        let (a, c) = (w.alice.clone(), w.carol.clone());
        w.db.write(move |tx| {
            // HR has tickets on too, with its own ENG-like key.
            set_settings(tx, &a, "hr", Some(true), Some("HRX"), &web(), 5)?;
            make(tx, &a, "hr", 1)?;
            make(tx, &c, "eng", 2)?;
            let review = StatusRef::Name("In review".into());
            for (before, after) in [
                (Some("HRX-1"), None),
                (None, Some("HRX-1")),
                (Some("ENG-9"), None),
            ] {
                assert!(
                    matches!(
                        move_ticket(tx, &c, "eng", 1, &todo(), before, after, &web(), 20),
                        Err(Error::Invalid(_))
                    ),
                    "{before:?} {after:?}"
                );
            }
            // A neighbour in another column, or the card itself, is refused too.
            assert!(matches!(
                move_ticket(tx, &c, "eng", 1, &review, Some("ENG-2"), None, &web(), 20),
                Err(Error::Invalid(_))
            ));
            assert!(matches!(
                move_ticket(tx, &c, "eng", 1, &todo(), Some("ENG-1"), None, &web(), 20),
                Err(Error::Invalid(_))
            ));
            // Nothing changed.
            assert_eq!(column(tx, &c, "To do")?, ["ENG-1", "ENG-2"]);
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn a_move_to_another_column_writes_the_same_event_and_notice_as_a_patch() {
    block_on(async {
        let w = enabled().await;
        let (a, c) = (w.alice.clone(), w.carol.clone());
        w.db.write(move |tx| {
            make(tx, &a, "eng", 1)?;
            let done = StatusRef::Name("Done".into());
            let t = move_ticket(tx, &c, "eng", 1, &done, None, None, &web(), 20)?;
            assert_eq!(t.status.name, "Done");
            assert_eq!(t.row.resolved_at, Some(20));
            let ev: Vec<_> = t
                .events
                .iter()
                .map(|e| (e.field.as_str(), e.new.clone()))
                .collect();
            assert_eq!(ev, [("status", Some("Done".to_string()))]);
            let kinds: Vec<NoticeKind> = list_notifications(tx, &a, false, None, None)?
                .items
                .iter()
                .map(|n| n.kind)
                .collect();
            assert_eq!(kinds, [NoticeKind::Status]);

            // Back to To do clears resolved_at; a move inside the column writes no event.
            let t = move_ticket(tx, &c, "eng", 1, &todo(), None, None, &web(), 21)?;
            assert_eq!(t.row.resolved_at, None);
            let n = t.events.len();
            let t = move_ticket(tx, &c, "eng", 1, &todo(), None, None, &web(), 22)?;
            assert_eq!(t.events.len(), n);
            Ok(())
        })
        .await
        .unwrap();
    });
}
