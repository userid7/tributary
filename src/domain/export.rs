//! Export a space as an Obsidian vault (SPEC section 13): which files, where, with what text.
//! Pure: it builds the list and never touches the disk. The zip or folder writer in `crate::export`
//! turns the list into bytes and reads the attachment blobs.

use std::collections::{HashMap, HashSet};

use serde_json::json;

use crate::domain::attachments::encode_filename;
use crate::domain::auth::Client;
use crate::domain::comments::CommentAnchor;
use crate::domain::page_download::Download;
use crate::domain::spaces::{self, Role};
use crate::domain::tickets::sprints::date_from_days;
use crate::domain::users::Actor;
use crate::domain::{CommentId, Error, PageId, Result, UserId};
use crate::store::{
    Comment, LinkKind, NewAuditEvent, Space, TicketQuery, TicketSort, TicketSummary, TreeNode, Tx,
    User,
};

pub enum Content {
    Text(String),
    /// An attachment: the file with this sha256 in the blob store.
    Blob(String),
}

pub struct Entry {
    /// Forward slashes, relative to the vault root.
    pub path: String,
    pub content: Content,
}

pub struct SpaceExport {
    pub key: String,
    pub entries: Vec<Entry>,
}

const TICKET_PAGE: usize = 500;

/// What every note of one space shares: file stems, attachment names and link rewrites.
struct Plan {
    space: Space,
    nodes: Vec<TreeNode>,
    tickets: Vec<TicketSummary>,
    files: Files,
    renames: HashMap<String, String>,
    /// Path and folder depth of each page, in order.
    layout: Vec<(PageId, String, usize)>,
    /// Key and file stem of each ticket, in the order of `tickets`.
    names: Vec<(String, String)>,
    /// Key of each ticket by page id.
    keys: HashMap<PageId, String>,
    /// File stem of each ticket by page id.
    stems: HashMap<PageId, String>,
    sprints: HashMap<i64, String>,
}

fn plan(tx: &mut dyn Tx, space: Space) -> Result<Plan> {
    let nodes = tx.tree(space.id)?;
    let tickets = all_tickets(tx, &space)?;

    // Attachments first: bodies are rewritten to point at the exported files.
    let mut files = Files::default();
    let page_ids = nodes
        .iter()
        .map(|n| n.id)
        .chain(tickets.iter().map(|t| t.page_id));
    for id in page_ids {
        for a in tx.attachments(id, false)? {
            files.add(&a.sha256, &a.filename);
        }
    }

    // File stems, so `[[Title]]` and `[[KEY-1]]` can be pointed at the right file.
    let mut namer = Namer::default();
    // The two folders the export adds at the top: no page may take their names.
    for reserved in ["tickets", "attachments"] {
        namer.unique("", reserved.into());
    }
    let mut stems: HashMap<PageId, String> = HashMap::new();
    let mut layout: Vec<(PageId, String, usize)> = Vec::new();
    let mut children: HashMap<Option<PageId>, Vec<&TreeNode>> = HashMap::new();
    for n in &nodes {
        children.entry(n.parent_id).or_default().push(n);
    }
    walk(&children, None, "", &mut namer, &mut stems, &mut layout);

    let mut renames: HashMap<String, String> = HashMap::new();
    for n in &nodes {
        if let Some(stem) = stems.get(&n.id)
            && *stem != n.title
        {
            renames.insert(n.title.clone(), stem.clone());
        }
    }
    let mut names = Vec::new();
    let mut keys = HashMap::new();
    let mut ticket_stems = HashMap::new();
    for t in &tickets {
        let key = format!("{}-{}", t.prefix, t.number);
        let stem = namer.unique("tickets", file_name(&format!("{key} {}", t.title)));
        renames.insert(key.clone(), stem.clone());
        keys.insert(t.page_id, key.clone());
        ticket_stems.insert(t.page_id, stem.clone());
        names.push((key, stem));
    }
    let sprints = tx
        .sprints(space.id)?
        .into_iter()
        .map(|s| (s.id, s.name))
        .collect();
    Ok(Plan {
        space,
        nodes,
        tickets,
        files,
        renames,
        layout,
        names,
        keys,
        stems: ticket_stems,
        sprints,
    })
}

/// The links of a ticket as front matter lists of `[[note name]]`, in the order blocks,
/// blocked_by, relates_to, duplicates, duplicated_by. A kind with no links is left out, and so is
/// a link to a ticket in the trash.
fn link_lists(tx: &mut dyn Tx, plan: &Plan, page: PageId) -> Result<Vec<(&'static str, String)>> {
    let rows = tx.ticket_links(page)?;
    let mut out = Vec::new();
    for (name, kind, outward) in [
        ("blocks", LinkKind::Blocks, Some(true)),
        ("blocked_by", LinkKind::Blocks, Some(false)),
        ("relates_to", LinkKind::Relates, None),
        ("duplicates", LinkKind::Duplicates, Some(true)),
        ("duplicated_by", LinkKind::Duplicates, Some(false)),
    ] {
        let items: Vec<String> = rows
            .iter()
            .filter(|l| l.kind == kind && outward.is_none_or(|o| (l.from == page) == o))
            .filter_map(|l| plan.stems.get(if l.from == page { &l.to } else { &l.from }))
            .map(|stem| quote(&format!("[[{stem}]]")))
            .collect();
        if !items.is_empty() {
            out.push((name, format!("[{}]", items.join(", "))));
        }
    }
    Ok(out)
}

/// The text with its comments section under it, a blank line apart. No section, the text as it is.
fn with_comments(body: &str, section: &str) -> String {
    if section.is_empty() {
        body.to_string()
    } else {
        format!("{}\n\n{section}", body.trim_end())
    }
}

/// `2026-12-25 10:30` in UTC.
fn minute(ts: i64) -> String {
    let (day, secs) = (ts.div_euclid(86_400), ts.rem_euclid(86_400));
    format!(
        "{} {:02}:{:02}",
        date_from_days(day),
        secs / 3600,
        secs % 3600 / 60
    )
}

/// The "## Comments" section a note ends with, or nothing when the page has no comments: each
/// comment as "**Name**, date UTC" ("**Name** via Key, date UTC" from an agent key; ", resolved" when it is), the text it is on as a quote, then
/// its Markdown; replies follow their parent as "Reply from **Name**, date UTC". Oldest first.
fn comments_section(tx: &mut dyn Tx, plan: &Plan, page: PageId, depth: usize) -> Result<String> {
    let live: Vec<Comment> = tx
        .comments(page)?
        .into_iter()
        .filter(|c| c.deleted_at.is_none())
        .collect();
    let ids: HashSet<CommentId> = live.iter().map(|c| c.id).collect();
    let block = |c: &Comment| {
        // Made with an agent key: name the key too, as the app does.
        let via = c
            .via
            .as_ref()
            .map(|v| format!(" via {v}"))
            .unwrap_or_default();
        let who = format!(
            "**{}**{via}, {} UTC",
            c.author_display_name,
            minute(c.created_at)
        );
        let head = match (c.parent_id, c.resolved_at) {
            (Some(_), _) => format!("Reply from {who}"),
            (None, Some(_)) => format!("{who}, resolved"),
            (None, None) => who,
        };
        let quote = c
            .anchor
            .as_deref()
            .and_then(CommentAnchor::from_json)
            .map(|a| format!("> {}\n\n", a.quote))
            .unwrap_or_default();
        let text = rewrite(c.body.trim_end(), depth, &plan.files.by_sha, &plan.renames);
        format!("{head}\n\n{quote}{text}")
    };
    let mut blocks = Vec::new();
    // A reply whose parent was deleted still shows, in its place by date.
    for top in live
        .iter()
        .filter(|c| c.parent_id.is_none_or(|p| !ids.contains(&p)))
    {
        blocks.push(block(top));
        blocks.extend(
            live.iter()
                .filter(|r| r.parent_id == Some(top.id))
                .map(block),
        );
    }
    Ok(if blocks.is_empty() {
        String::new()
    } else {
        format!("## Comments\n\n{}\n", blocks.join("\n\n"))
    })
}

/// The whole note of ticket `i` of the plan: front matter and text. The export and the ticket
/// download both write it.
fn ticket_note(tx: &mut dyn Tx, plan: &Plan, i: usize) -> Result<String> {
    let t = &plan.tickets[i];
    let key = &plan.names[i].0;
    let page = tx.page(t.page_id)?.ok_or(Error::NotFound)?;
    let author = tx.user(page.created_by)?.map(|u| u.username);
    let mut head = vec![
        ("id", page.id.0.to_string()),
        ("created", iso(page.created_at)),
        ("updated", iso(page.updated_at)),
    ];
    head.extend(author.map(|a| ("author", quote(&a))));
    head.push(("key", quote(key)));
    head.push(("type", quote(t.kind.as_str())));
    head.push(("status", quote(&t.status)));
    head.extend(t.assignee.as_ref().map(|(u, _)| ("assignee", quote(u))));
    head.push(("priority", quote(t.priority.as_str())));
    let labels: Vec<String> = t.labels.iter().map(|l| quote(l)).collect();
    head.push(("labels", format!("[{}]", labels.join(", "))));
    head.extend(
        t.sprint_id
            .and_then(|s| plan.sprints.get(&s))
            .map(|n| ("sprint", quote(n))),
    );
    head.extend(t.points.map(|p| ("points", p.to_string())));
    head.extend(t.due.as_deref().map(|d| ("due", quote(d))));
    head.extend(t.epic_key.as_deref().map(|e| ("epic", quote(e))));
    head.extend(
        t.parent_id
            .and_then(|p| plan.keys.get(&p))
            .map(|k| ("parent", quote(k))),
    );
    head.extend(link_lists(tx, plan, t.page_id)?);
    let body = rewrite(&page.body, 1, &plan.files.by_sha, &plan.renames);
    let comments = comments_section(tx, plan, t.page_id, 1)?;
    Ok(format!(
        "{}{}",
        front_matter(&head),
        with_comments(&body, &comments)
    ))
}

/// Viewers and above: ticket `number` as the export writes its note (front matter, text, links and
/// comments), with the file name `<KEY-n> <title>.md`.
pub fn ticket_download(tx: &mut dyn Tx, actor: &User, key: &str, number: i64) -> Result<Download> {
    let space = spaces::require_role(tx, actor, key, Role::Viewer)?.space;
    let row = tx
        .ticket_by_number(space.id, number)?
        .ok_or(Error::NotFound)?;
    let plan = plan(tx, space)?;
    let i = plan
        .tickets
        .iter()
        .position(|t| t.page_id == row.page_id)
        .ok_or(Error::NotFound)?;
    let (key, title) = (&plan.names[i].0, &plan.tickets[i].title);
    Ok(Download {
        filename: format!("{}.md", file_name(&format!("{key} {title}"))),
        body: ticket_note(tx, &plan, i)?,
    })
}

/// Space admins and site admins (and the command line). Audits `space.exported`, so it needs a
/// write transaction.
pub fn export_space(
    tx: &mut dyn Tx,
    actor: Actor<'_>,
    key: &str,
    client: &Client,
    now: i64,
) -> Result<SpaceExport> {
    let (space, actor_id, via) = match actor {
        Actor::User(u) => {
            let view = spaces::require_role(tx, u, key, Role::Admin)?;
            (view.space, Some(u.id), client.label())
        }
        Actor::Cli => {
            if client.web {
                return Err(Error::Forbidden);
            }
            // Site-admin view of a live space; the id is not read.
            let view = tx.space_for(UserId(0), true, key)?.ok_or(Error::NotFound)?;
            (view.space, None, "cli".to_string())
        }
    };

    let plan = plan(tx, space)?;
    let mut entries = Vec::new();
    for (id, path, depth) in &plan.layout {
        let page = tx.page(*id)?.ok_or(Error::NotFound)?;
        let author = tx.user(page.created_by)?.map(|u| u.username);
        let mut head = vec![
            ("id", page.id.0.to_string()),
            ("created", iso(page.created_at)),
            ("updated", iso(page.updated_at)),
        ];
        head.extend(author.map(|a| ("author", quote(&a))));
        let body = rewrite(&page.body, *depth, &plan.files.by_sha, &plan.renames);
        let comments = comments_section(tx, &plan, *id, *depth)?;
        entries.push(Entry {
            path: path.clone(),
            content: Content::Text(format!(
                "{}{}",
                front_matter(&head),
                with_comments(&body, &comments)
            )),
        });
    }
    for (i, (_, stem)) in plan.names.iter().enumerate() {
        entries.push(Entry {
            path: format!("tickets/{stem}.md"),
            content: Content::Text(ticket_note(tx, &plan, i)?),
        });
    }
    let (n_pages, n_tickets) = (plan.nodes.len(), plan.tickets.len());
    let Plan { space, files, .. } = plan;
    for (sha, name) in files.in_order {
        entries.push(Entry {
            path: format!("attachments/{name}"),
            content: Content::Blob(sha),
        });
    }

    tx.audit(&NewAuditEvent {
        at: now,
        actor_id,
        actor_via: Some(via),
        actor_client: client.agent.clone(),
        space_id: Some(space.id),
        action: "space.exported".into(),
        target_type: Some("space".into()),
        target_id: Some(space.id.0),
        detail: json!({
            "key": space.key,
            "pages": n_pages,
            "tickets": n_tickets,
            "attachments": entries.len() - n_pages - n_tickets,
        })
        .to_string(),
        ip: client.ip.clone(),
    })?;
    Ok(SpaceExport {
        key: space.key,
        entries,
    })
}

fn all_tickets(tx: &mut dyn Tx, space: &Space) -> Result<Vec<TicketSummary>> {
    let mut out = Vec::new();
    loop {
        let batch = tx.list_tickets(&TicketQuery {
            space_ids: vec![space.id],
            status_ids: Vec::new(),
            category: None,
            assignee: None,
            types: Vec::new(),
            label: None,
            priorities: Vec::new(),
            sprint: None,
            epic: None,
            parent: None,
            fields: Vec::new(),
            text: None,
            sort: TicketSort::Key,
            descending: false,
            limit: TICKET_PAGE as u32,
            offset: out.len() as u32,
        })?;
        let n = batch.len();
        out.extend(batch);
        if n < TICKET_PAGE {
            return Ok(out);
        }
    }
}

/// Attachments by content: one exported file per sha256, named after its first use.
#[derive(Default)]
struct Files {
    by_sha: HashMap<String, String>,
    in_order: Vec<(String, String)>,
    taken: HashSet<String>,
}

impl Files {
    fn add(&mut self, sha: &str, filename: &str) {
        if self.by_sha.contains_key(sha) {
            return;
        }
        let name = file_name(filename);
        let (stem, ext) = match name.rfind('.').filter(|&i| i > 0) {
            Some(i) => (&name[..i], &name[i..]),
            None => (name.as_str(), ""),
        };
        let mut candidate = name.clone();
        let mut n = 2;
        while !self.taken.insert(candidate.to_lowercase()) {
            candidate = format!("{stem} ({n}){ext}");
            n += 1;
        }
        self.by_sha.insert(sha.to_string(), candidate.clone());
        self.in_order.push((sha.to_string(), candidate));
    }
}

/// File and folder names already used in each folder, compared ignoring case (Windows and macOS).
#[derive(Default)]
struct Namer {
    used: HashMap<String, HashSet<String>>,
}

impl Namer {
    fn unique(&mut self, dir: &str, stem: String) -> String {
        let used = self.used.entry(dir.to_string()).or_default();
        let mut candidate = stem.clone();
        let mut n = 2;
        while !used.insert(candidate.to_lowercase()) {
            candidate = format!("{stem} ({n})");
            n += 1;
        }
        candidate
    }
}

/// Pre-order: a page with children becomes `Name/Name.md` (the folder note the importer reads
/// back as the folder page's body), a page without becomes `Name.md`. `layout` gets the path and
/// the folder depth of each file.
fn walk(
    children: &HashMap<Option<PageId>, Vec<&TreeNode>>,
    parent: Option<PageId>,
    dir: &str,
    namer: &mut Namer,
    stems: &mut HashMap<PageId, String>,
    layout: &mut Vec<(PageId, String, usize)>,
) {
    let depth = dir.matches('/').count();
    for n in children.get(&parent).map(Vec::as_slice).unwrap_or(&[]) {
        let stem = namer.unique(dir, file_name(&n.title));
        stems.insert(n.id, stem.clone());
        if children.contains_key(&Some(n.id)) {
            let sub = format!("{dir}{stem}/");
            layout.push((n.id, format!("{sub}{stem}.md"), depth + 1));
            // The folder note takes the folder's own name, so reserve it in the folder.
            namer
                .used
                .entry(sub.clone())
                .or_default()
                .insert(stem.to_lowercase());
            walk(children, Some(n.id), &sub, namer, stems, layout);
        } else {
            layout.push((n.id, format!("{dir}{stem}.md"), depth));
        }
    }
}

const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// A name every file system takes: no `<>:"/\|?*` or control characters, no trailing dot or
/// space, no Windows device name, at most 120 characters.
pub fn file_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control() && !"<>:\"/\\|?*".contains(*c))
        .take(120)
        .collect();
    let name = cleaned.trim().trim_end_matches('.').trim_end().to_string();
    let base = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    if name.is_empty() {
        "untitled".into()
    } else if RESERVED.contains(&base.as_str()) {
        format!("_{name}")
    } else {
        name
    }
}

fn iso(ts: i64) -> String {
    let (day, secs) = (ts.div_euclid(86_400), ts.rem_euclid(86_400));
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        date_from_days(day),
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// A YAML double-quoted string (JSON escapes are valid YAML).
fn quote(s: &str) -> String {
    serde_json::Value::String(s.to_string()).to_string()
}

fn front_matter(fields: &[(&str, String)]) -> String {
    let mut out = String::from("---\n");
    for (k, v) in fields {
        out.push_str(&format!("{k}: {v}\n"));
    }
    out.push_str("---\n\n");
    out
}

/// Points `/files/<sha>/<name>` links at the exported attachment (`depth` folders up from the
/// note) and `[[Target]]` links at the exported file stem.
/// shortcut: code fences are not skipped, so a literal `[[KEY-1]]` in code changes too; add a fence check if that matters.
fn rewrite(
    body: &str,
    depth: usize,
    files: &HashMap<String, String>,
    names: &HashMap<String, String>,
) -> String {
    rewrite_wikilinks(&rewrite_file_links(body, depth, files), names)
}

fn rewrite_file_links(body: &str, depth: usize, files: &HashMap<String, String>) -> String {
    const PREFIX: &str = "/files/";
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(at) = rest.find(PREFIX) {
        let (before, after) = rest.split_at(at);
        out.push_str(before);
        let tail = &after[PREFIX.len()..];
        let relative_start = out
            .chars()
            .next_back()
            .is_none_or(|c| c.is_whitespace() || matches!(c, '(' | '"' | '\'' | '<'));
        let mapped = (relative_start && tail.len() > 65 && tail.as_bytes()[64] == b'/')
            .then(|| files.get(&tail[..64]))
            .flatten();
        match mapped {
            Some(name) => {
                let end = tail[65..]
                    .find(|c: char| c.is_whitespace() || matches!(c, ')' | '"' | '\'' | '>' | ']'))
                    .map_or(tail.len(), |i| 65 + i);
                out.push_str(&"../".repeat(depth));
                out.push_str("attachments/");
                out.push_str(&encode_filename(name));
                rest = &tail[end..];
            }
            None => {
                out.push_str(PREFIX);
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

fn rewrite_wikilinks(body: &str, names: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(open) = rest.find("[[") {
        out.push_str(&rest[..open]);
        let inner_start = open + 2;
        let Some(close) = rest[inner_start..].find("]]") else {
            rest = &rest[open..];
            break;
        };
        let inner = &rest[inner_start..inner_start + close];
        let (target, label) = match inner.split_once('|') {
            Some((t, l)) => (t, Some(l)),
            None => (inner, None),
        };
        let (name, frag) = match target.split_once('#') {
            Some((n, f)) => (n, Some(f)),
            None => (target, None),
        };
        match names.get(name.trim()) {
            Some(stem) => {
                out.push_str("[[");
                out.push_str(stem);
                if let Some(f) = frag {
                    out.push('#');
                    out.push_str(f);
                }
                // A ticket key stays readable as the label.
                match label {
                    Some(l) => out.push_str(&format!("|{l}")),
                    None if stem != name.trim() => out.push_str(&format!("|{}", name.trim())),
                    None => {}
                }
                out.push_str("]]");
            }
            None => out.push_str(&rest[open..inner_start + close + 2]),
        }
        rest = &rest[inner_start + close + 2..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::attachments::attach;
    use crate::domain::auth::create_user;
    use crate::domain::pages::{create_page, delete_page};
    use crate::domain::spaces::{create_space, set_member_role};
    use crate::domain::tickets::{NewTicket, create_ticket, set_settings};
    use crate::store::LinkKind;
    use crate::store::block_on;
    use crate::store::sqlite::Db;
    use crate::store::{Priority, TicketType, User};

    const PW: &str = "correct horse battery";
    const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn web() -> Client {
        Client::web(None)
    }

    struct World {
        db: Db,
        alice: User,
        erin: User,
        bob: User,
        carol: User,
        dave: User,
    }

    /// alice: site admin. erin: admin of `eng` only. carol: editor, bob: viewer, dave: no role.
    async fn world() -> World {
        let db = Db::open_in_memory().unwrap();
        let users = db
            .write(|tx| {
                let mut out = Vec::new();
                for (name, admin) in [
                    ("alice", true),
                    ("erin", false),
                    ("bob", false),
                    ("carol", false),
                    ("dave", false),
                ] {
                    let id = create_user(tx, name, name, PW, admin, 1)?;
                    out.push(tx.user(id)?.unwrap());
                }
                let a = out[0].clone();
                create_space(tx, &a, "eng", "Engineering", &web(), 1)?;
                for (who, role) in [
                    ("erin", Role::Admin),
                    ("bob", Role::Viewer),
                    ("carol", Role::Editor),
                ] {
                    set_member_role(tx, &a, "eng", who, role, &web(), 2)?;
                }
                Ok(out)
            })
            .await
            .unwrap();
        let [alice, erin, bob, carol, dave]: [User; 5] = users.try_into().unwrap();
        World {
            db,
            alice,
            erin,
            bob,
            carol,
            dave,
        }
    }

    fn text<'a>(x: &'a SpaceExport, path: &str) -> &'a str {
        match &x
            .entries
            .iter()
            .find(|e| e.path == path)
            .unwrap_or_else(|| {
                panic!(
                    "no {path} in {:?}",
                    x.entries.iter().map(|e| &e.path).collect::<Vec<_>>()
                )
            })
            .content
        {
            Content::Text(t) => t,
            Content::Blob(_) => panic!("{path} is a blob"),
        }
    }

    #[test]
    fn layout_front_matter_and_links() {
        block_on(async {
            let w = world().await;
            let (a, c) = (w.alice.clone(), w.carol.clone());
            let export = w
                .db
                .write(move |tx| {
                    let home = create_page(tx, &c, "eng", None, "Home", "See [[Guide]] and [[What: Why?]] and [[ENG-1]].", "", &web(), 10)?.page.id;
                    let guide_body = format!("![pic](/files/{SHA}/pic.png) and [doc](/files/{SHA}/my%20doc.pdf) and https://x.test/files/{SHA}/pic.png");
                    let guide = create_page(tx, &c, "eng", Some(home), "Guide", &guide_body, "", &web(), 11)?.page.id;
                    create_page(tx, &c, "eng", Some(guide), "Deep", "deep", "", &web(), 13)?;
                    create_page(tx, &c, "eng", None, "What: Why?", "odd name", "", &web(), 14)?;
                    create_page(tx, &c, "eng", None, "Attachments", "a page named like the folder", "", &web(), 14)?;
                    let gone = create_page(tx, &c, "eng", None, "Gone", "trashed", "", &web(), 15)?.page.id;
                    delete_page(tx, &c, "eng", gone, &web(), 16)?;
                    attach(tx, &c, "eng", guide, "pic.png", SHA, 3, &web(), 17)?;
                    set_settings(tx, &a, "eng", Some(true), None, &web(), 18)?;
                    create_ticket(tx, &c, "eng", NewTicket {
                        title: "Fix: the <bug>".into(),
                        markdown: "Because of [[Home]].".into(),
                        kind: Some(TicketType::Bug),
                        priority: Some(Priority::High),
                        assignee: Some("carol".into()),
                        labels: vec!["ui".into(), "urgent".into()],
                        points: Some(3.0),
                        ..Default::default()
                    }, &web(), 19)?;
                    export_space(tx, Actor::User(&a), "eng", &web(), 100)
                })
                .await
                .unwrap();

            let mut paths: Vec<&str> = export.entries.iter().map(|e| e.path.as_str()).collect();
            paths.sort_unstable();
            assert_eq!(
                paths,
                [
                    "Attachments (2).md",
                    "Home/Guide/Deep.md",
                    "Home/Guide/Guide.md",
                    "Home/Home.md",
                    "What Why.md",
                    "attachments/pic.png",
                    "tickets/ENG-1 Fix the bug.md",
                ]
            );

            let home = text(&export, "Home/Home.md");
            assert!(home.starts_with("---\nid: "), "{home}");
            assert!(home.contains("\ncreated: 1970-01-01T00:00:10Z\n"), "{home}");
            assert!(home.contains("\nauthor: \"carol\"\n"), "{home}");
            assert!(home.trim_end().ends_with("---\n\nSee [[Guide]] and [[What Why|What: Why?]] and [[ENG-1 Fix the bug|ENG-1]]."), "{home}");

            let guide = text(&export, "Home/Guide/Guide.md");
            assert!(
                guide.contains(
                    "![pic](../../attachments/pic.png) and [doc](../../attachments/pic.png)"
                ),
                "{guide}"
            );
            assert!(
                guide.contains("https://x.test/files/"),
                "absolute URLs stay: {guide}"
            );

            let ticket = text(&export, "tickets/ENG-1 Fix the bug.md");
            for line in [
                "key: \"ENG-1\"",
                "type: \"bug\"",
                "assignee: \"carol\"",
                "priority: \"high\"",
                "labels: [\"ui\", \"urgent\"]",
                "points: 3",
                "author: \"carol\"",
            ] {
                assert!(
                    ticket.contains(&format!("\n{line}\n")),
                    "{line} in {ticket}"
                );
            }
            assert!(ticket.contains("\nstatus: \""), "{ticket}");
            assert!(
                !ticket.contains("\nsprint:")
                    && !ticket.contains("\nepic:")
                    && !ticket.contains("\nparent:")
            );
            assert!(
                ticket.trim_end().ends_with("Because of [[Home]]."),
                "{ticket}"
            );
            assert!(matches!(
                export.entries.iter().find(|e| e.path == "attachments/pic.png").unwrap().content,
                Content::Blob(ref s) if s == SHA
            ));

            let events = w.db.read(|tx| tx.audit_events(1)).await.unwrap();
            let e = &events[0].event;
            assert_eq!(e.action, "space.exported");
            assert!(
                e.detail.contains("\"pages\":5")
                    && e.detail.contains("\"tickets\":1")
                    && e.detail.contains("\"attachments\":1"),
                "{}",
                e.detail
            );
        });
    }

    #[test]
    fn a_ticket_note_lists_its_links_by_kind_and_leaves_out_trashed_ones() {
        use crate::domain::tickets::{get_ticket, link_tickets};
        block_on(async {
            let w = world().await;
            let (a, c) = (w.alice.clone(), w.carol.clone());
            let export =
                w.db.write(move |tx| {
                    set_settings(tx, &a, "eng", Some(true), None, &web(), 1)?;
                    for i in 1..=8 {
                        let n = NewTicket {
                            title: format!("T{i}"),
                            ..Default::default()
                        };
                        create_ticket(tx, &c, "eng", n, &web(), 10)?;
                    }
                    for (from, to, kind) in [
                        ("ENG-1", "ENG-2", LinkKind::Blocks),
                        ("ENG-3", "ENG-1", LinkKind::Blocks),
                        ("ENG-1", "ENG-4", LinkKind::Relates),
                        ("ENG-5", "ENG-1", LinkKind::Relates),
                        ("ENG-1", "ENG-6", LinkKind::Duplicates),
                        ("ENG-7", "ENG-1", LinkKind::Duplicates),
                        ("ENG-8", "ENG-1", LinkKind::Blocks),
                    ] {
                        link_tickets(tx, &c, from, to, kind, &web(), 20)?;
                    }
                    let gone = get_ticket(tx, &c, "eng", 8)?.page.page.id;
                    delete_page(tx, &c, "eng", gone, &web(), 21)?;
                    export_space(tx, Actor::User(&a), "eng", &web(), 100)
                })
                .await
                .unwrap();

            let one = text(&export, "tickets/ENG-1 T1.md");
            let lines: Vec<&str> = one.lines().filter(|l| l.contains("[[")).collect();
            assert_eq!(
                lines,
                [
                    "blocks: [\"[[ENG-2 T2]]\"]",
                    "blocked_by: [\"[[ENG-3 T3]]\"]",
                    "relates_to: [\"[[ENG-4 T4]]\", \"[[ENG-5 T5]]\"]",
                    "duplicates: [\"[[ENG-6 T6]]\"]",
                    "duplicated_by: [\"[[ENG-7 T7]]\"]",
                ],
                "{one}"
            );
            // A ticket with one link has one list; the other kinds are left out.
            let two = text(&export, "tickets/ENG-2 T2.md");
            assert!(two.contains("\nblocked_by: [\"[[ENG-1 T1]]\"]\n"), "{two}");
            assert!(
                !two.contains("\nblocks:") && !two.contains("relates_to"),
                "{two}"
            );
            let four = text(&export, "tickets/ENG-4 T4.md");
            assert!(
                four.contains("\nrelates_to: [\"[[ENG-1 T1]]\"]\n"),
                "{four}"
            );
            // No link, no list.
            assert!(!text(&export, "tickets/ENG-1 T1.md").contains("ENG-8"));
        });
    }

    #[test]
    fn notes_end_with_their_comments_oldest_first_replies_under_their_parent() {
        use crate::domain::comments::{
            anchor_for_quote, create_comment, create_comment_on, delete_comment, resolve_comment,
        };
        block_on(async {
            let w = world().await;
            let (a, c, b) = (w.alice.clone(), w.carol.clone(), w.bob.clone());
            let export =
                w.db.write(move |tx| {
                    let notes = create_page(
                        tx,
                        &c,
                        "eng",
                        None,
                        "Notes",
                        "Alpha beta gamma",
                        "",
                        &web(),
                        10,
                    )?
                    .page;
                    create_page(
                        tx,
                        &c,
                        "eng",
                        None,
                        "Quiet",
                        "no comments here",
                        "",
                        &web(),
                        10,
                    )?;
                    set_settings(tx, &a, "eng", Some(true), None, &web(), 11)?;
                    let ticket = create_ticket(
                        tx,
                        &c,
                        "eng",
                        NewTicket {
                            title: "Fix it".into(),
                            ..Default::default()
                        },
                        &web(),
                        12,
                    )?;
                    let anchor = anchor_for_quote(&notes.body, "beta")?;
                    let first = create_comment_on(
                        tx,
                        &c,
                        "eng",
                        notes.id,
                        None,
                        "first **bold**",
                        Some(anchor),
                        &web(),
                        1_798_194_642,
                    )?;
                    create_comment(
                        tx,
                        &c,
                        "eng",
                        notes.id,
                        None,
                        "second",
                        &web(),
                        1_798_196_000,
                    )?;
                    create_comment(
                        tx,
                        &b,
                        "eng",
                        notes.id,
                        Some(first.id),
                        "reply text",
                        &web(),
                        1_798_198_242,
                    )?;
                    create_comment(
                        tx,
                        &b,
                        "eng",
                        notes.id,
                        None,
                        "from the agent",
                        &Client::key(None, "Review5 agent".into()),
                        1_798_199_500,
                    )?;
                    let gone = create_comment(
                        tx,
                        &c,
                        "eng",
                        notes.id,
                        None,
                        "deleted",
                        &web(),
                        1_798_199_000,
                    )?;
                    delete_comment(tx, &c, "eng", notes.id, gone.id, &web(), 1_798_199_100)?;
                    resolve_comment(
                        tx,
                        &c,
                        "eng",
                        notes.id,
                        first.id,
                        true,
                        &web(),
                        1_798_200_000,
                    )?;
                    create_comment(
                        tx,
                        &c,
                        "eng",
                        ticket.page.page.id,
                        None,
                        "on the ticket",
                        &web(),
                        1_798_194_642,
                    )?;
                    export_space(tx, Actor::User(&a), "eng", &web(), 2_000_000_000)
                })
                .await
                .unwrap();

            let notes = text(&export, "Notes.md");
            assert!(
                notes.ends_with(
                    "Alpha beta gamma\n\n## Comments\n\n\
                     **carol**, 2026-12-25 10:30 UTC, resolved\n\n> beta\n\nfirst **bold**\n\n\
                     Reply from **bob**, 2026-12-25 11:30 UTC\n\nreply text\n\n\
                     **carol**, 2026-12-25 10:53 UTC\n\nsecond\n\n\
                     **bob** via Review5 agent, 2026-12-25 11:51 UTC\n\nfrom the agent\n"
                ),
                "{notes}"
            );
            assert!(!text(&export, "Quiet.md").contains("## Comments"));
            let ticket = text(&export, "tickets/ENG-1 Fix it.md");
            assert!(
                ticket.ends_with(
                    "\n\n## Comments\n\n**carol**, 2026-12-25 10:30 UTC\n\non the ticket\n"
                ),
                "{ticket}"
            );
        });
    }

    #[test]
    fn only_space_and_site_admins_and_the_cli_may_export() {
        block_on(async {
            let w = world().await;
            let who = [
                (w.alice.clone(), "site admin", Ok(())),
                (w.erin.clone(), "space admin", Ok(())),
                (w.carol.clone(), "editor", Err(Error::RoleTooLow)),
                (w.bob.clone(), "viewer", Err(Error::RoleTooLow)),
                (w.dave.clone(), "no role", Err(Error::NotFound)),
            ];
            for (user, label, want) in who {
                let got =
                    w.db.write(move |tx| {
                        export_space(tx, Actor::User(&user), "eng", &web(), 5).map(|_| ())
                    })
                    .await;
                assert_eq!(
                    got.map_err(|e| format!("{e:?}")),
                    want.map_err(|e: Error| format!("{e:?}")),
                    "{label}"
                );
            }
            // No such space is the same answer as no role.
            let a = w.alice.clone();
            let missing = w
                .db
                .write(move |tx| export_space(tx, Actor::User(&a), "nope", &web(), 5).map(|_| ()))
                .await;
            assert!(matches!(missing, Err(Error::NotFound)));

            // The command line works for a live space, but never over the web.
            let cli = w
                .db
                .write(|tx| export_space(tx, Actor::Cli, "eng", &Client::default(), 6).map(|_| ()))
                .await;
            assert!(cli.is_ok());
            let web_cli =
                w.db.write(|tx| export_space(tx, Actor::Cli, "eng", &web(), 6).map(|_| ()))
                    .await;
            assert!(matches!(web_cli, Err(Error::Forbidden)));

            // Refusals leave no audit row; successes do (alice, erin, cli).
            let n =
                w.db.read(|tx| {
                    Ok(tx
                        .audit_events(1000)?
                        .iter()
                        .filter(|e| e.event.action == "space.exported")
                        .count())
                })
                .await
                .unwrap();
            assert_eq!(n, 3);
        });
    }

    #[test]
    fn file_names_are_safe_and_clashes_get_a_number() {
        assert_eq!(file_name("a<b>c:d\"e/f\\g|h?i*j"), "abcdefghij");
        assert_eq!(file_name("trailing dots..."), "trailing dots");
        assert_eq!(file_name("  "), "untitled");
        assert_eq!(file_name(".."), "untitled");
        assert_eq!(file_name("con"), "_con");
        assert_eq!(file_name("Nul.txt"), "_Nul.txt");
        assert_eq!(
            file_name("caf\u{e9} \u{65e5}\u{672c}"),
            "caf\u{e9} \u{65e5}\u{672c}"
        );
        assert_eq!(file_name(&"x".repeat(300)).chars().count(), 120);

        let mut n = Namer::default();
        assert_eq!(n.unique("", "Foo".into()), "Foo");
        assert_eq!(n.unique("", "foo".into()), "foo (2)");
        assert_eq!(n.unique("", "Foo".into()), "Foo (3)");
        assert_eq!(n.unique("sub/", "Foo".into()), "Foo");

        let mut f = Files::default();
        f.add("s1", "pic.png");
        f.add("s2", "PIC.png");
        f.add("s1", "other-name.png");
        assert_eq!(
            f.in_order,
            [
                ("s1".into(), "pic.png".into()),
                ("s2".into(), "PIC (2).png".into())
            ]
        );
    }

    #[test]
    fn rewrite_leaves_unknown_links_alone() {
        let files = HashMap::from([(SHA.to_string(), "a b.png".to_string())]);
        let other = "b".repeat(64);
        let body = format!(
            "![x](/files/{SHA}/a%20b.png) <img src=\"/files/{SHA}/a%20b.png\"> [y](/files/{other}/z.png) [[nothing here]] [[open"
        );
        let out = rewrite(&body, 1, &files, &HashMap::new());
        assert_eq!(
            out,
            format!(
                "![x](../attachments/a%20b.png) <img src=\"../attachments/a%20b.png\"> [y](/files/{other}/z.png) [[nothing here]] [[open"
            )
        );
    }

    #[test]
    fn timestamps_are_iso() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(1_798_194_642), "2026-12-25T10:30:42Z");
    }
}
