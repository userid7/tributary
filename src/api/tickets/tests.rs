use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::api::{ApiConfig, router};
use crate::domain::spaces::Role;
use crate::store::NewSpace;
use crate::store::sqlite::Db;

const PW: &str = "correct horse battery";

struct Client {
    app: axum::Router,
    cookie: String,
}

impl Client {
    async fn send(&self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut req = Request::builder()
            .method(method)
            .uri(format!("/api{path}"))
            .header(header::HOST, "wiki.example.com")
            .header(header::COOKIE, &self.cookie)
            .header("sec-fetch-site", "same-origin");
        let body = match body {
            Some(b) => {
                req = req.header(header::CONTENT_TYPE, "application/json");
                Body::from(b.to_string())
            }
            None => Body::empty(),
        };
        let res = self
            .app
            .clone()
            .oneshot(req.body(body).unwrap())
            .await
            .unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn get(&self, path: &str) -> (StatusCode, Value) {
        self.send(Method::GET, path, None).await
    }
    async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.send(Method::POST, path, Some(body)).await
    }
    async fn patch(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.send(Method::PATCH, path, Some(body)).await
    }
}

async fn login(app: &axum::Router, user: &str) -> Client {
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
    let cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    Client {
        app: app.clone(),
        cookie,
    }
}

async fn world() -> (Client, Client, Client) {
    let db = Db::open_in_memory().unwrap();
    db.write(|tx| {
        let admin = crate::domain::auth::create_user(tx, "boss", "Boss", PW, false, 1)?;
        let ed = crate::domain::auth::create_user(tx, "ed", "Ed", PW, false, 1)?;
        let vw = crate::domain::auth::create_user(tx, "vw", "Vw", PW, false, 1)?;
        let eng = tx.create_space(&NewSpace {
            key: "eng".into(),
            name: "Engineering".into(),
            created_at: 1,
        })?;
        tx.set_user_role(eng, admin, Role::Admin)?;
        tx.set_user_role(eng, ed, Role::Editor)?;
        tx.set_user_role(eng, vw, Role::Viewer)?;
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
    (
        login(&app, "boss").await,
        login(&app, "ed").await,
        login(&app, "vw").await,
    )
}

#[tokio::test]
async fn settings_statuses_and_the_ticket_flow() {
    let (boss, ed, vw) = world().await;

    // Off by default; creating is refused until an admin turns tickets on.
    let (st, s) = boss.get("/spaces/eng/tickets/settings").await;
    assert_eq!((st, &s["enabled"]), (StatusCode::OK, &json!(false)));
    let (st, _) = ed
        .post("/spaces/eng/tickets", json!({ "title": "Too early" }))
        .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    let (st, _) = ed
        .send(
            Method::PUT,
            "/spaces/eng/tickets/settings",
            Some(json!({ "enabled": true })),
        )
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "editors cannot change settings");
    let (st, s) = boss
        .send(
            Method::PUT,
            "/spaces/eng/tickets/settings",
            Some(json!({ "enabled": true })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(s["prefix"], "ENG");

    let (_, list) = vw.get("/spaces/eng/ticket-statuses").await;
    let names: Vec<&str> = list["statuses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["To do", "In progress", "In review", "Done"]);
    let (st, _) = ed
        .post(
            "/spaces/eng/ticket-statuses",
            json!({ "name": "Blocked", "category": "in_progress" }),
        )
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, made) = boss
        .post(
            "/spaces/eng/ticket-statuses",
            json!({ "name": "Blocked", "category": "in_progress" }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED);
    let blocked = made["status"]["id"].as_i64().unwrap();

    // Create, read, patch.
    let (st, t) = ed
        .post(
            "/spaces/eng/tickets",
            json!({ "title": "Login fails", "markdown": "Steps", "type": "bug",
                    "priority": "high", "labels": ["Auth", "auth ", "web"], "points": 3 }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "{t}");
    assert_eq!(t["ticket"]["key"], "ENG-1");
    assert_eq!(t["ticket"]["reporter"]["username"], "ed");
    assert_eq!(t["page"]["kind"], "ticket");
    assert_eq!(t["ticket"]["labels"], json!(["auth", "web"]));

    let (st, _) = vw
        .patch("/spaces/eng/tickets/1", json!({ "points": 5 }))
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "viewers cannot edit");
    let (st, p) = ed
        .patch(
            "/spaces/eng/tickets/1",
            json!({ "status_id": blocked, "assignee": "me", "points": 5, "due": "2026-12-31" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{p}");
    assert_eq!(p["ticket"]["status"]["name"], "Blocked");
    assert_eq!(p["ticket"]["assignee"]["username"], "ed");
    assert_eq!(p["events"].as_array().unwrap().len(), 4);

    let (st, _) = ed
        .patch("/spaces/eng/tickets/1", json!({ "colour": "red" }))
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "unknown fields are refused");
    let (st, _) = ed
        .patch("/spaces/eng/tickets/1", json!({ "due": "31/12/2026" }))
        .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    let (st, _) = ed
        .post(
            "/spaces/eng/tickets",
            json!({ "title": "Sprint soon", "sprint_id": 1 }),
        )
        .await;
    assert_eq!(
        st,
        StatusCode::UNPROCESSABLE_ENTITY,
        "sprints are a later ticket"
    );

    // Lists, mine, tree.
    let (_, l) = vw.get("/spaces/eng/tickets?category=open&sort=key").await;
    assert_eq!(l["tickets"].as_array().unwrap().len(), 1);
    assert_eq!(l["tickets"][0]["key"], "ENG-1");
    let (_, l) = ed.get("/tickets/mine").await;
    assert_eq!(l["tickets"][0]["key"], "ENG-1");
    let (_, l) = vw.get("/tickets/mine").await;
    assert!(l["tickets"].as_array().unwrap().is_empty());
    let (_, tree) = vw.get("/spaces/eng/tree").await;
    assert!(
        tree["nodes"].as_array().is_none_or(|n| n.is_empty()),
        "tickets stay out of the page tree: {tree}"
    );

    // Deleting a status with tickets in it needs somewhere to move them.
    let (st, _) = boss
        .send(
            Method::DELETE,
            &format!("/spaces/eng/ticket-statuses/{blocked}"),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    let first = list["statuses"][0]["id"].as_i64().unwrap();
    let (st, _) = boss
        .send(
            Method::DELETE,
            &format!("/spaces/eng/ticket-statuses/{blocked}?move_to={first}"),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let (_, t) = vw.get("/spaces/eng/tickets/1").await;
    assert_eq!(t["ticket"]["status"]["name"], "To do");
    let (st, _) = vw.get("/spaces/eng/tickets/99").await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // The plain page route names the ticket, so the page view can open the ticket screen.
    let page_id = t["page"]["id"].as_i64().unwrap();
    let (st, p) = vw.get(&format!("/spaces/eng/pages/{page_id}")).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(p["page"]["kind"], "ticket");
    assert_eq!(p["ticket"]["key"], "ENG-1");
    assert_eq!(p["ticket"]["number"], 1);
}
