//! Bulk edit of tickets (SPEC section 17.6e). Thin: parse, call `domain::tickets::bulk_update`.

use std::collections::HashMap;

use axum::Json;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::auth::{AuthUser, ClientIp};
use super::tickets::patch_from;
use super::{AppState, error_response, now};
use crate::domain::Error;
use crate::domain::tickets::{self, BulkChange, BulkSet};

const SET_KEYS: [&str; 4] = ["status_id", "assignee", "sprint_id", "priority"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BulkBody {
    numbers: Vec<i64>,
    #[serde(default)]
    set: Option<Map<String, Value>>,
    #[serde(default)]
    trash: bool,
    #[serde(default)]
    ranks: HashMap<i64, f64>,
}

fn change_of(
    set: Option<Map<String, Value>>,
    trash: bool,
    ranks: HashMap<i64, f64>,
) -> Result<BulkChange, Error> {
    if trash && !ranks.is_empty() {
        return Err(Error::Invalid(
            "Ranks can only be sent with a status change.",
        ));
    }
    match (set, trash) {
        (None, true) => Ok(BulkChange::Trash),
        (Some(m), false) => {
            if let Some(k) = m.keys().find(|k| !SET_KEYS.contains(&k.as_str())) {
                return Err(Error::BadRequest(
                    format!("Cannot set {k} on many tickets. Choose from status_id, assignee, sprint_id, priority.")
                        .into(),
                ));
            }
            let p = patch_from(&m)?;
            Ok(BulkChange::Set(BulkSet {
                status: p.status,
                assignee: p.assignee,
                sprint: p.sprint,
                priority: p.priority,
                ranks,
            }))
        }
        _ => Err(Error::Invalid(
            "Send `set` with what to change, or `trash: true`, not both.",
        )),
    }
}

pub async fn bulk(
    State(st): State<AppState>,
    AuthUser(user): AuthUser,
    ClientIp(client): ClientIp,
    Path(key): Path<String>,
    Json(b): Json<BulkBody>,
) -> Response {
    let done = st
        .db
        .write(move |tx| {
            let change = change_of(b.set, b.trash, b.ranks)?;
            tickets::bulk_update(tx, &user, &key, &b.numbers, change, &client, now())
        })
        .await;
    match done {
        Ok(n) => Json(json!({ "ok": true, "count": n.len(), "numbers": n })).into_response(),
        Err(e) => error_response(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(body: Value) -> Result<BulkChange, Error> {
        let b: BulkBody = serde_json::from_value(body).unwrap();
        change_of(b.set, b.trash, b.ranks)
    }

    #[test]
    fn ranks_arrive_by_ticket_number_and_never_with_trash() {
        // Through text, as the route reads it: the map keys are JSON strings.
        let b: BulkBody =
            serde_json::from_str(r#"{"numbers":[3],"set":{"status_id":1},"ranks":{"3":1536.5}}"#)
                .unwrap();
        let Ok(BulkChange::Set(s)) = change_of(b.set, b.trash, b.ranks) else {
            panic!("a status change");
        };
        assert_eq!(s.ranks.get(&3), Some(&1536.5));
        let refused = parse(json!({ "numbers": [3], "trash": true, "ranks": { "3": 1 } }));
        assert!(matches!(refused, Err(Error::Invalid(_))));
    }
}
