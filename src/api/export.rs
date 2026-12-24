//! `GET /api/spaces/{key}/export.zip`. Thin: `domain::export` decides who may and lists the
//! files, this streams the zip (one 64 KB chunk at a time, attachments read from disk as they go).

use std::io::{self, Write};

use axum::body::{Body, Bytes};
use axum::extract::{Path, State};
use axum::http::{HeaderValue, header};
use axum::response::Response;
use http_body_util::channel::{Channel, Sender};
use tokio::runtime::Handle;

use super::auth::{AuthUser, ClientIp};
use super::{AppState, error_response, now};
use crate::domain::export;
use crate::domain::tickets::sprints::date_from_days;
use crate::domain::users::Actor;

const CHUNK: usize = 64 * 1024;

/// A blocking `Write` that hands each full chunk to the response body.
struct BodyWriter {
    tx: Sender<Bytes, io::Error>,
    rt: Handle,
    buf: Vec<u8>,
}

impl BodyWriter {
    fn send(&mut self) -> io::Result<()> {
        let chunk = Bytes::from(std::mem::take(&mut self.buf));
        // The client went away: stop writing the zip.
        self.rt
            .block_on(self.tx.send_data(chunk))
            .map_err(|_| io::ErrorKind::BrokenPipe.into())
    }
}

impl Write for BodyWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.buf.extend_from_slice(data);
        if self.buf.len() >= CHUNK {
            self.send()?;
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.buf.is_empty() {
            Ok(())
        } else {
            self.send()
        }
    }
}

pub async fn space_zip(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path(key): Path<String>,
) -> Response {
    let at = now();
    let key2 = key.clone();
    let planned = st
        .db
        .write(move |tx| export::export_space(tx, Actor::User(&user), &key2, &client, at))
        .await;
    let plan = match planned {
        Ok(p) => p,
        Err(e) => return error_response(e),
    };

    let (tx, channel) = Channel::<Bytes, io::Error>::new(4);
    let (blobs, rt) = (st.blobs.clone(), Handle::current());
    tokio::task::spawn_blocking(move || {
        let sink = BodyWriter {
            tx,
            rt,
            buf: Vec::with_capacity(CHUNK),
        };
        let done = crate::export::write_zip(sink, &plan, &blobs, at).and_then(|(mut w, _)| {
            w.flush()?;
            Ok(w)
        });
        // A failure half way cannot become a status code any more. The zip then ends without
        // its end record, which every unzip tool reports as a broken archive.
        if let Err(e) = done
            && e.kind() != io::ErrorKind::BrokenPipe
        {
            eprintln!("export of space {} failed: {e}", plan.key);
        }
    });

    let day = date_from_days(at.div_euclid(86_400)).replace('-', "");
    let mut res = Response::new(Body::new(channel));
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/zip"),
    );
    if let Ok(v) =
        HeaderValue::from_str(&format!("attachment; filename=\"{key}-export-{day}.zip\""))
    {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    res
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use http_body_util::BodyExt;
    use serde_json::json;
    use tower::ServiceExt;

    use crate::api::{ApiConfig, FilesConfig, router_with_files};
    use crate::domain::spaces::Role;
    use crate::export::zip::reader::read_back;
    use crate::store::blobs::FsBlobs;
    use crate::store::sqlite::Db;
    use crate::store::{NewAttachment, NewSpace, PageWrite};

    const PW: &str = "correct horse battery";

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

    #[tokio::test]
    async fn export_zip_streams_pages_and_attachments_to_space_admins_only() {
        let dir = std::env::temp_dir().join(format!("trib-api-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let blobs = FsBlobs::new(dir.join("files"));
        let mut w = blobs.begin().unwrap();
        w.write(b"hello").unwrap();
        let (sha, size) = w.finish().unwrap();

        let db = Db::open_in_memory().unwrap();
        let attach_sha = sha.clone();
        db.write(move |tx| {
            for n in ["ed", "ad", "nobody"] {
                crate::domain::auth::create_user(tx, n, n, PW, false, 1)?;
            }
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Eng".into(),
                created_at: 1,
            })?;
            for (n, r) in [("ed", Role::Editor), ("ad", Role::Admin)] {
                let id = tx.user_by_name(n)?.unwrap().id;
                tx.set_user_role(eng, id, r)?;
            }
            let ed = tx.user_by_name("ed")?.unwrap().id;
            let saved = tx.save_page(&PageWrite {
                id: None,
                space_id: eng,
                parent_id: None,
                position: 0,
                slug: "home".into(),
                title: "Home".into(),
                body: format!("[note](/files/{attach_sha}/hello.txt)"),
                base_version: None,
                actor_id: ed,
                via: None,
                summary: String::new(),
                now: 1,
            })?;
            tx.add_attachment(&NewAttachment {
                page_id: saved.id,
                sha256: attach_sha,
                filename: "hello.txt".into(),
                mime: "text/plain".into(),
                size: size as i64,
                uploaded_by: ed,
                uploaded_via: None,
                created_at: 1,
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
                max_upload_bytes: 1024,
            },
        )
        .unwrap();

        let get = |cookie: Option<String>| {
            let mut req = Request::get("/api/spaces/eng/export.zip")
                .header(header::HOST, "wiki.example.com")
                .header("sec-fetch-site", "same-origin");
            if let Some(c) = cookie {
                req = req.header("cookie", c);
            }
            app.clone().oneshot(req.body(Body::empty()).unwrap())
        };
        assert_eq!(get(None).await.unwrap().status(), StatusCode::UNAUTHORIZED);
        for (who, want) in [
            ("ed", StatusCode::FORBIDDEN),
            ("nobody", StatusCode::NOT_FOUND),
        ] {
            let res = get(Some(login(&app, who).await)).await.unwrap();
            assert_eq!(res.status(), want, "{who}");
        }

        let res = get(Some(login(&app, "ad").await)).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(res.headers()[header::CONTENT_TYPE], "application/zip");
        let disposition = res.headers()[header::CONTENT_DISPOSITION]
            .to_str()
            .unwrap()
            .to_string();
        assert!(
            disposition.starts_with("attachment; filename=\"eng-export-")
                && disposition.ends_with(".zip\""),
            "{disposition}"
        );
        let zip = res.into_body().collect().await.unwrap().to_bytes();
        let files = read_back(&zip);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Home.md", "attachments/hello.txt"]);
        let home = String::from_utf8(files[0].1.clone()).unwrap();
        assert!(home.ends_with("[note](attachments/hello.txt)"), "{home}");
        assert_eq!(files[1].1, b"hello");

        let logged = db
            .read(|tx| {
                Ok(tx
                    .audit_events(5)?
                    .into_iter()
                    .filter(|e| e.event.action == "space.exported")
                    .count())
            })
            .await
            .unwrap();
        assert_eq!(logged, 1, "refused requests are not logged");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
