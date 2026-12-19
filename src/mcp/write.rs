//! `create_page`, `update_page`, `move_page`. They call the same domain functions as the
//! JSON API, as the key's owner, so a write shows "via <key name>" and is audited with
//! `actor_via` and `actor_client`. There is no delete of any kind here (SPEC section 12).

use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};

use super::{Wiki, tool_error};
use crate::api::now;
use crate::domain::Error;
use crate::domain::PageId;
use crate::domain::pages::{self, PageView};
use crate::domain::spaces::Role;

#[derive(Deserialize, schemars::JsonSchema)]
pub struct CreatePage {
    /// Space key, from `list_spaces`.
    space: String,
    title: String,
    /// The page body in Markdown. `[[Page title]]` links to another page.
    markdown: String,
    /// Put the page under this page. Leave out for the top of the space.
    parent_id: Option<i64>,
    /// One line on why the page exists. Shown in history.
    summary: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct UpdatePage {
    page_id: i64,
    /// The `version` you got from `read_page` (or from your last save). Required.
    #[schemars(with = "i64")]
    base_version: u32,
    /// The whole new body, not a patch.
    markdown: String,
    /// A new title. Leave out to keep it.
    title: Option<String>,
    /// One line on what changed and why. Shown in history.
    summary: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct MovePage {
    page_id: i64,
    /// The new parent page. Leave out to move the page to the top of its space.
    new_parent_id: Option<i64>,
    /// Place among the new siblings, counting from 0. Leave out to put it last.
    position: Option<i64>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct Saved {
    page_id: i64,
    #[schemars(with = "i64")]
    version: u32,
    /// Link to the page for people.
    url: String,
    /// Mentioned usernames that exist but cannot see the space (nobody was notified for them).
    mentions_without_access: Vec<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct Done {
    ok: bool,
}

/// Write errors: a viewer is told so, since only an editor role is missing here.
fn write_error(e: Error) -> ErrorData {
    match e {
        Error::RoleTooLow => ErrorData::invalid_params(
            "Forbidden: your role in this space is viewer. Ask a space admin for the editor role.",
            None,
        ),
        e => tool_error(e),
    }
}

impl Wiki {
    fn saved(&self, v: &PageView) -> Json<Saved> {
        let path = pages::page_path(&v.space_key, v.page.id, &v.page.slug);
        Json(Saved {
            page_id: v.page.id.0,
            version: v.page.version,
            url: format!("{}{path}", self.base_url),
            mentions_without_access: v.mentions_without_access.clone(),
        })
    }
}

#[tool_router(router = write_router, vis = "pub(super)")]
impl Wiki {
    #[tool(
        description = "Create a page. Search before creating: if the page exists, update it instead of making a duplicate. Needs the editor role in the space. The title must be unique in the space. Returns the page id, version 1 and the URL."
    )]
    async fn create_page(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<CreatePage>,
    ) -> Result<Json<Saved>, ErrorData> {
        let (user, client) = self.acting(&context).await?;
        let view = self
            .db
            .write(move |tx| {
                pages::create_page(
                    tx,
                    &user,
                    &p.space,
                    p.parent_id.map(PageId),
                    &p.title,
                    &p.markdown,
                    p.summary.as_deref().unwrap_or_default(),
                    &client,
                    now(),
                )
            })
            .await
            .map_err(write_error)?;
        Ok(self.saved(&view))
    }

    #[tool(
        description = "Replace a page's body (and optionally its title). Always pass base_version: the version from read_page. Write a summary on every update, one line on what changed and why. If the page changed since, nothing is saved and you get a conflict error with `current`, the latest version: read the page again, merge your change into its text and save with base_version set to `current`. Needs the editor role."
    )]
    async fn update_page(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<UpdatePage>,
    ) -> Result<Json<Saved>, ErrorData> {
        let (user, client) = self.acting(&context).await?;
        let view = self
            .db
            .write(move |tx| {
                let id = PageId(p.page_id);
                let key = pages::page_space_key(tx, &user, id, Role::Editor)?;
                pages::update_page(
                    tx,
                    &user,
                    &key,
                    id,
                    p.title.as_deref(),
                    &p.markdown,
                    p.summary.as_deref().unwrap_or_default(),
                    p.base_version,
                    &client,
                    now(),
                )
            })
            .await
            .map_err(write_error)?;
        Ok(self.saved(&view))
    }

    #[tool(
        description = "Move a page under another page of the same space, or to the top of the space, and set its place among its siblings. Needs the editor role. Makes no new version. A page cannot move under itself or its own children."
    )]
    async fn move_page(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<MovePage>,
    ) -> Result<Json<Done>, ErrorData> {
        let (user, client) = self.acting(&context).await?;
        self.db
            .write(move |tx| {
                let id = PageId(p.page_id);
                let key = pages::page_space_key(tx, &user, id, Role::Editor)?;
                pages::move_page(
                    tx,
                    &user,
                    &key,
                    id,
                    p.new_parent_id.map(PageId),
                    p.position.unwrap_or(i64::MAX),
                    &client,
                    now(),
                )
            })
            .await
            .map_err(write_error)?;
        Ok(Json(Done { ok: true }))
    }
}

#[cfg(test)]
mod tests;
