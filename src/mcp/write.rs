//! `create_page`, `update_page`, `edit_section`, `move_page`. They call the same domain
//! functions as the JSON API, as the key's owner, so a write shows "via <key name>" and is
//! audited with `actor_via` and `actor_client`. There is no delete of any kind here (SPEC section 12).

use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};

use super::{Wiki, tool_error};
use crate::api::now;
use crate::domain::Error;
use crate::domain::PageId;
use crate::domain::pages::{self, PageView};
use crate::domain::sections::{self, SectionOp};
use crate::domain::spaces::Role;
use crate::domain::templates;
use crate::domain::tickets;
use crate::store::{Tx, User};

#[derive(Deserialize, schemars::JsonSchema)]
pub struct CreatePage {
    /// Space key, from `list_spaces`.
    space: String,
    title: String,
    /// The page body in Markdown. `[[Page title]]` links to another page. Optional with `template`: it is then added after the template text.
    #[serde(default)]
    markdown: Option<String>,
    /// Start from a template: the title of a template page in this space, or a built-in (`Meeting notes`, `Decision record`, `How-to guide`). `{{date}}` (today, UTC), `{{title}}` and `{{author}}` are filled in.
    #[serde(default)]
    template: Option<String>,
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
#[serde(rename_all = "lowercase")]
pub enum EditSectionOp {
    Replace,
    Append,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct EditSection {
    page_id: i64,
    /// `replace` swaps the section body (keeping its heading); `append` adds to the end of `section` or to the end of the page.
    op: EditSectionOp,
    /// The Markdown to replace the section body with or append.
    markdown: String,
    /// Heading anchor from `read_page` `headings`. Required for `replace`; leave out on `append` to add to the end of the page.
    section: Option<String>,
    /// Page version from `read_page`. Required for `replace`; ignored for `append`.
    #[schemars(with = "Option<i64>")]
    base_version: Option<u32>,
    /// One line on what changed and why. Defaults to "Edited section: <heading>" or "Appended to: <heading>".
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
    url: Option<String>,
    /// Mentioned usernames that exist but cannot see the space (nobody was notified for them).
    mentions_without_access: Vec<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct Done {
    ok: bool,
}

/// Write errors: a viewer is told so, since only an editor role is missing here.
pub(super) fn write_error(e: Error) -> ErrorData {
    match e {
        Error::RoleTooLow => ErrorData::invalid_params(
            "Forbidden: your role in this space is viewer. Ask a space admin for the editor role.",
            None,
        ),
        e => tool_error(e),
    }
}

/// A taken title with the id of the page that has it, so the agent can update that page.
fn name_the_page(tx: &mut dyn Tx, user: &User, space: &str, title: &str, e: Error) -> Error {
    match e {
        Error::Invalid(m) if m == pages::TITLE_TAKEN => {
            match pages::get_page_by_title(tx, user, space, title) {
                Ok(v) => Error::BadRequest(
                    format!("{m} It is page {}: update that page instead.", v.page.id.0).into(),
                ),
                Err(_) => Error::Invalid(m),
            }
        }
        e => e,
    }
}

/// The ticket number when the page is a ticket. Call only after the page's permission check.
pub(super) fn ticket_number(tx: &mut dyn Tx, id: PageId) -> crate::domain::Result<Option<i64>> {
    Ok(tickets::ticket_refs(tx, &[id])?.get(&id).map(|t| t.number))
}

impl Wiki {
    /// The link for people: the ticket screen when `number` is set, the page otherwise.
    pub(super) fn view_url(&self, v: &PageView, number: Option<i64>) -> Option<String> {
        match number {
            Some(n) => self.ticket_url(&v.space_key, n),
            None => {
                let path = pages::page_path(&v.space_key, v.page.id, &v.page.slug);
                self.web_url(&path)
            }
        }
    }

    pub(super) fn saved(&self, v: &PageView, number: Option<i64>) -> Json<Saved> {
        Json(Saved {
            page_id: v.page.id.0,
            version: v.page.version,
            url: self.view_url(v, number),
            mentions_without_access: v.mentions_without_access.clone(),
        })
    }
}

#[tool_router(router = write_router, vis = "pub(super)")]
impl Wiki {
    #[tool(
        description = "Create a page. Search before creating: if the page exists, update it instead of making a duplicate. Needs the editor role in the space. The title must be unique in the space. Pass markdown, a template (a template page title in the space, or Meeting notes, Decision record, How-to guide), or both. Returns the page id, version 1 and the URL."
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
                let markdown = match (p.template.as_deref(), p.markdown.as_deref()) {
                    (Some(name), extra) => {
                        let t = templates::find_template(tx, &user, &p.space, name)?;
                        let date = templates::date_of(now());
                        let mut md =
                            templates::fill(&t.markdown, p.title.trim(), &user.display_name, &date);
                        if let Some(extra) = extra.filter(|m| !m.trim().is_empty()) {
                            md.push('\n');
                            md.push_str(extra);
                        }
                        md
                    }
                    (None, Some(md)) => md.to_string(),
                    (None, None) => {
                        return Err(Error::BadRequest(
                            "Give markdown, a template, or both.".into(),
                        ));
                    }
                };
                pages::create_page(
                    tx,
                    &user,
                    &p.space,
                    p.parent_id.map(PageId),
                    &p.title,
                    &markdown,
                    p.summary.as_deref().unwrap_or_default(),
                    &client,
                    now(),
                )
                .map_err(|e| name_the_page(tx, &user, &p.space, &p.title, e))
            })
            .await
            .map_err(write_error)?;
        Ok(self.saved(&view, None))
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
        let (u, id, base, md) = (
            user.clone(),
            PageId(p.page_id),
            p.base_version,
            p.markdown.clone(),
        );
        let saved = self
            .db
            .write(move |tx| {
                let id = PageId(p.page_id);
                let key = pages::page_space_key(tx, &user, id, Role::Editor)?;
                let view = pages::update_page(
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
                .map_err(|e| {
                    name_the_page(tx, &user, &key, p.title.as_deref().unwrap_or_default(), e)
                })?;
                let number = ticket_number(tx, id)?;
                Ok((view, number))
            })
            .await;
        if let Err(Error::Conflict { current }) = saved {
            let merges = self
                .db
                .read(move |tx| pages::conflict_merges(tx, &u, id, base, &md))
                .await;
            if matches!(merges, Ok(true)) {
                return Err(ErrorData::invalid_params(
                    format!(
                        "Your change and the newer version touch different lines; call update_page again with base_version {current} and the text from read_page plus your change."
                    ),
                    Some(serde_json::json!({ "current": current })),
                ));
            }
        }
        let (view, number) = saved.map_err(write_error)?;
        Ok(self.saved(&view, number))
    }

    #[tool(
        description = "Edit one section of a page without sending the whole body; prefer this over update_page for a change inside one section. Pass section as the heading anchor from read_page headings. replace needs section and base_version and survives edits to other sections; append adds to the end of section (or the page when section is omitted) and never conflicts. Needs the editor role."
    )]
    async fn edit_section(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(p): Parameters<EditSection>,
    ) -> Result<Json<Saved>, ErrorData> {
        let (user, client) = self.acting(&context).await?;
        let op = match p.op {
            EditSectionOp::Replace => SectionOp::Replace,
            EditSectionOp::Append => SectionOp::Append,
        };
        let (view, number) = self
            .db
            .write(move |tx| {
                let id = PageId(p.page_id);
                let key = pages::page_space_key(tx, &user, id, Role::Editor)?;
                let view = sections::edit_section(
                    tx,
                    &user,
                    &key,
                    id,
                    p.section.as_deref(),
                    op,
                    &p.markdown,
                    p.summary.as_deref().unwrap_or_default(),
                    p.base_version,
                    &client,
                    now(),
                )?;
                let number = ticket_number(tx, id)?;
                Ok((view, number))
            })
            .await
            .map_err(write_error)?;
        Ok(self.saved(&view, number))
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
