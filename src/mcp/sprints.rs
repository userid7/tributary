//! Sprint tools and `restore_version` (SPEC section 17.9): `create_sprint`, `start_sprint`,
//! `complete_sprint`, `restore_version`. They call the same domain functions as the JSON API, as
//! the key's owner, so permissions are checked there and every change carries the key mark. Sprints
//! are named by name or id; a miss lists the valid names, so the agent can retry in one step.

use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};

use super::Wiki;
use super::tickets::{CALL_LIST_SPRINTS, SprintRow, key_hint, sprint_row};
use super::write::{ticket_number, write_error};
use crate::api::now;
use crate::domain::spaces::{self, Role};
use crate::domain::tickets::{self, MoveTo, SprintView};
use crate::domain::{Error, PageId, pages};
use crate::store::SprintState;

#[derive(Deserialize, schemars::JsonSchema)]
pub struct CreateSprint {
    /// Space key, from `list_spaces`. Tickets must be turned on in the space.
    space_key: String,
    name: String,
    /// `YYYY-MM-DD`. Default: today.
    start: Option<String>,
    /// `YYYY-MM-DD`. Default: two weeks after the start.
    end: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct StartSprint {
    /// Space key, from `list_spaces`.
    space_key: String,
    /// The sprint's name (or its id), from `list_sprints`.
    sprint: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct CompleteSprint {
    /// Space key, from `list_spaces`.
    space_key: String,
    /// The active sprint's name (or its id), from `list_sprints`.
    sprint: String,
    /// Where its tickets that are not done go: `backlog`, or the name of a planned sprint.
    move_open_to: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct RestoreVersion {
    /// The page. Give this or `ticket`.
    page_id: Option<i64>,
    /// A ticket key such as `ENG-42`, instead of `page_id`.
    ticket: Option<String>,
    /// The version to bring back, from `page_history`.
    #[schemars(with = "i64")]
    version: u32,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct Restored {
    page_id: i64,
    /// The version now current: the new one, or the one that already was.
    #[schemars(with = "i64")]
    version: u32,
    /// Link to the ticket screen for a ticket, to the page otherwise.
    url: Option<String>,
    /// Mentioned usernames that exist but cannot see the space (nobody was notified for them).
    mentions_without_access: Vec<String>,
    /// What happened, in words.
    message: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SprintSaved {
    sprint: SprintRow,
    /// `complete_sprint` only: what the closed sprint committed to and what got done, the same
    /// numbers as its row in the Reports velocity chart.
    #[serde(flatten)]
    #[schemars(flatten)]
    velocity: Option<Velocity>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct Velocity {
    committed: f64,
    completed: f64,
    /// `points`, or `count` (tickets) when the space's sprints have no points.
    unit: &'static str,
}

fn state_word(s: SprintState) -> &'static str {
    s.as_str()
}

fn names(list: &[SprintView], keep: impl Fn(&SprintView) -> bool) -> String {
    let all: Vec<_> = list
        .iter()
        .filter(|v| keep(v))
        .map(|v| format!("{} ({})", v.sprint.name, state_word(v.sprint.state)))
        .collect();
    if all.is_empty() {
        "none".to_string()
    } else {
        all.join(", ")
    }
}

/// The sprint called `wanted` (a name, else an id), or an error that lists the valid names.
fn pick<'a>(list: &'a [SprintView], wanted: &str) -> Result<&'a SprintView, Error> {
    let wanted = wanted.trim();
    list.iter()
        .find(|v| v.sprint.name.eq_ignore_ascii_case(wanted))
        .or_else(|| {
            wanted
                .parse::<i64>()
                .ok()
                .and_then(|id| list.iter().find(|v| v.sprint.id == id))
        })
        .ok_or_else(|| {
            Error::BadRequest(
                format!(
                    "{} {CALL_LIST_SPRINTS} Sprints: {}.",
                    tickets::NO_SUCH_SPRINT,
                    names(list, |_| true)
                )
                .into(),
            )
        })
}

#[tool_router(router = sprints_router, vis = "pub(super)")]
impl Wiki {
    #[tool(
        description = "Create a planned sprint in a space where tickets are on. Needs the editor role. Dates are optional: start defaults to today and end to two weeks after the start. The name must be unique in the space. Start it with start_sprint; put tickets in it with the `sprint` field of create_ticket and update_ticket."
    )]
    async fn create_sprint(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<CreateSprint>,
    ) -> Result<Json<SprintSaved>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let view = self
            .db
            .write(move |tx| {
                let (start, end) =
                    tickets::default_sprint_dates(now(), p.start.as_deref(), p.end.as_deref())?;
                tickets::create_sprint(
                    tx,
                    &user,
                    &p.space_key,
                    &p.name,
                    "",
                    Some(&start),
                    Some(&end),
                )
            })
            .await
            .map_err(write_error)?;
        Ok(Json(SprintSaved {
            sprint: sprint_row(view),
            velocity: None,
        }))
    }

    #[tool(
        description = "Start a planned sprint, by its name or id. Needs the editor role. Only one sprint is active per space: if another is, you are told which, and must complete it first with complete_sprint."
    )]
    async fn start_sprint(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<StartSprint>,
    ) -> Result<Json<SprintSaved>, ErrorData> {
        let (user, client) = self.acting(&context).await?;
        let view = self
            .db
            .write(move |tx| {
                let list = tickets::list_sprints(tx, &user, &p.space_key)?;
                let target = pick(&list, &p.sprint)?;
                if target.sprint.state != SprintState::Planned {
                    return Err(Error::BadRequest(
                        format!(
                            "{} is {}, and only a planned sprint can start. Sprints: {}.",
                            target.sprint.name,
                            state_word(target.sprint.state),
                            names(&list, |_| true)
                        )
                        .into(),
                    ));
                }
                tickets::start_sprint(tx, &user, &p.space_key, target.sprint.id, &client, now())
                    .map_err(|e| match e {
                        Error::Invalid(m) if m == tickets::ACTIVE_SPRINT_RUNNING => {
                            let running: Vec<_> = list
                                .iter()
                                .filter(|v| v.sprint.state == SprintState::Active)
                                .map(|v| v.sprint.name.as_str())
                                .collect();
                            Error::BadRequest(
                                format!(
                                    "{} is already running. Complete it before starting another.",
                                    running.join(", ")
                                )
                                .into(),
                            )
                        }
                        e => e,
                    })
            })
            .await
            .map_err(write_error)?;
        Ok(Json(SprintSaved {
            sprint: sprint_row(view),
            velocity: None,
        }))
    }

    #[tool(
        description = "Complete the active sprint, by its name or id. Needs the editor role. Its tickets that are not done move to the backlog (`move_open_to: \"backlog\"`) or to a planned sprint (its name); done tickets stay in the sprint. Answers `committed` and `completed` (in `unit`: points or count), as the Reports velocity chart shows them. Call list_sprints first if you do not know the names."
    )]
    async fn complete_sprint(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<CompleteSprint>,
    ) -> Result<Json<SprintSaved>, ErrorData> {
        let (user, client) = self.acting(&context).await?;
        let (view, velocity) = self
            .db
            .write(move |tx| {
                // Refuse a viewer before any name is checked, so the answer is the same as the web's.
                spaces::require_role(tx, &user, &p.space_key, Role::Editor)?;
                let list = tickets::list_sprints(tx, &user, &p.space_key)?;
                let target = pick(&list, &p.sprint)?;
                if target.sprint.state != SprintState::Active {
                    return Err(Error::BadRequest(
                        format!(
                            "{} is {}, and only the active sprint can be completed. Active: {}.",
                            target.sprint.name,
                            state_word(target.sprint.state),
                            names(&list, |v| v.sprint.state == SprintState::Active)
                        )
                        .into(),
                    ));
                }
                let to = p.move_open_to.trim();
                let move_to = if to.eq_ignore_ascii_case("backlog") {
                    MoveTo::Backlog
                } else {
                    let planned = list.iter().find(|v| {
                        v.sprint.state == SprintState::Planned
                            && v.sprint.name.eq_ignore_ascii_case(to)
                    });
                    match planned {
                        Some(v) => MoveTo::Sprint(v.sprint.id),
                        None => {
                            return Err(Error::BadRequest(
                                format!(
                                    "move_open_to is backlog or the name of a planned sprint, and there is no planned sprint called {to}. Planned: {}.",
                                    names(&list, |v| v.sprint.state == SprintState::Planned)
                                )
                                .into(),
                            ));
                        }
                    }
                };
                let view = tickets::close_sprint(
                    tx,
                    &user,
                    &p.space_key,
                    target.sprint.id,
                    move_to,
                    &client,
                    now(),
                )?;
                let report = tickets::velocity(tx, &user, &p.space_key)?;
                let velocity = report
                    .sprints
                    .iter()
                    .find(|r| r.sprint.id == view.sprint.id)
                    .map(|r| Velocity {
                        committed: r.committed,
                        completed: r.completed,
                        unit: report.unit,
                    });
                Ok((view, velocity))
            })
            .await
            .map_err(write_error)?;
        Ok(Json(SprintSaved {
            sprint: sprint_row(view),
            velocity,
        }))
    }

    #[tool(
        description = "Bring back an old version of a page or ticket text: it is saved as a new version on top (history is kept), exactly as Restore does in the web app. Give `page_id` or `ticket`, and the `version` from page_history. Needs the editor role. The title stays as it is now."
    )]
    async fn restore_version(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<RestoreVersion>,
    ) -> Result<Json<Restored>, ErrorData> {
        let (user, client) = self.acting(&context).await?;
        let version = p.version;
        let (view, saved, number) = self
            .db
            .write(move |tx| {
                let id = match (p.page_id, p.ticket) {
                    (Some(id), None) => PageId(id),
                    (None, Some(k)) => {
                        let found = tickets::find_by_key(tx, &user, &k);
                        key_hint(tx, &user, &k, found)?.1.page_id
                    }
                    _ => {
                        return Err(Error::BadRequest(
                            "Give page_id or ticket, one of the two.".into(),
                        ));
                    }
                };
                let key = pages::page_space_key(tx, &user, id, Role::Editor)?;
                let (view, saved) =
                    pages::restore_version(tx, &user, &key, id, version, &client, now())
                        .map_err(|e| match e {
                            // The page is readable and editable here, so what is missing is the version.
                            Error::NotFound => Error::BadRequest(
                                format!(
                                    "There is no version {version} of this page. Call page_history to see its versions."
                                )
                                .into(),
                            ),
                            e => e,
                        })?;
                let number = ticket_number(tx, id)?;
                Ok((view, saved, number))
            })
            .await
            .map_err(write_error)?;
        let url = self.view_url(&view, number);
        let message = if saved {
            format!(
                "Restored version {version} as version {}.",
                view.page.version
            )
        } else {
            format!("Version {version} is already the current text. Nothing to do.")
        };
        Ok(Json(Restored {
            page_id: view.page.id.0,
            version: view.page.version,
            url,
            mentions_without_access: view.mentions_without_access,
            message,
        }))
    }
}

#[cfg(test)]
mod tests;
