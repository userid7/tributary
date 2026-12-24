//! Saved filters (SPEC section 17.6f): personal, per space, named, at most 50.

use super::*;

#[test]
fn filters_are_a_persons_own_and_names_are_unique() {
    block_on(async {
        let w = enabled().await;
        let (a, b, c) = (w.alice.clone(), w.bob.clone(), w.carol.clone());
        w.db.write(move |tx| {
            // A viewer may save; the query loses a leading `?`.
            let mine = save_filter(tx, &b, "eng", "  Bugs for me ", "?type=bug&assignee=me", 10)?;
            assert_eq!(
                (mine.name.as_str(), mine.query.as_str(), mine.created_at),
                ("Bugs for me", "type=bug&assignee=me", 10)
            );
            save_filter(tx, &b, "eng", "Open", "", 11)?;
            assert_eq!(
                list_filters(tx, &b, "eng")?
                    .iter()
                    .map(|f| f.name.as_str())
                    .collect::<Vec<_>>(),
                ["Bugs for me", "Open"]
            );
            // Nobody else sees them, and the same name is free for them.
            assert!(list_filters(tx, &a, "eng")?.is_empty());
            save_filter(tx, &a, "eng", "Open", "category=done", 12)?;
            // A name is unique per person, ignoring case.
            assert!(matches!(
                save_filter(tx, &b, "eng", "open", "x=1", 13),
                Err(Error::Invalid(m)) if m.contains("already have a saved filter")
            ));
            assert!(matches!(
                save_filter(tx, &b, "eng", "   ", "", 13),
                Err(Error::Invalid(m)) if m.contains("name")
            ));
            assert!(matches!(
                save_filter(tx, &b, "eng", &"n".repeat(61), "", 13),
                Err(Error::Invalid(_))
            ));
            // Another person's filter answers as if it did not exist.
            let theirs = list_filters(tx, &a, "eng")?[0].id;
            assert!(matches!(
                rename_filter(tx, &b, "eng", theirs, "Mine now"),
                Err(Error::NotFound)
            ));
            assert!(matches!(
                delete_filter(tx, &b, "eng", theirs),
                Err(Error::NotFound)
            ));
            assert!(matches!(
                delete_filter(tx, &b, "eng", 9999),
                Err(Error::NotFound)
            ));
            assert_eq!(list_filters(tx, &a, "eng")?.len(), 1);
            // Rename keeps the query; a taken name is refused.
            let r = rename_filter(tx, &b, "eng", mine.id, "Bugs")?;
            assert_eq!(
                (r.name.as_str(), r.query.as_str()),
                ("Bugs", "type=bug&assignee=me")
            );
            assert!(matches!(
                rename_filter(tx, &b, "eng", mine.id, "OPEN"),
                Err(Error::Invalid(_))
            ));
            delete_filter(tx, &b, "eng", mine.id)?;
            assert_eq!(list_filters(tx, &b, "eng")?.len(), 1);
            // The editor has her own list; nothing leaked.
            assert!(list_filters(tx, &c, "eng")?.is_empty());
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn a_person_with_no_role_sees_no_space_and_the_limit_is_fifty() {
    block_on(async {
        let w = enabled().await;
        let (b, d) = (w.bob.clone(), w.dave.clone());
        w.db.write(move |tx| {
            assert!(matches!(list_filters(tx, &d, "eng"), Err(Error::NotFound)));
            assert!(matches!(
                save_filter(tx, &d, "eng", "x", "", 10),
                Err(Error::NotFound)
            ));
            for i in 0..crate::domain::tickets::filters::FILTERS_MAX {
                save_filter(tx, &b, "eng", &format!("Filter {i}"), "", 10)?;
            }
            assert!(matches!(
                save_filter(tx, &b, "eng", "One more", "", 11),
                Err(Error::Invalid(m)) if m.contains("50 saved filters")
            ));
            // Deleting one makes room.
            let first = list_filters(tx, &b, "eng")?[0].id;
            delete_filter(tx, &b, "eng", first)?;
            save_filter(tx, &b, "eng", "One more", "", 12)?;
            Ok(())
        })
        .await
        .unwrap();
    });
}
