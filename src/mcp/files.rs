//! `list_attachments`. There is no upload tool: agents cannot send files (SPEC section 12).

use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};

use super::{Wiki, tool_error};
use crate::domain::{PageId, attachments};

#[derive(Deserialize, schemars::JsonSchema)]
pub struct ListAttachmentsParams {
    /// Page id.
    page_id: i64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct AttachmentItem {
    filename: String,
    /// Size in bytes.
    size: i64,
    mime: String,
    /// Full web address of the file. Opening it needs the same login or key as the wiki.
    url: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct AttachmentsOutput {
    page_id: i64,
    attachments: Vec<AttachmentItem>,
}

#[tool_router(router = files_router, vis = "pub(super)")]
impl Wiki {
    #[tool(
        description = "List the files attached to a page: file name, size in bytes, type and web address, newest first. Pages link their files in the Markdown as /files/<hash>/<name>. You can list files but not upload them.",
        annotations(read_only_hint = true)
    )]
    async fn list_attachments(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(params): Parameters<ListAttachmentsParams>,
    ) -> Result<Json<AttachmentsOutput>, ErrorData> {
        let (user, _client) = self.acting(&context).await?;
        let id = PageId(params.page_id);
        let list = self
            .db
            .read(move |tx| attachments::list_attachments_by_page(tx, &user, id))
            .await
            .map_err(tool_error)?;
        Ok(Json(AttachmentsOutput {
            page_id: params.page_id,
            attachments: list
                .iter()
                .map(|a| AttachmentItem {
                    filename: a.filename.clone(),
                    size: a.size,
                    mime: a.mime.clone(),
                    url: format!("{}{}", self.base_url, attachments::file_path(a)),
                })
                .collect(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use crate::api::{ApiConfig, router};
    use crate::domain::attachments::{attach, delete_attachment};
    use crate::domain::auth::{Client, create_user};
    use crate::domain::pages::{create_page, delete_page};
    use crate::domain::spaces::{Role, create_space, set_member_role};
    use crate::domain::tokens::create_token;
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";
    const SHA: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    async fn list(app: &axum::Router, key: &str, page_id: i64) -> Value {
        let req = Request::post("/mcp")
            .header(header::HOST, "wiki.example.com")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json, text/event-stream")
            .header("mcp-protocol-version", "2025-06-18")
            .header(header::AUTHORIZATION, format!("Bearer {key}"))
            .body(Body::from(
                json!({
                    "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                    "params": { "name": "list_attachments", "arguments": { "page_id": page_id } },
                })
                .to_string(),
            ))
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap()
    }

    #[tokio::test]
    async fn lists_live_attachments_with_full_urls_for_people_who_can_see_the_page() {
        let db = Db::open_in_memory().unwrap();
        let (vw_key, no_key, page, trashed_page) = db
            .write(|tx| {
                let web = Client::web(None);
                let ids = ["ed", "vw", "nobody"].map(|n| create_user(tx, n, n, PW, n == "ed", 1));
                let [ed, vw, no] = ids.map(|i| tx.user(i.unwrap()).unwrap().unwrap());
                create_space(tx, &ed, "eng", "Eng", &web, 1)?;
                set_member_role(tx, &ed, "eng", "vw", Role::Viewer, &web, 2)?;
                let page = create_page(tx, &ed, "eng", None, "Home", "hi", "", &web, 3)?
                    .page
                    .id;
                let other = create_page(tx, &ed, "eng", None, "Gone", "bye", "", &web, 3)?
                    .page
                    .id;
                let a = attach(tx, &ed, "eng", page, "Q3 plan.pdf", SHA, 5, &web, 4)?;
                attach(tx, &ed, "eng", page, "notes.txt", SHA, 5, &web, 5)?;
                let removed = attach(tx, &ed, "eng", page, "old.zip", SHA, 5, &web, 6)?;
                delete_attachment(tx, &ed, "eng", page, removed.id, &web, 7)?;
                attach(tx, &ed, "eng", other, "x.txt", SHA, 5, &web, 8)?;
                delete_page(tx, &ed, "eng", other, &web, 9)?;
                assert!(a.id > 0);
                let key = |tx: &mut dyn crate::store::Tx, u| {
                    create_token(tx, u, "Claude Code", &web, 2).map(|(_, s)| s)
                };
                Ok((key(tx, &vw)?, key(tx, &no)?, page.0, other.0))
            })
            .await
            .unwrap();
        let app = router(
            db,
            ApiConfig {
                base_url: "https://wiki.example.com/".into(),
                trust_proxy: false,
            },
        )
        .unwrap();

        let res = list(&app, &vw_key, page).await;
        let sc = &res["result"]["structuredContent"];
        assert_eq!(sc["page_id"], page);
        assert_eq!(
            sc["attachments"],
            json!([
                { "filename": "notes.txt", "size": 5, "mime": "text/plain",
                  "url": format!("https://wiki.example.com/files/{SHA}/notes.txt") },
                { "filename": "Q3 plan.pdf", "size": 5, "mime": "application/pdf",
                  "url": format!("https://wiki.example.com/files/{SHA}/Q3%20plan.pdf") },
            ])
        );

        // no role, a trashed page and a missing page all look the same
        for (key, id) in [(&no_key, page), (&vw_key, trashed_page), (&vw_key, 999)] {
            let res = list(&app, key, id).await;
            assert_eq!(res["error"]["code"], -32602, "{res}");
            assert!(
                res["error"]["message"]
                    .as_str()
                    .unwrap()
                    .contains("Not found")
            );
        }
    }
}
