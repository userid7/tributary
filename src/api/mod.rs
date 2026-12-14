use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;

use crate::assets;
use crate::domain::Error;
use crate::store::sqlite::Db;

pub fn error_response(err: Error) -> Response {
    match err {
        Error::NotFound | Error::Forbidden => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": "not_found", "message": "not found" })),
        )
            .into_response(),
        Error::Conflict { current } => (
            StatusCode::CONFLICT,
            Json(json!({ "code": "conflict", "message": "conflict", "current": current })),
        )
            .into_response(),
        Error::Invalid(message) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "code": "invalid", "message": message })),
        )
            .into_response(),
        Error::Storage(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "storage", "message": "internal server error" })),
        )
            .into_response(),
    }
}

async fn health() -> impl IntoResponse {
    Json(json!({ "ok": true }))
}

async fn api_not_found() -> Response {
    error_response(Error::NotFound)
}

#[allow(dead_code)]
pub fn router(db: Db) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .fallback(api_not_found)
        .with_state(db);

    Router::new().nest("/api", api).fallback(assets::serve)
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use http_body_util::BodyExt;
    use serde_json::Value;
    use tower::ServiceExt;

    use super::*;

    async fn json_body(res: Response) -> Value {
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn health_returns_200_ok() {
        let db = Db::open_in_memory().unwrap();
        let app = router(db);

        let res = app
            .oneshot(Request::get("/api/health").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(json_body(res).await, serde_json::json!({ "ok": true }));
    }

    #[tokio::test]
    async fn unknown_api_path_returns_404_json_error() {
        let db = Db::open_in_memory().unwrap();
        let app = router(db);

        for path in ["/api/does-not-exist", "/api"] {
            let res = app
                .clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();

            assert_eq!(res.status(), StatusCode::NOT_FOUND, "path: {path}");
            let body = json_body(res).await;
            assert_eq!(body["code"], "not_found", "path: {path}");
            assert!(body["message"].is_string(), "path: {path}");
        }
    }

    #[tokio::test]
    async fn client_route_returns_index_html_fallback() {
        let db = Db::open_in_memory().unwrap();
        let app = router(db);
        let expected = include_str!("../../web/dist/index.html");

        for path in ["/some/client/route", "/", "/index.html"] {
            let res = app
                .clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();

            assert_eq!(res.status(), StatusCode::OK, "path: {path}");
            let ct = res
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            assert!(ct.starts_with("text/html"), "unexpected content-type: {ct}");
            let body = res.into_body().collect().await.unwrap().to_bytes();
            assert_eq!(std::str::from_utf8(&body).unwrap(), expected);
        }
    }

    #[tokio::test]
    async fn error_response_maps_every_variant() {
        let res = error_response(Error::NotFound);
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        let body = json_body(res).await;
        assert_eq!(body["code"], "not_found");
        assert!(body["message"].is_string());

        let res = error_response(Error::Forbidden);
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        let body = json_body(res).await;
        assert_eq!(body["code"], "not_found");
        assert!(body["message"].is_string());

        let res = error_response(Error::Conflict { current: 7 });
        assert_eq!(res.status(), StatusCode::CONFLICT);
        let body = json_body(res).await;
        assert_eq!(body["code"], "conflict");
        assert_eq!(body["current"], 7);
        assert!(body["message"].is_string());

        let res = error_response(Error::Invalid("title taken"));
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = json_body(res).await;
        assert_eq!(body["code"], "invalid");
        assert_eq!(body["message"], "title taken");

        let res = error_response(Error::Storage("secret sqlite detail".into()));
        assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body = json_body(res).await;
        assert_eq!(body["code"], "storage");
        let msg = body["message"].as_str().unwrap();
        assert!(!msg.contains("secret sqlite detail"));
    }
}
