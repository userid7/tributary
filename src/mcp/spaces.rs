//! `list_spaces`.

use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};

use super::{Wiki, tool_error};
use crate::domain::spaces;

#[derive(Serialize, schemars::JsonSchema)]
pub struct SpaceItem {
    /// Space key, short and lowercase. Pass it as `space` to other tools.
    key: String,
    name: String,
    /// Your role here: `viewer` (read only), `editor` (read and write) or `admin`.
    role: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SpaceList {
    spaces: Vec<SpaceItem>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct ListPeople {
    /// Space key, from `list_spaces`.
    space_key: String,
    /// Start of a username or display name. Leave it out for the first people.
    query: Option<String>,
    /// 1 to 20, default 8.
    #[schemars(with = "Option<i64>")]
    limit: Option<u32>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PersonItem {
    /// Pass this as `assignee`.
    username: String,
    display_name: String,
    /// False when the person has no role in the space: assigning them is possible, but they cannot open the ticket.
    can_see_space: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PeopleList {
    people: Vec<PersonItem>,
}

#[tool_router(router = spaces_router, vis = "pub(super)")]
impl Wiki {
    #[tool(
        description = "List the spaces you can see, with each space's key, name and your role in it (viewer, editor or admin). Call this first: other tools take a space key, and only editors and admins can write. Spaces you cannot see are not listed.",
        annotations(read_only_hint = true)
    )]
    async fn list_spaces(
        &self,
        context: RequestContext<RoleServer>,
    ) -> Result<Json<SpaceList>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let found = self
            .db
            .read(move |tx| spaces::list_spaces(tx, &user))
            .await
            .map_err(tool_error)?;
        Ok(Json(SpaceList {
            spaces: found
                .into_iter()
                .map(|v| SpaceItem {
                    key: v.space.key,
                    name: v.space.name,
                    role: v.role.as_str().into(),
                })
                .collect(),
        }))
    }

    #[tool(
        description = "Find people by the start of a username or display name, for `assignee` in create_ticket and update_ticket. People who can see the space come first. Needs a role in the space.",
        annotations(read_only_hint = true)
    )]
    async fn list_people(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<ListPeople>,
    ) -> Result<Json<PeopleList>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let found = self
            .db
            .read(move |tx| {
                spaces::list_people(tx, &user, &p.space_key, p.query.as_deref(), p.limit)
            })
            .await
            .map_err(tool_error)?;
        Ok(Json(PeopleList {
            people: found
                .into_iter()
                .map(|u| PersonItem {
                    username: u.username,
                    display_name: u.display_name,
                    can_see_space: u.can_see,
                })
                .collect(),
        }))
    }
}
