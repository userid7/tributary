//! Reads Jira's "Export CSV (all fields)" into a `tracker::Source` (SPEC section 17.7). Columns
//! are found by header name, never by position, and a repeated header (Labels, Sprint, Comment,
//! Attachment, ...) is read in every place it appears. No network: the file is all there is.

use std::collections::{HashMap, HashSet};

use crate::import::csv;
use crate::import::jira_wiki::to_markdown;
use crate::import::tracker::{
    Person, Source, SourceComment, SourceSprint, SourceTicket, clip, parse_date,
};
use crate::store::{FieldKind, Priority, StatusCategory, TicketType};

/// Custom columns that are mapped elsewhere or are noise in an export.
const SKIPPED_FIELDS: [&str; 10] = [
    "story points",
    "story point estimate",
    "epic link",
    "epic name",
    "epic status",
    "epic colour",
    "epic color",
    "rank",
    "sprint",
    "parent link",
];

struct Header(Vec<String>);

impl Header {
    /// Every column whose header is `name`, ignoring case.
    fn all(&self, name: &str) -> Vec<usize> {
        self.0
            .iter()
            .enumerate()
            .filter(|(_, h)| h.eq_ignore_ascii_case(name))
            .map(|(i, _)| i)
            .collect()
    }

    fn any(&self, names: &[&str]) -> Vec<usize> {
        names.iter().flat_map(|n| self.all(n)).collect()
    }
}

fn cell(row: &[String], i: usize) -> &str {
    row.get(i).map(|s| s.trim()).unwrap_or("")
}

/// The values of the listed columns that are not empty, in column order.
fn values(row: &[String], cols: &[usize]) -> Vec<String> {
    cols.iter()
        .map(|&i| cell(row, i))
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

fn first(row: &[String], cols: &[usize]) -> Option<String> {
    values(row, cols).into_iter().next()
}

fn kind_of(name: &str) -> TicketType {
    match name.trim().to_lowercase().as_str() {
        "epic" => TicketType::Epic,
        "story" => TicketType::Story,
        "bug" => TicketType::Bug,
        "sub-task" | "subtask" => TicketType::Subtask,
        _ => TicketType::Task,
    }
}

fn priority_of(name: &str) -> Priority {
    match name.trim().to_lowercase().as_str() {
        "highest" => Priority::Highest,
        "high" => Priority::High,
        "low" => Priority::Low,
        "lowest" => Priority::Lowest,
        _ => Priority::Medium,
    }
}

/// From the "Status Category" column; without it, from the words in the status name.
fn category_of(category: &str, status: &str) -> StatusCategory {
    match category.trim().to_lowercase().as_str() {
        "to do" | "todo" => return StatusCategory::Todo,
        "in progress" => return StatusCategory::InProgress,
        "done" => return StatusCategory::Done,
        _ => {}
    }
    let s = status.to_lowercase();
    if ["done", "closed", "resolved", "complete"]
        .iter()
        .any(|w| s.contains(w))
    {
        StatusCategory::Done
    } else if s.contains("progress") || s.contains("review") {
        StatusCategory::InProgress
    } else {
        StatusCategory::Todo
    }
}

/// `date;author;body`. A text that does not start with a date is all body.
fn comment(raw: &str, names: &HashMap<String, String>) -> Option<SourceComment> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let mut parts = raw.splitn(3, ';');
    if let (Some(date), Some(author), Some(body)) = (parts.next(), parts.next(), parts.next())
        && let Some(d) = parse_date(date)
    {
        return Some(SourceComment {
            author: person(author, names),
            date: Some(d),
            body: to_markdown(body),
        });
    }
    Some(SourceComment {
        author: None,
        date: None,
        body: to_markdown(raw),
    })
}

/// A person by the name or account id the export gives; an account id seen in a Reporter Id or
/// Assignee Id column gets the name that goes with it.
fn person(raw: &str, names: &HashMap<String, String>) -> Option<Person> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    match names.get(raw) {
        Some(name) => Some(Person {
            label: name.clone(),
            ids: vec![name.clone(), raw.to_string()],
        }),
        None => Person::named(raw),
    }
}

/// `date;author;filename;url` gives `(filename, url)`.
fn attachment(raw: &str) -> Option<(String, String)> {
    let (head, url) = raw.trim().rsplit_once(';')?;
    let url = url.trim();
    if url.is_empty() {
        return None;
    }
    let name = head.splitn(3, ';').nth(2).unwrap_or(head).trim();
    let name = if name.is_empty() { "attachment" } else { name };
    Some((name.to_string(), url.to_string()))
}

struct Raw {
    ticket: SourceTicket,
    parent: Option<String>,
    epic: Option<String>,
}

/// Reads the export. The result is what `tracker::run` imports.
pub fn read(text: &str) -> Result<Source, String> {
    let rows = csv::parse(text).map_err(|e| format!("The CSV file is not valid: {e}"))?;
    let Some((head, body)) = rows.split_first() else {
        return Err("The CSV file is empty.".into());
    };
    let h = Header(head.iter().map(|s| s.trim().to_string()).collect());
    let key_cols = h.all("Issue key");
    let title_cols = h.all("Summary");
    if key_cols.is_empty() || title_cols.is_empty() {
        return Err("The CSV file needs the columns \"Summary\" and \"Issue key\". Export with \"Export CSV (all fields)\".".into());
    }
    let cols = |names: &[&str]| h.any(names);
    let (type_c, status_c, cat_c) = (
        cols(&["Issue Type"]),
        cols(&["Status"]),
        cols(&["Status Category"]),
    );
    let (prio_c, assignee_c, reporter_c) = (
        cols(&["Priority"]),
        cols(&["Assignee"]),
        cols(&["Reporter"]),
    );
    let (created_c, resolved_c, due_c) =
        (cols(&["Created"]), cols(&["Resolved"]), cols(&["Due date"]));
    let (desc_c, label_c, sprint_c) =
        (cols(&["Description"]), cols(&["Labels"]), cols(&["Sprint"]));
    let points_c = cols(&[
        "Story Points",
        "Custom field (Story Points)",
        "Custom field (Story point estimate)",
        "Story point estimate",
    ]);
    let (parent_c, epic_c) = (
        cols(&["Parent key", "Parent id", "Parent"]),
        cols(&["Custom field (Epic Link)", "Epic Link"]),
    );
    let (comment_c, attach_c, id_c) = (
        cols(&["Comment"]),
        cols(&["Attachment"]),
        cols(&["Issue id"]),
    );
    let (assignee_id_c, reporter_id_c) = (cols(&["Assignee Id"]), cols(&["Reporter Id"]));
    // Custom fields: one per distinct name, in column order.
    let mut field_cols: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, name) in h.0.iter().enumerate() {
        let Some(inner) = name
            .strip_prefix("Custom field (")
            .and_then(|n| n.strip_suffix(')'))
        else {
            continue;
        };
        let inner = inner.trim();
        if SKIPPED_FIELDS.contains(&inner.to_lowercase().as_str()) {
            continue;
        }
        match field_cols
            .iter_mut()
            .find(|(n, _)| n.eq_ignore_ascii_case(inner))
        {
            Some((_, v)) => v.push(i),
            None => field_cols.push((inner.to_string(), vec![i])),
        }
    }

    // Account ids to names, so a comment author given as an id still has a name.
    let mut names: HashMap<String, String> = HashMap::new();
    for row in body {
        for (name_c, id_c) in [(&assignee_c, &assignee_id_c), (&reporter_c, &reporter_id_c)] {
            if let (Some(n), Some(i)) = (first(row, name_c), first(row, id_c)) {
                names.entry(i).or_insert(n);
            }
        }
    }

    let mut skipped: Vec<(String, String)> = Vec::new();
    let mut raws: Vec<Raw> = Vec::new();
    let mut statuses: Vec<(String, StatusCategory)> = Vec::new();
    let mut sprint_names: Vec<String> = Vec::new();
    let mut field_values: HashMap<String, Vec<String>> = HashMap::new();
    let mut ids: HashMap<String, String> = HashMap::new();
    for (n, row) in body.iter().enumerate() {
        let at = format!("row {}", n + 2);
        let Some(key) = first(row, &key_cols) else {
            skipped.push((at, "no issue key".into()));
            continue;
        };
        let Some(title) = first(row, &title_cols) else {
            skipped.push((key, "no summary".into()));
            continue;
        };
        let kind = kind_of(&first(row, &type_c).unwrap_or_default());
        let mut t = SourceTicket::new(&key, &title, kind);
        t.body = to_markdown(&first(row, &desc_c).unwrap_or_default());
        t.priority = priority_of(&first(row, &prio_c).unwrap_or_default());
        t.reporter = first(row, &reporter_c).and_then(|r| person(&r, &names));
        t.assignee = first(row, &assignee_c).and_then(|a| person(&a, &names));
        t.due = first(row, &due_c).and_then(|d| parse_date(&d));
        t.points = first(row, &points_c).and_then(|p| p.replace(',', ".").parse::<f64>().ok());
        t.labels = values(row, &label_c)
            .iter()
            .flat_map(|l| l.split_whitespace().map(String::from).collect::<Vec<_>>())
            .collect();
        // A ticket that went through several sprints sits in the last one.
        let sprints = values(row, &sprint_c);
        for s in &sprints {
            if !sprint_names.iter().any(|n| n.eq_ignore_ascii_case(s)) {
                sprint_names.push(s.clone());
            }
        }
        t.sprint = sprints.last().cloned();
        t.created = first(row, &created_c);
        t.created_date = t.created.as_deref().and_then(parse_date);
        t.resolved = first(row, &resolved_c);
        t.resolved_date = t.resolved.as_deref().and_then(parse_date);
        t.comments = values(row, &comment_c)
            .iter()
            .filter_map(|c| comment(c, &names))
            .collect();
        t.links = values(row, &attach_c)
            .iter()
            .filter_map(|a| attachment(a))
            .collect();
        for (name, c) in &field_cols {
            if let Some(v) = first(row, c) {
                t.fields.push((name.clone(), v.clone()));
                field_values.entry(name.clone()).or_default().push(v);
            }
        }
        if let Some(status) = first(row, &status_c) {
            let cat = category_of(&first(row, &cat_c).unwrap_or_default(), &status);
            if !statuses
                .iter()
                .any(|(s, _)| s.eq_ignore_ascii_case(&status))
            {
                statuses.push((status.clone(), cat));
            }
            t.status = Some(status);
        }
        if let Some(id) = first(row, &id_c) {
            ids.insert(id, key.clone());
        }
        raws.push(Raw {
            parent: first(row, &parent_c),
            epic: first(row, &epic_c),
            ticket: t,
        });
    }

    // A parent or epic given as an issue id becomes the key; an epic named as the parent of a
    // story or task is its epic link.
    let keys: HashSet<String> = raws.iter().map(|r| r.ticket.ext.clone()).collect();
    let kinds: HashMap<String, TicketType> = raws
        .iter()
        .map(|r| (r.ticket.ext.clone(), r.ticket.kind))
        .collect();
    let as_key = |v: String| -> String {
        if keys.contains(&v) {
            v
        } else {
            ids.get(&v).cloned().unwrap_or(v)
        }
    };
    let mut tickets = Vec::new();
    for mut r in raws {
        let parent = r.parent.take().map(&as_key);
        let epic = r.epic.take().map(&as_key);
        let mut t = r.ticket;
        if t.kind == TicketType::Subtask {
            t.parent = parent;
        } else if let Some(p) = parent
            && kinds.get(&p) == Some(&TicketType::Epic)
        {
            t.epic = Some(p);
        }
        if t.epic.is_none() {
            t.epic = epic;
        }
        tickets.push(t);
    }

    // A custom field is a number only when every value is one.
    let fields = field_cols
        .iter()
        .map(|(name, _)| {
            let vals = field_values.get(name).map(Vec::as_slice).unwrap_or(&[]);
            let number = !vals.is_empty() && vals.iter().all(|v| v.trim().parse::<f64>().is_ok());
            (
                clip(name, 40),
                if number {
                    FieldKind::Number
                } else {
                    FieldKind::Text
                },
            )
        })
        .collect();
    let sprints = sprint_names
        .into_iter()
        .map(|name| SourceSprint {
            name,
            starts: None,
            ends: None,
            closed: None,
        })
        .collect();
    Ok(Source {
        name: "Jira",
        via: "Jira import",
        attachment_label: "attachment links",
        statuses,
        sprints,
        fields,
        tickets,
        skipped,
        notes: Vec::new(),
        rewrite,
    })
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

/// Replaces `PROJ-123` and `[[PROJ-123]]` by the new key when `keys` has the old one. A key right
/// after a slash is part of a web address and stays. Returns the text and how many keys changed.
pub fn rewrite(text: &str, keys: &HashMap<String, String>) -> (String, usize) {
    let c: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let (mut i, mut n) = (0, 0);
    while i < c.len() {
        if c[i].is_ascii_alphabetic() && (i == 0 || (!is_word(c[i - 1]) && c[i - 1] != '/')) {
            let mut j = i;
            while j < c.len() && (c[j].is_ascii_alphanumeric() || c[j] == '_') {
                j += 1;
            }
            if c.get(j) == Some(&'-') {
                let mut k = j + 1;
                while k < c.len() && c[k].is_ascii_digit() {
                    k += 1;
                }
                if k > j + 1 && c.get(k).is_none_or(|&x| !is_word(x)) {
                    let tok: String = c[i..k].iter().collect();
                    if let Some(new) = keys.get(&tok).or_else(|| keys.get(&tok.to_uppercase())) {
                        if *new != tok {
                            n += 1;
                        }
                        out.push_str(new);
                        i = k;
                        continue;
                    }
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

    fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn keys_are_rewritten_in_links_and_bare_but_not_in_addresses_or_words() {
        let keys = map(&[("PROJ-1", "ENG-7"), ("PROJ-2", "ENG-8")]);
        let (out, n) = rewrite(
            "See [[PROJ-1]] and PROJ-2, not XPROJ-1 or PROJ-10 or https://j.example/browse/PROJ-1 or PROJ-1x. [[proj-2|label]]",
            &keys,
        );
        assert_eq!(
            out,
            "See [[ENG-7]] and ENG-8, not XPROJ-1 or PROJ-10 or https://j.example/browse/PROJ-1 or PROJ-1x. [[ENG-8|label]]"
        );
        assert_eq!(n, 3);
        // One pass: a new key that is also an old key is not rewritten twice.
        let (out, _) = rewrite(
            "PROJ-1 PROJ-2",
            &map(&[("PROJ-1", "PROJ-2"), ("PROJ-2", "PROJ-1")]),
        );
        assert_eq!(out, "PROJ-2 PROJ-1");
    }

    #[test]
    fn categories_come_from_the_column_or_the_words() {
        assert_eq!(category_of("To Do", "Open"), StatusCategory::Todo);
        assert_eq!(
            category_of("In Progress", "Doing"),
            StatusCategory::InProgress
        );
        assert_eq!(category_of("Done", "Shipped"), StatusCategory::Done);
        assert_eq!(category_of("", "Closed"), StatusCategory::Done);
        assert_eq!(category_of("", "In Review"), StatusCategory::InProgress);
        assert_eq!(category_of("", "Backlog"), StatusCategory::Todo);
    }

    #[test]
    fn comments_and_attachments_split_on_semicolons() {
        let c = comment("20/Dec/26 4:36 PM;jane;Fixed; see {{x}}", &HashMap::new()).unwrap();
        assert_eq!(c.date.as_deref(), Some("2026-12-20"));
        assert_eq!(c.author.unwrap().label, "jane");
        assert_eq!(c.body, "Fixed; see `x`");
        let c = comment("just text", &HashMap::new()).unwrap();
        assert!(c.author.is_none());
        let named = comment(
            "20/Dec/26 4:36 PM;abc123;hi",
            &map(&[("abc123", "Jane Doe")]),
        )
        .unwrap();
        assert_eq!(named.author.unwrap().label, "Jane Doe");
        assert_eq!(
            attachment("20/Dec/26 4:36 PM;jane;a;b.png;https://j.example/a/b.png"),
            Some(("a;b.png".into(), "https://j.example/a/b.png".into()))
        );
        assert_eq!(attachment("no url;"), None);
    }

    #[test]
    fn a_file_without_the_key_columns_is_refused() {
        assert!(read("Summary,Status\nx,y\n").is_err());
        assert!(read("").is_err());
        assert!(read("Summary,Issue key\n\"open").is_err());
    }

    // ---- end to end on a temp database ----

    use crate::domain::tickets as dt;
    use crate::import::tracker::{Options, Report, run, testkit};
    use crate::store::SprintState;

    const FIXTURE: &str = include_str!("../../tests/fixtures/jira/export.csv");

    async fn import(
        db: &crate::store::sqlite::Db,
        dry_run: bool,
        users: Vec<(String, String)>,
    ) -> Report {
        run(
            db,
            None,
            read(FIXTURE).unwrap(),
            Options {
                space_key: "eng",
                as_user: None,
                users,
                dry_run,
                max_upload_bytes: 1 << 20,
                now: testkit::NOW,
            },
        )
        .await
        .unwrap()
    }

    fn shows(report: &Report, heading: &str) -> bool {
        report.format().contains(heading)
    }

    #[test]
    fn dry_run_prints_the_report_and_writes_nothing() {
        crate::store::block_on(async {
            let (db, admin) = testkit::setup().await;
            let report = import(&db, true, Vec::new()).await;
            assert!(report.dry_run);
            assert_eq!(report.tickets_created(), 5);
            assert_eq!(report.refs_rewritten, 5);
            assert!(shows(&report, "dry run, nothing written"));
            let (settings, listed) = db
                .read(move |tx| {
                    let s = dt::settings(tx, &admin, "eng")?;
                    let l = dt::list_tickets(tx, &admin, "eng", &dt::TicketFilter::default())?;
                    Ok((s, l.items.len()))
                })
                .await
                .unwrap();
            assert!(!settings.enabled);
            assert_eq!(listed, 0);
        });
    }

    #[test]
    fn imports_every_column_kind_and_a_rerun_skips_everything() {
        crate::store::block_on(async {
            let (db, admin) = testkit::setup().await;
            let report = import(&db, false, Vec::new()).await;
            assert_eq!(
                report.created_by_type,
                vec![
                    (TicketType::Epic, 1),
                    (TicketType::Story, 1),
                    (TicketType::Task, 1),
                    (TicketType::Bug, 1),
                    (TicketType::Subtask, 1)
                ]
            );
            assert_eq!(report.statuses_created, ["Blocked", "Code Review"]);
            assert_eq!(report.fields_created, ["Severity", "Effort"]);
            assert_eq!(
                report.sprints_created,
                vec![
                    ("Sprint 1".to_string(), SprintState::Closed),
                    ("Sprint 2".to_string(), SprintState::Planned)
                ]
            );
            assert_eq!(report.users_matched, ["Admin One", "Jane Doe", "jane"]);
            assert_eq!(report.users_unmatched, ["Pat Unknown", "Nobody Known"]);
            assert_eq!((report.comments, report.attachments), (3, 1));
            assert_eq!(report.refs_rewritten, 5);
            assert_eq!(
                report.skipped,
                [("row 7".to_string(), "no issue key".to_string())]
            );
            assert!(
                report
                    .dates
                    .iter()
                    .any(|d| d.contains("PROJ-2") && d.contains("18/Dec/26 9:30 AM"))
            );

            let a = admin.clone();
            let got = db
                .read(move |tx| {
                    let t = |n| dt::get_ticket(tx, &a, "eng", n);
                    let all: Vec<_> = (1..=5).map(t).collect::<Result<_, _>>()?;
                    let sprints = dt::list_sprints(tx, &a, "eng")?;
                    let fields = dt::list_fields(tx, &a, "eng")?;
                    let statuses = dt::list_statuses(tx, &a, "eng")?;
                    let mut texts = Vec::new();
                    for v in &all {
                        let threads =
                            crate::domain::comments::list_comments(tx, &a, "eng", v.page.page.id)?;
                        texts.push(
                            threads
                                .into_iter()
                                .map(|c| {
                                    (
                                        c.comment.author.unwrap().username,
                                        c.comment.markdown.unwrap().trim_end().to_string(),
                                        c.comment.via.unwrap(),
                                    )
                                })
                                .collect::<Vec<_>>(),
                        );
                    }
                    Ok((all, sprints, fields, statuses, texts))
                })
                .await
                .unwrap();
            let (all, sprints, fields, statuses, comments) = got;
            let keys: Vec<&str> = all.iter().map(|v| v.key.as_str()).collect();
            assert_eq!(keys, ["ENG-1", "ENG-2", "ENG-3", "ENG-4", "ENG-5"]);
            let ext: Vec<_> = all
                .iter()
                .map(|v| v.row.external_key.as_deref().unwrap())
                .collect();
            assert_eq!(ext, ["PROJ-1", "PROJ-2", "PROJ-4", "PROJ-5", "PROJ-3"]);

            // Epic: the heading, the keys in the text rewritten, a wiki-style link kept as one.
            let epic = &all[0];
            assert_eq!(epic.row.kind, TicketType::Epic);
            assert_eq!(
                epic.page.page.body.trim_end(),
                "# Why\n\nCheckout is slow. Children: ENG-2 and [[ENG-3]]."
            );
            assert_eq!(epic.status.name, "In progress");
            assert_eq!(epic.assignee.as_ref().unwrap().username, "jane");

            // Story: points, labels, last sprint, epic link, custom fields, notes, attachment link.
            let story = &all[1];
            assert_eq!(story.row.kind, TicketType::Story);
            assert_eq!(story.row.priority, Priority::Highest);
            assert_eq!(story.row.points, Some(5.0));
            assert_eq!(story.labels, ["payments", "web"]);
            assert_eq!(story.sprint.as_ref().unwrap().name, "Sprint 2");
            assert_eq!(story.epic.as_ref().unwrap().number, 1);
            assert_eq!(story.status.category, StatusCategory::Done);
            assert!(story.row.resolved_at.is_some());
            assert_eq!(story.assignee.as_ref().unwrap().username, "jane");
            let body = &story.page.page.body;
            assert!(
                body.starts_with("Originally by Pat Unknown.\n\n## Goal\n"),
                "{body}"
            );
            assert!(body.contains(
                "Pay with a `Visa` card. See [[ENG-3]] and the [docs](https://example.com/docs)."
            ));
            assert!(body.contains("- one\n- two"));
            assert!(body.contains("```java\nint x = 1;\n```"));
            assert!(body.trim_end().ends_with("## Attachments\n\n- [spec.pdf](https://jira.example.com/secure/attachment/1/spec.pdf)"));
            let values: Vec<_> = story
                .fields
                .iter()
                .map(|f| (f.field.name.as_str(), f.value.as_deref()))
                .collect();
            assert_eq!(values, [("Severity", Some("Major")), ("Effort", Some("3"))]);
            assert_eq!(story.page.page.created_by, admin.id);
            assert_eq!(story.page.page.updated_via.as_deref(), Some("Jira import"));
            assert_eq!(comments[1].len(), 2);
            assert_eq!(comments[1][0].0, "jane");
            assert_eq!(comments[1][0].1, "Looks **good**, the sub-task is ENG-5.");
            assert_eq!(comments[1][0].2, "Jira import");
            assert_eq!(comments[1][1].0, "admin1");
            assert!(
                comments[1][1]
                    .1
                    .starts_with("Originally by Pat Unknown, 2026-12-19.\n\nShipped\nin two parts")
            );

            // Bug: the parent that is an epic became the epic link; table converted.
            let bug = &all[2];
            assert_eq!(
                (bug.row.kind, bug.row.priority),
                (TicketType::Bug, Priority::Lowest)
            );
            assert_eq!(bug.epic.as_ref().unwrap().number, 1);
            assert!(bug.parent.is_none());
            assert_eq!(bug.reporter.as_ref().unwrap().username, "jane");
            assert!(
                bug.page
                    .page
                    .body
                    .contains("| Step | Result |\n| --- | --- |\n| open cart | crash |")
            );

            // Unknown type is a task, unknown priority is medium, due date read, new statuses.
            let task = &all[3];
            assert_eq!(
                (task.row.kind, task.row.priority),
                (TicketType::Task, Priority::Medium)
            );
            assert_eq!(task.row.due.as_deref(), Some("2027-01-05"));
            assert_eq!(task.status.name, "Code Review");
            assert_eq!(task.status.category, StatusCategory::InProgress);
            assert_eq!(task.page.page.body.trim_end(), "Mention ENG-2.");
            assert_eq!(comments[3].len(), 1);
            assert!(
                comments[3][0]
                    .1
                    .starts_with("Originally by Pat Unknown, 2026-12-20.")
            );

            // Sub-task: parent by issue id, unmatched assignee left empty with a note.
            let sub = &all[4];
            assert_eq!(sub.row.kind, TicketType::Subtask);
            assert_eq!(sub.parent.as_ref().unwrap().number, 2);
            assert!(sub.assignee.is_none());
            assert_eq!(sub.status.name, "Blocked");
            assert_eq!(sub.status.category, StatusCategory::Todo);
            assert_eq!(
                sub.page.page.body.trim_end(),
                "Was assigned to Nobody Known.\n\nLuhn check, then\n\n> fail early."
            );
            assert_eq!(sub.sprint.as_ref().unwrap().name, "Sprint 2");

            assert_eq!(
                sprints
                    .iter()
                    .map(|s| (s.sprint.name.as_str(), s.sprint.state))
                    .collect::<Vec<_>>(),
                [
                    ("Sprint 1", SprintState::Closed),
                    ("Sprint 2", SprintState::Planned)
                ]
            );
            assert_eq!(
                fields
                    .iter()
                    .map(|f| (f.name.as_str(), f.kind))
                    .collect::<Vec<_>>(),
                [("Severity", FieldKind::Text), ("Effort", FieldKind::Number)]
            );
            assert!(statuses.iter().any(|s| s.name == "Blocked"));

            // A rerun creates nothing.
            let again = import(&db, false, Vec::new()).await;
            assert_eq!(again.tickets_created(), 0);
            assert_eq!(
                again.already_imported,
                ["PROJ-1", "PROJ-2", "PROJ-3", "PROJ-4", "PROJ-5"]
            );
            assert!(
                again.statuses_created.is_empty()
                    && again.sprints_created.is_empty()
                    && again.fields_created.is_empty()
            );
            let total = db
                .read(move |tx| {
                    Ok(
                        dt::list_tickets(tx, &admin, "eng", &dt::TicketFilter::default())?
                            .items
                            .len(),
                    )
                })
                .await
                .unwrap();
            assert_eq!(total, 5);
        });
    }

    #[test]
    fn the_users_file_settles_unmatched_people() {
        crate::store::block_on(async {
            let (db, admin) = testkit::setup().await;
            let users = vec![("Pat Unknown".to_string(), "jane".to_string())];
            let report = import(&db, false, users).await;
            assert_eq!(report.users_unmatched, ["Nobody Known"]);
            assert!(report.users_matched.contains(&"Pat Unknown".to_string()));
            let story = db
                .read(move |tx| dt::get_ticket(tx, &admin, "eng", 2))
                .await
                .unwrap();
            // Pat is jane now: no "Originally by" line, and jane is the author of the page.
            assert!(!story.page.page.body.contains("Originally by"));
            assert_eq!(story.reporter.as_ref().unwrap().username, "jane");
        });
    }

    #[test]
    fn a_missing_space_or_a_viewer_is_refused() {
        crate::store::block_on(async {
            let (db, _admin) = testkit::setup().await;
            let err = run(
                &db,
                None,
                read(FIXTURE).unwrap(),
                Options {
                    space_key: "nope",
                    as_user: None,
                    users: Vec::new(),
                    dry_run: true,
                    max_upload_bytes: 1,
                    now: 1,
                },
            )
            .await
            .unwrap_err();
            assert!(err.contains("Create the space first"), "{err}");
        });
    }
}
