//! Links between tickets (SPEC section 17.6d): kinds, same space, history on both sides, the
//! trash, and `blocked_by` in list rows.

use super::*;
use crate::store::LinkKind;

fn new(title: &str) -> NewTicket {
    NewTicket {
        title: title.into(),
        ..NewTicket::default()
    }
}

fn make(tx: &mut dyn Tx, who: &User, space: &str, n: usize) -> Result<()> {
    for i in 1..=n {
        create_ticket(tx, who, space, new(&format!("Ticket {i}")), &web(), 10)?;
    }
    Ok(())
}

fn phrases(tx: &mut dyn Tx, who: &User, n: i64) -> Result<Vec<String>> {
    Ok(get_ticket(tx, who, "eng", n)?
        .links
        .iter()
        .map(|l| format!("{} {}", l.phrase(), l.ticket.key()))
        .collect())
}

fn link_events(
    tx: &mut dyn Tx,
    who: &User,
    n: i64,
) -> Result<Vec<(Option<String>, Option<String>)>> {
    Ok(get_ticket(tx, who, "eng", n)?
        .events
        .into_iter()
        .filter(|e| e.field == "link")
        .map(|e| (e.old, e.new))
        .collect())
}

#[test]
fn kinds_read_both_ways_and_write_an_event_on_each_ticket() {
    block_on(async {
        let w = enabled().await;
        let (b, c) = (w.bob.clone(), w.carol.clone());
        w.db.write(move |tx| {
            make(tx, &c, "eng", 3)?;
            let agent = Client::key(None, "Claude".into());
            link_tickets(tx, &c, "ENG-1", "ENG-2", LinkKind::Blocks, &agent, 20)?;
            link_tickets(tx, &c, "ENG-1", "ENG-3", LinkKind::Relates, &web(), 21)?;
            link_tickets(tx, &c, "eng-3", "ENG-2", LinkKind::Duplicates, &web(), 22)?;

            assert_eq!(phrases(tx, &c, 1)?, ["blocks ENG-2", "relates to ENG-3"]);
            assert_eq!(
                phrases(tx, &c, 2)?,
                ["is blocked by ENG-1", "is duplicated by ENG-3"]
            );
            assert_eq!(
                phrases(tx, &c, 3)?,
                ["relates to ENG-1", "duplicates ENG-2"]
            );

            // One `link` event on each side, with the key mark of the agent that made it.
            assert_eq!(
                link_events(tx, &c, 2)?,
                [
                    (None, Some("is blocked by ENG-1".into())),
                    (None, Some("is duplicated by ENG-3".into()))
                ]
            );
            let first = get_ticket(tx, &c, "eng", 1)?;
            let ev = first.events.iter().find(|e| e.field == "link").unwrap();
            assert_eq!(ev.new.as_deref(), Some("blocks ENG-2"));
            assert_eq!(ev.actor_via.as_deref(), Some("Claude"));
            assert_eq!(ev.at, 20);

            // Viewers see links.
            assert_eq!(phrases(tx, &b, 1)?.len(), 2);
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn the_rules_same_space_no_self_link_no_repeat_no_reverse_and_who_may() {
    block_on(async {
        let w = enabled().await;
        let (a, b, c, d) = (
            w.alice.clone(),
            w.bob.clone(),
            w.carol.clone(),
            w.dave.clone(),
        );
        w.db.write(move |tx| {
            set_settings(tx, &a, "hr", Some(true), None, &web(), 5)?;
            make(tx, &c, "eng", 2)?;
            create_ticket(tx, &a, "hr", new("Hire"), &web(), 10)?;
            let link = |tx: &mut dyn Tx, who: &User, f: &str, t: &str, k| {
                link_tickets(tx, who, f, t, k, &web(), 30)
            };

            assert!(matches!(
                link(tx, &c, "ENG-1", "ENG-1", LinkKind::Blocks),
                Err(Error::Invalid(m)) if m.contains("itself")
            ));
            // Another space, a missing number and text that is no key are one answer.
            for to in ["HR-1", "ENG-9", "nonsense"] {
                assert!(
                    matches!(
                        link(tx, &c, "ENG-1", to, LinkKind::Blocks),
                        Err(Error::Invalid(m)) if m.contains("joins two tickets of one space")
                    ),
                    "{to}"
                );
            }

            link(tx, &c, "ENG-1", "ENG-2", LinkKind::Blocks)?;
            let again = link(tx, &c, "ENG-1", "ENG-2", LinkKind::Blocks).unwrap_err();
            assert!(matches!(&again, Error::BadRequest(m) if m.contains("ENG-1 already blocks ENG-2")));
            let reverse = link(tx, &c, "ENG-2", "ENG-1", LinkKind::Blocks).unwrap_err();
            assert!(
                matches!(&reverse, Error::BadRequest(m) if m.contains("ENG-1 already blocks ENG-2") && m.contains("Remove that link"))
            );
            // Another kind on the same pair is fine, and `relates` has no direction.
            link(tx, &c, "ENG-2", "ENG-1", LinkKind::Relates)?;
            assert!(link(tx, &c, "ENG-1", "ENG-2", LinkKind::Relates).is_err());

            // Viewers cannot, people without a role do not know the ticket exists.
            assert!(matches!(
                link(tx, &b, "ENG-1", "ENG-2", LinkKind::Duplicates),
                Err(Error::RoleTooLow)
            ));
            assert!(matches!(
                link(tx, &d, "ENG-1", "ENG-2", LinkKind::Duplicates),
                Err(Error::NotFound)
            ));
            assert!(matches!(
                unlink_tickets(tx, &b, "ENG-1", "ENG-2", LinkKind::Blocks, &web(), 31),
                Err(Error::RoleTooLow)
            ));
            assert_eq!(phrases(tx, &c, 1)?, ["blocks ENG-2", "relates to ENG-2"]);

            // Tickets off: links are refused like other edits.
            set_settings(tx, &a, "eng", Some(false), None, &web(), 32)?;
            assert!(matches!(
                link(tx, &c, "ENG-1", "ENG-2", LinkKind::Duplicates),
                Err(Error::Invalid(m)) if m.contains("turned off")
            ));
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn unlinking_removes_both_sides_and_says_what_is_missing() {
    block_on(async {
        let w = enabled().await;
        let c = w.carol.clone();
        w.db.write(move |tx| {
            make(tx, &c, "eng", 2)?;
            link_tickets(tx, &c, "ENG-1", "ENG-2", LinkKind::Blocks, &web(), 20)?;
            link_tickets(tx, &c, "ENG-2", "ENG-1", LinkKind::Relates, &web(), 21)?;

            // The wrong way round for `blocks` is a missing link; `relates` is found either way.
            let missing = unlink_tickets(tx, &c, "ENG-2", "ENG-1", LinkKind::Blocks, &web(), 22)
                .unwrap_err();
            assert!(matches!(&missing, Error::BadRequest(m) if m.contains("There is no link \"ENG-2 blocks ENG-1\"")));
            unlink_tickets(tx, &c, "ENG-1", "ENG-2", LinkKind::Relates, &web(), 23)?;
            assert_eq!(phrases(tx, &c, 1)?, ["blocks ENG-2"]);
            unlink_tickets(tx, &c, "ENG-1", "ENG-2", LinkKind::Blocks, &web(), 24)?;
            assert!(phrases(tx, &c, 1)?.is_empty());
            assert!(phrases(tx, &c, 2)?.is_empty());

            // The history keeps the whole story on both tickets.
            assert_eq!(
                link_events(tx, &c, 1)?,
                [
                    (None, Some("blocks ENG-2".into())),
                    (None, Some("relates to ENG-2".into())),
                    (Some("relates to ENG-2".into()), None),
                    (Some("blocks ENG-2".into()), None),
                ]
            );
            assert_eq!(link_events(tx, &c, 2)?.len(), 4);
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn the_trash_hides_links_and_restoring_brings_them_back() {
    block_on(async {
        let w = enabled().await;
        let (a, c) = (w.alice.clone(), w.carol.clone());
        w.db.write(move |tx| {
            make(tx, &c, "eng", 2)?;
            link_tickets(tx, &c, "ENG-1", "ENG-2", LinkKind::Blocks, &web(), 20)?;
            let page = get_ticket(tx, &c, "eng", 1)?.page.page.id;
            assert_eq!(blocked_by(tx, &c, "ENG-2")?, ["ENG-1"]);

            pages::delete_page(tx, &c, "eng", page, &web(), 21)?;
            assert!(phrases(tx, &c, 2)?.is_empty());
            assert!(blocked_by(tx, &c, "ENG-2")?.is_empty());
            // A trashed ticket cannot be linked to.
            assert!(link_tickets(tx, &c, "ENG-2", "ENG-1", LinkKind::Relates, &web(), 22).is_err());

            pages::restore_page(tx, &a, "eng", page, &web(), 23)?;
            assert_eq!(phrases(tx, &c, 2)?, ["is blocked by ENG-1"]);
            assert_eq!(blocked_by(tx, &c, "ENG-2")?, ["ENG-1"]);
            Ok(())
        })
        .await
        .unwrap();
    });
}

fn blocked_by(tx: &mut dyn Tx, who: &User, key: &str) -> Result<Vec<String>> {
    let page = list_tickets(tx, who, "eng", &TicketFilter::default())?;
    Ok(page
        .items
        .into_iter()
        .find(|s| s.key() == key)
        .unwrap()
        .blocked_by)
}

#[test]
fn list_rows_name_the_open_tickets_that_block_them() {
    block_on(async {
        let w = enabled().await;
        let c = w.carol.clone();
        w.db.write(move |tx| {
            make(tx, &c, "eng", 4)?;
            // ENG-1 and ENG-2 block ENG-3; ENG-4 only relates to it.
            link_tickets(tx, &c, "ENG-1", "ENG-3", LinkKind::Blocks, &web(), 20)?;
            link_tickets(tx, &c, "ENG-2", "ENG-3", LinkKind::Blocks, &web(), 20)?;
            link_tickets(tx, &c, "ENG-4", "ENG-3", LinkKind::Relates, &web(), 20)?;
            assert_eq!(blocked_by(tx, &c, "ENG-3")?, ["ENG-1", "ENG-2"]);
            assert!(blocked_by(tx, &c, "ENG-1")?.is_empty());
            assert!(blocked_by(tx, &c, "ENG-4")?.is_empty());

            // A done blocker no longer blocks.
            let patch = TicketPatch {
                status: Some(StatusRef::Name("Done".into())),
                ..TicketPatch::default()
            };
            update_ticket(tx, &c, "eng", 1, patch, &web(), 30)?;
            assert_eq!(blocked_by(tx, &c, "ENG-3")?, ["ENG-2"]);

            // The blocked ticket itself done: no marker.
            let patch = TicketPatch {
                status: Some(StatusRef::Name("Done".into())),
                ..TicketPatch::default()
            };
            update_ticket(tx, &c, "eng", 3, patch, &web(), 31)?;
            assert!(blocked_by(tx, &c, "ENG-3")?.is_empty());
            Ok(())
        })
        .await
        .unwrap();
    });
}
