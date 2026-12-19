//! Search endpoint (SPEC sections 8, 10 and 15). Thin: parse query, call `domain::search`, serialise.

use axum::Json;
use axum::extract::{Query, State};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::AuthUser;
use super::{AppState, error_response};
use crate::domain::search::{self, CommentSearchResult, HighlightRange, SearchResult};
use crate::store::TitleHit;

#[derive(Deserialize)]
pub struct SearchParams {
    #[serde(default)]
    q: String,
    space: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
    /// `exact=1` turns spelling correction off (the "search for what I typed" link).
    exact: Option<String>,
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

fn comment_result_json(c: &CommentSearchResult) -> Value {
    json!({
        "comment_id": c.comment_id.0,
        "page_id": c.page_id.0,
        "space_key": c.space_key,
        "page_title": c.page_title,
        "slug": c.slug,
        "snippet": {
            "text": c.snippet.text,
            "ranges": ranges_json(&c.snippet.ranges),
        },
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
            let exact = params
                .exact
                .as_deref()
                .is_some_and(|v| !matches!(v, "" | "0" | "false"));
            search::search_with_comments(
                tx,
                &user,
                &params.q,
                params.space.as_deref(),
                params.limit,
                params.offset,
                exact,
            )
        })
        .await
    {
        Ok(res) => Json(json!({
            "results": res.pages.results.iter().map(result_json).collect::<Vec<_>>(),
            "has_more": res.pages.has_more,
            "corrected_query": res.pages.corrected_query,
            "original_query": res.pages.original_query,
            "partial": res.pages.partial,
            "comments": res.comments.iter().map(comment_result_json).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => error_response(e),
    }
}

#[derive(Deserialize)]
pub struct SwitchParams {
    #[serde(default)]
    q: String,
}

fn title_hit_json(h: &TitleHit) -> Value {
    json!({
        "id": h.page_id.0,
        "space_key": h.space_key,
        "space_name": h.space_name,
        "title": h.title,
        "slug": h.slug,
        "parent_path": h.parent_path,
    })
}

pub async fn switch(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    Query(params): Query<SwitchParams>,
) -> Response {
    match st
        .db
        .read(move |tx| search::find_titles(tx, &user, &params.q, search::SWITCH_LIMIT))
        .await
    {
        Ok(pages) => Json(json!({
            "pages": pages.iter().map(title_hit_json).collect::<Vec<_>>(),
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

    async fn get_json(app: &axum::Router, cookie: &str, uri: &str) -> Value {
        let res = app
            .clone()
            .oneshot(
                Request::get(uri)
                    .header(header::COOKIE, cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        json_body(res).await
    }

    #[tokio::test]
    async fn search_api_returns_correction_partial_and_never_hidden_words() {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            let alice = crate::domain::auth::create_user(tx, "alice", "Alice", PW, true, 1)?;
            let bob = crate::domain::auth::create_user(tx, "bob", "Bob", PW, false, 1)?;
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 1,
            })?;
            tx.create_space(&NewSpace {
                key: "hr".into(),
                name: "Human Resources".into(),
                created_at: 1,
            })?;
            tx.set_user_role(eng, bob, Role::Viewer)?;
            let _ = alice;
            Ok(())
        })
        .await
        .unwrap();
        let app = router(
            db,
            ApiConfig {
                base_url: "https://wiki.example.com".into(),
                trust_proxy: false,
            },
        )
        .unwrap();
        let alice = login(&app, "alice").await;
        let bob = login(&app, "bob").await;
        for (space, title, body) in [
            ("eng", "Deployment guide", "rollback steps"),
            ("hr", "Payroll", "zephyrquartz salary"),
        ] {
            let res = app
                .clone()
                .oneshot(create_page(&alice, space, title, body))
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::CREATED);
        }

        // Normal hit: the new fields are present and empty.
        let ok = get_json(&app, &bob, "/api/search?q=deployment").await;
        assert_eq!(ok["corrected_query"], Value::Null);
        assert_eq!(ok["original_query"], Value::Null);
        assert_eq!(ok["partial"], false);

        // Typo: corrected results carry both texts; exact=1 turns it off.
        let fixed = get_json(&app, &bob, "/api/search?q=deploymnet").await;
        assert_eq!(fixed["results"][0]["title"], "Deployment guide");
        assert_eq!(fixed["corrected_query"], "deployment");
        assert_eq!(fixed["original_query"], "deploymnet");
        assert_eq!(fixed["partial"], false);
        let exact = get_json(&app, &bob, "/api/search?q=deploymnet&exact=1").await;
        assert_eq!(exact["results"], json!([]));
        assert_eq!(exact["corrected_query"], Value::Null);

        // Missing words: pages with most of them, flagged partial.
        let part = get_json(&app, &bob, "/api/search?q=what+is+the+rollback+unicorn").await;
        assert_eq!(part["partial"], true);
        assert_eq!(part["results"][0]["title"], "Deployment guide");
        assert_eq!(part["corrected_query"], Value::Null);

        // Bob cannot see hr: its word is never suggested, even for a near miss.
        let hidden = get_json(&app, &bob, "/api/search?q=zephyrquarz").await;
        assert_eq!(hidden["results"], json!([]));
        assert_eq!(hidden["corrected_query"], Value::Null);
        assert_eq!(hidden["partial"], false);
        let seen = get_json(&app, &alice, "/api/search?q=zephyrquarz").await;
        assert_eq!(seen["corrected_query"], "zephyrquartz");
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

    #[tokio::test]
    async fn switch_api_returns_recent_on_empty_matches_titles_and_enforces_visibility() {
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

        let create_under = |parent_id: Option<i64>, space: &str, title: &str, markdown: &str| {
            let mut payload = json!({ "title": title, "markdown": markdown });
            if let Some(pid) = parent_id {
                payload["parent_id"] = json!(pid);
            }
            Request::post(format!("/api/spaces/{space}/pages"))
                .header(header::HOST, "wiki.example.com")
                .header(header::COOKIE, &alice)
                .header(header::CONTENT_TYPE, "application/json")
                .header("sec-fetch-site", "same-origin")
                .body(Body::from(payload.to_string()))
                .unwrap()
        };

        let guides = json_body(
            app.clone()
                .oneshot(create_under(None, "eng", "Guides", "root"))
                .await
                .unwrap(),
        )
        .await;
        let guides_id = guides["page"]["id"].as_i64().unwrap();
        app.clone()
            .oneshot(create_under(
                Some(guides_id),
                "eng",
                "Deploy Staging",
                "steps",
            ))
            .await
            .unwrap();
        app.clone()
            .oneshot(create_under(None, "eng", "Deploy", "exact"))
            .await
            .unwrap();
        app.clone()
            .oneshot(create_under(
                None,
                "eng",
                "Runbook",
                "body mentions deploy staging only",
            ))
            .await
            .unwrap();
        app.clone()
            .oneshot(create_under(None, "hr", "Deploy Payroll", "private"))
            .await
            .unwrap();

        // Unauthenticated is 401.
        let anon = app
            .clone()
            .oneshot(Request::get("/api/switch").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(anon.status(), StatusCode::UNAUTHORIZED);

        // Nobody sees empty recent and empty matches.
        let nobody_res = app
            .clone()
            .oneshot(
                Request::get("/api/switch")
                    .header(header::COOKIE, &nobody)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(nobody_res.status(), StatusCode::OK);
        assert_eq!(json_body(nobody_res).await["pages"], json!([]));

        // Bob empty q returns recent pages in eng only (not hr).
        let bob_recent = json_body(
            app.clone()
                .oneshot(
                    Request::get("/api/switch")
                        .header(header::COOKIE, &bob)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap(),
        )
        .await;
        let recent_pages = bob_recent["pages"].as_array().unwrap();
        assert_eq!(recent_pages.len(), 4);
        assert!(recent_pages.iter().all(|p| p["space_key"] == "eng"));

        // Bob query matches titles only, exact first, nested page carries parent_path.
        let bob_q = json_body(
            app.clone()
                .oneshot(
                    Request::get("/api/switch?q=deploy")
                        .header(header::COOKIE, &bob)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap(),
        )
        .await;
        let hits = bob_q["pages"].as_array().unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0]["title"], "Deploy");
        assert_eq!(hits[0]["slug"], "deploy");
        assert_eq!(hits[0]["space_key"], "eng");
        assert_eq!(hits[0]["space_name"], "Engineering");
        assert_eq!(hits[0]["parent_path"], json!([]));
        assert_eq!(hits[1]["title"], "Deploy Staging");
        assert_eq!(hits[1]["parent_path"], json!(["Guides"]));

        // Prefix match on last word works.
        let bob_prefix = json_body(
            app.clone()
                .oneshot(
                    Request::get("/api/switch?q=deploy%20stag")
                        .header(header::COOKIE, &bob)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap(),
        )
        .await;
        let prefix_hits = bob_prefix["pages"].as_array().unwrap();
        assert_eq!(prefix_hits.len(), 1);
        assert_eq!(prefix_hits[0]["title"], "Deploy Staging");

        // Punctuation-only query returns empty array.
        let punct = json_body(
            app.oneshot(
                Request::get("/api/switch?q=---")
                    .header(header::COOKIE, &bob)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
        )
        .await;
        assert_eq!(punct["pages"], json!([]));
    }

    #[tokio::test]
    async fn search_api_returns_visible_comments_excludes_hidden_and_escapes_xss() {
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
            let _ = (alice, hr);
            Ok(())
        })
        .await
        .unwrap();

        let app = router(
            db,
            ApiConfig {
                base_url: "https://wiki.example.com".into(),
                trust_proxy: false,
            },
        )
        .unwrap();
        let alice = login(&app, "alice").await;
        let bob = login(&app, "bob").await;
        let nobody = login(&app, "nobody").await;

        let eng_page = json_body(
            app.clone()
                .oneshot(create_page(&alice, "eng", "Runbook", "overview"))
                .await
                .unwrap(),
        )
        .await["page"]["id"]
            .as_i64()
            .unwrap();
        let hr_page = json_body(
            app.clone()
                .oneshot(create_page(&alice, "hr", "Payroll", "overview"))
                .await
                .unwrap(),
        )
        .await["page"]["id"]
            .as_i64()
            .unwrap();

        let add_comment = |cookie: &str, space: &str, pid: i64, md: &str| {
            Request::post(format!("/api/spaces/{space}/pages/{pid}/comments"))
                .header(header::HOST, "wiki.example.com")
                .header(header::COOKIE, cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .header("sec-fetch-site", "same-origin")
                .body(Body::from(json!({ "markdown": md }).to_string()))
                .unwrap()
        };
        assert_eq!(
            app.clone()
                .oneshot(add_comment(
                    &bob,
                    "eng",
                    eng_page,
                    "canary <script>alert(1)</script> check"
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::CREATED
        );
        assert_eq!(
            app.clone()
                .oneshot(add_comment(
                    &alice,
                    "hr",
                    hr_page,
                    "canary confidential bonus"
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::CREATED
        );

        let nobody_res = get_json(&app, &nobody, "/api/search?q=canary").await;
        assert_eq!(nobody_res["comments"], json!([]));

        let bob_res = get_json(&app, &bob, "/api/search?q=canary").await;
        let comments = bob_res["comments"].as_array().unwrap();
        assert_eq!(comments.len(), 1);
        assert_eq!(comments[0]["page_id"], eng_page);
        assert_eq!(comments[0]["space_key"], "eng");
        assert_eq!(comments[0]["page_title"], "Runbook");
        assert_eq!(comments[0]["slug"], "runbook");
        let snip = comments[0]["snippet"]["text"].as_str().unwrap();
        assert!(snip.contains("<script>alert(1)</script>"));
        assert!(!snip.contains("<mark>"));
        assert!(
            !comments[0]["snippet"]["ranges"]
                .as_array()
                .unwrap()
                .is_empty()
        );

        let alice_res = get_json(&app, &alice, "/api/search?q=canary").await;
        assert_eq!(alice_res["comments"].as_array().unwrap().len(), 2);
    }
}
