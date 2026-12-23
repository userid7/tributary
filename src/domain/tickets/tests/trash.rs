//! A ticket is a page underneath: it is watched and moved to the trash like one.

use super::*;
use crate::domain::notify;

fn new(title: &str) -> NewTicket {
    NewTicket {
        title: title.into(),
        markdown: "details".into(),
        ..NewTicket::default()
    }
}

fn keys(tx: &mut dyn Tx, who: &User) -> Result<Vec<String>> {
    let page = list_tickets(tx, who, "eng", &TicketFilter::default())?;
    Ok(page.items.iter().map(TicketSummary::key).collect())
}

#[test]
fn a_ticket_is_watched_and_trashed_like_a_page() {
    block_on(async {
        let w = enabled().await;
        let (a, b, c, d) = (
            w.alice.clone(),
            w.bob.clone(),
            w.carol.clone(),
            w.dave.clone(),
        );
        w.db.write(move |tx| {
            let t = create_ticket(tx, &c, "eng", new("Login fails"), &web(), 10)?;
            let id = t.page.page.id;

            // Any reader watches and unwatches; a reader without a role cannot.
            notify::watch_page(tx, &b, "eng", id)?;
            assert!(get_ticket(tx, &b, "eng", 1)?.page.watch.you);
            notify::unwatch_page(tx, &b, "eng", id)?;
            assert!(!get_ticket(tx, &b, "eng", 1)?.page.watch.you);
            assert!(notify::watch_page(tx, &d, "eng", id).is_err());

            // A viewer cannot trash it; an editor can.
            assert!(matches!(
                pages::delete_page(tx, &b, "eng", id, &web(), 20),
                Err(Error::RoleTooLow)
            ));
            pages::delete_page(tx, &c, "eng", id, &web(), 21)?;
            assert!(matches!(get_ticket(tx, &c, "eng", 1), Err(Error::NotFound)));
            assert!(keys(tx, &c)?.is_empty());

            // Only a space admin sees the trash, with the key, and restores.
            assert!(matches!(
                pages::list_trash(tx, &c, "eng"),
                Err(Error::RoleTooLow)
            ));
            let trash = pages::list_trash(tx, &a, "eng")?;
            assert_eq!(trash.len(), 1);
            assert_eq!(trash[0].key.as_deref(), Some("ENG-1"));
            assert!(matches!(
                pages::restore_page(tx, &c, "eng", id, &web(), 22),
                Err(Error::RoleTooLow)
            ));
            pages::restore_page(tx, &a, "eng", id, &web(), 23)?;
            assert_eq!(keys(tx, &c)?, ["ENG-1"]);
            assert!(pages::list_trash(tx, &a, "eng")?.is_empty());
            Ok(())
        })
        .await
        .unwrap();
    });
}
