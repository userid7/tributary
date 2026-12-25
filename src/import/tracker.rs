//! The part of the Jira and Taiga importers that writes to Tributary (SPEC section 17.7).
//!
//! A source file is first read into a `Source` (tickets, statuses, sprints, custom fields, people
//! as written in the export). `run` then matches people to users, plans what has to be created,
//! and, unless `--dry-run`, writes it in one transaction through the same domain functions the
//! API uses: tickets in a first pass, then, once every ticket has its new key, the key rewriting,
//! comments and attachments in a second pass. Nothing here touches SQL.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::domain::attachments::{self, clean_filename};
use crate::domain::auth::Client;
use crate::domain::comments::{self, MAX_BODY_BYTES};
use crate::domain::spaces::{self, Role};
use crate::domain::tickets::{
    self, FieldRef, MoveTo, NewTicket, SprintRef, StatusRef,
    sprints::{date_from_days, days_from_date},
};
use crate::domain::{Error, PageId, pages};
use crate::import::obsidian::{format_domain_err, resolve_actor};
use crate::store::blobs::FsBlobs;
use crate::store::sqlite::Db;
use crate::store::{
    ExternalKey, FieldKind, Priority, Sprint, SprintState, StatusCategory, TicketField,
    TicketSettings, TicketStatus, TicketType, Tx, User, UserQuery, UserStatusFilter, UserSummary,
};

const NAME_MAX: usize = 40;
const SPRINT_NAME_MAX: usize = 60;
const TITLE_MAX: usize = 200;
const TEXT_VALUE_MAX: usize = 500;
const FIELDS_MAX: usize = 20;
const LABELS_MAX: usize = 20;

/// A person as the export names them: the text to show and every string that may identify them
/// (user name, e-mail, display name, account id).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Person {
    pub label: String,
    pub ids: Vec<String>,
}

impl Person {
    pub fn named(label: &str) -> Option<Self> {
        let label = label.trim();
        (!label.is_empty()).then(|| Self {
            label: label.to_string(),
            ids: vec![label.to_string()],
        })
    }
}

#[derive(Debug, Clone)]
pub struct SourceComment {
    pub author: Option<Person>,
    pub date: Option<String>,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct SourceTicket {
    /// The key or reference in the source (`PROJ-12`, `#34`); it goes to `external_key`.
    pub ext: String,
    pub title: String,
    /// Markdown, before the notes and the key rewriting.
    pub body: String,
    pub kind: TicketType,
    pub status: Option<String>,
    pub priority: Priority,
    pub reporter: Option<Person>,
    pub assignee: Option<Person>,
    /// `YYYY-MM-DD`.
    pub due: Option<String>,
    pub points: Option<f64>,
    pub labels: Vec<String>,
    pub sprint: Option<String>,
    /// `ext` of the epic.
    pub epic: Option<String>,
    /// `ext` of the parent (sub-tasks only).
    pub parent: Option<String>,
    /// Custom field name and value.
    pub fields: Vec<(String, String)>,
    pub comments: Vec<SourceComment>,
    /// Attachment links (name, url) put at the end of the text (Jira).
    pub links: Vec<(String, String)>,
    /// Attachment files (Taiga).
    pub files: Vec<SourceFile>,
    /// When it was created in the source, as written: for the report only.
    pub created: Option<String>,
    pub resolved: Option<String>,
    /// `YYYY-MM-DD`, to date a sprint that has no dates of its own.
    pub created_date: Option<String>,
    pub resolved_date: Option<String>,
}

impl SourceTicket {
    pub fn new(ext: &str, title: &str, kind: TicketType) -> Self {
        Self {
            ext: ext.to_string(),
            title: title.to_string(),
            body: String::new(),
            kind,
            status: None,
            priority: Priority::Medium,
            reporter: None,
            assignee: None,
            due: None,
            points: None,
            labels: Vec::new(),
            sprint: None,
            epic: None,
            parent: None,
            fields: Vec::new(),
            comments: Vec::new(),
            links: Vec::new(),
            files: Vec::new(),
            created: None,
            resolved: None,
            created_date: None,
            resolved_date: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SourceSprint {
    pub name: String,
    pub starts: Option<String>,
    pub ends: Option<String>,
    /// `Some` when the source says (Taiga's `closed`); `None` means closed when every ticket in
    /// it is done (Jira).
    pub closed: Option<bool>,
}

pub struct Source {
    /// `Jira` or `Taiga`.
    pub name: &'static str,
    /// `Jira import` or `Taiga import`.
    pub via: &'static str,
    /// `attachment links` or `attachments`.
    pub attachment_label: &'static str,
    pub statuses: Vec<(String, StatusCategory)>,
    pub sprints: Vec<SourceSprint>,
    pub fields: Vec<(String, FieldKind)>,
    pub tickets: Vec<SourceTicket>,
    /// Rows or items the reader could not use: what they were and why.
    pub skipped: Vec<(String, String)>,
    pub notes: Vec<String>,
    /// Rewrites references to source keys; returns the new text and how many it changed.
    pub rewrite: fn(&str, &HashMap<String, String>) -> (String, usize),
}

pub struct Options<'a> {
    pub space_key: &'a str,
    pub as_user: Option<&'a str>,
    /// `source,username` rows of the `--users` file.
    pub users: Vec<(String, String)>,
    pub dry_run: bool,
    pub max_upload_bytes: u64,
    pub now: i64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub source: String,
    pub space_key: String,
    pub actor_username: String,
    pub dry_run: bool,
    pub created_by_type: Vec<(TicketType, usize)>,
    pub already_imported: Vec<String>,
    pub statuses_created: Vec<String>,
    pub sprints_created: Vec<(String, SprintState)>,
    pub fields_created: Vec<String>,
    pub users_matched: Vec<String>,
    pub users_unmatched: Vec<String>,
    /// Matched, but without the editor role (they could not be the author).
    pub users_limited: Vec<String>,
    pub comments: usize,
    pub attachments: usize,
    pub attachment_label: String,
    pub refs_rewritten: usize,
    pub skipped: Vec<(String, String)>,
    pub skipped_large_files: Vec<(String, u64)>,
    pub notes: Vec<String>,
    pub dates: Vec<String>,
}

impl Report {
    pub fn tickets_created(&self) -> usize {
        self.created_by_type.iter().map(|(_, n)| n).sum()
    }

    pub fn format(&self) -> String {
        let mut out = format!(
            "{} import into space \"{}\" (as {}){}:\n",
            self.source,
            self.space_key,
            self.actor_username,
            if self.dry_run {
                ", dry run, nothing written"
            } else {
                ""
            }
        );
        let by_type: Vec<String> = self
            .created_by_type
            .iter()
            .map(|(k, n)| format!("{} {n}", k.as_str()))
            .collect();
        out.push_str(&format!(
            "Tickets {}: {}{}\n",
            if self.dry_run { "to create" } else { "created" },
            self.tickets_created(),
            if by_type.is_empty() {
                String::new()
            } else {
                format!(" ({})", by_type.join(", "))
            }
        ));
        list(&mut out, "Already imported", &self.already_imported);
        list(&mut out, "Statuses created", &self.statuses_created);
        let sprints: Vec<String> = self
            .sprints_created
            .iter()
            .map(|(n, s)| format!("{n} ({})", s.as_str()))
            .collect();
        list(&mut out, "Sprints created", &sprints);
        list(&mut out, "Custom fields created", &self.fields_created);
        list(&mut out, "Users matched", &self.users_matched);
        list(&mut out, "Users unmatched", &self.users_unmatched);
        if !self.users_limited.is_empty() {
            list(
                &mut out,
                "Users matched but without the editor role (their text is written as the import user)",
                &self.users_limited,
            );
        }
        out.push_str(&format!("Comments: {}\n", self.comments));
        out.push_str(&format!(
            "{}: {}\n",
            capitalise(&self.attachment_label),
            self.attachments
        ));
        out.push_str(&format!("References rewritten: {}\n", self.refs_rewritten));
        let skipped: Vec<String> = self
            .skipped
            .iter()
            .map(|(what, why)| format!("{what}: {why}"))
            .collect();
        list(&mut out, "Rows skipped", &skipped);
        if !self.skipped_large_files.is_empty() {
            let large: Vec<String> = self
                .skipped_large_files
                .iter()
                .map(|(n, s)| format!("{n} ({s} bytes)"))
                .collect();
            list(&mut out, "Skipped large files", &large);
        }
        if !self.notes.is_empty() {
            list(&mut out, "Notes", &self.notes);
        }
        if !self.dates.is_empty() {
            list(
                &mut out,
                &format!("Dates in {} (not stored)", self.source),
                &self.dates,
            );
        }
        out
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

fn list(out: &mut String, heading: &str, items: &[String]) {
    if items.is_empty() {
        out.push_str(&format!("{heading}: 0\n"));
        return;
    }
    out.push_str(&format!("{heading} ({}):\n", items.len()));
    for item in items {
        out.push_str(&format!("  - {item}\n"));
    }
}

// ---- small helpers shared with the readers ---------------------------------------------------

/// At most `n` characters, trimmed.
pub fn clip(s: &str, n: usize) -> String {
    s.trim()
        .chars()
        .take(n)
        .collect::<String>()
        .trim()
        .to_string()
}

fn valid_date(y: i64, m: i64, d: i64) -> bool {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    y >= 1 && (1..=days).contains(&d)
}

fn month_number(name: &str) -> Option<i64> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let lower = name.to_ascii_lowercase();
    MONTHS
        .iter()
        .position(|m| lower.starts_with(m))
        .map(|p| p as i64 + 1)
}

/// `2026-12-20`, `2026-12-20 16:36`, `2026-12-20T16:36:00Z` and Jira's `20/Dec/26 4:36 PM` (also
/// `20/Dec/2026`) as `YYYY-MM-DD`. Anything else is `None`.
pub fn parse_date(s: &str) -> Option<String> {
    let first = s.split_whitespace().next()?;
    let (y, m, d) = if first.len() >= 10 && first.as_bytes().get(4) == Some(&b'-') {
        let part = first.get(..10)?;
        let n = |a: usize, b: usize| part.get(a..b)?.parse::<i64>().ok();
        (n(0, 4)?, n(5, 7)?, n(8, 10)?)
    } else {
        let parts: Vec<&str> = first.split(['/', '-']).collect();
        if parts.len() != 3 {
            return None;
        }
        let d: i64 = parts[0].parse().ok()?;
        let m = month_number(parts[1])?;
        let mut y: i64 = parts[2].parse().ok()?;
        if parts[2].len() <= 2 {
            y += 2000;
        }
        (y, m, d)
    };
    valid_date(y, m, d).then(|| format!("{y:04}-{m:02}-{d:02}"))
}

/// Reads the rows of a `--users` file: `source,username`. A first row that says `source` is a
/// header and is skipped.
pub fn parse_user_map(text: &str) -> Result<Vec<(String, String)>, String> {
    let rows = crate::import::csv::parse(text)
        .map_err(|e| format!("The users file is not valid: {e}."))?;
    let mut out = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let source = row.first().map(|s| s.trim()).unwrap_or("");
        let user = row.get(1).map(|s| s.trim()).unwrap_or("");
        if i == 0 && source.eq_ignore_ascii_case("source") {
            continue;
        }
        if source.is_empty() || user.is_empty() {
            return Err(format!(
                "Row {} of the users file needs a source and a username.",
                i + 1
            ));
        }
        out.push((source.to_string(), user.to_string()));
    }
    Ok(out)
}

// ---- people ----------------------------------------------------------------------------------

/// The user a person is: match by user name, then e-mail, then display name (each ignoring case),
/// then the `--users` rows. A name that fits two people is not a match.
pub fn match_person<'a>(
    p: &Person,
    users: &'a [UserSummary],
    map: &[(String, String)],
) -> Option<&'a UserSummary> {
    let ids: Vec<String> = std::iter::once(&p.label)
        .chain(p.ids.iter())
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    type Stage = dyn Fn(&UserSummary) -> Option<String>;
    let stages: [&Stage; 3] = [
        &|u| Some(u.username.to_lowercase()),
        &|u| u.email.as_ref().map(|e| e.to_lowercase()),
        &|u| Some(u.display_name.to_lowercase()),
    ];
    for stage in stages {
        for id in &ids {
            let found: Vec<&UserSummary> = users
                .iter()
                .filter(|u| stage(u).as_deref() == Some(id.as_str()))
                .collect();
            if found.len() == 1 {
                return Some(found[0]);
            }
        }
    }
    for id in &ids {
        for (source, username) in map {
            if source.trim().to_lowercase() == *id {
                let username = username.trim().to_lowercase();
                if let Some(u) = users.iter().find(|u| u.username.to_lowercase() == username) {
                    return Some(u);
                }
            }
        }
    }
    None
}

fn people_of(src: &Source) -> Vec<Person> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<Person> = Vec::new();
    let mut add = |p: &Person| {
        let key = p.label.to_lowercase();
        match seen.get(&key) {
            Some(&i) => {
                for id in &p.ids {
                    if !out[i].ids.contains(id) {
                        out[i].ids.push(id.clone());
                    }
                }
            }
            None => {
                seen.insert(key, out.len());
                out.push(p.clone());
            }
        }
    };
    for t in &src.tickets {
        t.reporter.iter().for_each(&mut add);
        t.assignee.iter().for_each(&mut add);
        for c in &t.comments {
            c.author.iter().for_each(&mut add);
        }
    }
    out
}

// ---- what the database holds -----------------------------------------------------------------

struct Resolved {
    user: User,
    role: Option<Role>,
}

struct Snapshot {
    importer: User,
    space_id: crate::domain::SpaceId,
    settings: TicketSettings,
    statuses: Vec<TicketStatus>,
    sprints: Vec<Sprint>,
    fields: Vec<TicketField>,
    existing: Vec<ExternalKey>,
    /// By lower-case label.
    resolved: HashMap<String, Resolved>,
}

fn storage(msg: String) -> Error {
    Error::Storage(msg.into())
}

fn snapshot(
    tx: &mut dyn Tx,
    key: &str,
    as_user: Option<&str>,
    people: &[Person],
    map: &[(String, String)],
) -> crate::domain::Result<Snapshot> {
    let importer = resolve_actor(tx, as_user)?;
    if tx.space_for(importer.id, true, key)?.is_none() {
        return Err(storage(format!(
            "Create the space first: space '{key}' does not exist."
        )));
    }
    let view = spaces::require_role(tx, &importer, key, Role::Editor).map_err(|e| match e {
        Error::RoleTooLow => storage(format!(
            "User '{}' does not have editor permission in space '{key}'.",
            importer.username
        )),
        Error::NotFound => storage(format!(
            "User '{}' has no access to space '{key}'.",
            importer.username
        )),
        other => other,
    })?;
    let space_id = view.space.id;
    let mut users: Vec<UserSummary> = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let batch = tx.list_users(&UserQuery {
            search: None,
            status: UserStatusFilter::Active,
            after_username: after.clone(),
            limit: 100,
        })?;
        after = batch.last().map(|u| u.username.clone());
        let n = batch.len();
        users.extend(batch);
        if n < 100 {
            break;
        }
    }
    let mut resolved = HashMap::new();
    for p in people {
        if let Some(u) = match_person(p, &users, map) {
            let user = tx.user(u.id)?.ok_or(Error::NotFound)?;
            let role = tx
                .space_for(user.id, user.is_site_admin, key)?
                .map(|v| v.role);
            resolved.insert(p.label.to_lowercase(), Resolved { user, role });
        }
    }
    Ok(Snapshot {
        importer,
        space_id,
        settings: tx.ticket_settings(space_id)?,
        statuses: tx.ticket_statuses(space_id)?,
        sprints: tx.sprints(space_id)?,
        fields: tx.ticket_fields(space_id)?,
        existing: tx.ticket_external_keys(space_id)?,
        resolved,
    })
}

// ---- the plan --------------------------------------------------------------------------------

struct PlannedComment {
    actor: User,
    body: String,
}

struct PlannedTicket {
    t: SourceTicket,
    actor: User,
    /// Username of the assignee, when they match and can see the space.
    assignee: Option<String>,
    /// The text before the key rewriting.
    text: String,
    comments: Vec<PlannedComment>,
    /// Name, sha256 and size of the files already stored.
    stored: Vec<(String, String, u64)>,
}

struct PlannedSprint {
    name: String,
    starts: Option<String>,
    ends: Option<String>,
    close: bool,
}

struct Plan {
    key: String,
    via: &'static str,
    now: i64,
    importer: User,
    enable: bool,
    statuses: Vec<(String, StatusCategory)>,
    fields: Vec<(String, FieldKind)>,
    sprints: Vec<PlannedSprint>,
    /// In creation order: epics, then the other tickets, then sub-tasks.
    tickets: Vec<PlannedTicket>,
    /// Source key to the key it has in Tributary, for tickets already there.
    known_keys: HashMap<String, String>,
    next_number: i64,
    prefix: Option<String>,
    rewrite: fn(&str, &HashMap<String, String>) -> (String, usize),
}

fn note_once(notes: &mut Vec<String>, n: String) {
    if !notes.contains(&n) {
        notes.push(n);
    }
}

fn build(src: Source, snap: &Snapshot, opts: &Options<'_>) -> (Plan, Report) {
    let mut report = Report {
        source: src.name.to_string(),
        space_key: opts.space_key.trim().to_string(),
        actor_username: snap.importer.username.clone(),
        dry_run: opts.dry_run,
        attachment_label: src.attachment_label.to_string(),
        skipped: src.skipped.clone(),
        notes: src.notes.clone(),
        ..Report::default()
    };

    // Which rows are new: the first row of a key wins; a key already in the space is skipped.
    let existing: HashMap<&str, &ExternalKey> =
        snap.existing.iter().map(|k| (k.key.as_str(), k)).collect();
    let prefix = snap.settings.prefix.clone();
    let shown_prefix = prefix.clone().unwrap_or_else(|| "KEY".into());
    let mut seen: HashSet<String> = HashSet::new();
    let mut create: Vec<SourceTicket> = Vec::new();
    for t in src.tickets {
        if !seen.insert(t.ext.clone()) {
            report
                .skipped
                .push((t.ext.clone(), "the key appears twice in the file".into()));
        } else if existing.contains_key(t.ext.as_str()) {
            report.already_imported.push(t.ext.clone());
        } else {
            create.push(t);
        }
    }

    // Links between tickets: a sub-task needs a parent that is no sub-task, an epic link needs an
    // epic.
    let mut kinds: HashMap<String, TicketType> = snap
        .existing
        .iter()
        .filter(|k| k.live)
        .map(|k| (k.key.clone(), k.kind))
        .collect();
    for t in &create {
        kinds.insert(t.ext.clone(), t.kind);
    }
    for t in &mut create {
        let parent = t.parent.take();
        if t.kind == TicketType::Subtask {
            let ok = parent.as_deref().is_some_and(|p| {
                p != t.ext && kinds.get(p).is_some_and(|k| *k != TicketType::Subtask)
            });
            if ok {
                t.parent = parent;
            } else {
                t.kind = TicketType::Task;
                report.notes.push(format!(
                    "{}: a sub-task whose parent is not in the export (or is a sub-task) was imported as a task",
                    t.ext
                ));
            }
        }
        let epic = t.epic.take();
        if let Some(e) = epic {
            let is_epic = kinds.get(&e) == Some(&TicketType::Epic);
            if t.kind != TicketType::Epic && is_epic && e != t.ext {
                t.epic = Some(e);
            } else if t.kind != TicketType::Epic {
                report.notes.push(format!(
                    "{}: the link to {e} is not to an epic and was dropped",
                    t.ext
                ));
            }
        }
    }

    // Statuses.
    let mut status_cat: HashMap<String, StatusCategory> = snap
        .statuses
        .iter()
        .map(|s| (s.name.to_lowercase(), s.category))
        .collect();
    if snap.statuses.is_empty() && !snap.settings.enabled {
        for (name, cat) in tickets::DEFAULT_STATUSES {
            status_cat.insert(name.to_lowercase(), cat);
        }
    }
    let mut new_statuses: Vec<(String, StatusCategory)> = Vec::new();
    let wanted = src.statuses.iter().cloned().chain(
        create
            .iter()
            .filter_map(|t| t.status.clone())
            .map(|s| (s, StatusCategory::Todo)),
    );
    for (name, cat) in wanted {
        let name = clip(&name, NAME_MAX);
        if name.is_empty() || status_cat.contains_key(&name.to_lowercase()) {
            continue;
        }
        status_cat.insert(name.to_lowercase(), cat);
        new_statuses.push((name, cat));
    }
    for t in &mut create {
        t.status = t
            .status
            .as_deref()
            .map(|s| clip(s, NAME_MAX))
            .filter(|s| !s.is_empty());
    }
    report.statuses_created = new_statuses.iter().map(|(n, _)| n.clone()).collect();

    // Custom fields: only those that some new ticket has a value for, and room for at most 20.
    let existing_fields: HashMap<String, &TicketField> = snap
        .fields
        .iter()
        .map(|f| (f.name.to_lowercase(), f))
        .collect();
    let mut usable: HashMap<String, FieldKind> = HashMap::new();
    let mut new_fields: Vec<(String, FieldKind)> = Vec::new();
    for (name, kind) in &src.fields {
        let name = clip(name, NAME_MAX);
        let lower = name.to_lowercase();
        if name.is_empty() || usable.contains_key(&lower) {
            continue;
        }
        if !create.iter().any(|t| {
            t.fields
                .iter()
                .any(|(n, v)| clip(n, NAME_MAX).to_lowercase() == lower && !v.trim().is_empty())
        }) {
            continue;
        }
        if let Some(f) = existing_fields.get(&lower) {
            if matches!(f.kind, FieldKind::Text | FieldKind::Number) {
                usable.insert(lower, f.kind);
            } else {
                note_once(
                    &mut report.notes,
                    format!(
                        "custom field {name}: the space already has a {} field of that name, so its values were not imported",
                        f.kind.as_str()
                    ),
                );
            }
        } else if snap.fields.len() + new_fields.len() >= FIELDS_MAX {
            note_once(
                &mut report.notes,
                format!(
                    "custom field {name} was not created: a space has at most 20 custom fields"
                ),
            );
        } else {
            usable.insert(lower, *kind);
            new_fields.push((name, *kind));
        }
    }
    report.fields_created = new_fields.iter().map(|(n, _)| n.clone()).collect();
    let (mut cut, mut not_number) = (0usize, 0usize);
    for t in &mut create {
        let mut kept: Vec<(String, String)> = Vec::new();
        for (name, value) in std::mem::take(&mut t.fields) {
            let name = clip(&name, NAME_MAX);
            let Some(kind) = usable.get(&name.to_lowercase()) else {
                continue;
            };
            let value = value.trim().to_string();
            if value.is_empty() {
                continue;
            }
            let value = if *kind == FieldKind::Number {
                match value.parse::<f64>() {
                    Ok(n) if n.is_finite() && n.abs() <= 1e12 => value,
                    _ => {
                        not_number += 1;
                        continue;
                    }
                }
            } else if value.chars().count() > TEXT_VALUE_MAX {
                cut += 1;
                value.chars().take(TEXT_VALUE_MAX).collect()
            } else {
                value
            };
            if !kept.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)) {
                kept.push((name, value));
            }
        }
        t.fields = kept;
    }
    if cut > 0 {
        report.notes.push(format!(
            "{cut} custom field values were cut to 500 characters"
        ));
    }
    if not_number > 0 {
        report.notes.push(format!(
            "{not_number} custom field values were not numbers and were skipped"
        ));
    }

    // Sprints.
    let existing_sprints: HashMap<String, &Sprint> = snap
        .sprints
        .iter()
        .map(|s| (s.name.to_lowercase(), s))
        .collect();
    let can_close = !snap.sprints.iter().any(|s| s.state == SprintState::Active);
    let mut planned: Vec<PlannedSprint> = Vec::new();
    let mut sprint_names: HashSet<String> = HashSet::new();
    for s in &src.sprints {
        let name = clip(&s.name, SPRINT_NAME_MAX);
        let lower = name.to_lowercase();
        if name.is_empty() || !sprint_names.insert(lower.clone()) {
            continue;
        }
        if existing_sprints.contains_key(&lower) {
            continue;
        }
        let members: Vec<&SourceTicket> = create
            .iter()
            .filter(|t| {
                t.sprint
                    .as_deref()
                    .map(|n| clip(n, SPRINT_NAME_MAX).to_lowercase())
                    == Some(lower.clone())
            })
            .collect();
        let is_done = |t: &&SourceTicket| {
            t.status
                .as_deref()
                .and_then(|n| status_cat.get(&n.to_lowercase()))
                == Some(&StatusCategory::Done)
        };
        let derived = !members.is_empty() && members.iter().all(is_done);
        let want_closed = s.closed.unwrap_or(derived);
        let valid = |d: &Option<String>| d.as_deref().and_then(parse_date);
        let (mut starts, mut ends) = (valid(&s.starts), valid(&s.ends));
        if want_closed && starts.is_none() && ends.is_none() {
            starts = members.iter().filter_map(|t| t.created_date.clone()).min();
            ends = members
                .iter()
                .filter_map(|t| t.resolved_date.clone().or_else(|| t.created_date.clone()))
                .max();
        }
        if starts.is_some() != ends.is_some() {
            let one = starts.clone().or_else(|| ends.clone());
            starts = one.clone();
            ends = one;
        }
        if let (Some(a), Some(b)) = (&starts, &ends) {
            let (da, db) = (days_from_date(a), days_from_date(b));
            if db < da {
                ends = starts.clone();
            } else if db - da >= 366 {
                ends = Some(date_from_days(da + 365));
            }
        }
        let close = want_closed && can_close && starts.is_some();
        if want_closed && !close {
            report.notes.push(format!(
                "sprint {name} is closed in {} but could not be closed here (no dates, or another sprint is active); it was created as planned",
                src.name
            ));
        } else if close && s.closed == Some(true) {
            let open = members.iter().filter(|t| !is_done(t)).count();
            if open > 0 {
                report.notes.push(format!(
                    "sprint {name}: closing it moves its {open} unfinished tickets to the backlog"
                ));
            }
        }
        report.sprints_created.push((
            name.clone(),
            if close {
                SprintState::Closed
            } else {
                SprintState::Planned
            },
        ));
        planned.push(PlannedSprint {
            name,
            starts,
            ends,
            close,
        });
    }
    let mut dropped_sprints = 0;
    for t in &mut create {
        if let Some(n) = t.sprint.take() {
            let name = clip(&n, SPRINT_NAME_MAX);
            let lower = name.to_lowercase();
            let closed_existing = existing_sprints
                .get(&lower)
                .is_some_and(|s| s.state == SprintState::Closed);
            if !closed_existing && sprint_names.contains(&lower) {
                t.sprint = Some(name);
            } else {
                dropped_sprints += 1;
            }
        }
    }
    if dropped_sprints > 0 {
        report.notes.push(format!(
            "{dropped_sprints} tickets named a sprint that is already closed here and were left out of it"
        ));
    }

    // People, text and comments.
    let mut matched: Vec<String> = Vec::new();
    let mut unmatched: Vec<String> = Vec::new();
    let mut limited: Vec<String> = Vec::new();
    let mut note_person = |p: &Person, r: Option<&Resolved>| {
        let list = match r {
            None => &mut unmatched,
            Some(r) => {
                if r.role.is_none_or(|x| x < Role::Editor) && !limited.contains(&p.label) {
                    limited.push(p.label.clone());
                }
                &mut matched
            }
        };
        if !list.contains(&p.label) {
            list.push(p.label.clone());
        }
    };
    let mut planned_tickets: Vec<PlannedTicket> = Vec::new();
    let now_label = src.name;
    for t in create {
        let lookup = |p: &Person| snap.resolved.get(&p.label.to_lowercase());
        let mut header: Vec<String> = Vec::new();
        let mut actor = snap.importer.clone();
        if let Some(p) = &t.reporter {
            let r = lookup(p);
            note_person(p, r);
            match r {
                Some(r) if r.role.is_some_and(|x| x >= Role::Editor) => actor = r.user.clone(),
                _ => header.push(format!("Originally by {}.", p.label)),
            }
        }
        let mut assignee = None;
        if let Some(p) = &t.assignee {
            let r = lookup(p);
            note_person(p, r);
            match r {
                Some(r) if r.role.is_some() => assignee = Some(r.user.username.clone()),
                _ => header.push(format!("Was assigned to {}.", p.label)),
            }
        }
        let mut text = header.join("\n");
        let body = t.body.trim();
        if !body.is_empty() {
            if !text.is_empty() {
                text.push_str("\n\n");
            }
            text.push_str(body);
        }
        if !t.links.is_empty() {
            if !text.is_empty() {
                text.push_str("\n\n");
            }
            text.push_str("## Attachments\n\n");
            let items: Vec<String> = t
                .links
                .iter()
                .map(|(name, url)| format!("- [{}]({})", name.replace(['[', ']'], ""), url))
                .collect();
            text.push_str(&items.join("\n"));
        }
        let mut comments = Vec::new();
        for c in &t.comments {
            let mut actor = snap.importer.clone();
            let mut lines = String::new();
            if let Some(p) = &c.author {
                let r = lookup(p);
                note_person(p, r);
                match r {
                    Some(r) if r.role.is_some() => actor = r.user.clone(),
                    _ => {
                        lines = match &c.date {
                            Some(d) => format!("Originally by {}, {d}.\n\n", p.label),
                            None => format!("Originally by {}.\n\n", p.label),
                        }
                    }
                }
            }
            let mut body = format!("{lines}{}", c.body.trim());
            if body.trim().is_empty() {
                continue;
            }
            if body.len() > MAX_BODY_BYTES {
                let mut end = MAX_BODY_BYTES - 40;
                while !body.is_char_boundary(end) {
                    end -= 1;
                }
                body.truncate(end);
                body.push_str("\n\n(comment cut to 64 KB)");
                report
                    .notes
                    .push(format!("{}: a comment over 64 KB was cut", t.ext));
            }
            comments.push(PlannedComment { actor, body });
        }
        report.comments += comments.len();
        report.attachments += t.links.len();
        if let Some(c) = &t.created {
            let mut line = format!("{}: created in {now_label} on {c}.", t.ext);
            if let Some(r) = &t.resolved {
                line.push_str(&format!(" Resolved {r}."));
            }
            report.dates.push(line);
        }
        planned_tickets.push(PlannedTicket {
            t,
            actor,
            assignee,
            text,
            comments,
            stored: Vec::new(),
        });
    }
    report.users_matched = matched;
    report.users_unmatched = unmatched;
    report.users_limited = limited;

    // Files: too large ones are left out.
    for p in &mut planned_tickets {
        let files = std::mem::take(&mut p.t.files);
        for f in files {
            if f.bytes.len() as u64 > opts.max_upload_bytes {
                report
                    .skipped_large_files
                    .push((format!("{}: {}", p.t.ext, f.name), f.bytes.len() as u64));
            } else {
                report.attachments += 1;
                p.t.files.push(f);
            }
        }
    }

    // Order: epics first, then the rest, then sub-tasks (stable inside each group).
    let rank = |k: TicketType| match k {
        TicketType::Epic => 0,
        TicketType::Subtask => 2,
        _ => 1,
    };
    planned_tickets.sort_by_key(|p| rank(p.t.kind));
    let mut counts: BTreeMap<u8, (TicketType, usize)> = BTreeMap::new();
    for p in &planned_tickets {
        let order = match p.t.kind {
            TicketType::Epic => 0,
            TicketType::Story => 1,
            TicketType::Task => 2,
            TicketType::Bug => 3,
            TicketType::Subtask => 4,
        };
        counts.entry(order).or_insert((p.t.kind, 0)).1 += 1;
    }
    report.created_by_type = counts.into_values().collect();

    let known_keys: HashMap<String, String> = snap
        .existing
        .iter()
        .filter(|k| k.live)
        .map(|k| (k.key.clone(), format!("{shown_prefix}-{}", k.number)))
        .collect();
    (
        Plan {
            key: opts.space_key.trim().to_string(),
            via: src.via,
            now: opts.now,
            importer: snap.importer.clone(),
            enable: !snap.settings.enabled,
            statuses: new_statuses,
            fields: new_fields,
            sprints: planned,
            tickets: planned_tickets,
            known_keys,
            next_number: snap.settings.next_number,
            prefix,
            rewrite: src.rewrite,
        },
        report,
    )
}

/// What `rewrite` would change if the tickets got the keys they are about to get. Used for the
/// dry run; the real run counts the same thing from the keys it was given.
fn predicted_rewrites(plan: &Plan) -> usize {
    let prefix = plan.prefix.clone().unwrap_or_else(|| "KEY".into());
    let mut keys = plan.known_keys.clone();
    for (i, p) in plan.tickets.iter().enumerate() {
        keys.insert(
            p.t.ext.clone(),
            format!("{prefix}-{}", plan.next_number + i as i64),
        );
    }
    let mut n = 0;
    for p in &plan.tickets {
        n += (plan.rewrite)(&p.text, &keys).1;
        for c in &p.comments {
            n += (plan.rewrite)(&c.body, &keys).1;
        }
    }
    n
}

// ---- writing ---------------------------------------------------------------------------------

fn at(what: &str, e: Error) -> Error {
    match e {
        Error::Storage(inner) => storage(format!("{what}: {inner}")),
        other => storage(format!("{what}: {other}")),
    }
}

fn apply(tx: &mut dyn Tx, plan: Plan) -> crate::domain::Result<usize> {
    let key = plan.key.as_str();
    let now = plan.now;
    let client = Client {
        web: false,
        ip: None,
        via: Some(plan.via.into()),
        agent: None,
    };
    let admin = &plan.importer;
    let need_admin = |e: Error, what: &str| match e {
        Error::RoleTooLow => storage(format!(
            "{what} needs the space admin role; run the import as a space admin (--as)"
        )),
        other => at(what, other),
    };
    if plan.enable {
        tickets::set_settings(tx, admin, key, Some(true), None, &client, now)
            .map_err(|e| need_admin(e, "Turning tickets on"))?;
    }
    let prefix = tickets::settings(tx, admin, key)?
        .prefix
        .unwrap_or_default();
    for (name, cat) in &plan.statuses {
        tickets::create_status(tx, admin, key, name, *cat, &client, now)
            .map_err(|e| need_admin(e, &format!("Creating the status {name}")))?;
    }
    for (name, kind) in &plan.fields {
        tickets::create_field(tx, admin, key, name, *kind, &[], &client, now)
            .map_err(|e| need_admin(e, &format!("Creating the custom field {name}")))?;
    }
    let mut sprint_ids: HashMap<String, i64> = HashMap::new();
    for s in &plan.sprints {
        let v = tickets::create_sprint(
            tx,
            admin,
            key,
            &s.name,
            "",
            s.starts.as_deref(),
            s.ends.as_deref(),
        )
        .map_err(|e| at(&format!("Creating the sprint {}", s.name), e))?;
        sprint_ids.insert(s.name.to_lowercase(), v.sprint.id);
    }

    // Pass 1: every ticket, in an order that puts parents and epics first.
    let mut keys = plan.known_keys.clone();
    for k in keys.values_mut() {
        if let Some((_, n)) = k.rsplit_once('-') {
            *k = format!("{prefix}-{n}");
        }
    }
    let mut made: Vec<(PageId, i64)> = Vec::new();
    for p in &plan.tickets {
        let t = &p.t;
        let new = NewTicket {
            title: clip(&t.title.replace(['\r', '\n'], " "), TITLE_MAX),
            markdown: p.text.clone(),
            kind: Some(t.kind),
            status: t.status.clone().map(StatusRef::Name),
            assignee: p.assignee.clone(),
            priority: Some(t.priority),
            labels: t
                .labels
                .iter()
                .map(|l| clip(l, 40).replace(char::is_whitespace, "-"))
                .filter(|l| !l.is_empty())
                .take(LABELS_MAX)
                .collect(),
            due: t.due.clone(),
            points: t.points,
            sprint: t.sprint.clone().map(SprintRef::Name),
            epic: t.epic.as_ref().and_then(|e| keys.get(e).cloned()),
            parent: t.parent.as_ref().and_then(|e| keys.get(e).cloned()),
            fields: t
                .fields
                .iter()
                .map(|(n, v)| (FieldRef::Name(n.clone()), Some(v.clone())))
                .collect(),
            external_key: Some(t.ext.clone()),
        };
        let v = tickets::create_ticket(tx, &p.actor, key, new, &client, now)
            .map_err(|e| at(&t.ext, e))?;
        keys.insert(t.ext.clone(), v.key.clone());
        made.push((v.page.page.id, v.row.number));
    }

    // Pass 2: the new keys are known.
    let mut rewritten = 0;
    for (p, (page, _)) in plan.tickets.iter().zip(&made) {
        let (text, n) = (plan.rewrite)(&p.text, &keys);
        if n > 0 && text != p.text {
            rewritten += n;
            pages::update_page(
                tx,
                &p.actor,
                key,
                *page,
                None,
                &text,
                "Keys rewritten",
                1,
                &client,
                now,
            )
            .map_err(|e| at(&p.t.ext, e))?;
        }
        for (name, sha, size) in &p.stored {
            attachments::attach(tx, admin, key, *page, name, sha, *size, &client, now)
                .map_err(|e| at(&format!("{}: attachment {name}", p.t.ext), e))?;
        }
        for c in &p.comments {
            let (body, n) = (plan.rewrite)(&c.body, &keys);
            rewritten += n;
            comments::create_comment(tx, &c.actor, key, *page, None, &body, &client, now)
                .map_err(|e| at(&format!("{}: comment", p.t.ext), e))?;
        }
    }

    // Closed sprints close last, once their tickets are in.
    for s in plan.sprints.iter().filter(|s| s.close) {
        let id = sprint_ids[&s.name.to_lowercase()];
        tickets::start_sprint(tx, admin, key, id, &client, now)
            .map_err(|e| at(&format!("Starting the sprint {}", s.name), e))?;
        tickets::close_sprint(tx, admin, key, id, MoveTo::Backlog, &client, now)
            .map_err(|e| at(&format!("Closing the sprint {}", s.name), e))?;
    }
    Ok(rewritten)
}

fn store_files(plan: &mut Plan, blobs: Option<&FsBlobs>) -> Result<(), String> {
    for p in &mut plan.tickets {
        let files = std::mem::take(&mut p.t.files);
        if files.is_empty() {
            continue;
        }
        let blobs = blobs.ok_or("There is no file store for the attachments.")?;
        for f in files {
            let name = clean_filename(&f.name).unwrap_or_else(|_| "attachment".into());
            let mut w = blobs
                .begin()
                .map_err(|e| format!("{}: cannot start a file write: {e}", p.t.ext))?;
            w.write(&f.bytes)
                .map_err(|e| format!("{}: cannot write {name}: {e}", p.t.ext))?;
            let (sha, size) = w
                .finish()
                .map_err(|e| format!("{}: cannot finish {name}: {e}", p.t.ext))?;
            p.stored.push((name, sha, size));
        }
    }
    Ok(())
}

/// Plans the import and, unless `opts.dry_run`, writes it. `blobs` is needed when the source has
/// attachment files.
pub async fn run(
    db: &Db,
    blobs: Option<&FsBlobs>,
    src: Source,
    opts: Options<'_>,
) -> Result<Report, String> {
    let people = people_of(&src);
    let key = opts.space_key.trim().to_string();
    let as_user = opts.as_user.map(|u| u.trim().to_string());
    let map = opts.users.clone();
    let snap = db
        .read(move |tx| snapshot(tx, &key, as_user.as_deref(), &people, &map))
        .await
        .map_err(format_domain_err)?;
    let _ = snap.space_id;
    let (mut plan, mut report) = build(src, &snap, &opts);
    if opts.dry_run {
        report.refs_rewritten = predicted_rewrites(&plan);
        return Ok(report);
    }
    store_files(&mut plan, blobs)?;
    report.refs_rewritten = db
        .write(move |tx| apply(tx, plan))
        .await
        .map_err(format_domain_err)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::UserId;

    fn user(id: i64, username: &str, display: &str, email: Option<&str>) -> UserSummary {
        UserSummary {
            id: UserId(id),
            username: username.into(),
            display_name: display.into(),
            email: email.map(String::from),
            is_site_admin: false,
            must_change_password: false,
            created_at: 1,
            deactivated_at: None,
            last_login_at: None,
        }
    }

    #[test]
    fn dates_in_the_formats_the_exports_use() {
        assert_eq!(parse_date("2026-12-20").as_deref(), Some("2026-12-20"));
        assert_eq!(
            parse_date("2026-12-20 16:36").as_deref(),
            Some("2026-12-20")
        );
        assert_eq!(
            parse_date("2026-12-20T16:36:00.000Z").as_deref(),
            Some("2026-12-20")
        );
        assert_eq!(
            parse_date("20/Dec/26 4:36 PM").as_deref(),
            Some("2026-12-20")
        );
        assert_eq!(parse_date("5/jan/2027").as_deref(), Some("2027-01-05"));
        assert_eq!(parse_date("2026-02-30"), None);
        assert_eq!(parse_date("31/Foo/26"), None);
        assert_eq!(parse_date(""), None);
        assert_eq!(parse_date("yesterday"), None);
    }

    #[test]
    fn people_match_by_username_then_email_then_name_then_the_file() {
        let users = vec![
            user(1, "alice", "Alice Anders", Some("a@example.com")),
            user(2, "bob", "Bob Brown", None),
            user(3, "carol", "Same Name", None),
            user(4, "dave", "Same Name", None),
            user(5, "erin", "Erin Evans", Some("Erin.E@example.com")),
        ];
        let by = |label: &str, ids: &[&str], map: &[(&str, &str)]| {
            let p = Person {
                label: label.into(),
                ids: ids.iter().map(|s| s.to_string()).collect(),
            };
            let map: Vec<(String, String)> = map
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect();
            match_person(&p, &users, &map).map(|u| u.username.clone())
        };
        assert_eq!(by("ALICE", &[], &[]).as_deref(), Some("alice"));
        assert_eq!(by("A@example.com", &[], &[]).as_deref(), Some("alice"));
        assert_eq!(by("bob brown", &[], &[]).as_deref(), Some("bob"));
        assert_eq!(by("erin.e@example.com", &[], &[]).as_deref(), Some("erin"));
        // An id from the export matches too.
        assert_eq!(by("Someone", &["bob"], &[]).as_deref(), Some("bob"));
        // A display name two people share is no match; the file can settle it.
        assert_eq!(by("Same Name", &[], &[]), None);
        assert_eq!(
            by("Same Name", &[], &[("same name", "DAVE")]).as_deref(),
            Some("dave")
        );
        // The file maps ids the export uses.
        assert_eq!(
            by("Jo Bloggs", &["5d1234"], &[("5D1234", "carol")]).as_deref(),
            Some("carol")
        );
        // A mapped name that is no user stays unmatched.
        assert_eq!(by("Zed", &[], &[("zed", "nobody")]), None);
        assert_eq!(by("Nobody Here", &[], &[]), None);
    }

    #[test]
    fn the_users_file_has_an_optional_header() {
        assert_eq!(
            parse_user_map("source,username\nJane Doe,jane\n\"Doe, John\",john\n").unwrap(),
            [
                ("Jane Doe".to_string(), "jane".to_string()),
                ("Doe, John".to_string(), "john".to_string())
            ]
        );
        assert_eq!(parse_user_map("a,b\n").unwrap().len(), 1);
        assert!(parse_user_map("onlyone\n").is_err());
        assert!(parse_user_map("\"open,x").is_err());
    }
}

/// A database with a site admin `admin1`, an editor `jane` ("Jane Doe") and the space `eng`,
/// for the importer tests.
#[cfg(test)]
pub(crate) mod testkit {
    use super::*;

    pub const NOW: i64 = 1_797_000_000;

    pub async fn setup() -> (Db, User) {
        let db = Db::open_in_memory().unwrap();
        let admin = db
            .write(|tx| {
                let client = Client::default();
                let a = crate::domain::auth::create_user(
                    tx,
                    "admin1",
                    "Admin One",
                    "pw-pw-pw-pw-1",
                    true,
                    10,
                )?;
                let admin = tx.user(a)?.unwrap();
                crate::domain::auth::create_user(
                    tx,
                    "jane",
                    "Jane Doe",
                    "pw-pw-pw-pw-2",
                    false,
                    10,
                )?;
                spaces::create_space(tx, &admin, "eng", "Engineering", &client, 10)?;
                spaces::set_member_role(tx, &admin, "eng", "jane", Role::Editor, &client, 10)?;
                Ok(admin)
            })
            .await
            .unwrap();
        (db, admin)
    }
}
