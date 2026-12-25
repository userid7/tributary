//! Ticket tools (SPEC section 17.6): `create_ticket`, `update_ticket`, `list_tickets`. They call
//! the same domain functions as the JSON API, as the key's owner. Status is given by name,
//! assignee by username (`me` is the key's owner). Text edits use `update_page` and `edit_section`.

use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::write::write_error;
use super::{Wiki, tool_error};
use crate::api::now;
use crate::domain::Error;
use crate::domain::spaces;
use crate::domain::tickets::{
    self, FieldRef, NewTicket, Patch, SprintRef, SprintView, StatusRef, TicketFilter, TicketPatch,
    TicketView,
};
use crate::store::{LinkKind, Priority, TicketSummary, TicketType};

/// The work fields of a ticket, as an agent reads them.
#[derive(Serialize, schemars::JsonSchema)]
pub struct TicketFields {
    /// `ENG-42`.
    key: String,
    #[serde(rename = "type")]
    kind: String,
    /// The status name, as the board shows it.
    status: String,
    /// `todo`, `in_progress` or `done`.
    category: String,
    /// Username.
    assignee: Option<String>,
    /// Username of whoever created the ticket.
    reporter: Option<String>,
    priority: String,
    labels: Vec<String>,
    /// `YYYY-MM-DD`.
    due: Option<String>,
    points: Option<f64>,
    /// Sprint name.
    sprint: Option<String>,
    /// Key of the epic.
    epic: Option<String>,
    /// Key of the parent ticket (a sub-task's parent).
    parent: Option<String>,
    /// Keys of the sub-tasks.
    subtasks: Vec<String>,
    resolved_at: Option<i64>,
    /// Custom fields of the space with this ticket's values.
    fields: Vec<FieldOut>,
    /// Links to other tickets of the space (see `link_tickets`).
    links: Vec<LinkOut>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct LinkOut {
    /// `blocks`, `is blocked by`, `relates to`, `duplicates` or `is duplicated by`, read from this ticket.
    relation: String,
    /// Key of the other ticket.
    ticket: String,
    title: String,
    status: String,
    /// `todo`, `in_progress` or `done`.
    category: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct FieldOut {
    name: String,
    /// `text`, `number`, `date`, `select` or `user`.
    kind: String,
    /// Text, a number, or null when the ticket has no value.
    value: Value,
}

/// `{"Field name": value}`; null clears a value.
fn field_values(m: Option<Map<String, Value>>) -> Result<Vec<(FieldRef, Option<String>)>, Error> {
    m.unwrap_or_default()
        .into_iter()
        .map(|(name, v)| {
            let value = match v {
                Value::Null => None,
                Value::String(s) => Some(s),
                Value::Number(n) => Some(n.to_string()),
                _ => {
                    return Err(Error::BadRequest(
                        format!("The value of {name} is text, a number or null.").into(),
                    ));
                }
            };
            Ok((FieldRef::Name(name), value))
        })
        .collect()
}

fn link_out(l: &tickets::Link) -> LinkOut {
    LinkOut {
        relation: l.phrase().into(),
        ticket: l.ticket.key(),
        title: l.ticket.title.clone(),
        status: l.ticket.status.clone(),
        category: l.ticket.category.as_str().into(),
    }
}

impl TicketFields {
    pub(super) fn of(v: &TicketView) -> Self {
        Self {
            key: v.key.clone(),
            kind: v.row.kind.as_str().into(),
            status: v.status.name.clone(),
            category: v.status.category.as_str().into(),
            assignee: v.assignee.as_ref().map(|u| u.username.clone()),
            reporter: v.reporter.as_ref().map(|u| u.username.clone()),
            priority: v.row.priority.as_str().into(),
            labels: v.labels.clone(),
            due: v.row.due.clone(),
            points: v.row.points,
            sprint: v.sprint.as_ref().map(|s| s.name.clone()),
            epic: v.epic.as_ref().map(TicketSummary::key),
            parent: v.parent.as_ref().map(TicketSummary::key),
            subtasks: v.subtasks.iter().map(TicketSummary::key).collect(),
            resolved_at: v.row.resolved_at,
            fields: v
                .fields
                .iter()
                .map(|f| FieldOut {
                    name: f.field.name.clone(),
                    kind: f.field.kind.as_str().into(),
                    value: f.json_value(),
                })
                .collect(),
            links: v.links.iter().map(link_out).collect(),
        }
    }
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct TicketSaved {
    page_id: i64,
    #[schemars(with = "i64")]
    version: u32,
    title: String,
    /// Link to the ticket for people.
    url: String,
    ticket: TicketFields,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct CreateTicket {
    /// Space key, from `list_spaces`. Tickets must be turned on in the space.
    space_key: String,
    title: String,
    /// What the ticket is about, in Markdown. `[[ENG-42]]` links to a ticket.
    markdown: Option<String>,
    /// `task` (default), `story`, `bug`, `epic` or `subtask`.
    #[serde(rename = "type")]
    kind: Option<String>,
    /// Status name, such as `In progress`. Default: the first To do status.
    status: Option<String>,
    /// Username, or `me` for the owner of this key.
    assignee: Option<String>,
    /// `lowest`, `low`, `medium` (default), `high` or `highest`.
    priority: Option<String>,
    labels: Option<Vec<String>>,
    /// `YYYY-MM-DD`.
    due: Option<String>,
    /// Story points: zero or more, one decimal at most.
    points: Option<f64>,
    /// Name of a planned or active sprint of the space (see `list_sprints`).
    sprint: Option<String>,
    /// Key of the epic this ticket belongs to, such as `ENG-3`.
    epic: Option<String>,
    /// Key of the parent ticket. Required for a `subtask`.
    parent: Option<String>,
    /// Custom field values by field name, such as `{"Team": "Core", "Estimate": 3}`.
    fields: Option<Map<String, Value>>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct UpdateTicket {
    /// Ticket key, such as `ENG-42`.
    ticket: String,
    #[serde(rename = "type")]
    kind: Option<String>,
    /// Status name. Moving to another status puts the card at the bottom of that column.
    status: Option<String>,
    /// Username, or `me` for the owner of this key.
    assignee: Option<String>,
    priority: Option<String>,
    /// The whole new list of labels.
    labels: Option<Vec<String>>,
    /// `YYYY-MM-DD`.
    due: Option<String>,
    points: Option<f64>,
    /// Name of a planned or active sprint. Leave it out to keep the sprint.
    sprint: Option<String>,
    /// Key of an epic.
    epic: Option<String>,
    /// Key of the parent ticket.
    parent: Option<String>,
    /// Custom field values by field name; a null value clears the field.
    fields: Option<Map<String, Value>>,
    /// Fields to empty: any of `assignee`, `due`, `points`, `sprint`, `epic`, `parent`.
    clear: Option<Vec<String>>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct LinkTickets {
    /// Key of the ticket the kind reads from: `ENG-1` in "ENG-1 blocks ENG-2".
    from: String,
    /// Key of the other ticket, in the same space.
    to: String,
    /// `blocks`, `relates` or `duplicates`. To say "is blocked by", swap `from` and `to`.
    kind: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct LinksChanged {
    /// The links of `from` now.
    links: Vec<LinkOut>,
    /// Set when nothing was done, for example "ENG-1 already blocks ENG-2. Nothing changed."
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct ListTickets {
    /// Space key. Leave out to list the tickets assigned to the owner of this key in every space they can see.
    space_key: Option<String>,
    /// Status names, comma separated.
    status: Option<String>,
    /// `todo`, `in_progress`, `done` or `open` (not done).
    category: Option<String>,
    /// Username, `me` for the owner of this key, or `none` for unassigned.
    assignee: Option<String>,
    /// Types, comma separated.
    #[serde(rename = "type")]
    kind: Option<String>,
    label: Option<String>,
    /// Priorities, comma separated.
    priority: Option<String>,
    /// Sprint name, `active` or `backlog`.
    sprint: Option<String>,
    /// Key of an epic: only its tickets. `none`: tickets in no epic.
    epic: Option<String>,
    /// Key of a parent ticket: only its sub-tasks.
    parent: Option<String>,
    /// Words in the title.
    q: Option<String>,
    /// `rank` (default), `key`, `updated`, `priority`, `due` or `points`.
    sort: Option<String>,
    /// `asc` or `desc`.
    order: Option<String>,
    /// Maximum rows (1 to 200, default 50).
    #[schemars(with = "Option<i64>")]
    limit: Option<u32>,
    /// `next_cursor` of the last call.
    cursor: Option<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct TicketRowItem {
    key: String,
    page_id: i64,
    title: String,
    #[serde(rename = "type")]
    kind: String,
    status: String,
    category: String,
    assignee: Option<String>,
    priority: String,
    labels: Vec<String>,
    due: Option<String>,
    points: Option<f64>,
    /// Key of the epic the ticket belongs to, such as `ENG-3`.
    epic_key: Option<String>,
    url: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct ListSprints {
    /// Space key, from `list_spaces`.
    space_key: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SprintRow {
    id: i64,
    name: String,
    goal: String,
    /// `YYYY-MM-DD`.
    starts_on: Option<String>,
    ends_on: Option<String>,
    /// `planned`, `active` or `closed`.
    state: String,
    tickets: i64,
    done_tickets: i64,
    points: f64,
    done_points: f64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct StatusItem {
    /// Pass this as `status`.
    name: String,
    /// `todo`, `in_progress` or `done`.
    category: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct FieldDef {
    /// Pass this as a key of `fields`.
    name: String,
    /// `text`, `number`, `date`, `select` or `user`.
    kind: String,
    /// The allowed values of a `select` field; empty for the other kinds.
    options: Vec<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct TicketSetup {
    statuses: Vec<StatusItem>,
    types: Vec<String>,
    priorities: Vec<String>,
    fields: Vec<FieldDef>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SprintList {
    sprints: Vec<SprintRow>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct TicketList {
    tickets: Vec<TicketRowItem>,
    /// Pass as `cursor` to get the next rows. Missing on the last page.
    next_cursor: Option<String>,
}

fn kind_of(raw: &str) -> Result<TicketType, Error> {
    TicketType::parse(raw.trim().to_lowercase().as_str()).ok_or(Error::Invalid(
        "The type is task, story, bug, epic or subtask.",
    ))
}

fn link_kind_of(raw: &str) -> Result<LinkKind, Error> {
    LinkKind::parse(raw.trim().to_lowercase().as_str()).ok_or(Error::Invalid(
        "The kind is blocks, relates or duplicates. To say \"is blocked by\", swap from and to.",
    ))
}

fn priority_of(raw: &str) -> Result<Priority, Error> {
    Priority::parse(raw.trim().to_lowercase().as_str()).ok_or(Error::Invalid(
        "The priority is lowest, low, medium, high or highest.",
    ))
}

pub(super) const CALL_LIST_SPRINTS: &str = "Call list_sprints to see the sprints.";

/// A key whose prefix no visible space uses (`ENGINEERING-1` for `ENG-1`) names the prefixes
/// there are, so the agent can retry. Any other miss stays "Not found".
pub(super) fn key_hint<T>(
    tx: &mut dyn crate::store::Tx,
    user: &crate::store::User,
    key: &str,
    found: crate::domain::Result<T>,
) -> crate::domain::Result<T> {
    let Err(Error::NotFound) = found else {
        return found;
    };
    let Some((prefix, number)) = key.trim().rsplit_once('-') else {
        return found;
    };
    let known = spaces::ticket_prefixes(tx, user)?;
    if number.is_empty()
        || !number.bytes().all(|b| b.is_ascii_digit())
        || known.is_empty()
        || known.iter().any(|k| k.eq_ignore_ascii_case(prefix))
    {
        return found;
    }
    Err(Error::BadRequest(
        format!(
            "No ticket {}. Ticket keys here start with {}.",
            key.trim(),
            known.join(", ")
        )
        .into(),
    ))
}

/// Says what to do next: "no such status" with the names that exist, "no such person" with the tool
/// that lists the people, so the agent can retry in one step.
fn guide_the_agent(
    tx: &mut dyn crate::store::Tx,
    user: &crate::store::User,
    space: &str,
    e: Error,
) -> Error {
    match e {
        Error::Invalid(m) if m == tickets::NO_SUCH_STATUS => {
            match tickets::list_statuses(tx, user, space) {
                Ok(list) => {
                    let names = list
                        .into_iter()
                        .map(|s| s.name)
                        .collect::<Vec<_>>()
                        .join(", ");
                    Error::BadRequest(format!("{m} Use one of: {names}.").into())
                }
                Err(_) => Error::Invalid(m),
            }
        }
        Error::Invalid(m) if m == tickets::NO_SUCH_SPRINT => {
            Error::BadRequest(format!("{m} {CALL_LIST_SPRINTS}").into())
        }
        Error::Invalid(m) if m == tickets::NO_SUCH_PERSON => {
            Error::BadRequest(format!("{m} Call list_people to see who is in the space.").into())
        }
        e => e,
    }
}

pub(super) fn sprint_row(v: SprintView) -> SprintRow {
    SprintRow {
        id: v.sprint.id,
        name: v.sprint.name,
        goal: v.sprint.goal,
        starts_on: v.sprint.starts_on,
        ends_on: v.sprint.ends_on,
        state: v.sprint.state.as_str().into(),
        tickets: v.totals.tickets,
        done_tickets: v.totals.done_tickets,
        points: v.totals.points,
        done_points: v.totals.done_points,
    }
}

impl Wiki {
    /// The ticket screen, `/s/<space>/t/<number>`; the page URL only redirects there.
    pub(super) fn ticket_url(&self, space_key: &str, number: i64) -> String {
        format!(
            "{}{}",
            self.base_url,
            tickets::ticket_path(space_key, number)
        )
    }

    fn ticket_saved(&self, v: &TicketView) -> Json<TicketSaved> {
        Json(TicketSaved {
            page_id: v.page.page.id.0,
            version: v.page.page.version,
            title: v.page.page.title.clone(),
            url: self.ticket_url(&v.page.space_key, v.row.number),
            ticket: TicketFields::of(v),
        })
    }
}

#[tool_router(router = tickets_router, vis = "pub(super)")]
impl Wiki {
    #[tool(
        description = "List the sprints of a space with their dates, state (planned, active, closed) and totals (tickets, points, done points). Use a sprint's name as `sprint` in create_ticket, update_ticket and list_tickets.",
        annotations(read_only_hint = true)
    )]
    async fn list_sprints(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<ListSprints>,
    ) -> Result<Json<SprintList>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let list = self
            .db
            .read(move |tx| tickets::list_sprints(tx, &user, &p.space_key))
            .await
            .map_err(tool_error)?;
        Ok(Json(SprintList {
            sprints: list.into_iter().map(sprint_row).collect(),
        }))
    }

    #[tool(
        description = "List what a space accepts on a ticket: its statuses (name and category, in board order), the ticket types, the priorities and the custom fields (name, kind, options of a select field). Call it before create_ticket or update_ticket when you do not know the exact status or field names.",
        annotations(read_only_hint = true)
    )]
    async fn list_ticket_fields(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<ListSprints>,
    ) -> Result<Json<TicketSetup>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let (statuses, fields) = self
            .db
            .read(move |tx| {
                Ok((
                    tickets::list_statuses(tx, &user, &p.space_key)?,
                    tickets::list_fields(tx, &user, &p.space_key)?,
                ))
            })
            .await
            .map_err(tool_error)?;
        let words = |l: &[&str]| l.iter().map(|w| w.to_string()).collect();
        Ok(Json(TicketSetup {
            statuses: statuses
                .into_iter()
                .map(|s| StatusItem {
                    name: s.name,
                    category: s.category.as_str().into(),
                })
                .collect(),
            types: words(&["task", "story", "bug", "epic", "subtask"]),
            priorities: words(&["lowest", "low", "medium", "high", "highest"]),
            fields: fields
                .into_iter()
                .map(|f| FieldDef {
                    name: f.name,
                    kind: f.kind.as_str().into(),
                    options: f.options,
                })
                .collect(),
        }))
    }

    #[tool(
        description = "Create a ticket (a task, bug, story, epic or subtask) in a space where tickets are on. Search or list first so you do not duplicate one. Needs the editor role. Status and sprint are names such as `In progress`; assignee is a username or `me`; `fields` sets custom fields by name. Returns the key (such as ENG-42), the page id and the URL."
    )]
    async fn create_ticket(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<CreateTicket>,
    ) -> Result<Json<TicketSaved>, ErrorData> {
        let (user, client) = self.acting(&context).await?;
        let view = self
            .db
            .write(move |tx| {
                let new = NewTicket {
                    title: p.title,
                    markdown: p.markdown.unwrap_or_default(),
                    kind: p.kind.as_deref().map(kind_of).transpose()?,
                    status: p.status.map(StatusRef::Name),
                    assignee: p.assignee,
                    priority: p.priority.as_deref().map(priority_of).transpose()?,
                    labels: p.labels.unwrap_or_default(),
                    due: p.due,
                    points: p.points,
                    sprint: p.sprint.map(SprintRef::Name),
                    epic: p.epic,
                    parent: p.parent,
                    fields: field_values(p.fields)?,
                    external_key: None,
                };
                tickets::create_ticket(tx, &user, &p.space_key, new, &client, now())
                    .map_err(|e| guide_the_agent(tx, &user, &p.space_key, e))
            })
            .await
            .map_err(write_error)?;
        Ok(self.ticket_saved(&view))
    }

    #[tool(
        description = "Change fields of a ticket by its key: status (by name), assignee, priority, labels, due date, points, sprint (by name), custom `fields` (by name), type, epic, parent. Only the fields you pass change; list fields to empty in `clear`. Needs the editor role. To change the text use update_page or edit_section with the page_id."
    )]
    async fn update_ticket(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<UpdateTicket>,
    ) -> Result<Json<TicketSaved>, ErrorData> {
        let (user, client) = self.acting(&context).await?;
        let view = self
            .db
            .write(move |tx| {
                let found = tickets::find_by_key(tx, &user, &p.ticket);
                let (found, row) = key_hint(tx, &user, &p.ticket, found)?;
                let clear = p.clear.unwrap_or_default();
                let wants = |name: &str| clear.iter().any(|c| c.trim().eq_ignore_ascii_case(name));
                if let Some(bad) = clear.iter().find(|c| {
                    !["assignee", "due", "points", "sprint", "epic", "parent"]
                        .contains(&c.trim().to_lowercase().as_str())
                }) {
                    return Err(Error::BadRequest(
                        format!(
                            "Cannot clear {bad}. Choose from assignee, due, points, sprint, epic, parent."
                        )
                        .into(),
                    ));
                }
                let text = |set: Option<String>, name: &str| match (set, wants(name)) {
                    (Some(_), true) => Err(Error::BadRequest(
                        format!("Pass {name} or clear it, not both.").into(),
                    )),
                    (Some(v), false) => Ok(Patch::Set(v)),
                    (None, true) => Ok(Patch::Clear),
                    (None, false) => Ok(Patch::Keep),
                };
                let points = match (p.points, wants("points")) {
                    (Some(_), true) => {
                        return Err(Error::BadRequest(
                            "Pass points or clear it, not both.".into(),
                        ));
                    }
                    (Some(v), false) => Patch::Set(v),
                    (None, true) => Patch::Clear,
                    (None, false) => Patch::Keep,
                };
                let patch = TicketPatch {
                    kind: p.kind.as_deref().map(kind_of).transpose()?,
                    status: p.status.map(StatusRef::Name),
                    assignee: text(p.assignee, "assignee")?,
                    priority: p.priority.as_deref().map(priority_of).transpose()?,
                    labels: p.labels,
                    due: text(p.due, "due")?,
                    points,
                    sprint: match text(p.sprint, "sprint")? {
                        Patch::Set(n) => Patch::Set(SprintRef::Name(n)),
                        Patch::Clear => Patch::Clear,
                        Patch::Keep => Patch::Keep,
                    },
                    epic: text(p.epic, "epic")?,
                    parent: text(p.parent, "parent")?,
                    fields: field_values(p.fields)?,
                };
                tickets::update_ticket(
                    tx,
                    &user,
                    &found.space.key,
                    row.number,
                    patch,
                    &client,
                    now(),
                )
                .map_err(|e| guide_the_agent(tx, &user, &found.space.key, e))
            })
            .await
            .map_err(write_error)?;
        Ok(self.ticket_saved(&view))
    }

    #[tool(
        description = "Link two tickets of one space: `from` `kind` `to`, such as ENG-1 blocks ENG-2 (kind is blocks, relates or duplicates; to say \"is blocked by\", swap from and to). Needs the editor role. Both tickets get a history entry. Returns the links of `from`; a link that already exists is not an error: nothing changes and `message` says so. Remove one with unlink_tickets."
    )]
    async fn link_tickets(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<LinkTickets>,
    ) -> Result<Json<LinksChanged>, ErrorData> {
        let (user, client) = self.acting(&context).await?;
        let (links, message) = self
            .db
            .write(move |tx| {
                let kind = link_kind_of(&p.kind)?;
                let said = tickets::link_tickets(tx, &user, &p.from, &p.to, kind, &client, now());
                let said = key_hint(tx, &user, &p.from, said)?;
                let links = tickets::get_ticket_by_key(tx, &user, &p.from)?.links;
                Ok((links, said))
            })
            .await
            .map_err(write_error)?;
        Ok(Json(LinksChanged {
            links: links.iter().map(link_out).collect(),
            message,
        }))
    }

    #[tool(
        description = "Remove a link made by link_tickets: `from` `kind` `to` exactly as you linked them (a `relates` link is found in either order). Needs the editor role. Returns the links of `from` that remain."
    )]
    async fn unlink_tickets(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<LinkTickets>,
    ) -> Result<Json<LinksChanged>, ErrorData> {
        let (user, client) = self.acting(&context).await?;
        let links = self
            .db
            .write(move |tx| {
                let kind = link_kind_of(&p.kind)?;
                let gone = tickets::unlink_tickets(tx, &user, &p.from, &p.to, kind, &client, now());
                key_hint(tx, &user, &p.from, gone)?;
                tickets::get_ticket_by_key(tx, &user, &p.from).map(|v| v.links)
            })
            .await
            .map_err(write_error)?;
        Ok(Json(LinksChanged {
            links: links.iter().map(link_out).collect(),
            message: None,
        }))
    }

    #[tool(
        description = "List tickets with filters: by space (leave out for your own assigned tickets in every space), status names, category (todo, in_progress, done, open), assignee (a username, `me` or `none`), type, label, priority, epic, parent, title words, sort and paging (`epic` takes a key or `none`). Rows are compact: key, title, type, status, assignee, priority, labels, due, points, epic key and URL. Use read_page with `ticket` for one ticket in full. `sprint` filters by sprint name, `active` or `backlog`.",
        annotations(read_only_hint = true)
    )]
    async fn list_tickets(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<ListTickets>,
    ) -> Result<Json<TicketList>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let space = p.space_key.clone();
        let filter = TicketFilter {
            status: p.status,
            category: p.category,
            assignee: p.assignee,
            kind: p.kind,
            label: p.label,
            priority: p.priority,
            sprint: p.sprint,
            epic: p.epic,
            parent: p.parent,
            fields: Vec::new(),
            q: p.q,
            sort: p.sort,
            order: p.order,
            limit: p.limit,
            cursor: p.cursor,
        };
        let page = self
            .db
            .read(move |tx| match space {
                Some(key) => tickets::list_tickets(tx, &user, &key, &filter)
                    .map_err(|e| guide_the_agent(tx, &user, &key, e)),
                None => tickets::my_tickets(tx, &user, &filter)
                    .map_err(|e| guide_the_agent(tx, &user, "", e)),
            })
            .await
            .map_err(tool_error)?;
        Ok(Json(TicketList {
            tickets: page
                .items
                .iter()
                .map(|s| TicketRowItem {
                    key: s.key(),
                    page_id: s.page_id.0,
                    title: s.title.clone(),
                    kind: s.kind.as_str().into(),
                    status: s.status.clone(),
                    category: s.category.as_str().into(),
                    assignee: s.assignee.as_ref().map(|(u, _)| u.clone()),
                    priority: s.priority.as_str().into(),
                    labels: s.labels.clone(),
                    due: s.due.clone(),
                    points: s.points,
                    epic_key: s.epic_key.clone(),
                    url: self.ticket_url(&s.space_key, s.number),
                })
                .collect(),
            next_cursor: page.next_cursor,
        }))
    }
}

#[cfg(test)]
mod tests;
