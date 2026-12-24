//! The port for tickets: settings, statuses, ticket rows, labels and field history (SPEC section 17).
//! A ticket is a page; `pages.kind = 'ticket'` and the row here carry its work fields.

use crate::domain::{PageId, Result, SpaceId, UserId};

/// Where a status sits in the flow. `done` sets `resolved_at` on the ticket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusCategory {
    Todo,
    InProgress,
    Done,
}

impl StatusCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Done => "done",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "todo" => Self::Todo,
            "in_progress" => Self::InProgress,
            "done" => Self::Done,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TicketType {
    Task,
    Story,
    Bug,
    Epic,
    Subtask,
}

impl TicketType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Story => "story",
            Self::Bug => "bug",
            Self::Epic => "epic",
            Self::Subtask => "subtask",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "task" => Self::Task,
            "story" => Self::Story,
            "bug" => Self::Bug,
            "epic" => Self::Epic,
            "subtask" => Self::Subtask,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    Lowest,
    Low,
    Medium,
    High,
    Highest,
}

impl Priority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lowest => "lowest",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Highest => "highest",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "lowest" => Self::Lowest,
            "low" => Self::Low,
            "medium" => Self::Medium,
            "high" => Self::High,
            "highest" => Self::Highest,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SprintState {
    Planned,
    Active,
    Closed,
}

impl SprintState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Active => "active",
            Self::Closed => "closed",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "planned" => Self::Planned,
            "active" => Self::Active,
            "closed" => Self::Closed,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprint {
    pub id: i64,
    pub space_id: SpaceId,
    pub name: String,
    pub goal: String,
    /// `YYYY-MM-DD`.
    pub starts_on: Option<String>,
    pub ends_on: Option<String>,
    pub state: SprintState,
    pub closed_at: Option<i64>,
}

/// What a sprint holds right now (live tickets only).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SprintTotals {
    pub tickets: i64,
    pub done_tickets: i64,
    pub points: f64,
    pub done_points: f64,
}

/// One field change of a ticket, as the burndown reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BurnEvent {
    pub at: i64,
    /// `points`, `status` or `sprint`.
    pub field: String,
    pub old: Option<String>,
    pub new: Option<String>,
}

/// A live ticket that is in a sprint or was once: its values now and its changes to the fields
/// the burndown follows, oldest first.
#[derive(Debug, Clone, PartialEq)]
pub struct BurnTicket {
    pub created_at: i64,
    pub points: Option<f64>,
    /// Status name.
    pub status: String,
    /// Sprint name.
    pub sprint: Option<String>,
    pub events: Vec<BurnEvent>,
}

/// A live ticket as the cumulative flow reads it: when it was created, its status name now and
/// its `status` changes (`BurnEvent` with `field` `status`), oldest first.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowTicket {
    pub created_at: i64,
    pub status: String,
    pub events: Vec<BurnEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Text,
    Number,
    Date,
    Select,
    User,
}

impl FieldKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::Date => "date",
            Self::Select => "select",
            Self::User => "user",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "text" => Self::Text,
            "number" => Self::Number,
            "date" => Self::Date,
            "select" => Self::Select,
            "user" => Self::User,
            _ => return None,
        })
    }
}

/// A custom field of a space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketField {
    pub id: i64,
    pub space_id: SpaceId,
    pub name: String,
    pub kind: FieldKind,
    /// The choices of a `select` field; empty for the other kinds.
    pub options: Vec<String>,
    pub position: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketSettings {
    pub enabled: bool,
    pub prefix: Option<String>,
    /// The number the next ticket gets. Above 1 once the space has ever had a ticket.
    pub next_number: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketStatus {
    pub id: i64,
    pub space_id: SpaceId,
    pub name: String,
    pub category: StatusCategory,
    pub position: i64,
}

/// A ticket that came from an import: the key it had in Jira or Taiga.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalKey {
    pub key: String,
    pub number: i64,
    pub kind: TicketType,
    /// False for a ticket in the trash.
    pub live: bool,
}

/// The work fields of one ticket, exactly as stored.
#[derive(Debug, Clone, PartialEq)]
pub struct TicketRow {
    pub page_id: PageId,
    pub space_id: SpaceId,
    pub number: i64,
    pub kind: TicketType,
    pub status_id: i64,
    pub assignee_id: Option<UserId>,
    pub priority: Priority,
    /// `YYYY-MM-DD`.
    pub due: Option<String>,
    pub points: Option<f64>,
    pub sprint_id: Option<i64>,
    pub epic_id: Option<PageId>,
    pub rank: f64,
    pub resolved_at: Option<i64>,
    pub external_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTicketEvent {
    pub page_id: PageId,
    pub at: i64,
    pub actor_id: Option<UserId>,
    pub actor_via: Option<String>,
    /// `status`, `assignee`, `points`, ... or `field:<id>`.
    pub field: String,
    pub old: Option<String>,
    pub new: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketEvent {
    pub id: i64,
    pub at: i64,
    pub actor_username: Option<String>,
    pub actor_display_name: Option<String>,
    pub actor_via: Option<String>,
    pub field: String,
    pub old: Option<String>,
    pub new: Option<String>,
}

/// A ticket as a list row or a link: the page title plus the fields a table or a card shows.
#[derive(Debug, Clone, PartialEq)]
pub struct TicketSummary {
    pub page_id: PageId,
    pub space_key: String,
    pub prefix: String,
    pub number: i64,
    pub title: String,
    pub slug: String,
    pub kind: TicketType,
    pub status_id: i64,
    pub status: String,
    pub category: StatusCategory,
    /// Username and display name.
    pub assignee: Option<(String, String)>,
    pub priority: Priority,
    pub due: Option<String>,
    pub points: Option<f64>,
    pub sprint_id: Option<i64>,
    pub epic_id: Option<PageId>,
    pub parent_id: Option<PageId>,
    pub rank: f64,
    pub resolved_at: Option<i64>,
    pub updated_at: i64,
    pub labels: Vec<String>,
    /// `ENG-7`: the key of `epic_id`, so a row names its epic without another read.
    pub epic_key: Option<String>,
    /// `(field id, stored value)` of the custom fields that are set, by field position. Filled by
    /// `list_tickets` only; empty in `ticket_summaries`.
    pub fields: Vec<(i64, String)>,
    /// Set by `list_tickets` on epics only.
    pub progress: Option<EpicProgress>,
    /// Keys of the live tickets that block this one and are not done (`blocks` links). Filled by
    /// `list_tickets` for rows that are not done themselves; empty in `ticket_summaries`.
    pub blocked_by: Vec<String>,
}

/// How two tickets are linked. `Blocks` and `Duplicates` read the other way round from the
/// other ticket ("is blocked by", "is duplicated by"); `Relates` reads the same both ways.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    Blocks,
    Relates,
    Duplicates,
}

impl LinkKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Blocks => "blocks",
            Self::Relates => "relates",
            Self::Duplicates => "duplicates",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "blocks" => Self::Blocks,
            "relates" => Self::Relates,
            "duplicates" => Self::Duplicates,
            _ => return None,
        })
    }
}

/// One stored link. `from` is the ticket the kind reads from ("`from` blocks `to`").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TicketLinkRow {
    pub id: i64,
    pub from: PageId,
    pub to: PageId,
    pub kind: LinkKind,
    pub created_at: i64,
}

/// A person's saved list filter: the address query of the ticket list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedFilter {
    pub id: i64,
    pub name: String,
    /// The list's address query without the `?`, such as `assignee=me&type=bug`.
    pub query: String,
    pub created_at: i64,
}

/// What an epic's live child tickets (`epic_id` = the epic) add up to.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EpicProgress {
    pub total: i64,
    pub done: i64,
    /// A child without points counts 0.
    pub total_points: f64,
    pub done_points: f64,
}

impl TicketSummary {
    /// `ENG-42`.
    pub fn key(&self) -> String {
        format!("{}-{}", self.prefix, self.number)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryFilter {
    Only(StatusCategory),
    /// Not done.
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SprintFilter {
    Id(i64),
    Active,
    /// Open tickets in no sprint.
    Backlog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpicFilter {
    Id(PageId),
    /// Tickets in no epic.
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TicketSort {
    Rank,
    Key,
    Updated,
    Priority,
    Due,
    Points,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TicketQuery {
    /// The spaces to look in. The caller has already checked the reader can see each one.
    pub space_ids: Vec<SpaceId>,
    pub status_ids: Vec<i64>,
    pub category: Option<CategoryFilter>,
    /// `Some(None)` is "unassigned", `Some(Some(u))` is that person.
    pub assignee: Option<Option<UserId>>,
    pub types: Vec<TicketType>,
    pub label: Option<String>,
    pub priorities: Vec<Priority>,
    pub sprint: Option<SprintFilter>,
    pub epic: Option<EpicFilter>,
    pub parent: Option<PageId>,
    /// `(field id, stored value)`: the ticket holds exactly this value in every listed field.
    pub fields: Vec<(i64, String)>,
    /// Matches titles, case-insensitively.
    pub text: Option<String>,
    pub sort: TicketSort,
    pub descending: bool,
    pub limit: u32,
    pub offset: u32,
}

pub trait TicketStore {
    fn ticket_settings(&mut self, space: SpaceId) -> Result<TicketSettings>;
    fn set_tickets_enabled(&mut self, space: SpaceId, enabled: bool) -> Result<()>;
    /// `Error::Invalid` when another space has the prefix.
    fn set_ticket_prefix(&mut self, space: SpaceId, prefix: &str) -> Result<()>;
    /// The space that owns this prefix, deleted spaces included (the prefix stays taken).
    fn space_by_ticket_prefix(&mut self, prefix: &str) -> Result<Option<SpaceId>>;
    /// Returns the next key number of the space and moves the counter on. Numbers are never reused.
    fn take_ticket_number(&mut self, space: SpaceId) -> Result<i64>;

    /// By position.
    fn ticket_statuses(&mut self, space: SpaceId) -> Result<Vec<TicketStatus>>;
    /// `Error::Invalid` when the name is taken in the space (ignoring case).
    fn add_ticket_status(
        &mut self,
        space: SpaceId,
        name: &str,
        category: StatusCategory,
        position: i64,
    ) -> Result<i64>;
    fn update_ticket_status(&mut self, id: i64, name: &str, category: StatusCategory)
    -> Result<()>;
    /// Gives the listed statuses positions `0..n` in this order.
    fn set_ticket_status_order(&mut self, ids: &[i64]) -> Result<()>;
    /// Deletes the status. Tickets still in it (trashed ones too) move to `fallback`, which
    /// the caller has checked is another status of the same space.
    fn delete_ticket_status(&mut self, id: i64, fallback: i64) -> Result<()>;
    /// Live tickets in the status, in rank order.
    fn tickets_in_status(&mut self, status: i64) -> Result<Vec<PageId>>;

    /// None when the page is not a live ticket.
    fn ticket(&mut self, page: PageId) -> Result<Option<TicketRow>>;
    fn ticket_by_number(&mut self, space: SpaceId, number: i64) -> Result<Option<TicketRow>>;
    /// A live ticket by the prefix and number of its key, in any space.
    fn ticket_by_key(&mut self, prefix: &str, number: i64) -> Result<Option<TicketRow>>;
    /// Every ticket of the space that has an `external_key`, trashed ones too.
    fn ticket_external_keys(&mut self, space: SpaceId) -> Result<Vec<ExternalKey>>;
    fn insert_ticket(&mut self, t: &TicketRow) -> Result<()>;
    /// Writes every work field of the row (not `number`, `space_id` or `external_key`).
    fn save_ticket(&mut self, t: &TicketRow) -> Result<()>;
    /// A rank that puts a card below every other card in the column.
    fn bottom_rank(&mut self, space: SpaceId, status: i64) -> Result<f64>;
    /// The rank of the card next to `rank` in the column, below it (`below`) or above it, leaving
    /// out `except` (the card being moved). `None` at the end of the column.
    fn neighbour_rank(
        &mut self,
        space: SpaceId,
        status: i64,
        rank: f64,
        below: bool,
        except: PageId,
    ) -> Result<Option<f64>>;
    /// Gives the cards of the column the ranks 1024, 2048, ... in their current order, in one
    /// statement.
    fn renumber_column(&mut self, space: SpaceId, status: i64) -> Result<()>;
    /// Sorted.
    fn ticket_labels(&mut self, page: PageId) -> Result<Vec<String>>;
    fn set_ticket_labels(&mut self, page: PageId, labels: &[String]) -> Result<()>;
    fn add_ticket_event(&mut self, e: &NewTicketEvent) -> Result<()>;
    /// Oldest first.
    fn ticket_events(&mut self, page: PageId) -> Result<Vec<TicketEvent>>;
    /// Rows for the live tickets among `ids`, in no particular order.
    fn ticket_summaries(&mut self, ids: &[PageId]) -> Result<Vec<TicketSummary>>;
    fn list_tickets(&mut self, q: &TicketQuery) -> Result<Vec<TicketSummary>>;
    /// By id.
    fn sprints(&mut self, space: SpaceId) -> Result<Vec<Sprint>>;
    fn sprint(&mut self, id: i64) -> Result<Option<Sprint>>;
    fn add_sprint(
        &mut self,
        space: SpaceId,
        name: &str,
        goal: &str,
        starts_on: Option<&str>,
        ends_on: Option<&str>,
    ) -> Result<i64>;
    /// Writes name, goal, dates, state and `closed_at`. `Error::Invalid` when the space already
    /// has another active sprint.
    fn save_sprint(&mut self, s: &Sprint) -> Result<()>;
    /// Totals of every sprint of the space that holds a live ticket, by sprint id.
    fn sprint_totals(&mut self, space: SpaceId) -> Result<Vec<(i64, SprintTotals)>>;
    /// Live tickets in the sprint.
    fn sprint_ticket_ids(&mut self, sprint: i64) -> Result<Vec<PageId>>;
    /// The tickets in the sprint now or once (by its `sprint` events).
    fn burndown_tickets(&mut self, space: SpaceId, sprint: &Sprint) -> Result<Vec<BurnTicket>>;
    /// Every live (not trashed) ticket of the space with its status changes, for the cumulative
    /// flow report.
    fn flow_tickets(&mut self, space: SpaceId) -> Result<Vec<FlowTicket>>;
    /// Rewrites `old` to `new` in the `old` and `new` of the field's events of the space's
    /// tickets, so a renamed status or sprint reads the same in the whole history.
    fn rename_ticket_event_values(
        &mut self,
        space: SpaceId,
        field: &str,
        old: &str,
        new: &str,
    ) -> Result<()>;

    /// By position.
    fn ticket_fields(&mut self, space: SpaceId) -> Result<Vec<TicketField>>;
    fn add_ticket_field(
        &mut self,
        space: SpaceId,
        name: &str,
        kind: FieldKind,
        options: &[String],
        position: i64,
    ) -> Result<i64>;
    fn update_ticket_field(&mut self, id: i64, name: &str, options: &[String]) -> Result<()>;
    /// Gives the listed fields positions `0..n` in this order.
    fn set_ticket_field_order(&mut self, ids: &[i64]) -> Result<()>;
    /// Deletes the field and every value of it; returns how many values went.
    fn delete_ticket_field(&mut self, id: i64) -> Result<i64>;
    /// `(field id, value)` of a ticket, by field position.
    fn ticket_field_values(&mut self, page: PageId) -> Result<Vec<(i64, String)>>;
    /// `None` removes the value.
    fn set_ticket_field_value(
        &mut self,
        page: PageId,
        field: i64,
        value: Option<&str>,
    ) -> Result<()>;
    /// The distinct values the field holds now.
    fn field_used_values(&mut self, field: i64) -> Result<Vec<String>>;

    /// Live sub-tasks of a ticket, by number.
    fn subtask_ids(&mut self, parent: PageId) -> Result<Vec<PageId>>;
    /// True when a live ticket names this one as its epic or its parent.
    fn ticket_has_dependents(&mut self, page: PageId) -> Result<bool>;
    fn set_page_parent(&mut self, page: PageId, parent: Option<PageId>) -> Result<()>;

    /// Links of a ticket in both directions, oldest first, leaving out links whose other ticket
    /// is in the trash (they come back when it is restored).
    fn ticket_links(&mut self, page: PageId) -> Result<Vec<TicketLinkRow>>;
    fn has_ticket_link(&mut self, from: PageId, to: PageId, kind: LinkKind) -> Result<bool>;
    /// `Error::Invalid` when the link exists or a ticket is linked to itself.
    fn add_ticket_link(
        &mut self,
        from: PageId,
        to: PageId,
        kind: LinkKind,
        by: UserId,
        now: i64,
    ) -> Result<()>;
    /// True when a link was removed.
    fn remove_ticket_link(&mut self, from: PageId, to: PageId, kind: LinkKind) -> Result<bool>;

    /// The person's saved filters of one space, by name (ignoring case).
    fn saved_filters(&mut self, user: UserId, space: SpaceId) -> Result<Vec<SavedFilter>>;
    /// `None` unless the filter belongs to this person in this space.
    fn saved_filter(
        &mut self,
        user: UserId,
        space: SpaceId,
        id: i64,
    ) -> Result<Option<SavedFilter>>;
    /// `Error::Invalid` when the person already has a filter of this name in the space.
    fn add_saved_filter(
        &mut self,
        user: UserId,
        space: SpaceId,
        name: &str,
        query: &str,
        now: i64,
    ) -> Result<i64>;
    /// `Error::Invalid` when the new name is taken.
    fn rename_saved_filter(&mut self, id: i64, name: &str) -> Result<()>;
    fn delete_saved_filter(&mut self, id: i64) -> Result<()>;
}
