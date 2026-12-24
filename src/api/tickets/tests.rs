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

async fn enable(boss: &Client) {
    let (st, _) = boss
        .send(
            Method::PUT,
            "/spaces/eng/tickets/settings",
            Some(json!({ "enabled": true })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
}

async fn statuses(c: &Client) -> Vec<i64> {
    let (_, l) = c.get("/spaces/eng/ticket-statuses").await;
    l["statuses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_i64().unwrap())
        .collect()
}

#[tokio::test]
async fn move_puts_a_card_between_neighbours_and_changes_the_column() {
    let (boss, ed, vw) = world().await;
    enable(&boss).await;
    let ids = statuses(&vw).await;
    for t in ["One", "Two", "Three"] {
        let (st, _) = ed.post("/spaces/eng/tickets", json!({ "title": t })).await;
        assert_eq!(st, StatusCode::CREATED);
    }
    let path = |n: i64| format!("/spaces/eng/tickets/{n}/move");

    let (st, _) = vw
        .post(&path(3), json!({ "status_id": ids[0], "after": "ENG-1" }))
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "viewers cannot move cards");
    let (st, t) = ed
        .post(&path(3), json!({ "status_id": ids[0], "after": "ENG-1" }))
        .await;
    assert_eq!(st, StatusCode::OK, "{t}");
    assert_eq!(t["ticket"]["rank"], 1536.0);
    let (_, l) = vw.get("/spaces/eng/tickets").await;
    let keys: Vec<&str> = l["tickets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["ENG-1", "ENG-3", "ENG-2"]);

    // Another column: same event as a patch.
    let (st, t) = ed
        .post(&path(1), json!({ "status_id": ids[3], "before": null }))
        .await;
    assert_eq!(st, StatusCode::OK, "{t}");
    assert_eq!(t["ticket"]["status"]["name"], "Done");
    assert!(t["ticket"]["resolved_at"].is_i64());
    assert_eq!(t["events"][0]["field"], "status");

    // Refusals: neighbour in another column, unknown key, unknown status, unknown field.
    for body in [
        json!({ "status_id": ids[0], "before": "ENG-1" }),
        json!({ "status_id": ids[0], "before": "XYZ-1" }),
        json!({ "status_id": 9999 }),
    ] {
        let (st, _) = ed.post(&path(2), body).await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let (st, _) = ed
        .post(&path(2), json!({ "status_id": ids[0], "colour": 1 }))
        .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    let (st, _) = ed.post(&path(99), json!({ "status_id": ids[0] })).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn sprints_start_close_and_report_over_the_api() {
    let (boss, ed, vw) = world().await;
    enable(&boss).await;
    // Starts today so the tickets made below are part of the starting scope.
    let today = crate::api::now().div_euclid(86_400);
    let (from, to) = (
        crate::domain::tickets::sprints::date_from_days(today),
        crate::domain::tickets::sprints::date_from_days(today + 4),
    );
    let (st, s) = ed
        .post(
            "/spaces/eng/sprints",
            json!({ "name": "Sprint 1", "goal": "Login", "starts_on": from, "ends_on": to }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "{s}");
    let sid = s["sprint"]["id"].as_i64().unwrap();
    assert_eq!(s["sprint"]["state"], "planned");
    assert_eq!(s["sprint"]["totals"]["tickets"], 0);
    let (st, _) = vw
        .post("/spaces/eng/sprints", json!({ "name": "Nope" }))
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, _) = ed
        .post("/spaces/eng/sprints", json!({ "name": "S2", "colour": 1 }))
        .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // Tickets join by sprint_id on create and on patch; closed sprints are refused below.
    let (st, t) = ed
        .post(
            "/spaces/eng/tickets",
            json!({ "title": "A", "points": 3, "sprint_id": sid }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "{t}");
    assert_eq!(t["ticket"]["sprint"], sid);
    assert_eq!(t["ticket"]["sprint_name"], "Sprint 1");
    ed.post("/spaces/eng/tickets", json!({ "title": "B", "points": 2 }))
        .await;
    let (st, t) = ed
        .patch("/spaces/eng/tickets/2", json!({ "sprint_id": sid }))
        .await;
    assert_eq!(st, StatusCode::OK, "{t}");
    let (st, _) = ed
        .patch("/spaces/eng/tickets/2", json!({ "sprint_id": 999 }))
        .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, p) = ed
        .patch(
            &format!("/spaces/eng/sprints/{sid}"),
            json!({ "goal": "Login works" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{p}");
    let (st, p) = ed
        .post(&format!("/spaces/eng/sprints/{sid}/start"), json!({}))
        .await;
    assert_eq!(st, StatusCode::OK, "{p}");
    assert_eq!(p["sprint"]["state"], "active");
    assert_eq!(p["sprint"]["totals"]["points"], 5.0);
    let (_, l) = vw.get("/spaces/eng/tickets?sprint=active").await;
    assert_eq!(l["tickets"].as_array().unwrap().len(), 2);

    let (st, b) = vw.get(&format!("/spaces/eng/sprints/{sid}/burndown")).await;
    assert_eq!(st, StatusCode::OK, "{b}");
    assert_eq!(b["unit"], "points");
    assert_eq!(b["total"], 5.0);
    assert_eq!(b["ideal"].as_array().unwrap().len(), 5);
    assert_eq!(b["ideal"][0]["date"], from);
    assert_eq!(b["days"][0], json!({ "date": from, "remaining": 5.0 }));

    // `today` is the asker's own day: one day either side of the server's UTC day is read, more is refused.
    let day = |n: i64| crate::domain::tickets::sprints::date_from_days(today + n);
    let (st, east) = vw
        .get(&format!(
            "/spaces/eng/sprints/{sid}/burndown?today={}",
            day(1)
        ))
        .await;
    assert_eq!(st, StatusCode::OK, "{east}");
    assert_eq!(east["days"].as_array().unwrap().len(), 2);
    assert_eq!(east["days"][1]["date"], day(1));
    let (st, west) = vw
        .get(&format!(
            "/spaces/eng/sprints/{sid}/burndown?today={}",
            day(-1)
        ))
        .await;
    assert_eq!(st, StatusCode::OK, "{west}");
    assert!(
        west["days"].as_array().unwrap().is_empty(),
        "before the start day"
    );
    let (st, far) = vw
        .get(&format!(
            "/spaces/eng/sprints/{sid}/burndown?today={}",
            day(2)
        ))
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert_eq!(far["code"], "bad_request");
    assert!(far["message"].as_str().unwrap().contains("within one day"));
    let (st, _) = vw
        .get(&format!("/spaces/eng/sprints/{sid}/burndown?today=soon"))
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, _) = ed
        .post(&format!("/spaces/eng/sprints/{sid}/close"), json!({}))
        .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "move_to is required");
    let (st, _) = ed
        .post(
            &format!("/spaces/eng/sprints/{sid}/close"),
            json!({ "move_to": "elsewhere" }),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, p) = ed
        .post(
            &format!("/spaces/eng/sprints/{sid}/close"),
            json!({ "move_to": "backlog" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{p}");
    assert_eq!(p["sprint"]["state"], "closed");
    let (_, l) = vw.get("/spaces/eng/tickets?sprint=backlog").await;
    assert_eq!(l["tickets"].as_array().unwrap().len(), 2);
    let (_, l) = vw.get("/spaces/eng/sprints").await;
    assert_eq!(l["sprints"][0]["totals"]["tickets"], 0);
    let (st, _) = vw.get("/spaces/eng/sprints/999/burndown").await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn custom_fields_values_filters_and_deleting_over_the_api() {
    let (boss, ed, vw) = world().await;
    enable(&boss).await;
    let (st, _) = ed
        .post(
            "/spaces/eng/ticket-fields",
            json!({ "name": "Team", "kind": "text" }),
        )
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "admins manage fields");
    let (st, f) = boss
        .post(
            "/spaces/eng/ticket-fields",
            json!({ "name": "Env", "kind": "select", "options": ["prod", "staging"] }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "{f}");
    let env = f["field"]["id"].as_i64().unwrap();
    assert_eq!(f["field"]["options"], json!(["prod", "staging"]));
    let (_, f) = boss
        .post(
            "/spaces/eng/ticket-fields",
            json!({ "name": "Estimate", "kind": "number" }),
        )
        .await;
    let est = f["field"]["id"].as_i64().unwrap();
    let (st, _) = boss
        .post(
            "/spaces/eng/ticket-fields",
            json!({ "name": "Bad", "kind": "colour" }),
        )
        .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    let (_, l) = vw.get("/spaces/eng/ticket-fields").await;
    assert_eq!(l["fields"].as_array().unwrap().len(), 2);

    // Values on create and patch, in the ticket JSON.
    let (st, t) = ed
        .post(
            "/spaces/eng/tickets",
            json!({ "title": "A", "fields": { env.to_string(): "prod", est.to_string(): 3 } }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "{t}");
    assert_eq!(
        t["ticket"]["fields"],
        json!([
            { "id": env, "name": "Env", "kind": "select", "value": "prod" },
            { "id": est, "name": "Estimate", "kind": "number", "value": 3.0 },
        ])
    );
    ed.post("/spaces/eng/tickets", json!({ "title": "B" }))
        .await;
    let (st, t) = ed
        .patch(
            "/spaces/eng/tickets/2",
            json!({ "fields": { env.to_string(): "STAGING" } }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{t}");
    assert_eq!(t["ticket"]["fields"][0]["value"], "staging");
    assert_eq!(t["ticket"]["fields"][1]["value"], Value::Null);
    assert_eq!(t["events"][0]["field"], format!("field:{env}"));
    for body in [
        json!({ "fields": { env.to_string(): "dev" } }),
        json!({ "fields": { est.to_string(): "many" } }),
        json!({ "fields": { "999": "x" } }),
    ] {
        let (st, _) = ed.patch("/spaces/eng/tickets/2", body).await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let (st, _) = ed
        .patch(
            "/spaces/eng/tickets/2",
            json!({ "fields": { "Env": "prod" } }),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "the API keys fields by id");
    let (st, _) = vw
        .patch(
            "/spaces/eng/tickets/2",
            json!({ "fields": { env.to_string(): "prod" } }),
        )
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Filter, then delete with the confirm.
    let (st, l) = vw
        .get(&format!("/spaces/eng/tickets?field:{env}=staging&limit=5"))
        .await;
    assert_eq!(st, StatusCode::OK, "{l}");
    assert_eq!(l["tickets"].as_array().unwrap().len(), 1);
    assert_eq!(l["tickets"][0]["key"], "ENG-2");
    let del = format!("/spaces/eng/ticket-fields/{env}");
    let (st, _) = boss.send(Method::DELETE, &del, None).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "needs ?confirm=true");
    let (st, _) = ed
        .send(Method::DELETE, &format!("{del}?confirm=true"), None)
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, d) = boss
        .send(Method::DELETE, &format!("{del}?confirm=true"), None)
        .await;
    assert_eq!(st, StatusCode::OK, "{d}");
    assert_eq!(d["values_removed"], 2);
    let (_, t) = vw.get("/spaces/eng/tickets/1").await;
    assert_eq!(t["ticket"]["fields"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn list_rows_carry_fields_epic_key_and_epic_progress() {
    let (boss, ed, vw) = world().await;
    enable(&boss).await;
    let (_, f) = boss
        .post(
            "/spaces/eng/ticket-fields",
            json!({ "name": "Estimate", "kind": "number" }),
        )
        .await;
    let est = f["field"]["id"].as_i64().unwrap();
    let (_, e) = ed
        .post(
            "/spaces/eng/tickets",
            json!({ "title": "E", "type": "epic" }),
        )
        .await;
    assert_eq!(e["ticket"]["key"], "ENG-1");
    let done = statuses(&ed).await.pop().unwrap();
    let mut trash = 0;
    for body in [
        json!({ "title": "A", "epic": "ENG-1", "points": 3, "fields": { est.to_string(): 2 } }),
        json!({ "title": "B", "epic": "ENG-1", "status_id": done, "points": 5 }),
        json!({ "title": "C", "epic": "ENG-1", "status_id": done }),
        json!({ "title": "D" }),
    ] {
        let (st, t) = ed.post("/spaces/eng/tickets", body).await;
        assert_eq!(st, StatusCode::CREATED, "{t}");
        if t["ticket"]["key"] == "ENG-4" {
            trash = t["page"]["id"].as_i64().unwrap();
        }
    }
    let (st, _) = ed
        .send(Method::DELETE, &format!("/spaces/eng/pages/{trash}"), None)
        .await;
    assert!(st.is_success(), "trash C");

    let (st, l) = vw.get("/spaces/eng/tickets?sort=key&order=asc").await;
    assert_eq!(st, StatusCode::OK, "{l}");
    let rows = l["tickets"].as_array().unwrap();
    assert_eq!(rows.len(), 4, "{l}");
    assert_eq!(
        rows[0]["progress"],
        json!({ "done": 1, "total": 2, "done_points": 5.0, "total_points": 8.0 })
    );
    assert!(
        rows[1].get("progress").is_none(),
        "only epics have progress"
    );
    assert_eq!(rows[1]["epic_key"], "ENG-1");
    assert_eq!(
        rows[1]["fields"],
        json!([{ "id": est, "name": "Estimate", "kind": "number", "value": 2.0 }])
    );
    assert_eq!(rows[2]["fields"], json!([]));
    assert_eq!(rows[3]["epic_key"], Value::Null);

    let (_, l) = vw.get("/spaces/eng/tickets?epic=none&sort=key").await;
    let keys: Vec<_> = l["tickets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["key"].clone())
        .collect();
    assert_eq!(keys, [json!("ENG-5"), json!("ENG-1")]);
    let (_, l) = vw.get("/spaces/eng/tickets?epic=ENG-1").await;
    assert_eq!(l["tickets"].as_array().unwrap().len(), 2);
}
