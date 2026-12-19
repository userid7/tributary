//! `list_attachments` and `upload_attachment` (SPEC section 12).

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD_NO_PAD_INDIFFERENT;
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::{Deserialize, Serialize};

use super::write::write_error;
use super::{Wiki, tool_error};
use crate::api::now;
use crate::domain::spaces::Role;
use crate::domain::{Error, PageId, attachments, pages};

/// 1 MiB decoded cap on base64 tool uploads (SPEC section 12).
const MAX_MCP_UPLOAD_BYTES: u64 = 1_048_576;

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

#[derive(Deserialize, schemars::JsonSchema)]
pub struct UploadAttachmentParams {
    /// Page id.
    page_id: i64,
    /// File name (e.g. `diagram.png` or `report.csv`).
    filename: String,
    /// File bytes as standard base64 (padding optional; whitespace and newlines ignored). At most 1 MiB decoded.
    content_base64: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct UploadAttachmentOutput {
    id: i64,
    page_id: i64,
    filename: String,
    /// Size in bytes.
    size: i64,
    mime: String,
    /// Full web address of the file. Opening it needs the same login or key as the wiki.
    url: String,
    /// Ready Markdown link (`![name](/files/...)` for images, `[name](/files/...)` otherwise) for `edit_section` or `update_page`.
    markdown: String,
}

impl Wiki {
    fn too_large_upload_error(
        &self,
        key: &str,
        page_id: i64,
        filename: &str,
        max_bytes: usize,
    ) -> ErrorData {
        let limit = if max_bytes == MAX_MCP_UPLOAD_BYTES as usize {
            "1 MiB".to_string()
        } else {
            format!("{max_bytes} bytes")
        };
        ErrorData::invalid_params(
            format!(
                "Files over {limit} go through POST {}/api/spaces/{key}/pages/{page_id}/attachments?filename={} with your key; see SKILL.md.",
                self.base_url,
                attachments::encode_filename(filename),
            ),
            None,
        )
    }
}

#[tool_router(router = files_router, vis = "pub(super)")]
impl Wiki {
    #[tool(
        description = "List the files attached to a page: file name, size in bytes, type and web address, newest first. Pages link their files in the Markdown as /files/<hash>/<name>. Use upload_attachment to attach new files.",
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

    #[tool(
        description = "Attach a file you generated (such as a diagram, CSV or log excerpt) to a page, up to 1 MiB decoded. Bigger files and files already on disk go through the HTTP route in SKILL.md. Returns the attachment metadata and a ready markdown link to put into the page with edit_section or update_page. Needs the editor role."
    )]
    async fn upload_attachment(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(params): Parameters<UploadAttachmentParams>,
    ) -> Result<Json<UploadAttachmentOutput>, ErrorData> {
        let (user, client) = self.acting(&context).await?;
        let id = PageId(params.page_id);
        let u = user.clone();
        let raw_name = params.filename.clone();
        // Refuse a viewer, a missing page and a bad name before decoding or checking the payload.
        let (key, filename) = self
            .db
            .read(move |tx| {
                let key = pages::page_space_key(tx, &u, id, Role::Editor)?;
                let filename = attachments::prepare_upload(tx, &u, &key, id, &raw_name)?;
                Ok((key, filename))
            })
            .await
            .map_err(write_error)?;

        let max_bytes = MAX_MCP_UPLOAD_BYTES.min(self.max_upload_bytes) as usize;
        let max_encoded = max_bytes.div_ceil(3).saturating_mul(4);
        let non_ws_len = params
            .content_base64
            .bytes()
            .filter(|b| !b.is_ascii_whitespace())
            .count();
        if non_ws_len > max_encoded {
            return Err(self.too_large_upload_error(&key, params.page_id, &filename, max_bytes));
        }
        let mut clean = Vec::with_capacity(non_ws_len);
        clean.extend(
            params
                .content_base64
                .bytes()
                .filter(|b| !b.is_ascii_whitespace()),
        );
        let bytes = STANDARD_NO_PAD_INDIFFERENT
            .decode(&clean)
            .map_err(|_| ErrorData::invalid_params("content_base64 is not valid base64.", None))?;
        drop(clean);

        if bytes.is_empty() {
            return Err(ErrorData::invalid_params("The file is empty.", None));
        }
        if bytes.len() > max_bytes {
            return Err(self.too_large_upload_error(&key, params.page_id, &filename, max_bytes));
        }

        let blobs = self.blobs.clone();
        let (sha, size) = tokio::task::spawn_blocking(move || {
            let mut writer = blobs.begin()?;
            writer.write(&bytes)?;
            writer.finish()
        })
        .await
        .map_err(|_| tool_error(Error::Storage("upload task failed".into())))?
        .map_err(|e| tool_error(Error::Storage(e.into())))?;

        let a = self
            .db
            .write(move |tx| {
                attachments::attach(tx, &user, &key, id, &filename, &sha, size, &client, now())
            })
            .await
            .map_err(write_error)?;
        let path = attachments::file_path(&a);
        // Brackets in a file name would end the link text early.
        let label = a.filename.replace('[', "\\[").replace(']', "\\]");
        let markdown = if a.mime.starts_with("image/") {
            format!("![{label}]({path})")
        } else {
            format!("[{label}]({path})")
        };
        Ok(Json(UploadAttachmentOutput {
            id: a.id,
            page_id: a.page_id.0,
            filename: a.filename,
            size: a.size,
            mime: a.mime,
            url: format!("{}{path}", self.base_url),
            markdown,
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use crate::api::{ApiConfig, FilesConfig, router, router_with_files};
    use crate::domain::PageId;
    use crate::domain::attachments::{attach, delete_attachment};
    use crate::domain::auth::{Client, create_user};
    use crate::domain::pages::{create_page, delete_page};
    use crate::domain::spaces::{Role, create_space, set_member_role};
    use crate::domain::tokens::create_token;
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";
    const SHA: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    struct Site {
        app: axum::Router,
        db: Db,
        dir: PathBuf,
        ed_key: String,
        vw_key: String,
        no_key: String,
        page_id: i64,
    }

    impl Drop for Site {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    async fn site(name: &str, max_upload_bytes: u64) -> Site {
        let dir =
            std::env::temp_dir().join(format!("trib-mcp-files-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open_in_memory().unwrap();
        let (ed_key, vw_key, no_key, page_id) = db
            .write(|tx| {
                let web = Client::web(None);
                let ids = ["ed", "vw", "nobody"].map(|n| create_user(tx, n, n, PW, n == "ed", 1));
                let [ed, vw, no] = ids.map(|i| tx.user(i.unwrap()).unwrap().unwrap());
                create_space(tx, &ed, "eng", "Eng", &web, 1)?;
                set_member_role(tx, &ed, "eng", "vw", Role::Viewer, &web, 2)?;
                let page = create_page(tx, &ed, "eng", None, "Home", "hi", "", &web, 3)?
                    .page
                    .id;
                let key = |tx: &mut dyn crate::store::Tx, u, label| {
                    create_token(tx, u, label, &web, 2).map(|(_, s)| s)
                };
                Ok((
                    key(tx, &ed, "claude-bot")?,
                    key(tx, &vw, "viewer-bot")?,
                    key(tx, &no, "stranger-bot")?,
                    page.0,
                ))
            })
            .await
            .unwrap();
        let app = router_with_files(
            db.clone(),
            ApiConfig {
                base_url: "https://wiki.example.com/".into(),
                trust_proxy: false,
            },
            FilesConfig {
                dir: dir.join("files"),
                max_upload_bytes,
            },
        )
        .unwrap();
        Site {
            app,
            db,
            dir,
            ed_key,
            vw_key,
            no_key,
            page_id,
        }
    }

    async fn mcp_call(app: &axum::Router, key: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::post("/mcp")
            .header(header::HOST, "wiki.example.com")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json, text/event-stream")
            .header("mcp-protocol-version", "2025-06-18")
            .header(header::AUTHORIZATION, format!("Bearer {key}"))
            .body(Body::from(body.to_string()))
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn tool(app: &axum::Router, key: &str, name: &str, args: Value) -> Value {
        let (status, v) = mcp_call(
            app,
            key,
            json!({
                "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": { "name": name, "arguments": args },
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{v}");
        v
    }

    async fn list(app: &axum::Router, key: &str, page_id: i64) -> Value {
        tool(app, key, "list_attachments", json!({ "page_id": page_id })).await
    }

    fn blob_count(site: &Site) -> usize {
        fn walk(p: &std::path::Path, n: &mut usize) {
            let Ok(rd) = std::fs::read_dir(p) else { return };
            for e in rd.flatten() {
                let path = e.path();
                if path.is_dir() {
                    walk(&path, n);
                } else {
                    *n += 1;
                }
            }
        }
        let mut n = 0;
        walk(&site.dir.join("files"), &mut n);
        n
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

    #[tokio::test]
    async fn upload_attachment_stores_text_and_png_with_markdown_via_and_audit() {
        let s = site("happy", 25 * 1024 * 1024).await;
        // Initialize so the key records its client name for the audit log.
        let (st, _) = mcp_call(
            &s.app,
            &s.ed_key,
            json!({
                "jsonrpc": "2.0", "id": 0, "method": "initialize",
                "params": {
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": { "name": "claude-code", "version": "2.1" },
                },
            }),
        )
        .await;
        assert_eq!(st, StatusCode::OK);

        // "hello" with whitespace, newline, and missing padding ("aGVsbG8=")
        let txt_res = tool(
            &s.app,
            &s.ed_key,
            "upload_attachment",
            json!({
                "page_id": s.page_id,
                "filename": "../my note.txt",
                "content_base64": "aGVs\n bG8",
            }),
        )
        .await;
        let txt = &txt_res["result"]["structuredContent"];
        let txt_id = txt["id"].as_i64().unwrap();
        assert!(txt_id > 0);
        assert_eq!(txt["page_id"], s.page_id);
        assert_eq!(txt["filename"], "my note.txt");
        assert_eq!(txt["size"], 5);
        assert_eq!(txt["mime"], "text/plain");
        assert_eq!(
            txt["url"],
            format!("https://wiki.example.com/files/{SHA}/my%20note.txt")
        );
        assert_eq!(
            txt["markdown"],
            format!("[my note.txt](/files/{SHA}/my%20note.txt)")
        );

        // Small PNG with PNG signature
        let png_bytes: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR";
        // Base64 of png_bytes: "iVBORw0KGgoAAAANSUhEUg==" (22 chars + ==)
        let png_b64 = "iVBORw0KGgoAAAANSUhEUg==";
        let png_res = tool(
            &s.app,
            &s.ed_key,
            "upload_attachment",
            json!({
                "page_id": s.page_id,
                "filename": "chart.png",
                "content_base64": png_b64,
            }),
        )
        .await;
        let png = &png_res["result"]["structuredContent"];
        assert_eq!(png["filename"], "chart.png");
        assert_eq!(png["size"], png_bytes.len() as i64);
        assert_eq!(png["mime"], "image/png");
        let png_url = png["url"].as_str().unwrap();
        let png_path = png_url.strip_prefix("https://wiki.example.com").unwrap();
        assert!(png_path.starts_with("/files/") && png_path.ends_with("/chart.png"));
        assert_eq!(png["markdown"], format!("![chart.png]({png_path})"));

        // list_attachments shows both, newest first
        let listed = list(&s.app, &s.vw_key, s.page_id).await;
        let items = listed["result"]["structuredContent"]["attachments"]
            .as_array()
            .unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["filename"], "chart.png");
        assert_eq!(items[1]["filename"], "my note.txt");

        // GET /files/<sha>/<name> serves the exact bytes
        let req = Request::get(format!("/files/{SHA}/my%20note.txt"))
            .header(header::AUTHORIZATION, format!("Bearer {}", s.vw_key))
            .body(Body::empty())
            .unwrap();
        let res = s.app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let got = res.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(got.as_ref(), b"hello");

        let req = Request::get(png_path)
            .header(header::AUTHORIZATION, format!("Bearer {}", s.vw_key))
            .body(Body::empty())
            .unwrap();
        let res = s.app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let got = res.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(got.as_ref(), png_bytes);

        // Stored row has uploaded_via and audit event has actor_client
        let page = PageId(s.page_id);
        let (row, events) =
            s.db.read(move |tx| Ok((tx.attachment(page, txt_id)?.unwrap(), tx.audit_events(10)?)))
                .await
                .unwrap();
        assert_eq!(row.uploaded_via.as_deref(), Some("claude-bot"));
        let ev = events
            .iter()
            .find(|e| e.event.action == "attachment.uploaded")
            .unwrap();
        assert_eq!(ev.event.actor_via.as_deref(), Some("claude-bot"));
        assert_eq!(ev.event.actor_client.as_deref(), Some("claude-code"));
    }

    #[tokio::test]
    async fn upload_attachment_refuses_viewer_missing_page_and_bad_filename_before_decoding() {
        let s = site("perms", 1024 * 1024).await;

        // Viewer is refused with the viewer message even if base64 is invalid
        let res = tool(
            &s.app,
            &s.vw_key,
            "upload_attachment",
            json!({
                "page_id": s.page_id,
                "filename": "a.txt",
                "content_base64": "!!!not-base64!!!",
            }),
        )
        .await;
        assert_eq!(res["error"]["code"], -32602, "{res}");
        assert_eq!(
            res["error"]["message"],
            "Forbidden: your role in this space is viewer. Ask a space admin for the editor role."
        );

        // No role or missing page returns Not found
        for (key, id) in [(&s.no_key, s.page_id), (&s.ed_key, 999)] {
            let res = tool(
                &s.app,
                key,
                "upload_attachment",
                json!({
                    "page_id": id,
                    "filename": "a.txt",
                    "content_base64": "aGVsbG8=",
                }),
            )
            .await;
            assert_eq!(res["error"]["code"], -32602, "{res}");
            assert!(
                res["error"]["message"]
                    .as_str()
                    .unwrap()
                    .contains("Not found")
            );
        }

        // Bad filename refused by prepare_upload before base64 decoding
        for bad in ["", "   ", "..", "dir/"] {
            let res = tool(
                &s.app,
                &s.ed_key,
                "upload_attachment",
                json!({
                    "page_id": s.page_id,
                    "filename": bad,
                    "content_base64": "!!!not-base64!!!",
                }),
            )
            .await;
            assert_eq!(res["error"]["code"], -32602, "{bad:?}: {res}");
            assert_eq!(res["error"]["message"], "Give the file a name.", "{bad:?}");
        }
        assert_eq!(blob_count(&s), 0);
    }

    #[tokio::test]
    async fn upload_attachment_rejects_bad_base64_and_empty_files() {
        let s = site("decode", 1024 * 1024).await;

        for bad in ["not!valid", "a", "====", "SGVsbG8==="] {
            let res = tool(
                &s.app,
                &s.ed_key,
                "upload_attachment",
                json!({
                    "page_id": s.page_id,
                    "filename": "a.txt",
                    "content_base64": bad,
                }),
            )
            .await;
            assert_eq!(res["error"]["code"], -32602, "{bad:?}: {res}");
            assert_eq!(
                res["error"]["message"], "content_base64 is not valid base64.",
                "{bad:?}"
            );
        }

        for empty in ["", "  \n\t "] {
            let res = tool(
                &s.app,
                &s.ed_key,
                "upload_attachment",
                json!({
                    "page_id": s.page_id,
                    "filename": "a.txt",
                    "content_base64": empty,
                }),
            )
            .await;
            assert_eq!(res["error"]["code"], -32602, "{empty:?}: {res}");
            assert_eq!(res["error"]["message"], "The file is empty.");
        }
        assert_eq!(blob_count(&s), 0);
    }

    #[tokio::test]
    async fn upload_attachment_enforces_1_mib_and_server_caps_with_http_hint() {
        let s = site("cap", 25 * 1024 * 1024).await;

        // Exact 1 MiB passes the /mcp body limit and stores cleanly.
        {
            let one_mib_b64 = "AAAA".repeat(1_048_576 / 3) + "AA=="; // 349_525 * 3 + 1 = 1_048_576 bytes
            let res = tool(
                &s.app,
                &s.ed_key,
                "upload_attachment",
                json!({
                    "page_id": s.page_id,
                    "filename": "exact.bin",
                    "content_base64": one_mib_b64,
                }),
            )
            .await;
            assert_eq!(
                res["result"]["structuredContent"]["size"], 1_048_576,
                "{res}"
            );
        }

        // 1 MiB + 1 byte (same encoded length, caught after decoding) and > 4/3 encoded length (caught before)
        for over in [
            "AAAA".repeat(1_048_576 / 3) + "AAA=", // 1_048_577 bytes
            "AAAA".repeat(1_048_576 / 3 + 2),      // > 4/3 * 1 MiB encoded chars
        ] {
            let res = tool(
                &s.app,
                &s.ed_key,
                "upload_attachment",
                json!({
                    "page_id": s.page_id,
                    "filename": "big.bin",
                    "content_base64": over,
                }),
            )
            .await;
            assert_eq!(res["error"]["code"], -32602, "{res}");
            let msg = res["error"]["message"].as_str().unwrap();
            assert!(msg.contains("1 MiB"), "{msg}");
            assert!(
                msg.contains(&format!(
                    "POST https://wiki.example.com/api/spaces/eng/pages/{}/attachments?filename=big.bin",
                    s.page_id
                )),
                "{msg}"
            );
            assert!(msg.contains("SKILL.md"), "{msg}");
        }

        // Also capped by server max_upload_bytes when lower than 1 MiB.
        let small = site("small-cap", 10).await;
        let res = tool(
            &small.app,
            &small.ed_key,
            "upload_attachment",
            json!({
                "page_id": small.page_id,
                "filename": "eleven.txt",
                "content_base64": "MTIzNDU2Nzg5MDE=", // 11 bytes
            }),
        )
        .await;
        assert_eq!(res["error"]["code"], -32602, "{res}");
        assert!(
            res["error"]["message"]
                .as_str()
                .unwrap()
                .contains("10 bytes")
        );
    }
}
