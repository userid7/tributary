//! Section-level page reads and edits (SPEC section 12).
//! Sync and I/O free; delegates saves to `pages::update_page` so versioning,
//! link rebuilding, FTS indexing, @mentions, notifications and audit stay identical.

use crate::domain::auth::Client;
use crate::domain::markdown::{self, Section};
use crate::domain::pages::{self, PageView};
use crate::domain::spaces::{self, Role};
use crate::domain::{Error, PageId, Result};
use crate::store::{Tx, User};

/// Section edit operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionOp {
    Replace,
    Append,
}

/// Finds a section by heading anchor, or returns `Error::BadRequest` listing all anchors.
pub fn find_section_or_err(md: &str, anchor: &str) -> Result<Section> {
    let all = markdown::sections(md);
    if let Some(sec) = all.into_iter().find(|s| s.anchor == anchor) {
        return Ok(sec);
    }
    let anchors: Vec<_> = markdown::headings(md)
        .into_iter()
        .map(|h| h.anchor)
        .collect();
    if anchors.is_empty() {
        Err(Error::BadRequest(
            format!("No section '{anchor}'. This page has no sections.").into(),
        ))
    } else {
        Err(Error::BadRequest(
            format!("No section '{anchor}'. Sections: {}", anchors.join(", ")).into(),
        ))
    }
}

/// Extracts one section (heading line included) by heading anchor.
pub fn read_section(md: &str, anchor: &str) -> Result<String> {
    let sec = find_section_or_err(md, anchor)?;
    Ok(md[sec.heading_start..sec.end].to_string())
}

/// Editors and above. Replaces the body of one section or appends Markdown to a section
/// (or to the end of the page when `section` is `None`), then saves via `pages::update_page`.
#[allow(clippy::too_many_arguments)]
pub fn edit_section(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    id: PageId,
    section: Option<&str>,
    op: SectionOp,
    markdown: &str,
    summary: &str,
    base_version: Option<u32>,
    client: &Client,
    now: i64,
) -> Result<PageView> {
    let view = spaces::require_role(tx, actor, key, Role::Editor)?;
    let page = tx
        .page(id)?
        .filter(|p| p.space_id == view.space.id)
        .ok_or(Error::NotFound)?;

    let target = match (op, section) {
        (SectionOp::Replace, None) => {
            return Err(Error::BadRequest(
                "replace requires a section anchor.".into(),
            ));
        }
        (SectionOp::Replace, Some(anchor)) => {
            let base = base_version
                .ok_or_else(|| Error::BadRequest("replace requires base_version.".into()))?;
            let sec = find_section_or_err(&page.body, anchor)?;
            check_replace_conflict(tx, id, &page.body, &sec, page.version, base)?;
            Some(sec)
        }
        (SectionOp::Append, Some(anchor)) => Some(find_section_or_err(&page.body, anchor)?),
        (SectionOp::Append, None) => None,
    };

    let updated_body = match (op, &target) {
        (SectionOp::Replace, Some(sec)) => splice(
            &page.body[..sec.body_start],
            markdown,
            &page.body[sec.end..],
        ),
        (SectionOp::Replace, None) => unreachable!("replace always has a section"),
        (SectionOp::Append, Some(sec)) => {
            splice(&page.body[..sec.end], markdown, &page.body[sec.end..])
        }
        (SectionOp::Append, None) => splice(&page.body, markdown, ""),
    };

    let effective_summary = match summary.trim() {
        "" => match (op, &target) {
            (SectionOp::Replace, Some(sec)) => format!("Edited section: {}", sec.text),
            (SectionOp::Replace, None) => unreachable!("replace always has a section"),
            (SectionOp::Append, Some(sec)) => format!("Appended to: {}", sec.text),
            (SectionOp::Append, None) => "Appended to the page".to_string(),
        },
        s => s.to_string(),
    };

    pages::update_page(
        tx,
        actor,
        key,
        id,
        None,
        &updated_body,
        &effective_summary,
        page.version,
        client,
        now,
    )
}

fn check_replace_conflict(
    tx: &mut dyn Tx,
    id: PageId,
    current_body: &str,
    current_sec: &Section,
    current_version: u32,
    base_version: u32,
) -> Result<()> {
    if base_version == current_version {
        return Ok(());
    }
    if base_version > current_version || base_version == 0 {
        return Err(Error::Conflict {
            current: current_version,
        });
    }
    let Some(base_page) = tx.page_version(id, base_version)? else {
        return Err(Error::Conflict {
            current: current_version,
        });
    };
    let Some(base_sec) = markdown::find_section(&base_page.body, &current_sec.anchor) else {
        return Err(Error::Conflict {
            current: current_version,
        });
    };
    let base_text = base_page.body[base_sec.heading_start..base_sec.end].trim_end();
    let cur_text = current_body[current_sec.heading_start..current_sec.end].trim_end();
    if base_text != cur_text {
        return Err(Error::Conflict {
            current: current_version,
        });
    }
    Ok(())
}

/// Joins `before` (trimmed of trailing whitespace), `new_md`, and `after` with one blank line
/// around `new_md` and before `after` (or a single trailing newline at EOF).
fn splice(before: &str, new_md: &str, after: &str) -> String {
    let before = before.trim_end();
    let new_md = new_md.trim_matches(|c| c == '\r' || c == '\n').trim_end();
    let mut out = String::with_capacity(before.len() + new_md.len() + after.len() + 6);
    out.push_str(before);
    if !new_md.is_empty() {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(new_md);
    }
    if after.is_empty() {
        out.push('\n');
    } else {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(after);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::auth::create_user;
    use crate::domain::notify;
    use crate::store::block_on;
    use crate::store::sqlite::Db;
    use crate::store::{InboxQuery, NewSpace, NoticeKind};

    const PW: &str = "correct horse battery";

    async fn setup() -> (Db, User, User, PageId) {
        let db = Db::open_in_memory().unwrap();
        let (ed, vw, page_id) = db
            .write(|tx| {
                let ed_id = create_user(tx, "ed", "Ed", PW, false, 1)?;
                let vw_id = create_user(tx, "vw", "Vw", PW, false, 1)?;
                let eng = tx.create_space(&NewSpace {
                    key: "eng".into(),
                    name: "Eng".into(),
                    created_at: 1,
                })?;
                tx.set_user_role(eng, ed_id, Role::Editor)?;
                tx.set_user_role(eng, vw_id, Role::Viewer)?;
                let ed = tx.user(ed_id)?.unwrap();
                let vw = tx.user(vw_id)?.unwrap();
                let initial = "\
---
title: Spec
---

Preamble with `keep \\[[raw]]`.

# Intro

Intro body.

## Setup

Old setup step.

## Setup

Second setup body.

# Next

Footer text.";
                let page = pages::create_page(
                    tx,
                    &ed,
                    "eng",
                    None,
                    "Spec",
                    initial,
                    "init",
                    &Client::web(None),
                    10,
                )?;
                Ok((ed, vw, page.page.id))
            })
            .await
            .unwrap();
        (db, ed, vw, page_id)
    }

    #[test]
    fn replace_keeps_heading_and_surrounding_text_byte_identical() {
        block_on(async {
            let (db, ed, _, id) = setup().await;
            let before = db
                .read({
                    let ed = ed.clone();
                    move |tx| pages::get_page(tx, &ed, "eng", id)
                })
                .await
                .unwrap();

            let edited = db
                .write({
                    let ed = ed.clone();
                    move |tx| {
                        edit_section(
                            tx,
                            &ed,
                            "eng",
                            id,
                            Some("setup"),
                            SectionOp::Replace,
                            "\nNew setup step 1.\n\nNew setup step 2.\n",
                            "",
                            Some(1),
                            &Client::key(None, "Cursor".into()),
                            20,
                        )
                    }
                })
                .await
                .unwrap();

            assert_eq!(edited.page.version, 2);
            assert_eq!(edited.page.updated_via.as_deref(), Some("Cursor"));

            let expected = "\
---
title: Spec
---

Preamble with `keep \\[[raw]]`.

# Intro

Intro body.

## Setup

New setup step 1.

New setup step 2.

## Setup

Second setup body.

# Next

Footer text.
";
            assert_eq!(edited.page.body, expected);
            // Verify everything outside `setup` matches byte-for-byte.
            let old_sec = markdown::find_section(&before.page.body, "setup").unwrap();
            let new_sec = markdown::find_section(&edited.page.body, "setup").unwrap();
            assert_eq!(
                &before.page.body[..old_sec.body_start],
                &edited.page.body[..new_sec.body_start]
            );
            assert_eq!(
                &before.page.body[old_sec.end..],
                &edited.page.body[new_sec.end..]
            );

            // Default summary stored on version 2.
            let hist = db
                .read(move |tx| pages::list_versions_by_id(tx, &ed, id, None, None))
                .await
                .unwrap();
            assert_eq!(hist.versions[0].version, 2);
            assert_eq!(hist.versions[0].summary, "Edited section: Setup");
        });
    }

    #[test]
    fn append_with_and_without_section_and_default_summaries() {
        block_on(async {
            let (db, ed, _, id) = setup().await;

            // Append to a middle section with a stale base_version (ignored) and empty summary.
            let v2 = db
                .write({
                    let ed = ed.clone();
                    move |tx| {
                        edit_section(
                            tx,
                            &ed,
                            "eng",
                            id,
                            Some("setup"),
                            SectionOp::Append,
                            "Extra setup line.",
                            "",
                            Some(999),
                            &Client::web(None),
                            20,
                        )
                    }
                })
                .await
                .unwrap();
            assert_eq!(v2.page.version, 2);
            assert!(v2.page.body.contains(
                "Old setup step.\n\nExtra setup line.\n\n## Setup\n\nSecond setup body."
            ));

            // Append to the page (no section) even with stale base_version = 1.
            let v3 = db
                .write({
                    let ed = ed.clone();
                    move |tx| {
                        edit_section(
                            tx,
                            &ed,
                            "eng",
                            id,
                            None,
                            SectionOp::Append,
                            "## Appendix\n\nAdded at end.",
                            "",
                            Some(1),
                            &Client::web(None),
                            30,
                        )
                    }
                })
                .await
                .unwrap();
            assert_eq!(v3.page.version, 3);
            assert!(
                v3.page
                    .body
                    .ends_with("Footer text.\n\n## Appendix\n\nAdded at end.\n")
            );

            let hist = db
                .read(move |tx| pages::list_versions_by_id(tx, &ed, id, None, None))
                .await
                .unwrap();
            assert_eq!(hist.versions[0].summary, "Appended to the page");
            assert_eq!(hist.versions[1].summary, "Appended to: Setup");
        });
    }

    #[test]
    fn stale_base_version_allows_other_section_edits_and_conflicts_on_same_section() {
        block_on(async {
            let (db, ed, _, id) = setup().await;

            // v2 changes `next` only.
            db.write({
                let ed = ed.clone();
                move |tx| {
                    edit_section(
                        tx,
                        &ed,
                        "eng",
                        id,
                        Some("next"),
                        SectionOp::Replace,
                        "Updated footer.",
                        "update next",
                        Some(1),
                        &Client::web(None),
                        20,
                    )
                }
            })
            .await
            .unwrap();

            // Replace on `intro` with stale base_version = 1 succeeds because `intro` is unchanged.
            let v3 = db
                .write({
                    let ed = ed.clone();
                    move |tx| {
                        edit_section(
                            tx,
                            &ed,
                            "eng",
                            id,
                            Some("intro"),
                            SectionOp::Replace,
                            "Updated intro.",
                            "update intro",
                            Some(1),
                            &Client::web(None),
                            30,
                        )
                    }
                })
                .await
                .unwrap();
            assert_eq!(v3.page.version, 3);
            assert!(v3.page.body.contains("Updated intro."));
            assert!(v3.page.body.contains("Updated footer."));

            // Replace on `next` with stale base_version = 1 conflicts because `next` changed in v2.
            let err = db
                .write({
                    let ed = ed.clone();
                    move |tx| {
                        edit_section(
                            tx,
                            &ed,
                            "eng",
                            id,
                            Some("next"),
                            SectionOp::Replace,
                            "Conflicting footer.",
                            "",
                            Some(1),
                            &Client::web(None),
                            40,
                        )
                    }
                })
                .await
                .unwrap_err();
            assert!(matches!(err, Error::Conflict { current: 3 }));

            // base_version above current is a conflict too.
            let err_future = db
                .write({
                    let ed = ed.clone();
                    move |tx| {
                        edit_section(
                            tx,
                            &ed,
                            "eng",
                            id,
                            Some("next"),
                            SectionOp::Replace,
                            "Future.",
                            "",
                            Some(99),
                            &Client::web(None),
                            50,
                        )
                    }
                })
                .await
                .unwrap_err();
            assert!(matches!(err_future, Error::Conflict { current: 3 }));

            // Section added after base_version conflicts when replacing with that stale base_version.
            db.write({
                let ed = ed.clone();
                move |tx| {
                    edit_section(
                        tx,
                        &ed,
                        "eng",
                        id,
                        None,
                        SectionOp::Append,
                        "## Brand New\n\nAdded in v4.",
                        "",
                        None,
                        &Client::web(None),
                        60,
                    )
                }
            })
            .await
            .unwrap();
            let err_missing_at_base = db
                .write({
                    let ed = ed.clone();
                    move |tx| {
                        edit_section(
                            tx,
                            &ed,
                            "eng",
                            id,
                            Some("brand-new"),
                            SectionOp::Replace,
                            "Overwrite.",
                            "",
                            Some(1),
                            &Client::web(None),
                            70,
                        )
                    }
                })
                .await
                .unwrap_err();
            assert!(matches!(
                err_missing_at_base,
                Error::Conflict { current: 4 }
            ));
        });
    }

    #[test]
    fn read_section_returns_heading_and_body_or_lists_anchors() {
        let md = "# Alpha\n\nOne.\n\n## Beta\n\nTwo.\n";
        assert_eq!(read_section(md, "alpha").unwrap(), md);
        assert_eq!(read_section(md, "beta").unwrap(), "## Beta\n\nTwo.\n");
        let err = read_section(md, "missing").unwrap_err();
        assert!(matches!(
            err,
            Error::BadRequest(ref m) if m == "No section 'missing'. Sections: alpha, beta"
        ));
        let none_err = read_section("Just text.\n", "missing").unwrap_err();
        assert!(matches!(
            none_err,
            Error::BadRequest(ref m) if m == "No section 'missing'. This page has no sections."
        ));
    }

    #[test]
    fn errors_unknown_anchor_missing_args_and_permissions() {
        block_on(async {
            let (db, ed, vw, id) = setup().await;

            // Unknown anchor lists every anchor on the page.
            let err = db
                .write({
                    let ed = ed.clone();
                    move |tx| {
                        edit_section(
                            tx,
                            &ed,
                            "eng",
                            id,
                            Some("foo"),
                            SectionOp::Replace,
                            "x",
                            "",
                            Some(1),
                            &Client::web(None),
                            20,
                        )
                    }
                })
                .await
                .unwrap_err();
            match err {
                Error::BadRequest(msg) => {
                    assert_eq!(
                        msg.as_ref(),
                        "No section 'foo'. Sections: intro, setup, setup-1, next"
                    );
                }
                other => panic!("expected BadRequest, got {other:?}"),
            }

            // Replace requires both section and base_version.
            let no_sec = db
                .write({
                    let ed = ed.clone();
                    move |tx| {
                        edit_section(
                            tx,
                            &ed,
                            "eng",
                            id,
                            None,
                            SectionOp::Replace,
                            "x",
                            "",
                            Some(1),
                            &Client::web(None),
                            20,
                        )
                    }
                })
                .await
                .unwrap_err();
            assert!(matches!(no_sec, Error::BadRequest(_)));

            let no_ver = db
                .write({
                    let ed = ed.clone();
                    move |tx| {
                        edit_section(
                            tx,
                            &ed,
                            "eng",
                            id,
                            Some("intro"),
                            SectionOp::Replace,
                            "x",
                            "",
                            None,
                            &Client::web(None),
                            20,
                        )
                    }
                })
                .await
                .unwrap_err();
            assert!(matches!(no_ver, Error::BadRequest(_)));

            // Viewer gets RoleTooLow.
            let role_err = db
                .write(move |tx| {
                    edit_section(
                        tx,
                        &vw,
                        "eng",
                        id,
                        Some("intro"),
                        SectionOp::Replace,
                        "x",
                        "",
                        Some(1),
                        &Client::web(None),
                        20,
                    )
                })
                .await
                .unwrap_err();
            assert!(matches!(role_err, Error::RoleTooLow));
        });
    }

    #[test]
    fn mention_in_section_edit_notifies_member() {
        block_on(async {
            let (db, ed, vw, id) = setup().await;
            let (vw_id, vw_user) = (vw.id, vw);
            // Ensure vw is not watching, so notification comes from @mention.
            db.write(move |tx| notify::unwatch_page(tx, &vw_user, "eng", id))
                .await
                .unwrap();

            db.write({
                let ed = ed.clone();
                move |tx| {
                    edit_section(
                        tx,
                        &ed,
                        "eng",
                        id,
                        Some("intro"),
                        SectionOp::Append,
                        "Please review @vw.",
                        "ping vw",
                        None,
                        &Client::web(None),
                        20,
                    )
                }
            })
            .await
            .unwrap();

            let inbox = db
                .read(move |tx| {
                    tx.notifications(&InboxQuery {
                        user: vw_id,
                        site_admin: false,
                        unread_only: false,
                        before: None,
                        limit: 10,
                    })
                })
                .await
                .unwrap();
            assert_eq!(inbox.len(), 1);
            assert_eq!(inbox[0].kind, NoticeKind::Mention);
        });
    }
}
