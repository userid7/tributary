//! Port contract tests for the people picker and sign-in links. Run from `contract::run`.

use crate::store::NewUser;
use crate::store::sqlite::Db;

pub async fn run(open: &impl Fn() -> Db) {
    search_people_matches_prefix_and_substring_and_skips_deactivated(open).await;
}

fn new_user(username: &str, display_name: &str) -> NewUser {
    NewUser {
        username: username.into(),
        display_name: display_name.into(),
        password_hash: "h".into(),
        is_site_admin: false,
        must_change_password: false,
        created_at: 100,
    }
}

async fn search_people_matches_prefix_and_substring_and_skips_deactivated(open: &impl Fn() -> Db) {
    let db = open();
    db.write(|tx| {
        tx.create_user(&new_user("alice", "Alice Admin"))?;
        tx.create_user(&new_user("bob", "Albie Viewer"))?;
        tx.create_user(&new_user("carol", "Carol Mallory"))?;
        let dave = tx.create_user(&new_user("dave", "Al Deactivated"))?;
        tx.create_user(&new_user("pct-user", "100% Sure"))?;
        tx.set_deactivated(dave, Some(105))
    })
    .await
    .unwrap();
    let names = |hits: Vec<crate::store::Person>| -> Vec<String> {
        hits.into_iter().map(|p| p.username).collect()
    };

    // Case-insensitive; starts-with first (alice, bob), then contains ("Mallory"); no dave.
    let al = db
        .read(|tx| tx.search_people(Some("AL"), 10))
        .await
        .unwrap();
    assert_eq!(names(al), ["alice", "bob", "carol"]);
    // Contains, on the username too.
    let ol = db
        .read(|tx| tx.search_people(Some("aro"), 10))
        .await
        .unwrap();
    assert_eq!(names(ol), ["carol"]);
    // No query: everyone active by username; the limit applies.
    let all = db.read(|tx| tx.search_people(None, 10)).await.unwrap();
    assert_eq!(names(all), ["alice", "bob", "carol", "pct-user"]);
    let two = db.read(|tx| tx.search_people(Some(" "), 2)).await.unwrap();
    assert_eq!(two.len(), 2);
    // LIKE wildcards in the text are literal.
    let pct = db.read(|tx| tx.search_people(Some("%"), 10)).await.unwrap();
    assert_eq!(names(pct), ["pct-user"]);
    let us = db.read(|tx| tx.search_people(Some("_"), 10)).await.unwrap();
    assert!(us.is_empty());
    let hit = db
        .read(|tx| tx.search_people(Some("Albie"), 10))
        .await
        .unwrap();
    assert_eq!(hit[0].display_name, "Albie Viewer");
}
