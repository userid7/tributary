//! A ticket key in `[[links]]`, in search and in the quick switcher.

use super::*;
use crate::domain::search;

fn new(title: &str) -> NewTicket {
    NewTicket {
        title: title.into(),
        markdown: "Users cannot sign in".into(),
        ..NewTicket::default()
    }
}

#[test]
fn a_key_in_a_wiki_link_opens_the_ticket_for_anyone_who_can_see_it() {
    block_on(async {
        let w = enabled().await;
        let (a, b, c) = (w.alice.clone(), w.bob.clone(), w.carol.clone());
        w.db.write(move |tx| {
            set_settings(tx, &a, "hr", Some(true), None, &web(), 3)?;
            let eng = create_ticket(tx, &c, "eng", new("Login fails"), &web(), 10)?;
            let hr = create_ticket(tx, &a, "hr", new("Onboarding"), &web(), 11)?;
            assert_eq!((eng.key.as_str(), hr.key.as_str()), ("ENG-1", "HR-1"));

            let notes = pages::create_page(
                tx,
                &c,
                "eng",
                None,
                "Notes",
                "See [[ENG-1]], [[eng-1]], [[HR-1]] and [[ENG-9]].",
                "",
                &web(),
                12,
            )?;
            let ticket_href = format!("/s/eng/p/{}", eng.page.page.id.0);
            let hr_href = format!("/s/hr/p/{}", hr.page.page.id.0);

            // Carol and Bob see the ENG ticket as a link, the HR one (no role) and the missing one not.
            for who in [&c, &b] {
                let html = pages::get_page(tx, who, "eng", notes.page.id)?.html;
                assert_eq!(html.matches(&ticket_href).count(), 2, "{html}");
                assert!(!html.contains(&hr_href), "{html}");
            }
            // Alice is a site admin and sees both.
            let html = pages::get_page(tx, &a, "eng", notes.page.id)?.html;
            assert!(html.contains(&hr_href), "{html}");

            // The link is a backlink on the ticket for a reader who can see the page.
            let t = get_ticket(tx, &b, "eng", 1)?;
            assert_eq!(t.page.linked_from.len(), 1);
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn search_and_recent_changes_mark_tickets_and_leave_pages_alone() {
    block_on(async {
        let w = enabled().await;
        let (b, c) = (w.bob.clone(), w.carol.clone());
        w.db.write(move |tx| {
            create_ticket(tx, &c, "eng", new("Login fails"), &web(), 10)?;
            pages::create_page(
                tx,
                &c,
                "eng",
                None,
                "Login notes",
                "How login works",
                "",
                &web(),
                11,
            )?;

            // By words and by key: the ticket carries its key and type, the page carries nothing.
            let hits = search::search(tx, &b, "login", None, None, None)?.results;
            let ticket = hits.iter().find(|h| h.title == "Login fails").unwrap();
            let t = ticket.ticket.as_ref().unwrap();
            assert_eq!((t.key.as_str(), t.number), ("ENG-1", 1));
            assert_eq!(t.kind.as_str(), "task");
            assert!(
                hits.iter()
                    .find(|h| h.title == "Login notes")
                    .unwrap()
                    .ticket
                    .is_none()
            );
            let by_key = search::search(tx, &b, "ENG-1", None, None, None)?.results;
            assert_eq!(by_key[0].ticket.as_ref().unwrap().key, "ENG-1");

            let recent = pages::recent_changes(tx, &b, None, None)?;
            assert_eq!(recent.tickets.len(), 1);
            let ticket_change = recent
                .changes
                .iter()
                .find(|c| c.title == "Login fails")
                .unwrap();
            assert_eq!(recent.tickets[&ticket_change.page_id].key, "ENG-1");
            let page_change = recent
                .changes
                .iter()
                .find(|c| c.title == "Login notes")
                .unwrap();
            assert!(!recent.tickets.contains_key(&page_change.page_id));
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn a_query_that_is_exactly_a_key_finds_the_ticket_first() {
    block_on(async {
        let w = enabled().await;
        let (a, b, c, d) = (
            w.alice.clone(),
            w.bob.clone(),
            w.carol.clone(),
            w.dave.clone(),
        );
        w.db.write(move |tx| {
            create_ticket(tx, &c, "eng", new("Login fails"), &web(), 10)?;
            // A page that mentions the key in its text ranks by search; the ticket still leads.
            pages::create_page(
                tx,
                &c,
                "eng",
                None,
                "Notes",
                "ENG-1 is the login bug",
                "",
                &web(),
                11,
            )?;

            let hits = search::search(tx, &b, "ENG-1", None, None, None)?.results;
            assert_eq!(hits[0].title, "Login fails");
            assert_eq!(hits[0].space_key, "eng");
            assert_eq!(hits.iter().filter(|h| h.title == "Login fails").count(), 1);
            let lower = search::search(tx, &b, "eng-1", None, None, None)?.results;
            assert_eq!(lower[0].title, "Login fails");

            // Inside another space the key does not match; a reader without access gets nothing.
            let other = search::search(tx, &a, "ENG-1", Some("hr"), None, None)?.results;
            assert!(other.iter().all(|h| h.title != "Login fails"));
            let none = search::search(tx, &d, "ENG-1", None, None, None)?.results;
            assert!(none.is_empty());
            let missing = search::search(tx, &b, "ENG-7", None, None, None)?.results;
            assert!(missing.iter().all(|h| h.title != "Login fails"));

            // Quick switcher.
            let titles = search::find_titles(tx, &b, "ENG-1", 8)?;
            assert_eq!(titles[0].title, "Login fails");
            assert_eq!(
                titles[0].ticket.as_ref().map(|t| t.key.as_str()),
                Some("ENG-1")
            );
            // Recent rows (empty query) carry the key too; a plain page carries none.
            let recent = search::find_titles(tx, &b, "", 8)?;
            let ticket = recent.iter().find(|h| h.title == "Login fails").unwrap();
            assert_eq!(
                ticket.ticket.as_ref().map(|t| t.key.as_str()),
                Some("ENG-1")
            );
            let note = recent.iter().find(|h| h.title == "Notes").unwrap();
            assert!(note.ticket.is_none());
            assert!(search::find_titles(tx, &d, "ENG-1", 8)?.is_empty());
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn parse_key_takes_prefix_dash_number_only() {
    assert_eq!(parse_key("ENG-42"), Some(("ENG".into(), 42)));
    assert_eq!(parse_key(" eng-7 "), Some(("ENG".into(), 7)));
    assert_eq!(parse_key("A1-3"), Some(("A1".into(), 3)));
    for bad in [
        "ENG",
        "ENG-",
        "ENG-0",
        "E-1",
        "ENG-1a",
        "1NG-1",
        "ENG 1",
        "TOOLONGPREFIX-1",
    ] {
        assert_eq!(parse_key(bad), None, "{bad}");
    }
}
