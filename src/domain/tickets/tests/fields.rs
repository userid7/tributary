//! Custom fields: definitions, values by kind, events, filters and deleting.

use super::*;
use crate::store::{FieldKind, TicketField};

fn mk(
    tx: &mut dyn Tx,
    who: &User,
    name: &str,
    kind: FieldKind,
    options: &[&str],
) -> Result<TicketField> {
    let options: Vec<String> = options.iter().map(|o| o.to_string()).collect();
    create_field(tx, who, "eng", name, kind, &options, &web(), 5)
}

fn new_with(title: &str, fields: Vec<(FieldRef, Option<String>)>) -> NewTicket {
    NewTicket {
        title: title.into(),
        fields,
        ..NewTicket::default()
    }
}

fn set(id: i64, v: &str) -> (FieldRef, Option<String>) {
    (FieldRef::Id(id), Some(v.into()))
}

fn patch(fields: Vec<(FieldRef, Option<String>)>) -> TicketPatch {
    TicketPatch {
        fields,
        ..TicketPatch::default()
    }
}

#[test]
fn admins_manage_fields_with_rules_and_audit() {
    block_on(async {
        let w = enabled().await;
        let (a, b, c) = (w.alice.clone(), w.bob.clone(), w.carol.clone());
        w.db.write(move |tx| {
            assert!(matches!(
                mk(tx, &c, "Team", FieldKind::Text, &[]),
                Err(Error::RoleTooLow)
            ));
            let team = mk(tx, &a, " Team ", FieldKind::Text, &[])?;
            let env = mk(tx, &a, "Env", FieldKind::Select, &["prod", "Staging"])?;
            assert_eq!(
                (team.name.as_str(), team.position, env.position),
                ("Team", 0, 1)
            );
            assert_eq!(env.options, ["prod", "Staging"]);
            assert_eq!(list_fields(tx, &b, "eng")?.len(), 2, "viewers read");

            // Rules: names are unique, options only on select and 1 to 50 distinct ones.
            for bad in [
                mk(tx, &a, "team", FieldKind::Text, &[]),
                mk(tx, &a, " ", FieldKind::Text, &[]),
                mk(tx, &a, "X", FieldKind::Text, &["a"]),
                mk(tx, &a, "X", FieldKind::Select, &[]),
                mk(tx, &a, "X", FieldKind::Select, &["a", "A"]),
                mk(tx, &a, "X", FieldKind::Select, &[""]),
            ] {
                assert!(matches!(bad, Err(Error::Invalid(_))));
            }
            for i in 0..18 {
                mk(tx, &a, &format!("F{i}"), FieldKind::Number, &[])?;
            }
            assert!(
                matches!(
                    mk(tx, &a, "One too many", FieldKind::Text, &[]),
                    Err(Error::Invalid(_))
                ),
                "at most 20"
            );

            // Rename, options, order.
            let renamed = update_field(tx, &a, "eng", team.id, Some("Squad"), None, &web(), 6)?;
            assert_eq!(renamed.name, "Squad");
            assert!(
                matches!(
                    update_field(
                        tx,
                        &a,
                        "eng",
                        team.id,
                        None,
                        Some(&["x".to_string()]),
                        &web(),
                        6
                    ),
                    Err(Error::Invalid(_))
                ),
                "only select has options"
            );
            assert!(matches!(
                update_field(tx, &c, "eng", team.id, Some("Nope"), None, &web(), 6),
                Err(Error::RoleTooLow)
            ));
            let ids: Vec<i64> = list_fields(tx, &a, "eng")?
                .iter()
                .map(|f| f.id)
                .rev()
                .collect();
            let after = reorder_fields(tx, &a, "eng", &ids, &web(), 7)?;
            assert_eq!(after.iter().map(|f| f.id).collect::<Vec<_>>(), ids);
            assert!(matches!(
                reorder_fields(tx, &a, "eng", &ids[1..], &web(), 7),
                Err(Error::Invalid(_))
            ));

            let actions: Vec<String> = audit_actions(tx)
                .into_iter()
                .filter(|a| a.starts_with("ticket_field."))
                .collect();
            assert_eq!(
                actions
                    .iter()
                    .filter(|a| *a == "ticket_field.created")
                    .count(),
                20
            );
            assert_eq!(
                actions
                    .iter()
                    .filter(|a| *a == "ticket_field.updated")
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
fn values_are_checked_by_kind_and_every_change_is_an_event() {
    block_on(async {
        let w = enabled().await;
        let (a, c) = (w.alice.clone(), w.carol.clone());
        w.db.write(move |tx| {
            let text = mk(tx, &a, "Text", FieldKind::Text, &[])?.id;
            let num = mk(tx, &a, "Num", FieldKind::Number, &[])?.id;
            let date = mk(tx, &a, "Date", FieldKind::Date, &[])?.id;
            let sel = mk(tx, &a, "Sel", FieldKind::Select, &["Red", "Blue"])?.id;
            let who = mk(tx, &a, "Who", FieldKind::User, &[])?.id;

            let t = create_ticket(
                tx,
                &c,
                "eng",
                new_with(
                    "A",
                    vec![
                        set(text, " hello "),
                        set(num, "3.50"),
                        set(date, "2026-12-31"),
                        set(sel, "blue"),
                        set(who, "bob"),
                    ],
                ),
                &web(),
                10,
            )?;
            let held: Vec<(String, Value)> = t
                .fields
                .iter()
                .map(|f| (f.field.name.clone(), f.json_value()))
                .collect();
            assert_eq!(
                held,
                [
                    ("Text".to_string(), json!("hello")),
                    ("Num".into(), json!(3.5)),
                    ("Date".into(), json!("2026-12-31")),
                    ("Sel".into(), json!("Blue")),
                    ("Who".into(), json!("bob")),
                ]
            );
            assert!(t.events.is_empty(), "creating writes no events");

            // Refused: each kind's bad values, an unknown field, a person without access.
            for (field, value) in [
                (num, "abc"),
                (num, "inf"),
                (date, "31/12/2026"),
                (sel, "Green"),
                (who, "nobody"),
                (who, "dave"),
                (text, &"x".repeat(501)),
                (9999, "x"),
            ] {
                assert!(
                    matches!(
                        update_ticket(tx, &c, "eng", 1, patch(vec![set(field, value)]), &web(), 11),
                        Err(Error::Invalid(_))
                    ),
                    "{field} {value}"
                );
            }
            // By name, "me" for a user, unchanged values and clears.
            let t = update_ticket(
                tx,
                &c,
                "eng",
                1,
                patch(vec![
                    (FieldRef::Name("who".into()), Some("me".into())),
                    set(text, "hello"),
                    (FieldRef::Id(num), Some("4".into())),
                    (FieldRef::Id(date), None),
                ]),
                &web(),
                12,
            )?;
            let ev: Vec<(String, Option<String>, Option<String>)> = t
                .events
                .iter()
                .map(|e| (e.field.clone(), e.old.clone(), e.new.clone()))
                .collect();
            assert_eq!(
                ev,
                [
                    (
                        format!("field:{who}"),
                        Some("bob".to_string()),
                        Some("carol".to_string())
                    ),
                    (
                        format!("field:{num}"),
                        Some("3.5".to_string()),
                        Some("4".to_string())
                    ),
                    (
                        format!("field:{date}"),
                        Some("2026-12-31".to_string()),
                        None
                    ),
                ],
                "text was unchanged, so it writes nothing"
            );
            assert_eq!(t.fields[2].value, None);

            // Viewers cannot set values.
            assert!(matches!(
                update_ticket(
                    tx,
                    &w.bob.clone(),
                    "eng",
                    1,
                    patch(vec![set(text, "x")]),
                    &web(),
                    13
                ),
                Err(Error::RoleTooLow)
            ));
            Ok(())
        })
        .await
        .unwrap();
    });
}

#[test]
fn lists_filter_by_field_and_deleting_a_field_removes_its_values() {
    block_on(async {
        let w = enabled().await;
        let (a, c) = (w.alice.clone(), w.carol.clone());
        w.db.write(move |tx| {
            let sel = mk(tx, &a, "Sel", FieldKind::Select, &["Red", "Blue"])?.id;
            let num = mk(tx, &a, "Num", FieldKind::Number, &[])?.id;
            for (title, v) in [("one", "Red"), ("two", "Blue"), ("three", "Red")] {
                create_ticket(
                    tx,
                    &c,
                    "eng",
                    new_with(title, vec![set(sel, v), set(num, "2.0")]),
                    &web(),
                    10,
                )?;
            }
            create_ticket(tx, &c, "eng", new_with("four", vec![]), &web(), 10)?;
            let keys = |tx: &mut dyn Tx, fields: Vec<(FieldRef, String)>| -> Result<Vec<String>> {
                let f = TicketFilter {
                    fields,
                    ..TicketFilter::default()
                };
                Ok(list_tickets(tx, &c, "eng", &f)?
                    .items
                    .iter()
                    .map(TicketSummary::key)
                    .collect())
            };
            assert_eq!(
                keys(tx, vec![(FieldRef::Id(sel), "red".into())])?,
                ["ENG-1", "ENG-3"]
            );
            assert_eq!(
                keys(
                    tx,
                    vec![
                        (FieldRef::Name("Sel".into()), "Red".into()),
                        (FieldRef::Id(num), "2".into())
                    ]
                )?,
                ["ENG-1", "ENG-3"]
            );
            assert!(keys(tx, vec![(FieldRef::Id(sel), "Green".into())]).is_err());
            assert!(keys(tx, vec![(FieldRef::Id(9999), "x".into())]).is_err());

            // Options in use cannot be dropped; unused ones can.
            let two = vec!["Red".to_string()];
            assert!(update_field(tx, &a, "eng", sel, None, Some(&two), &web(), 20).is_err());
            let three = vec!["Red".to_string(), "Blue".to_string(), "Green".to_string()];
            update_field(tx, &a, "eng", sel, None, Some(&three), &web(), 20)?;

            // Deleting needs the confirm, goes with its values and is audited.
            assert!(matches!(
                delete_field(tx, &c, "eng", sel, true, &web(), 30),
                Err(Error::RoleTooLow)
            ));
            assert!(matches!(
                delete_field(tx, &a, "eng", sel, false, &web(), 30),
                Err(Error::Invalid(_))
            ));
            assert_eq!(delete_field(tx, &a, "eng", sel, true, &web(), 30)?, 3);
            let t = get_ticket(tx, &c, "eng", 1)?;
            assert_eq!(t.fields.len(), 1);
            assert_eq!(t.fields[0].field.id, num);
            assert!(matches!(
                delete_field(tx, &a, "eng", sel, true, &web(), 31),
                Err(Error::NotFound)
            ));
            let actions: Vec<String> = audit_actions(tx)
                .into_iter()
                .filter(|a| a.starts_with("ticket_field."))
                .collect();
            assert_eq!(
                actions,
                [
                    "ticket_field.created",
                    "ticket_field.created",
                    "ticket_field.updated",
                    "ticket_field.deleted"
                ]
            );
            Ok(())
        })
        .await
        .unwrap();
    });
}
