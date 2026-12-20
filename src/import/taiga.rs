//! Reads a Taiga project export (JSON) into a `tracker::Source` (SPEC section 17.7). Epics become
//! epics, user stories stories, tasks sub-tasks of their story, issues bugs. The export is read
//! loosely: a key that is missing or has another shape is skipped, never a crash. No network.

use std::collections::HashMap;

use serde_json::Value;

use crate::import::tracker::{
    Person, Source, SourceComment, SourceFile, SourceSprint, SourceTicket, parse_date,
};
use crate::store::{FieldKind, Priority, StatusCategory, TicketType};

use base64::Engine as _;

fn text(v: &Value, key: &str) -> Option<String> {
    let s = match v.get(key)? {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    (!s.is_empty()).then_some(s)
}

fn items<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

/// A reference number, which the export writes as a number or as text.
fn ref_of(v: &Value, key: &str) -> Option<String> {
    text(v, key).map(|r| format!("#{}", r.trim_start_matches('#')))
}

/// A person as the export gives them: an e-mail text, or a user object, or `[username, name]`.
fn person(v: Option<&Value>) -> Option<Person> {
    match v? {
        Value::String(s) => Person::named(s),
        Value::Array(a) => {
            let ids: Vec<String> = a
                .iter()
                .filter_map(|x| x.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            Some(Person {
                label: ids.last()?.clone(),
                ids,
            })
        }
        o @ Value::Object(_) => {
            let ids: Vec<String> = ["username", "name", "email"]
                .iter()
                .filter_map(|k| text(o, k))
                .collect();
            let label = text(o, "name").or_else(|| text(o, "username"))?;
            Some(Person { label, ids })
        }
        _ => None,
    }
}

fn category_of(name: &str, closed: bool) -> StatusCategory {
    let n = name.to_lowercase();
    if closed {
        StatusCategory::Done
    } else if n.contains("progress") || n.contains("review") {
        StatusCategory::InProgress
    } else {
        StatusCategory::Todo
    }
}

fn priority_of(name: &str) -> Priority {
    match name.trim().to_lowercase().as_str() {
        "high" => Priority::High,
        "low" => Priority::Low,
        _ => Priority::Medium,
    }
}

/// The total of a story's role points: the project's point table gives a name its value, and a
/// name that is a number counts as itself. `?` counts for nothing.
fn story_points(us: &Value, table: &HashMap<String, Option<f64>>) -> Option<f64> {
    let mut total = None;
    for rp in items(us, "role_points") {
        let name = text(rp, "points")?;
        let value = match table.get(&name) {
            Some(v) => *v,
            None => name.parse::<f64>().ok(),
        };
        if let Some(v) = value {
            *total.get_or_insert(0.0) += v;
        }
    }
    total
}

fn tags(v: &Value) -> Vec<String> {
    items(v, "tags")
        .iter()
        .filter_map(|t| match t {
            Value::String(s) => Some(s.clone()),
            Value::Array(a) => a.first().and_then(Value::as_str).map(String::from),
            _ => None,
        })
        .collect()
}

fn comments(v: &Value) -> Vec<SourceComment> {
    items(v, "history")
        .iter()
        .filter(|h| h.get("delete_comment_date").is_none_or(Value::is_null))
        .filter_map(|h| {
            Some(SourceComment {
                author: person(h.get("user")),
                date: text(h, "created_at").and_then(|d| parse_date(&d)),
                body: text(h, "comment")?,
            })
        })
        .collect()
}

/// Files held inside the export as base64.
fn files(v: &Value) -> Vec<SourceFile> {
    items(v, "attachments")
        .iter()
        .filter_map(|a| {
            let f = a.get("attached_file")?;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(text(f, "data")?.as_bytes())
                .ok()?;
            Some(SourceFile {
                name: text(f, "name").unwrap_or_else(|| "attachment".into()),
                bytes,
            })
        })
        .collect()
}

/// The values of a ticket's custom attributes by attribute name. The values may be keyed by the
/// attribute's id or by its name.
fn custom(v: &Value, defs: &[Value]) -> Vec<(String, String)> {
    let Some(values) = v
        .pointer("/custom_attributes_values/values")
        .and_then(Value::as_object)
    else {
        return Vec::new();
    };
    values
        .iter()
        .filter_map(|(k, val)| {
            let val = match val {
                Value::String(s) => s.trim().to_string(),
                Value::Number(n) => n.to_string(),
                Value::Bool(b) => b.to_string(),
                _ => return None,
            };
            let name = defs
                .iter()
                .find(|d| text(d, "id").as_deref() == Some(k.as_str()))
                .and_then(|d| text(d, "name"))
                .unwrap_or_else(|| k.clone());
            (!val.is_empty()).then_some((name, val))
        })
        .collect()
}

fn base(v: &Value, kind: TicketType, defs: &[Value]) -> Option<SourceTicket> {
    let ext = ref_of(v, "ref")?;
    let mut t = SourceTicket::new(&ext, &text(v, "subject")?, kind);
    t.body = text(v, "description").unwrap_or_default();
    t.status = text(v, "status");
    t.reporter = person(v.get("owner"));
    t.assignee = person(v.get("assigned_to"));
    t.labels = tags(v);
    t.due = text(v, "due_date").and_then(|d| parse_date(&d));
    t.sprint = text(v, "milestone");
    t.fields = custom(v, defs);
    t.comments = comments(v);
    t.files = files(v);
    t.created = text(v, "created_date");
    t.created_date = t.created.as_deref().and_then(parse_date);
    Some(t)
}

/// Reads the export. The result is what `tracker::run` imports.
pub fn read(raw: &str) -> Result<Source, String> {
    let v: Value =
        serde_json::from_str(raw).map_err(|e| format!("The file is not valid JSON: {e}"))?;
    if !["epics", "user_stories", "tasks", "issues"]
        .iter()
        .any(|k| v.get(k).is_some_and(Value::is_array))
    {
        return Err(
            "This is not a Taiga project export (no epics, user_stories, tasks or issues).".into(),
        );
    }
    let table: HashMap<String, Option<f64>> = items(&v, "points")
        .iter()
        .filter_map(|p| Some((text(p, "name")?, p.get("value").and_then(Value::as_f64))))
        .collect();

    let mut statuses: Vec<(String, StatusCategory)> = Vec::new();
    for key in [
        "us_statuses",
        "task_statuses",
        "issue_statuses",
        "epic_statuses",
    ] {
        for s in items(&v, key) {
            let Some(name) = text(s, "name") else {
                continue;
            };
            let closed = s.get("is_closed").and_then(Value::as_bool).unwrap_or(false);
            if !statuses.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)) {
                let cat = category_of(&name, closed);
                statuses.push((name, cat));
            }
        }
    }

    let defs = |key: &str| items(&v, key).to_vec();
    let (epic_defs, us_defs) = (
        defs("epic_custom_attributes"),
        defs("userstory_custom_attributes"),
    );
    let (task_defs, issue_defs) = (
        defs("task_custom_attributes"),
        defs("issue_custom_attributes"),
    );
    let mut fields: Vec<(String, FieldKind)> = Vec::new();
    for d in [&epic_defs, &us_defs, &task_defs, &issue_defs]
        .into_iter()
        .flatten()
    {
        if let Some(n) = text(d, "name")
            && !fields.iter().any(|(f, _)| f.eq_ignore_ascii_case(&n))
        {
            fields.push((n, FieldKind::Text));
        }
    }

    let mut skipped: Vec<(String, String)> = Vec::new();
    let mut tickets: Vec<SourceTicket> = Vec::new();
    let mut story_epic: HashMap<String, String> = HashMap::new();
    for (i, e) in items(&v, "epics").iter().enumerate() {
        let Some(t) = base(e, TicketType::Epic, &epic_defs) else {
            skipped.push((format!("epic {}", i + 1), "no ref or subject".into()));
            continue;
        };
        for rel in items(e, "related_user_stories") {
            let us = rel.get("user_story").unwrap_or(rel);
            let r = match us {
                Value::Number(n) => Some(format!("#{n}")),
                Value::String(s) => Some(format!("#{}", s.trim_start_matches('#'))),
                _ => None,
            };
            if let Some(r) = r {
                story_epic.entry(r).or_insert_with(|| t.ext.clone());
            }
        }
        tickets.push(t);
    }
    for (i, s) in items(&v, "user_stories").iter().enumerate() {
        let Some(mut t) = base(s, TicketType::Story, &us_defs) else {
            skipped.push((format!("user story {}", i + 1), "no ref or subject".into()));
            continue;
        };
        t.points = story_points(s, &table);
        t.epic = story_epic.get(&t.ext).cloned();
        if t.status.is_none() && s.get("is_closed").and_then(Value::as_bool) == Some(true) {
            t.status = Some("Done".into());
        }
        tickets.push(t);
    }
    // Tasks are normally at the top of the export; accept them inside a story too.
    let mut task_rows: Vec<(Value, Option<String>)> = items(&v, "tasks")
        .iter()
        .map(|t| (t.clone(), ref_of(t, "user_story")))
        .collect();
    for s in items(&v, "user_stories") {
        let parent = ref_of(s, "ref");
        task_rows.extend(
            items(s, "tasks")
                .iter()
                .map(|t| (t.clone(), parent.clone())),
        );
    }
    for (i, (task, parent)) in task_rows.iter().enumerate() {
        let Some(mut t) = base(task, TicketType::Subtask, &task_defs) else {
            skipped.push((format!("task {}", i + 1), "no ref or subject".into()));
            continue;
        };
        match parent {
            Some(p) => t.parent = Some(p.clone()),
            None => t.kind = TicketType::Task,
        }
        tickets.push(t);
    }
    for (i, issue) in items(&v, "issues").iter().enumerate() {
        let Some(mut t) = base(issue, TicketType::Bug, &issue_defs) else {
            skipped.push((format!("issue {}", i + 1), "no ref or subject".into()));
            continue;
        };
        t.priority = priority_of(&text(issue, "priority").unwrap_or_default());
        tickets.push(t);
    }

    let sprints = items(&v, "milestones")
        .iter()
        .filter_map(|m| {
            Some(SourceSprint {
                name: text(m, "name")?,
                starts: text(m, "estimated_start"),
                ends: text(m, "estimated_finish"),
                closed: Some(m.get("closed").and_then(Value::as_bool).unwrap_or(false)),
            })
        })
        .collect();
    Ok(Source {
        name: "Taiga",
        via: "Taiga import",
        attachment_label: "attachments",
        statuses,
        sprints,
        fields,
        tickets,
        skipped,
        notes: Vec::new(),
        rewrite,
    })
}

/// Replaces `#123` by the new key when `keys` has `#123`. A `#` after a letter, digit or slash
/// (a web address, an anchor) and one followed by more letters or digits stay as they are.
pub fn rewrite(text: &str, keys: &HashMap<String, String>) -> (String, usize) {
    let c: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let (mut i, mut n) = (0, 0);
    while i < c.len() {
        if c[i] == '#'
            && (i == 0
                || !(c[i - 1].is_alphanumeric() || matches!(c[i - 1], '/' | '&' | '#' | '_')))
        {
            let mut k = i + 1;
            while k < c.len() && c[k].is_ascii_digit() {
                k += 1;
            }
            if k > i + 1 && c.get(k).is_none_or(|x| !(x.is_alphanumeric() || *x == '_')) {
                let tok: String = c[i..k].iter().collect();
                if let Some(new) = keys.get(&tok) {
                    if *new != tok {
                        n += 1;
                    }
                    out.push_str(new);
                    i = k;
                    continue;
                }
            }
        }
        out.push(c[i]);
        i += 1;
    }
    (out, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::tickets as dt;
    use crate::import::tracker::{Options, Report, run, testkit};
    use crate::store::SprintState;

    const FIXTURE: &str = include_str!("../../tests/fixtures/taiga/export.json");

    #[test]
    fn refs_are_rewritten_only_when_known_and_not_inside_words_or_addresses() {
        let keys: HashMap<String, String> = [("#2", "ENG-7"), ("#12", "ENG-8")]
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        let (out, n) = rewrite(
            "See #2, (#12). Not #3, #22, a#2, page#2, https://x/y#2, #2x, ## 2, or &#2;. Also #2",
            &keys,
        );
        assert_eq!(
            out,
            "See ENG-7, (ENG-8). Not #3, #22, a#2, page#2, https://x/y#2, #2x, ## 2, or &#2;. Also ENG-7"
        );
        assert_eq!(n, 3);
    }

    #[test]
    fn the_export_maps_kinds_links_points_and_sprints() {
        let src = read(FIXTURE).unwrap();
        let kinds: Vec<_> = src
            .tickets
            .iter()
            .map(|t| (t.ext.as_str(), t.kind))
            .collect();
        assert_eq!(
            kinds,
            [
                ("#1", TicketType::Epic),
                ("#2", TicketType::Story),
                ("#5", TicketType::Story),
                ("#3", TicketType::Subtask),
                ("#4", TicketType::Bug)
            ]
        );
        let by = |r: &str| src.tickets.iter().find(|t| t.ext == r).unwrap();
        assert_eq!(by("#2").points, Some(3.0));
        assert_eq!(by("#5").points, None);
        assert_eq!(by("#2").epic.as_deref(), Some("#1"));
        assert_eq!(by("#3").parent.as_deref(), Some("#2"));
        assert_eq!(by("#4").priority, Priority::High);
        assert_eq!(by("#2").labels, ["mobile", "web"]);
        assert_eq!(by("#2").fields, [("Risk".to_string(), "High".to_string())]);
        assert_eq!(by("#2").comments.len(), 2);
        assert_eq!(by("#2").files[0].bytes, b"hello\n");
        assert_eq!(by("#2").due.as_deref(), Some("2027-01-10"));
        assert_eq!(src.sprints.len(), 2);
        assert_eq!(src.sprints[0].closed, Some(true));
        let cats: Vec<_> = src.statuses.iter().map(|(n, c)| (n.as_str(), *c)).collect();
        assert_eq!(
            cats,
            [
                ("New", StatusCategory::Todo),
                ("In progress", StatusCategory::InProgress),
                ("Done", StatusCategory::Done),
                ("Needs review", StatusCategory::InProgress),
                ("Closed", StatusCategory::Done)
            ]
        );
    }

    #[test]
    fn a_file_that_is_not_an_export_is_refused() {
        assert!(read("{").is_err());
        assert!(read("{\"name\": \"x\"}").is_err());
        assert!(read("[]").is_err());
    }

    fn blob_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("trib-taiga-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    async fn import(
        db: &crate::store::sqlite::Db,
        blobs: &crate::store::blobs::FsBlobs,
        dry_run: bool,
        max_upload_bytes: u64,
    ) -> Report {
        run(
            db,
            Some(blobs),
            read(FIXTURE).unwrap(),
            Options {
                space_key: "eng",
                as_user: None,
                users: Vec::new(),
                dry_run,
                max_upload_bytes,
                now: testkit::NOW,
            },
        )
        .await
        .unwrap()
    }

    #[test]
    fn dry_run_writes_nothing_not_even_the_files() {
        crate::store::block_on(async {
            let (db, admin) = testkit::setup().await;
            let dir = blob_dir("dry");
            let blobs = crate::store::blobs::FsBlobs::new(&dir);
            let report = import(&db, &blobs, true, 1 << 20).await;
            assert_eq!(report.tickets_created(), 5);
            assert_eq!(report.attachments, 1);
            assert_eq!(report.refs_rewritten, 8);
            assert!(!dir.exists());
            let enabled = db
                .read(move |tx| Ok(dt::settings(tx, &admin, "eng")?.enabled))
                .await
                .unwrap();
            assert!(!enabled);
        });
    }

    #[test]
    fn imports_the_export_and_a_rerun_skips_everything() {
        crate::store::block_on(async {
            let (db, admin) = testkit::setup().await;
            let dir = blob_dir("full");
            let blobs = crate::store::blobs::FsBlobs::new(&dir);
            let report = import(&db, &blobs, false, 1 << 20).await;
            assert_eq!(
                report.created_by_type,
                vec![
                    (TicketType::Epic, 1),
                    (TicketType::Story, 2),
                    (TicketType::Bug, 1),
                    (TicketType::Subtask, 1)
                ]
            );
            assert_eq!(report.statuses_created, ["New", "Needs review", "Closed"]);
            assert_eq!(report.fields_created, ["Risk"]);
            assert_eq!(
                report.sprints_created,
                vec![
                    ("Sprint A".to_string(), SprintState::Closed),
                    ("Sprint B".to_string(), SprintState::Planned)
                ]
            );
            assert_eq!(report.users_matched, ["Jane Doe"]);
            assert_eq!(
                report.users_unmatched,
                ["pat@example.com", "jane@example.com", "Pat Unknown"]
            );
            assert_eq!((report.comments, report.attachments), (2, 1));
            assert_eq!(report.refs_rewritten, 8);

            let a = admin.clone();
            let (all, files, comments) = db
                .read(move |tx| {
                    let all: Vec<_> = (1..=5)
                        .map(|n| dt::get_ticket(tx, &a, "eng", n))
                        .collect::<Result<_, _>>()?;
                    let files = crate::domain::attachments::list_attachments(
                        tx,
                        &a,
                        "eng",
                        all[1].page.page.id,
                        false,
                    )?;
                    let threads =
                        crate::domain::comments::list_comments(tx, &a, "eng", all[1].page.page.id)?;
                    let comments: Vec<_> = threads
                        .into_iter()
                        .map(|c| {
                            (
                                c.comment.author.unwrap().username,
                                c.comment.markdown.unwrap().trim_end().to_string(),
                            )
                        })
                        .collect();
                    Ok((all, files, comments))
                })
                .await
                .unwrap();
            let ext: Vec<_> = all
                .iter()
                .map(|v| v.row.external_key.as_deref().unwrap())
                .collect();
            assert_eq!(ext, ["#1", "#2", "#5", "#4", "#3"]);
            assert_eq!(
                all[0].page.page.body.trim_end(),
                "Originally by pat@example.com.\nWas assigned to jane@example.com.\n\nAll about ENG-2 and ENG-4."
            );
            let story = &all[1];
            assert_eq!(story.row.points, Some(3.0));
            assert_eq!(story.labels, ["mobile", "web"]);
            assert_eq!(story.row.due.as_deref(), Some("2027-01-10"));
            assert_eq!(story.epic.as_ref().unwrap().number, 1);
            assert_eq!(story.sprint.as_ref().unwrap().name, "Sprint B");
            assert_eq!(story.status.name, "In progress");
            assert_eq!(story.fields[0].value.as_deref(), Some("High"));
            assert!(
                story
                    .page
                    .page
                    .body
                    .trim_end()
                    .ends_with("Depends on ENG-3, see ENG-5."),
                "{}",
                story.page.page.body
            );
            assert_eq!(all[2].status.category, StatusCategory::Done);
            assert_eq!(all[2].sprint.as_ref().unwrap().name, "Sprint A");
            assert_eq!(all[3].row.kind, TicketType::Bug);
            assert_eq!(all[3].row.priority, Priority::High);
            assert_eq!(all[3].status.name, "Closed");
            assert_eq!(all[4].parent.as_ref().unwrap().number, 2);
            assert_eq!(all[4].status.name, "Needs review");
            assert_eq!(files.len(), 1);
            assert_eq!(files[0].filename, "note.txt");
            assert_eq!(files[0].size, 6);
            assert_eq!(files[0].uploaded_via.as_deref(), Some("Taiga import"));
            assert_eq!(
                comments[0],
                ("jane".to_string(), "Looks good, same as ENG-3.".to_string())
            );
            assert!(
                comments[1]
                    .1
                    .starts_with("Originally by Pat Unknown, 2026-12-04.\n\nWho owns ENG-5?")
            );
            let (file, size) = blobs.open(&files[0].sha256).unwrap().unwrap();
            assert_eq!(size, 6);
            drop(file);

            let again = import(&db, &blobs, false, 1 << 20).await;
            assert_eq!(again.tickets_created(), 0);
            assert_eq!(again.already_imported.len(), 5);
            assert_eq!(again.attachments, 0);
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn a_file_over_the_upload_limit_is_skipped_and_reported() {
        crate::store::block_on(async {
            let (db, admin) = testkit::setup().await;
            let dir = blob_dir("big");
            let blobs = crate::store::blobs::FsBlobs::new(&dir);
            let report = import(&db, &blobs, false, 3).await;
            assert_eq!(report.attachments, 0);
            assert_eq!(
                report.skipped_large_files,
                [("#2: note.txt".to_string(), 6)]
            );
            assert_eq!(report.tickets_created(), 5);
            let page = db
                .read(move |tx| {
                    let v = dt::get_ticket(tx, &admin, "eng", 2)?;
                    crate::domain::attachments::list_attachments(
                        tx,
                        &admin,
                        "eng",
                        v.page.page.id,
                        false,
                    )
                })
                .await
                .unwrap();
            assert!(page.is_empty());
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
}
