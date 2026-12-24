//! Page templates (SPEC "Writing extras"): the built-ins, a space's template pages, and the
//! placeholders filled when a page is made from one. Sync and I/O free: the caller passes `now`.

use serde_json::json;

use crate::domain::auth::Client;
use crate::domain::pages;
use crate::domain::spaces::{self, Role};
use crate::domain::tickets::sprints::date_from_days;
use crate::domain::{Error, PageId, Result};
use crate::store::{NewAuditEvent, PageKind, Tx, User};

/// One entry of the "Start from" list. `id` is the template page for a space template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub name: String,
    pub builtin: bool,
    pub id: Option<PageId>,
    pub markdown: String,
}

pub const NOT_A_PAGE: &str = "Only pages can be templates.";
pub const BAD_DATE: &str = "The date must look like 2026-12-25.";

const MEETING_NOTES: &str = "\
## Meeting: {{title}}

Date: {{date}}. Notes by {{author}}.

### Who was there

-

### Agenda

1.

### Notes

### Decisions

-

### Actions

- [ ] Owner: what, and by when
";

const DECISION_RECORD: &str = "\
## {{title}}

Decided on {{date}} by {{author}}. Status: proposed.

### Context

What is the situation, and what forces are in play?

### Options

1. Option one: what it costs, what it gives.
2. Option two: what it costs, what it gives.

### Decision

What we chose, and the main reason.

### Consequences

- What gets easier.
- What gets harder.

### Follow-ups

- [ ] First thing to do
";

const HOW_TO: &str = "\
## How to {{title}}

Written by {{author}} on {{date}}. Last checked: {{date}}.

### Before you start

- [ ] What you need
- [ ] Access you need

### Steps

1. First step. Say exactly what to click or type.
2. Second step.
3. Check that it worked: what you should see.

### If something goes wrong

What the usual failure looks like, and what to do about it.
";

const BUILTINS: [(&str, &str); 3] = [
    ("Meeting notes", MEETING_NOTES),
    ("Decision record", DECISION_RECORD),
    ("How-to guide", HOW_TO),
];

/// Replaces `{{date}}`, `{{title}}` and `{{author}}` in one pass, so a value that itself holds a
/// placeholder is not replaced again. Other `{{...}}` text stays as written.
pub fn fill(markdown: &str, title: &str, author: &str, date: &str) -> String {
    let mut out = String::with_capacity(markdown.len());
    let mut rest = markdown;
    while let Some(at) = rest.find("{{") {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let value = [
            ("{{date}}", date),
            ("{{title}}", title),
            ("{{author}}", author),
        ]
        .into_iter()
        .find(|(token, _)| rest.starts_with(token));
        match value {
            Some((token, v)) => {
                out.push_str(v);
                rest = &rest[token.len()..];
            }
            None => {
                out.push_str("{{");
                rest = &rest[2..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// `YYYY-MM-DD` in UTC for a unix time.
pub fn date_of(now: i64) -> String {
    date_from_days(now.div_euclid(86_400))
}

/// Checks a `YYYY-MM-DD` date sent by the web app.
pub fn check_date(date: &str) -> Result<()> {
    let b = date.as_bytes();
    let num = |a: usize, z: usize| date.get(a..z).and_then(|s| s.parse::<u32>().ok());
    let ok = b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        && num(5, 7).is_some_and(|m| (1..=12).contains(&m))
        && num(8, 10).is_some_and(|d| (1..=31).contains(&d));
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(BAD_DATE))
    }
}

/// Viewers and above. This space's template pages (by title), then the built-ins.
pub fn list_templates(tx: &mut dyn Tx, actor: &User, key: &str) -> Result<Vec<Template>> {
    let view = spaces::require_role(tx, actor, key, Role::Viewer)?;
    let mut out: Vec<Template> = tx
        .template_pages(view.space.id)?
        .into_iter()
        .map(|t| Template {
            name: t.title,
            builtin: false,
            id: Some(t.id),
            markdown: t.body,
        })
        .collect();
    out.extend(BUILTINS.iter().map(|(name, md)| Template {
        name: (*name).into(),
        builtin: true,
        id: None,
        markdown: (*md).into(),
    }));
    Ok(out)
}

/// A template by name, ignoring case: the space's own template page first, then a built-in.
/// An unknown name is an error that lists the names.
pub fn find_template(tx: &mut dyn Tx, actor: &User, key: &str, name: &str) -> Result<Template> {
    let all = list_templates(tx, actor, key)?;
    let want = name.trim();
    if let Some(t) = all.iter().find(|t| t.name.eq_ignore_ascii_case(want)) {
        return Ok(t.clone());
    }
    let names: Vec<&str> = all.iter().map(|t| t.name.as_str()).collect();
    Err(Error::BadRequest(
        format!(
            "There is no template called \"{want}\". Templates here: {}.",
            names.join(", ")
        )
        .into(),
    ))
}

/// Editors and above. Marks or unmarks a page as a template. No new version.
pub fn set_template(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    page_id: PageId,
    on: bool,
    client: &Client,
    now: i64,
) -> Result<pages::PageView> {
    let view = spaces::require_role(tx, actor, key, Role::Editor)?;
    let page = tx
        .page(page_id)?
        .filter(|p| p.space_id == view.space.id)
        .ok_or(Error::NotFound)?;
    if page.kind != PageKind::Page {
        return Err(Error::Invalid(NOT_A_PAGE));
    }
    if page.template != on {
        tx.set_template(page_id, on)?;
        tx.audit(&NewAuditEvent {
            at: now,
            actor_id: Some(actor.id),
            actor_via: Some(client.label()),
            actor_client: client.agent.clone(),
            space_id: Some(view.space.id),
            action: if on {
                "page.template_set"
            } else {
                "page.template_cleared"
            }
            .into(),
            target_type: Some("page".into()),
            target_id: Some(page_id.0),
            detail: json!({ "title": page.title }).to_string(),
            ip: client.ip.clone(),
        })?;
    }
    pages::get_page(tx, actor, key, page_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_replaces_each_placeholder_once_and_leaves_the_rest() {
        let got = fill(
            "{{title}} {{date}} {{author}} {{other}} {{",
            "T {{date}}",
            "Ayu",
            "2026-12-25",
        );
        assert_eq!(got, "T {{date}} 2026-12-25 Ayu {{other}} {{");
    }

    #[test]
    fn dates() {
        assert_eq!(date_of(0), "1970-01-01");
        assert_eq!(date_of(1_798_156_800), "2026-12-25");
        assert!(check_date("2026-12-25").is_ok());
        for bad in [
            "",
            "2026-13-01",
            "2026-12-32",
            "26-12-2026",
            "2026/12/25",
            "2026-1x-25",
        ] {
            assert!(check_date(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn built_ins_have_a_task_list_and_a_heading() {
        for (name, md) in BUILTINS {
            assert!(md.contains("### "), "{name}");
            assert!(md.contains("- [ ] "), "{name}");
            assert!(!md.contains('\u{2014}'), "{name}");
        }
    }
    use crate::domain::auth::create_user;
    use crate::domain::pages::{create_page, delete_page};
    use crate::domain::spaces::{create_space, set_member_role};
    use crate::store::sqlite::Db;
    use crate::store::{PageWrite, block_on};

    const PW: &str = "correct horse battery";

    async fn seed() -> (Db, User, User, User, User) {
        let db = Db::open_in_memory().unwrap();
        let users = db
            .write(|tx| {
                let c = Client::web(None);
                let a = create_user(tx, "alice", "Alice", PW, true, 1)?;
                let v = create_user(tx, "bob", "Bob", PW, false, 1)?;
                let e = create_user(tx, "carol", "Carol", PW, false, 1)?;
                let n = create_user(tx, "nobody", "Nobody", PW, false, 1)?;
                let (a, v, e, n) = (
                    tx.user(a)?.unwrap(),
                    tx.user(v)?.unwrap(),
                    tx.user(e)?.unwrap(),
                    tx.user(n)?.unwrap(),
                );
                create_space(tx, &a, "eng", "Engineering", &c, 1)?;
                set_member_role(tx, &a, "eng", "bob", Role::Viewer, &c, 2)?;
                set_member_role(tx, &a, "eng", "carol", Role::Editor, &c, 2)?;
                Ok((a, v, e, n))
            })
            .await
            .unwrap();
        (db, users.0, users.1, users.2, users.3)
    }

    #[test]
    fn marking_needs_an_editor_lists_by_title_and_skips_trashed_pages() {
        block_on(async {
            let (db, admin, viewer, editor, nobody) = seed().await;
            let c = Client::web(None);
            let (zeta, alpha) = db
                .write({
                    let (a, c) = (admin.clone(), c.clone());
                    move |tx| {
                        let z =
                            create_page(tx, &a, "eng", None, "Zeta plan", "z {{date}}", "", &c, 3)?;
                        let al = create_page(tx, &a, "eng", None, "Alpha plan", "a", "", &c, 3)?;
                        Ok((z.page.id, al.page.id))
                    }
                })
                .await
                .unwrap();

            for (who, ok) in [(&viewer, false), (&nobody, false), (&editor, true)] {
                let (w, c2) = (who.clone(), c.clone());
                let got = db
                    .write(move |tx| set_template(tx, &w, "eng", zeta, true, &c2, 4))
                    .await;
                match (ok, got) {
                    (true, Ok(v)) => assert!(v.page.template),
                    (false, Err(Error::RoleTooLow | Error::NotFound | Error::Forbidden)) => {}
                    (_, other) => panic!("unexpected {other:?}"),
                }
            }
            db.write({
                let (a, c) = (admin.clone(), c.clone());
                move |tx| set_template(tx, &a, "eng", alpha, true, &c, 5)
            })
            .await
            .unwrap();

            // A viewer reads the list: the space's templates by title, then the three built-ins.
            let v = viewer.clone();
            let listed = db
                .read(move |tx| list_templates(tx, &v, "eng"))
                .await
                .unwrap();
            let names: Vec<_> = listed
                .iter()
                .map(|t| (t.name.as_str(), t.builtin))
                .collect();
            assert_eq!(
                names,
                [
                    ("Alpha plan", false),
                    ("Zeta plan", false),
                    ("Meeting notes", true),
                    ("Decision record", true),
                    ("How-to guide", true)
                ]
            );
            assert_eq!(listed[1].markdown, "z {{date}}\n");
            assert_eq!(listed[0].id, Some(alpha));
            let n = nobody.clone();
            assert!(
                db.read(move |tx| list_templates(tx, &n, "eng"))
                    .await
                    .is_err()
            );

            // Names resolve ignoring case; the space's own page wins; an unknown name lists the names.
            let a = admin.clone();
            let found = db
                .read(move |tx| find_template(tx, &a, "eng", "zeta PLAN"))
                .await
                .unwrap();
            assert_eq!(found.id, Some(zeta));
            let a = admin.clone();
            let builtin = db
                .read(move |tx| find_template(tx, &a, "eng", "how-to guide"))
                .await
                .unwrap();
            assert!(builtin.builtin);
            let a = admin.clone();
            let err = db
                .read(move |tx| find_template(tx, &a, "eng", "nope"))
                .await
                .unwrap_err();
            assert!(
                matches!(&err, Error::BadRequest(m) if m.contains("Alpha plan") && m.contains("Meeting notes"))
            );

            // The flag shows in the tree; a trashed template drops out of the list.
            let a = admin.clone();
            let tree = db
                .read(move |tx| {
                    let s = tx.space_id_by_key("eng")?.unwrap();
                    tx.tree(s)
                })
                .await
                .unwrap();
            assert!(tree.iter().all(|n| n.template));
            db.write({
                let (a, c) = (a, c.clone());
                move |tx| delete_page(tx, &a, "eng", zeta, &c, 6).map(|_| ())
            })
            .await
            .unwrap();
            let a = admin.clone();
            let listed = db
                .read(move |tx| list_templates(tx, &a, "eng"))
                .await
                .unwrap();
            assert!(listed.iter().all(|t| t.name != "Zeta plan"));

            // Unmarking is audited and writes no version.
            let a = admin.clone();
            let v = db
                .write({
                    let c = c.clone();
                    move |tx| set_template(tx, &a, "eng", alpha, false, &c, 7)
                })
                .await
                .unwrap();
            assert!(!v.page.template);
            assert_eq!(v.page.version, 1);
            let mut actions: Vec<String> = db
                .read(|tx| {
                    Ok(tx
                        .audit_events(100)?
                        .into_iter()
                        .map(|e| e.event.action)
                        .filter(|a| a.starts_with("page.template"))
                        .collect())
                })
                .await
                .unwrap();
            actions.sort();
            assert_eq!(
                actions,
                [
                    "page.template_cleared",
                    "page.template_set",
                    "page.template_set"
                ]
            );
        });
    }

    #[test]
    fn a_ticket_cannot_be_a_template() {
        block_on(async {
            let (db, admin, ..) = seed().await;
            let c = Client::web(None);
            let id = db
                .write({
                    let a = admin.clone();
                    move |tx| {
                        let space = tx.space_id_by_key("eng")?.unwrap();
                        Ok(tx
                            .save_page_kind(
                                &PageWrite {
                                    id: None,
                                    space_id: space,
                                    parent_id: None,
                                    position: 0,
                                    slug: "t".into(),
                                    title: "A ticket".into(),
                                    body: "x".into(),
                                    base_version: None,
                                    actor_id: a.id,
                                    via: None,
                                    summary: String::new(),
                                    now: 3,
                                },
                                PageKind::Ticket,
                            )?
                            .id)
                    }
                })
                .await
                .unwrap();
            let got = db
                .write(move |tx| set_template(tx, &admin, "eng", id, true, &c, 4))
                .await;
            assert!(matches!(got, Err(Error::Invalid(m)) if m == NOT_A_PAGE));
        });
    }
}
