//! Read tools: `search`, `page_tree`, `read_page`, `backlinks`, `recent_changes`,
//! `page_history`, and `read_version`.

use std::collections::HashMap;

use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};

use super::tickets::{TicketFields, key_hint};
use super::{Wiki, tool_error};
use crate::domain::{Error, PageId, pages, search, sections, tickets};
use crate::store::{PageRef, TreeNode};

const MCP_SEARCH_DEFAULT_LIMIT: u32 = 10;

#[derive(Deserialize, schemars::JsonSchema)]
pub struct SearchParams {
    /// Search terms to match against page titles and body text.
    query: String,
    /// Optional space key to limit results to one space.
    space: Option<String>,
    /// Maximum number of hits to return (1 to 50, default 10).
    #[schemars(with = "Option<i64>")]
    limit: Option<u32>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SearchHitItem {
    id: i64,
    space: String,
    title: String,
    snippet: String,
    updated_at: i64,
    /// The ticket key such as `ENG-42` when the hit is a ticket, else null.
    ticket_key: Option<String>,
    /// Link for people: the ticket screen for a ticket, the page otherwise.
    url: Option<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SearchOutput {
    results: Vec<SearchHitItem>,
    has_more: bool,
    /// Set only when nothing matched the words as typed and a close spelling would match: search again with it. The query is never rewritten.
    suggestion: Option<String>,
    /// True when no page has every word and these are pages with most of them.
    partial: bool,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct PageTreeParams {
    /// Space key (from `list_spaces`).
    space: String,
    /// Optional parent page id to return only the subtree below that page.
    parent_id: Option<i64>,
    /// Maximum depth of levels to return (1 = top level only). Omit for the full tree.
    #[schemars(with = "Option<i64>")]
    depth: Option<u32>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct TreeItem {
    id: i64,
    title: String,
    slug: String,
    children: Vec<TreeItem>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PageTreeOutput {
    space: String,
    pages: Vec<TreeItem>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct ReadPageParams {
    /// Page id. Provide either `page_id`, `ticket`, or both `space` and `title`.
    page_id: Option<i64>,
    /// A ticket key such as `ENG-42`, instead of `page_id`. The ticket fields come back with the page.
    ticket: Option<String>,
    /// Space key (required when reading by title).
    space: Option<String>,
    /// Exact page title in `space` (required when reading by space and title).
    title: Option<String>,
    /// Optional heading anchor (from `headings`) to return only that section (heading included).
    section: Option<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct HeadingItem {
    #[schemars(with = "i64")]
    level: u8,
    text: String,
    anchor: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PageRefItem {
    id: i64,
    space: String,
    title: String,
    slug: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ReadPageOutput {
    id: i64,
    space: String,
    parent_id: Option<i64>,
    title: String,
    slug: String,
    #[schemars(with = "i64")]
    version: u32,
    markdown: String,
    headings: Vec<HeadingItem>,
    author: String,
    via: Option<String>,
    updated_at: i64,
    /// The ticket screen for a ticket, the page otherwise.
    url: Option<String>,
    /// The ticket key such as `ENG-42` when the page is a ticket, else null.
    ticket_key: Option<String>,
    backlinks: Vec<PageRefItem>,
    /// The work fields, when the page is a ticket.
    ticket: Option<super::tickets::TicketFields>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct PageIdParams {
    /// Page id.
    page_id: i64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct BacklinksOutput {
    page_id: i64,
    backlinks: Vec<PageRefItem>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct RecentChangesParams {
    /// Optional space key to filter changes to one space.
    space: Option<String>,
    /// Optional unix timestamp in seconds; returns changes at or after this time.
    since: Option<i64>,
    /// Maximum number of changes to return (1 to 100, default 20).
    #[schemars(with = "Option<i64>")]
    limit: Option<u32>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct RecentChangePage {
    id: i64,
    space: String,
    title: String,
    slug: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct RecentChangeItem {
    page: RecentChangePage,
    #[schemars(with = "i64")]
    version: u32,
    actor: String,
    via: Option<String>,
    summary: String,
    time: i64,
    /// The ticket key such as `ENG-42` when the page is a ticket, else null.
    ticket_key: Option<String>,
    /// Link for people: the ticket screen for a ticket, the page otherwise.
    url: Option<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct RecentChangesOutput {
    changes: Vec<RecentChangeItem>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct VersionItem {
    #[schemars(with = "i64")]
    version: u32,
    title: String,
    actor: String,
    via: Option<String>,
    summary: String,
    created_at: i64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PageHistoryOutput {
    page_id: i64,
    versions: Vec<VersionItem>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct ReadVersionParams {
    /// Page id.
    page_id: i64,
    /// Version number (1 or greater, from `page_history`).
    #[schemars(with = "i64")]
    version: u32,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ReadVersionOutput {
    page_id: i64,
    #[schemars(with = "i64")]
    version: u32,
    title: String,
    markdown: String,
    actor: String,
    via: Option<String>,
    summary: String,
    created_at: i64,
}

fn ref_item(r: PageRef) -> PageRefItem {
    PageRefItem {
        id: r.id.0,
        space: r.space_key,
        title: r.title,
        slug: r.slug,
    }
}

fn nest_tree(nodes: Vec<TreeNode>, parent_id: Option<PageId>, depth: Option<u32>) -> Vec<TreeItem> {
    let mut by_parent: HashMap<Option<PageId>, Vec<TreeNode>> = HashMap::new();
    for node in nodes {
        by_parent.entry(node.parent_id).or_default().push(node);
    }
    build_level(&mut by_parent, parent_id, depth)
}

fn build_level(
    by_parent: &mut HashMap<Option<PageId>, Vec<TreeNode>>,
    parent: Option<PageId>,
    remaining_depth: Option<u32>,
) -> Vec<TreeItem> {
    if remaining_depth == Some(0) {
        return Vec::new();
    }
    let Some(children) = by_parent.remove(&parent) else {
        return Vec::new();
    };
    let next_depth = remaining_depth.map(|d| d - 1);
    children
        .into_iter()
        .map(|n| {
            let kids = build_level(by_parent, Some(n.id), next_depth);
            TreeItem {
                id: n.id.0,
                title: n.title,
                slug: n.slug,
                children: kids,
            }
        })
        .collect()
}

impl Wiki {
    /// Link for people: the ticket screen for a ticket, the page otherwise.
    fn link(
        &self,
        space_key: &str,
        id: PageId,
        slug: &str,
        ticket: Option<&tickets::TicketRef>,
    ) -> Option<String> {
        let path = match ticket {
            Some(t) => tickets::ticket_path(space_key, t.number),
            None => pages::page_path(space_key, id, slug),
        };
        self.web_url(&path)
    }
}

fn ticket_ref(t: &tickets::TicketView) -> tickets::TicketRef {
    tickets::TicketRef {
        key: t.key.clone(),
        number: t.row.number,
        kind: t.row.kind,
    }
}

#[tool_router(router = read_router, vis = "pub(super)")]
impl Wiki {
    #[tool(
        description = "Search pages you can see by title and body text. Call this before create_page to check whether a page on the topic already exists, or to find page ids when you do not know the space or exact title. Returns plain-text snippets without markers. Each hit has ticket_key (null for a page) and url (the ticket screen for a ticket). When no page has every word it returns pages that have most of them (partial true); when nothing matches at all it may set suggestion to a close spelling that would, and you can search again with it.",
        annotations(read_only_hint = true)
    )]
    async fn search(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(params): Parameters<SearchParams>,
    ) -> Result<Json<SearchOutput>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let limit = params.limit.unwrap_or(MCP_SEARCH_DEFAULT_LIMIT);
        let page = self
            .db
            .read(move |tx| {
                search::search_with(
                    tx,
                    &user,
                    &params.query,
                    params.space.as_deref(),
                    Some(limit),
                    None,
                    true,
                )
            })
            .await
            .map_err(tool_error)?;
        Ok(Json(SearchOutput {
            results: page
                .results
                .into_iter()
                .map(|r| SearchHitItem {
                    id: r.id.0,
                    url: self.link(&r.space_key, r.id, &r.slug, r.ticket.as_ref()),
                    ticket_key: r.ticket.map(|t| t.key),
                    space: r.space_key,
                    title: r.title,
                    snippet: r.snippet.text,
                    updated_at: r.updated_at,
                })
                .collect(),
            has_more: page.has_more,
            suggestion: page.suggestion,
            partial: page.partial,
        }))
    }

    #[tool(
        description = "Return the page hierarchy of a space as nested titles and ids. Use this to browse how a space is organised, or pass parent_id and depth to inspect part of a large tree.",
        annotations(read_only_hint = true)
    )]
    async fn page_tree(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(params): Parameters<PageTreeParams>,
    ) -> Result<Json<PageTreeOutput>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let space = params.space;
        let space_key = space.clone();
        let nodes = self
            .db
            .read(move |tx| pages::get_tree(tx, &user, &space_key))
            .await
            .map_err(tool_error)?;
        if params.depth == Some(0) {
            return Err(tool_error(Error::Invalid("Depth must be at least 1.")));
        }
        if let Some(pid) = params.parent_id
            && !nodes.iter().any(|n| n.id == PageId(pid))
        {
            return Err(tool_error(Error::NotFound));
        }
        let pages = nest_tree(nodes, params.parent_id.map(PageId), params.depth);
        Ok(Json(PageTreeOutput { space, pages }))
    }

    #[tool(
        description = "Read a page's current Markdown, headings, version, author, via label, backlinks and web URL (for a ticket, the ticket screen URL and its ticket_key). Pass one of page_id, ticket (a key such as ENG-42; the ticket fields come back too), or both space and title, and optionally section (a heading anchor from headings) to read only that section. Use the returned version as base_version when calling update_page or edit_section.",
        annotations(read_only_hint = true)
    )]
    async fn read_page(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(params): Parameters<ReadPageParams>,
    ) -> Result<Json<ReadPageOutput>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let (view, ticket, ticket_ref) =
            match (params.ticket, params.page_id, params.space, params.title) {
                (Some(key), None, None, None) => self
                    .db
                    .read(move |tx| {
                        let t = tickets::get_ticket_by_key(tx, &user, &key);
                        let t = key_hint(tx, &user, &key, t)?;
                        let fields = TicketFields::of(&t);
                        let tref = ticket_ref(&t);
                        Ok((t.page, Some(fields), Some(tref)))
                    })
                    .await
                    .map_err(tool_error)?,
                (None, Some(id), None, None) => self
                    .db
                    .read(move |tx| {
                        let page = pages::get_page_by_id(tx, &user, PageId(id))?;
                        let t = tickets::ticket_of_page(tx, &user, &page)?;
                        let fields = t.as_ref().map(TicketFields::of);
                        Ok((page, fields, t.as_ref().map(ticket_ref)))
                    })
                    .await
                    .map_err(tool_error)?,
                (None, None, Some(space), Some(title)) => self
                    .db
                    .read(move |tx| {
                        let page = pages::get_page_by_title(tx, &user, &space, &title)?;
                        Ok((page, None, None))
                    })
                    .await
                    .map_err(tool_error)?,
                (Some(_), ..) | (_, Some(_), ..) => {
                    return Err(tool_error(Error::Invalid(
                        "Pass one of ticket, page_id, or space and title.",
                    )));
                }
                _ => {
                    return Err(tool_error(Error::Invalid(
                        "Pass either page_id, ticket, or both space and title.",
                    )));
                }
            };
        let markdown = match params.section.as_deref() {
            Some(anchor) => sections::read_section(&view.page.body, anchor).map_err(tool_error)?,
            None => view.page.body,
        };
        let headings = view
            .headings
            .into_iter()
            .map(|h| HeadingItem {
                level: h.level,
                text: h.text,
                anchor: h.anchor,
            })
            .collect();
        let url = self.link(
            &view.space_key,
            view.page.id,
            &view.page.slug,
            ticket_ref.as_ref(),
        );
        Ok(Json(ReadPageOutput {
            id: view.page.id.0,
            space: view.space_key,
            parent_id: view.page.parent_id.map(|p| p.0),
            title: view.page.title,
            slug: view.page.slug,
            version: view.page.version,
            markdown,
            headings,
            author: view.updated_by_name,
            via: view.page.updated_via,
            updated_at: view.page.updated_at,
            url,
            ticket_key: ticket_ref.map(|t| t.key),
            backlinks: view.linked_from.into_iter().map(ref_item).collect(),
            ticket,
        }))
    }

    #[tool(
        description = "List live pages in spaces you can see that link to this page via [[wiki links]]. Useful to see what references a page before editing or reorganising it.",
        annotations(read_only_hint = true)
    )]
    async fn backlinks(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(params): Parameters<PageIdParams>,
    ) -> Result<Json<BacklinksOutput>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let id = PageId(params.page_id);
        let links = self
            .db
            .read(move |tx| pages::backlinks(tx, &user, id))
            .await
            .map_err(tool_error)?;
        Ok(Json(BacklinksOutput {
            page_id: params.page_id,
            backlinks: links.into_iter().map(ref_item).collect(),
        }))
    }

    #[tool(
        description = "List the latest change per recently updated page across spaces you can see, newest first. Optionally filter by space key or since (unix seconds).",
        annotations(read_only_hint = true)
    )]
    async fn recent_changes(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(params): Parameters<RecentChangesParams>,
    ) -> Result<Json<RecentChangesOutput>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let page = self
            .db
            .read(move |tx| {
                pages::recent_changes_filtered(
                    tx,
                    &user,
                    params.space.as_deref(),
                    params.since,
                    params.limit,
                    None,
                )
            })
            .await
            .map_err(tool_error)?;
        Ok(Json(RecentChangesOutput {
            changes: page
                .changes
                .into_iter()
                .map(|c| RecentChangeItem {
                    url: self.link(
                        &c.space_key,
                        c.page_id,
                        &c.slug,
                        page.tickets.get(&c.page_id),
                    ),
                    ticket_key: page.tickets.get(&c.page_id).map(|t| t.key.clone()),
                    page: RecentChangePage {
                        id: c.page_id.0,
                        space: c.space_key,
                        title: c.title,
                        slug: c.slug,
                    },
                    version: c.version,
                    actor: c.actor_display_name,
                    via: c.via,
                    summary: c.summary,
                    time: c.at,
                })
                .collect(),
        }))
    }

    #[tool(
        description = "List the saved version history of a page newest first, showing each version's author, via label, summary and timestamp. Use read_version to inspect an earlier version's Markdown.",
        annotations(read_only_hint = true)
    )]
    async fn page_history(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(params): Parameters<PageIdParams>,
    ) -> Result<Json<PageHistoryOutput>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let id = PageId(params.page_id);
        let list = self
            .db
            .read(move |tx| pages::list_versions_by_id(tx, &user, id, None, None))
            .await
            .map_err(tool_error)?;
        Ok(Json(PageHistoryOutput {
            page_id: params.page_id,
            versions: list
                .versions
                .into_iter()
                .map(|v| VersionItem {
                    version: v.version,
                    title: v.title,
                    actor: v.author_name,
                    via: v.via,
                    summary: v.summary,
                    created_at: v.created_at,
                })
                .collect(),
        }))
    }

    #[tool(
        description = "Read the Markdown content of a specific saved version of a page. Call page_history first to find available version numbers.",
        annotations(read_only_hint = true)
    )]
    async fn read_version(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(params): Parameters<ReadVersionParams>,
    ) -> Result<Json<ReadVersionOutput>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let id = PageId(params.page_id);
        let version = params.version;
        let pv = self
            .db
            .read(move |tx| pages::read_version(tx, &user, id, version))
            .await
            .map_err(tool_error)?;
        Ok(Json(ReadVersionOutput {
            page_id: params.page_id,
            version: pv.version,
            title: pv.title,
            markdown: pv.body,
            actor: pv.author_name,
            via: pv.via,
            summary: pv.summary,
            created_at: pv.created_at,
        }))
    }
}
