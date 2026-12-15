//! `list_spaces`.

use rmcp::handler::server::wrapper::Json;
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::Serialize;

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
}
