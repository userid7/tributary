//! Search endpoint (SPEC sections 8, 10 and 15). Thin: parse query, call `domain::search`, serialise.

use axum::Json;
use axum::extract::{Query, State};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::AuthUser;
use super::{AppState, error_response};
use crate::domain::search::{self, HighlightRange, SearchResult};

#[derive(Deserialize)]
pub struct SearchParams {
    #[serde(default)]
    q: String,
    space: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
}

fn ranges_json(ranges: &[HighlightRange]) -> Vec<Value> {
    ranges
        .iter()
        .map(|r| json!({ "start": r.start, "end": r.end }))
        .collect()
}

fn result_json(r: &SearchResult) -> Value {
    json!({
        "id": r.id.0,
        "slug": r.slug,
        "title": r.title,
        "title_ranges": ranges_json(&r.title_ranges),
        "space": {
            "key": r.space_key,
            "name": r.space_name,
        },
        "snippet": {
            "text": r.snippet.text,
            "ranges": ranges_json(&r.snippet.ranges),
        },
        "version": r.version,
        "updated_by": r.updated_by,
        "updated_via": r.updated_via,
        "updated_at": r.updated_at,
    })
}

pub async fn query(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Query(params): Query<SearchParams>,
) -> Response {
    match st
        .db
        .read(move |tx| {
            search::search(
                tx,
                &user,
                &params.q,
                params.space.as_deref(),
                params.limit,
                params.offset,
            )
        })
        .await
    {
        Ok(page) => Json(json!({
            "results": page.results.iter().map(result_json).collect::<Vec<_>>(),
            "has_more": page.has_more,
        }))
        .into_response(),
        Err(e) => error_response(e),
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
    use crate::domain::spaces::Role;
    use crate::store::NewSpace;
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";

    async fn json_body(res: axum::response::Response) -> Value {
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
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
        res.headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string()
    }

    fn create_page(cookie: &str, space: &str, title: &str, markdown: &str) -> Request<Body> {
        Request::post(format!("/api/spaces/{space}/pages"))
            .header(header::HOST, "wiki.example.com")
            .header(header::COOKIE, cookie)
            .header(header::CONTENT_TYPE, "application/json")
            .header("sec-fetch-site", "same-origin")
            .body(Body::from(
                json!({ "title": title, "markdown": markdown }).to_string(),
            ))
            .unwrap()
    }

    #[tokio::test]
    async fn search_api_enforces_two_space_visibility_filters_and_returns_data_not_html() {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            let alice = crate::domain::auth::create_user(tx, "alice", "Alice", PW, true, 1)?;
            let bob = crate::domain::auth::create_user(tx, "bob", "Bob", PW, false, 1)?;
            crate::domain::auth::create_user(tx, "nobody", "Nobody", PW, false, 1)?;
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 1,
            })?;
            let hr = tx.create_space(&NewSpace {
                key: "hr".into(),
                name: "Human Resources".into(),
                created_at: 1,
            })?;
            tx.set_user_role(eng, bob, Role::Viewer)?;
            tx.set_user_role(hr, alice, Role::Admin)?;
            Ok(())
        })
        .await
        .unwrap();

        let cfg = ApiConfig {
            base_url: "https://wiki.example.com".into(),
            trust_proxy: false,
        };
        let app = router(db, cfg).unwrap();
        let alice = login(&app, "alice").await;
        let bob = login(&app, "bob").await;
        let nobody = login(&app, "nobody").await;

        // Seed pages in eng (one body match, one title match with XSS payload) and hr.
        assert_eq!(
            app.clone()
                .oneshot(create_page(
                    &alice,
                    "eng",
                    "Runbook",
                    "deploy <script>alert(1)</script> and <img onerror=alert(1)> safely",
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::CREATED
        );
        assert_eq!(
            app.clone()
                .oneshot(create_page(
                    &alice,
                    "eng",
                    "Deploy <script>Guide</script>",
                    "overview",
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::CREATED
        );
        assert_eq!(
            app.clone()
                .oneshot(create_page(
                    &alice,
                    "hr",
                    "Deploy Payroll",
                    "secret deploy schedule",
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::CREATED
        );

        // Anonymous is 401.
        let anon = app
            .clone()
            .oneshot(
                Request::get("/api/search?q=deploy")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(anon.status(), StatusCode::UNAUTHORIZED);

        // Nobody gets empty results, never sees eng or hr.
        let res_nobody = app
            .clone()
            .oneshot(
                Request::get("/api/search?q=deploy")
                    .header(header::COOKIE, &nobody)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_nobody.status(), StatusCode::OK);
        assert_eq!(json_body(res_nobody).await["results"], json!([]));

        // Bob sees only eng results, title match first, snippet ranges are data (no <mark> HTML).
        let res_bob = app
            .clone()
            .oneshot(
                Request::get("/api/search?q=deploy")
                    .header(header::COOKIE, &bob)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_bob.status(), StatusCode::OK);
        let body = json_body(res_bob).await;
        let results = body["results"].as_array().unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0]["title"], "Deploy <script>Guide</script>");
        assert_eq!(results[0]["space"]["key"], "eng");
        assert_eq!(results[0]["space"]["name"], "Engineering");
        assert!(!results[0]["title_ranges"].as_array().unwrap().is_empty());

        assert_eq!(results[1]["title"], "Runbook");
        let snip_text = results[1]["snippet"]["text"].as_str().unwrap();
        assert!(snip_text.contains("<script>alert(1)</script>"));
        assert!(!snip_text.contains("<mark>"));
        let ranges = results[1]["snippet"]["ranges"].as_array().unwrap();
        assert!(!ranges.is_empty());
        let first = &ranges[0];
        let start = first["start"].as_u64().unwrap() as usize;
        let end = first["end"].as_u64().unwrap() as usize;
        let utf16: Vec<u16> = snip_text.encode_utf16().collect();
        assert_eq!(
            String::from_utf16(&utf16[start..end])
                .unwrap()
                .to_lowercase(),
            "deploy"
        );

        // Bob filtering to hr sees nothing.
        let bob_hr = app
            .clone()
            .oneshot(
                Request::get("/api/search?q=deploy&space=hr")
                    .header(header::COOKIE, &bob)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bob_hr.status(), StatusCode::OK);
        assert_eq!(json_body(bob_hr).await["results"], json!([]));

        // Site admin sees both spaces and can filter to hr.
        let alice_all = app
            .clone()
            .oneshot(
                Request::get("/api/search?q=deploy")
                    .header(header::COOKIE, &alice)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            json_body(alice_all).await["results"]
                .as_array()
                .unwrap()
                .len(),
            3
        );

        let alice_hr = app
            .clone()
            .oneshot(
                Request::get("/api/search?q=deploy&space=hr")
                    .header(header::COOKIE, &alice)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let hr_results = json_body(alice_hr).await;
        assert_eq!(hr_results["results"].as_array().unwrap().len(), 1);
        assert_eq!(hr_results["results"][0]["space"]["key"], "hr");

        // Punctuation-only and raw FTS syntax queries return 200 empty, never 500.
        let weird = app
            .oneshot(
                Request::get("/api/search?q=---%20***")
                    .header(header::COOKIE, &bob)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(weird.status(), StatusCode::OK);
        assert_eq!(json_body(weird).await["results"], json!([]));
    }
}
