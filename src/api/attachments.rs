//! Attachments. Thin: parse, call `domain::attachments`, serialise. The file bytes are streamed
//! to and from `store::blobs` here (one chunk at a time, never the whole file in memory).
//! Upload is the raw request body with `?filename=`, not multipart: no new crate is needed.

use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use http_body_util::BodyExt;
use http_body_util::channel::Channel;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::Read;

use super::auth::{AuthUser, ClientIp};
use super::{AppState, error_response, now};
use crate::domain::attachments::{self, file_path, is_inline};
use crate::domain::{Error, PageId};
use crate::store::Attachment;

const CHUNK: usize = 64 * 1024;

pub(super) fn attachment_json(a: &Attachment) -> Value {
    let mut v = json!({
        "id": a.id,
        "filename": a.filename,
        "mime": a.mime,
        "size": a.size,
        "url": file_path(a),
        "uploaded_by": {
            "id": a.uploaded_by.0,
            "username": a.uploader_username,
            "display_name": a.uploader_display_name,
        },
        "via": a.uploaded_via,
        "created_at": a.created_at,
    });
    if let Some(at) = a.deleted_at {
        v["deleted_at"] = json!(at);
    }
    v
}

fn page_id(s: &str) -> Result<PageId, Response> {
    s.parse::<i64>()
        .map(PageId)
        .map_err(|_| error_response(Error::NotFound))
}

fn too_large(max: u64) -> Response {
    (
        StatusCode::PAYLOAD_TOO_LARGE,
        Json(json!({
            "code": "too_large",
            "message": format!("This file is over the {} MB upload limit.", max.div_ceil(1024 * 1024)),
        })),
    )
        .into_response()
}

fn bad_body() -> Response {
    error_response(Error::Invalid("The upload was interrupted. Try again."))
}

#[derive(Deserialize)]
pub struct UploadQuery {
    filename: String,
}

pub async fn upload(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id)): Path<(String, String)>,
    Query(q): Query<UploadQuery>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let id = match page_id(&id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    // Refuse a viewer, a missing page and a bad name before a byte of the file is read.
    let (u, k, name) = (user.clone(), key.clone(), q.filename.clone());
    let filename = match st
        .db
        .read(move |tx| attachments::prepare_upload(tx, &u, &k, id, &name))
        .await
    {
        Ok(n) => n,
        Err(e) => return error_response(e),
    };
    let max = st.max_upload_bytes;
    let declared = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    if declared.is_some_and(|n| n > max) {
        return too_large(max);
    }

    let blobs = st.blobs.clone();
    let Ok(Ok(mut writer)) = tokio::task::spawn_blocking(move || blobs.begin()).await else {
        return error_response(Error::Storage("cannot start the upload".into()));
    };
    let mut body = body;
    while let Some(frame) = body.frame().await {
        let Ok(frame) = frame else {
            return bad_body();
        };
        let Ok(chunk) = frame.into_data() else {
            continue;
        };
        if writer.size() + chunk.len() as u64 > max {
            return too_large(max); // dropping the writer deletes the temp file
        }
        match tokio::task::spawn_blocking(move || writer.write(&chunk).map(|()| writer)).await {
            Ok(Ok(w)) => writer = w,
            _ => return error_response(Error::Storage("cannot write the upload".into())),
        }
    }
    let Ok(Ok((sha, size))) = tokio::task::spawn_blocking(move || writer.finish()).await else {
        return error_response(Error::Storage("cannot store the upload".into()));
    };
    if size == 0 {
        return error_response(Error::Invalid("The file is empty."));
    }
    match st
        .db
        .write(move |tx| {
            attachments::attach(tx, &user, &key, id, &filename, &sha, size, &client, now())
        })
        .await
    {
        Ok(a) => (StatusCode::CREATED, Json(attachment_json(&a))).into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    trashed: bool,
}

pub async fn list(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((key, id)): Path<(String, String)>,
    Query(q): Query<ListQuery>,
) -> Response {
    let id = match page_id(&id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    match st
        .db
        .read(move |tx| attachments::list_attachments(tx, &user, &key, id, q.trashed))
        .await
    {
        Ok(list) => {
            Json(json!({ "attachments": list.iter().map(attachment_json).collect::<Vec<_>>() }))
                .into_response()
        }
        Err(e) => error_response(e),
    }
}

pub async fn delete(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id, aid)): Path<(String, String, String)>,
) -> Response {
    let (id, Ok(aid)) = (
        match page_id(&id) {
            Ok(id) => id,
            Err(r) => return r,
        },
        aid.parse::<i64>(),
    ) else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .write(move |tx| attachments::delete_attachment(tx, &user, &key, id, aid, &client, now()))
        .await
    {
        Ok(a) => Json(json!({ "ok": true, "id": a.id, "filename": a.filename })).into_response(),
        Err(e) => error_response(e),
    }
}

pub async fn restore(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path((key, id, aid)): Path<(String, String, String)>,
) -> Response {
    let (id, Ok(aid)) = (
        match page_id(&id) {
            Ok(id) => id,
            Err(r) => return r,
        },
        aid.parse::<i64>(),
    ) else {
        return error_response(Error::NotFound);
    };
    match st
        .db
        .write(move |tx| attachments::restore_attachment(tx, &user, &key, id, aid, &client, now()))
        .await
    {
        Ok(a) => Json(attachment_json(&a)).into_response(),
        Err(e) => error_response(e),
    }
}

/// `Content-Disposition` with an ASCII fallback name and the real one as `filename*`.
fn disposition(inline: bool, filename: &str) -> String {
    let fallback: String = filename
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() && !matches!(c, '"' | '\\') || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut encoded = String::new();
    for b in filename.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            encoded.push(b as char);
        } else {
            encoded.push_str(&format!("%{b:02X}"));
        }
    }
    let kind = if inline { "inline" } else { "attachment" };
    format!("{kind}; filename=\"{fallback}\"; filename*=UTF-8''{encoded}")
}

/// `GET /files/<sha256>/<filename>`. The name in the URL is only for people; the hash finds the
/// row. Anything the caller may not see, and any bad hash, is the same plain 404.
pub async fn serve(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Path((sha, _name)): Path<(String, String)>,
) -> Response {
    let sha2 = sha.clone();
    let a = match st
        .db
        .read(move |tx| attachments::visible_file(tx, &user, &sha2))
        .await
    {
        Ok(a) => a,
        Err(e) => return error_response(e),
    };
    let blobs = st.blobs.clone();
    let opened = tokio::task::spawn_blocking(move || blobs.open(&sha)).await;
    let Ok(Ok(Some((mut file, len)))) = opened else {
        return error_response(Error::NotFound);
    };

    let (mut tx, channel) = Channel::<Bytes, std::io::Error>::new(4);
    tokio::spawn(async move {
        loop {
            let step = tokio::task::spawn_blocking(move || {
                let mut buf = vec![0u8; CHUNK];
                let n = file.read(&mut buf)?;
                buf.truncate(n);
                Ok::<_, std::io::Error>((file, buf))
            })
            .await;
            match step {
                Ok(Ok((_, buf))) if buf.is_empty() => break,
                Ok(Ok((f, buf))) => {
                    file = f;
                    if tx.send_data(Bytes::from(buf)).await.is_err() {
                        break; // the client went away
                    }
                }
                Ok(Err(e)) => return tx.abort(e),
                Err(_) => break,
            }
        }
    });

    let mut res = Response::new(Body::new(channel));
    let h = res.headers_mut();
    h.insert(header::CONTENT_LENGTH, HeaderValue::from(len));
    if let Ok(v) = HeaderValue::from_str(&a.mime) {
        h.insert(header::CONTENT_TYPE, v);
    }
    if let Ok(v) = HeaderValue::from_str(&disposition(is_inline(&a.mime), &a.filename)) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=31536000, immutable"),
    );
    res
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use std::path::PathBuf;
    use tower::ServiceExt;

    use crate::api::{ApiConfig, FilesConfig, router_with_files};
    use crate::domain::spaces::Role;
    use crate::store::NewSpace;
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";
    const HELLO_SHA: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    struct Site {
        app: axum::Router,
        db: Db,
        dir: PathBuf,
    }

    impl Drop for Site {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// Space `eng` with page 1; ed edits, vw views, ad is space admin, nobody has no role. Uploads over `max` bytes fail.
    async fn site(name: &str, max: u64) -> Site {
        let dir = std::env::temp_dir().join(format!("trib-api-att-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            for n in ["ed", "vw", "nobody", "ad"] {
                crate::domain::auth::create_user(tx, n, n, PW, false, 1)?;
            }
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Eng".into(),
                created_at: 1,
            })?;
            for (n, r) in [
                ("ed", Role::Editor),
                ("vw", Role::Viewer),
                ("ad", Role::Admin),
            ] {
                let id = tx.user_by_name(n)?.unwrap().id;
                tx.set_user_role(eng, id, r)?;
            }
            let ed = tx.user_by_name("ed")?.unwrap().id;
            tx.save_page(&crate::store::PageWrite {
                id: None,
                space_id: eng,
                parent_id: None,
                position: 0,
                slug: "home".into(),
                title: "Home".into(),
                body: "hi".into(),
                base_version: None,
                actor_id: ed,
                via: None,
                summary: String::new(),
                now: 1,
            })?;
            Ok(())
        })
        .await
        .unwrap();
        let app = router_with_files(
            db.clone(),
            ApiConfig {
                base_url: "https://wiki.example.com".into(),
                trust_proxy: false,
            },
            FilesConfig {
                dir: dir.join("files"),
                max_upload_bytes: max,
            },
        )
        .unwrap();
        Site { app, db, dir }
    }

    async fn login(app: &axum::Router, user: &str) -> String {
        let req = Request::post("/api/login")
            .header(header::HOST, "wiki.example.com")
            .header(header::CONTENT_TYPE, "application/json")
            .header("sec-fetch-site", "same-origin")
            .body(Body::from(
                json!({ "username": user, "password": PW }).to_string(),
            ))
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let c = res
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap();
        c.split(';').next().unwrap().to_string()
    }

    async fn send(
        app: &axum::Router,
        method: &str,
        uri: &str,
        auth: (&str, &str),
        body: Vec<u8>,
        len: bool,
    ) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
        let mut req = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::HOST, "wiki.example.com")
            .header("sec-fetch-site", "same-origin")
            .header(auth.0, auth.1);
        if len {
            req = req.header(header::CONTENT_LENGTH, body.len());
        }
        let res = app
            .clone()
            .oneshot(req.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        let (status, headers) = (res.status(), res.headers().clone());
        let bytes = res.into_body().collect().await.unwrap().to_bytes().to_vec();
        (status, headers, bytes)
    }

    fn json_of(b: &[u8]) -> Value {
        serde_json::from_slice(b).unwrap()
    }

    const UP: &str = "/api/spaces/eng/pages/1/attachments";

    fn blob_files(site: &Site) -> Vec<PathBuf> {
        fn walk(p: &std::path::Path, out: &mut Vec<PathBuf>) {
            let Ok(rd) = std::fs::read_dir(p) else { return };
            for e in rd.flatten() {
                let path = e.path();
                if path.is_dir() {
                    walk(&path, out);
                } else {
                    out.push(path);
                }
            }
        }
        let mut out = Vec::new();
        walk(&site.dir.join("files"), &mut out);
        out
    }

    #[tokio::test]
    async fn upload_stores_once_by_hash_and_lists_newest_first() {
        let s = site("upload", 1024).await;
        let ed = ("cookie", login(&s.app, "ed").await);
        let ed = (ed.0, ed.1.as_str());

        let (st, _, body) = send(
            &s.app,
            "POST",
            &format!("{UP}?filename=..%2Fmy%20note.txt"),
            ed,
            b"hello".to_vec(),
            true,
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        let a = json_of(&body);
        assert_eq!(a["filename"], "my note.txt");
        assert_eq!(a["mime"], "text/plain");
        assert_eq!(a["size"], 5);
        assert_eq!(a["url"], format!("/files/{HELLO_SHA}/my%20note.txt"));
        assert_eq!(a["uploaded_by"]["username"], "ed");
        assert_eq!(a["via"], Value::Null);
        assert!(a["id"].as_i64().unwrap() > 0 && a["created_at"].is_i64());

        // the same bytes again: a second row, still one file on disk
        let (st, _, _) = send(
            &s.app,
            "POST",
            &format!("{UP}?filename=copy.txt"),
            ed,
            b"hello".to_vec(),
            false,
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        let files = blob_files(&s);
        assert_eq!(files.len(), 1, "{files:?}");
        assert!(files[0].ends_with(format!("2c/f2/{HELLO_SHA}")));

        let (st, _, body) = send(&s.app, "GET", UP, ed, vec![], false).await;
        assert_eq!(st, StatusCode::OK);
        let names: Vec<_> = json_of(&body)["attachments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["filename"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(names, ["copy.txt", "my note.txt"]);

        // the page JSON carries the same list
        let (_, _, body) = send(&s.app, "GET", "/api/spaces/eng/pages/1", ed, vec![], false).await;
        assert_eq!(
            json_of(&body)["page"]["attachments"]
                .as_array()
                .unwrap()
                .len(),
            2
        );

        // an empty body and a missing page
        let (st, _, _) = send(
            &s.app,
            "POST",
            &format!("{UP}?filename=e.txt"),
            ed,
            vec![],
            true,
        )
        .await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
        let (st, _, _) = send(
            &s.app,
            "POST",
            "/api/spaces/eng/pages/99/attachments?filename=e.txt",
            ed,
            b"x".to_vec(),
            true,
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn an_api_key_upload_records_the_key_name_as_via() {
        let s = site("via", 1024).await;
        let secret =
            s.db.write(|tx| {
                let ed = tx.user_by_name("ed")?.unwrap();
                Ok(crate::domain::tokens::create_token(
                    tx,
                    &ed,
                    "claude-bot",
                    &Default::default(),
                    2,
                )?
                .1)
            })
            .await
            .unwrap();
        let bearer = format!("Bearer {secret}");
        let (st, _, body) = send(
            &s.app,
            "POST",
            &format!("{UP}?filename=a.png"),
            ("authorization", &bearer),
            b"png".to_vec(),
            true,
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        assert_eq!(json_of(&body)["via"], "claude-bot");
    }

    #[tokio::test]
    async fn api_key_upload_without_cookie_or_origin_succeeds_like_curl() {
        let s = site("curl-via", 1024).await;
        let secret =
            s.db.write(|tx| {
                let ed = tx.user_by_name("ed")?.unwrap();
                Ok(
                    crate::domain::tokens::create_token(
                        tx,
                        &ed,
                        "cli-key",
                        &Default::default(),
                        2,
                    )?
                    .1,
                )
            })
            .await
            .unwrap();
        let req = Request::post(format!("{UP}?filename=x.txt"))
            .header(header::HOST, "wiki.example.com")
            .header(header::AUTHORIZATION, format!("Bearer {secret}"))
            .body(Body::from(b"raw bytes".to_vec()))
            .unwrap();
        let res = s.app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let body = json_of(&bytes);
        let id = body["id"].as_i64().unwrap();
        assert_eq!(body["via"], "cli-key");
        let row =
            s.db.read(move |tx| tx.attachment(crate::domain::PageId(1), id))
                .await
                .unwrap()
                .unwrap();
        assert_eq!(row.uploaded_via.as_deref(), Some("cli-key"));
    }

    #[tokio::test]
    async fn too_big_uploads_get_413_and_leave_nothing_behind() {
        let s = site("big", 10).await;
        let ed = login(&s.app, "ed").await;
        let ed = ("cookie", ed.as_str());
        // declared too large, and too large only once streamed (no Content-Length)
        for len in [true, false] {
            let (st, _, body) = send(
                &s.app,
                "POST",
                &format!("{UP}?filename=big.bin"),
                ed,
                vec![7; 11],
                len,
            )
            .await;
            assert_eq!(st, StatusCode::PAYLOAD_TOO_LARGE, "len header: {len}");
            let j = json_of(&body);
            assert_eq!(j["code"], "too_large");
            assert!(j["message"].as_str().unwrap().contains("1 MB upload limit"));
        }
        assert!(blob_files(&s).is_empty());
        let (_, _, body) = send(&s.app, "GET", UP, ed, vec![], false).await;
        assert!(json_of(&body)["attachments"].as_array().unwrap().is_empty());
        // exactly at the limit is fine
        let (st, _, _) = send(
            &s.app,
            "POST",
            &format!("{UP}?filename=ok.bin"),
            ed,
            vec![7; 10],
            true,
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
    }

    #[tokio::test]
    async fn roles_decide_upload_list_delete_and_restore() {
        let s = site("roles", 1024).await;
        let ad = login(&s.app, "ad").await;
        let ad = ("cookie", ad.as_str());
        let ed = login(&s.app, "ed").await;
        let vw = login(&s.app, "vw").await;
        let no = login(&s.app, "nobody").await;
        let (ed, vw, no) = (
            ("cookie", ed.as_str()),
            ("cookie", vw.as_str()),
            ("cookie", no.as_str()),
        );
        let q = format!("{UP}?filename=a.txt");

        assert_eq!(
            send(&s.app, "POST", &q, vw, b"x".to_vec(), true).await.0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            send(&s.app, "POST", &q, no, b"x".to_vec(), true).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            send(&s.app, "GET", UP, no, vec![], false).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            send(&s.app, "GET", UP, vw, vec![], false).await.0,
            StatusCode::OK
        );
        assert!(blob_files(&s).is_empty(), "a refused upload stores nothing");

        let (_, _, body) = send(&s.app, "POST", &q, ed, b"x".to_vec(), true).await;
        let id = json_of(&body)["id"].as_i64().unwrap();
        let one = format!("{UP}/{id}");

        assert_eq!(
            send(&s.app, "DELETE", &one, vw, vec![], false).await.0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            send(&s.app, "DELETE", &one, no, vec![], false).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            send(&s.app, "DELETE", &format!("{UP}/999"), ed, vec![], false)
                .await
                .0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            send(&s.app, "DELETE", &one, ed, vec![], false).await.0,
            StatusCode::OK
        );
        assert_eq!(
            send(&s.app, "DELETE", &one, ed, vec![], false).await.0,
            StatusCode::NOT_FOUND
        );

        // gone from the list, in the admins' trash list, the file stays on disk
        let (_, _, body) = send(&s.app, "GET", UP, vw, vec![], false).await;
        assert!(json_of(&body)["attachments"].as_array().unwrap().is_empty());
        let trash = format!("{UP}?trashed=true");
        assert_eq!(
            send(&s.app, "GET", &trash, vw, vec![], false).await.0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            send(&s.app, "GET", &trash, ed, vec![], false).await.0,
            StatusCode::FORBIDDEN
        );
        let (_, _, body) = send(&s.app, "GET", &trash, ad, vec![], false).await;
        let t = json_of(&body);
        assert_eq!(t["attachments"][0]["id"], id);
        assert!(t["attachments"][0]["deleted_at"].is_i64());
        assert_eq!(blob_files(&s).len(), 1);

        // restore: space admins only, like page trash
        let restore = format!("{one}/restore");
        for who in [vw, ed] {
            assert_eq!(
                send(&s.app, "POST", &restore, who, vec![], false).await.0,
                StatusCode::FORBIDDEN
            );
        }
        assert_eq!(
            send(&s.app, "POST", &restore, ad, vec![], false).await.0,
            StatusCode::OK
        );
        assert_eq!(
            send(&s.app, "POST", &restore, ad, vec![], false).await.0,
            StatusCode::NOT_FOUND
        );
        let (_, _, body) = send(&s.app, "GET", UP, vw, vec![], false).await;
        assert_eq!(json_of(&body)["attachments"][0]["id"], id);
    }

    #[tokio::test]
    async fn files_are_served_only_to_people_who_can_see_a_live_attachment() {
        let s = site("serve", 1024).await;
        let ed = login(&s.app, "ed").await;
        let vw = login(&s.app, "vw").await;
        let no = login(&s.app, "nobody").await;
        let (ed, vw, no) = (
            ("cookie", ed.as_str()),
            ("cookie", vw.as_str()),
            ("cookie", no.as_str()),
        );
        let (_, _, body) = send(
            &s.app,
            "POST",
            &format!("{UP}?filename=my%20note.txt"),
            ed,
            b"hello".to_vec(),
            true,
        )
        .await;
        let a = json_of(&body);
        let url = a["url"].as_str().unwrap().to_string();
        let id = a["id"].as_i64().unwrap();

        let (st, h, bytes) = send(&s.app, "GET", &url, vw, vec![], false).await;
        assert_eq!((st, bytes.as_slice()), (StatusCode::OK, &b"hello"[..]));
        assert_eq!(h[header::CONTENT_LENGTH], "5");
        // the name in the URL is only for people
        assert_eq!(
            send(
                &s.app,
                "GET",
                &format!("/files/{HELLO_SHA}/other.bin"),
                vw,
                vec![],
                false
            )
            .await
            .0,
            StatusCode::OK
        );

        // no role, no login, and the same 404 for a hash that does not exist
        assert_eq!(
            send(&s.app, "GET", &url, no, vec![], false).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            send(&s.app, "GET", &url, ("x-none", ""), vec![], false)
                .await
                .0,
            StatusCode::UNAUTHORIZED
        );
        let missing = format!("/files/{}/x.txt", "0".repeat(64));
        let (st, _, miss_body) = send(&s.app, "GET", &missing, vw, vec![], false).await;
        let (_, _, no_role_body) = send(&s.app, "GET", &url, no, vec![], false).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
        assert_eq!(miss_body, no_role_body);

        // malformed hashes and traversal never reach the disk
        for bad in [
            "/files/abc/x.txt".to_string(),
            format!("/files/{}/x.txt", HELLO_SHA.to_uppercase()),
            "/files/%2e%2e%2f%2e%2e%2fetc/passwd".to_string(),
            "/files/..%5c..%5cWindows/x".to_string(),
            format!("/files/{}/x", &HELLO_SHA[..63]),
        ] {
            assert_eq!(
                send(&s.app, "GET", &bad, ed, vec![], false).await.0,
                StatusCode::NOT_FOUND,
                "{bad}"
            );
        }

        // deleted attachment: 404; restored: 200; trashed page: 404
        send(&s.app, "DELETE", &format!("{UP}/{id}"), ed, vec![], false).await;
        assert_eq!(
            send(&s.app, "GET", &url, vw, vec![], false).await.0,
            StatusCode::NOT_FOUND
        );
        send(
            &s.app,
            "POST",
            &format!("{UP}/{id}/restore"),
            ("cookie", login(&s.app, "ad").await.as_str()),
            vec![],
            false,
        )
        .await;
        assert_eq!(
            send(&s.app, "GET", &url, vw, vec![], false).await.0,
            StatusCode::OK
        );
        send(
            &s.app,
            "DELETE",
            "/api/spaces/eng/pages/1",
            ed,
            vec![],
            false,
        )
        .await;
        assert_eq!(
            send(&s.app, "GET", &url, vw, vec![], false).await.0,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn headers_depend_on_the_file_type() {
        let s = site("headers", 1024).await;
        let ed = login(&s.app, "ed").await;
        let ed = ("cookie", ed.as_str());
        // (filename, bytes, content type, disposition starts with)
        let cases = [
            ("pic.png", "png", "image/png", "inline"),
            ("doc.pdf", "pdf", "application/pdf", "inline"),
            (
                "logo.svg",
                "<svg onload=alert(1)/>",
                "image/svg+xml",
                "attachment",
            ),
            ("data.zip", "zip", "application/zip", "attachment"),
            (
                "page.html",
                "<script>1</script>",
                "application/octet-stream",
                "attachment",
            ),
        ];
        for (name, bytes, ct, disp) in cases {
            let (_, _, body) = send(
                &s.app,
                "POST",
                &format!("{UP}?filename={name}"),
                ed,
                bytes.as_bytes().to_vec(),
                true,
            )
            .await;
            let url = json_of(&body)["url"].as_str().unwrap().to_string();
            let (st, h, got) = send(&s.app, "GET", &url, ed, vec![], false).await;
            assert_eq!(st, StatusCode::OK, "{name}");
            assert_eq!(got, bytes.as_bytes(), "{name}");
            assert_eq!(h[header::CONTENT_TYPE], ct, "{name}");
            let d = h[header::CONTENT_DISPOSITION].to_str().unwrap();
            assert!(d.starts_with(disp), "{name}: {d}");
            assert!(d.contains(&format!("filename=\"{name}\"")), "{d}");
            assert_eq!(h[header::X_CONTENT_TYPE_OPTIONS], "nosniff", "{name}");
            assert_eq!(
                h[header::CACHE_CONTROL],
                "private, max-age=31536000, immutable",
                "{name}"
            );
        }
        // a non-ASCII name keeps an ASCII fallback and the real name as filename*
        let (_, _, body) = send(
            &s.app,
            "POST",
            &format!("{UP}?filename=r%C3%A9sum%C3%A9.zip"),
            ed,
            b"z2".to_vec(),
            true,
        )
        .await;
        let url = json_of(&body)["url"].as_str().unwrap().to_string();
        let (_, h, _) = send(&s.app, "GET", &url, ed, vec![], false).await;
        assert_eq!(
            h[header::CONTENT_DISPOSITION],
            "attachment; filename=\"r_sum_.zip\"; filename*=UTF-8''r%C3%A9sum%C3%A9.zip"
        );
    }
}
