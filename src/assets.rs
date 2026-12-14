use axum::http::{Uri, header};
use axum::response::{IntoResponse, Response};

#[derive(rust_embed::Embed)]
#[folder = "web/dist/"]
struct Assets;

pub async fn serve(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let (file, mime) = match Assets::get(path) {
        Some(f) => {
            let mime = f.metadata.mimetype();
            let ct = if mime == "text/html" {
                "text/html; charset=utf-8".to_string()
            } else {
                mime.to_string()
            };
            (f, ct)
        }
        None => {
            let f = Assets::get("index.html").expect("web/dist/index.html embedded");
            (f, "text/html; charset=utf-8".to_string())
        }
    };
    ([(header::CONTENT_TYPE, mime)], file.data).into_response()
}
