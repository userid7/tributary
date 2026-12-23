use std::borrow::Cow;

use axum::body::Body;
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};

#[derive(rust_embed::Embed)]
#[folder = "web/dist/"]
struct Assets;

/// One embedded file: its bytes and mime type.
struct Found {
    data: Cow<'static, [u8]>,
    mime: String,
}

fn embedded(path: &str) -> Option<Found> {
    let f = Assets::get(path)?;
    Some(Found {
        mime: f.metadata.mimetype().to_string(),
        data: f.data,
    })
}

pub async fn serve(uri: Uri, headers: HeaderMap) -> Response {
    let accept = headers
        .get(header::ACCEPT_ENCODING)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    respond(uri.path(), accept, embedded)
}

/// `Accept-Encoding` allows gzip: listed, and not `gzip;q=0`.
fn accepts_gzip(accept: &str) -> bool {
    accept.split(',').any(|item| {
        let mut parts = item.split(';');
        parts
            .next()
            .is_some_and(|n| n.trim().eq_ignore_ascii_case("gzip"))
            && !parts.any(|p| {
                p.trim()
                    .strip_prefix("q=")
                    .is_some_and(|q| q.trim().parse::<f32>() == Ok(0.0))
            })
    })
}

/// A request to an embedded file, or the SPA index for a route the browser owns.
/// `get` is the lookup, so tests need no embedded folder.
fn respond(uri_path: &str, accept: &str, get: impl Fn(&str) -> Option<Found>) -> Response {
    let path = uri_path.trim_start_matches('/');
    let hashed = path.starts_with("assets/");
    let (path, file) = match get(path) {
        Some(f) => (path, f),
        // A stale chunk name must be a 404, not HTML the browser then fails to parse as a script.
        None if hashed => return StatusCode::NOT_FOUND.into_response(),
        None => (
            "index.html",
            get("index.html").expect("web/dist/index.html embedded"),
        ),
    };
    let cache = if hashed {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let content_type = if file.mime == "text/html" {
        "text/html; charset=utf-8".to_string()
    } else {
        file.mime
    };
    let mut res = Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, cache);
    let body = match get(&format!("{path}.gz")) {
        Some(gz) => {
            res = res.header(header::VARY, "Accept-Encoding");
            if accepts_gzip(accept) {
                res = res.header(header::CONTENT_ENCODING, "gzip");
                gz.data
            } else {
                file.data
            }
        }
        None => file.data,
    };
    res.body(Body::from(body.into_owned()))
        .expect("static headers are valid")
}

#[cfg(test)]
mod tests {
    use http_body_util::BodyExt;

    use super::*;

    fn fixture(path: &str) -> Option<Found> {
        let (data, mime): (&'static [u8], &str) = match path {
            "index.html" => (b"<html>", "text/html"),
            "assets/app-abc.js" => (b"plain js", "text/javascript"),
            "assets/app-abc.js.gz" => (b"gz js", "application/gzip"),
            "assets/tiny-def.js" => (b"tiny", "text/javascript"),
            _ => return None,
        };
        Some(Found {
            data: Cow::Borrowed(data),
            mime: mime.into(),
        })
    }

    async fn body(res: Response) -> Vec<u8> {
        res.into_body().collect().await.unwrap().to_bytes().to_vec()
    }

    fn h(res: &Response, name: header::HeaderName) -> Option<&str> {
        res.headers().get(name).and_then(|v| v.to_str().ok())
    }

    #[tokio::test]
    async fn hashed_asset_is_immutable_and_gzip_only_when_accepted() {
        let res = respond("/assets/app-abc.js", "gzip, br", fixture);
        assert_eq!(h(&res, header::CONTENT_ENCODING), Some("gzip"));
        assert_eq!(h(&res, header::VARY), Some("Accept-Encoding"));
        assert_eq!(h(&res, header::CONTENT_TYPE), Some("text/javascript"));
        assert_eq!(
            h(&res, header::CACHE_CONTROL),
            Some("public, max-age=31536000, immutable")
        );
        assert_eq!(body(res).await, b"gz js");

        for accept in ["", "br", "gzip;q=0", "identity"] {
            let res = respond("/assets/app-abc.js", accept, fixture);
            assert_eq!(h(&res, header::CONTENT_ENCODING), None, "{accept}");
            assert_eq!(h(&res, header::VARY), Some("Accept-Encoding"));
            assert_eq!(body(res).await, b"plain js");
        }
    }

    #[tokio::test]
    async fn file_without_a_gz_is_plain_and_has_no_vary() {
        let res = respond("/assets/tiny-def.js", "gzip", fixture);
        assert_eq!(h(&res, header::CONTENT_ENCODING), None);
        assert_eq!(h(&res, header::VARY), None);
        assert_eq!(body(res).await, b"tiny");
    }

    #[tokio::test]
    async fn missing_asset_is_404_but_an_app_route_gets_the_index() {
        let res = respond("/assets/Old-chunk-abc123.js", "gzip", fixture);
        assert_eq!(res.status(), StatusCode::NOT_FOUND);

        for route in ["/", "/s/eng/pages/3"] {
            let res = respond(route, "gzip", fixture);
            assert_eq!(res.status(), StatusCode::OK);
            assert_eq!(
                h(&res, header::CONTENT_TYPE),
                Some("text/html; charset=utf-8")
            );
            assert_eq!(h(&res, header::CACHE_CONTROL), Some("no-cache"));
            assert_eq!(body(res).await, b"<html>");
        }
    }

    #[test]
    fn accepts_gzip_reads_the_header_list() {
        assert!(accepts_gzip("gzip"));
        assert!(accepts_gzip("deflate, GZip;q=0.8, br"));
        assert!(!accepts_gzip("gzip;q=0"));
        assert!(!accepts_gzip("br, deflate"));
        assert!(!accepts_gzip(""));
    }
}
