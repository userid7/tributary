//! Port contract tests for the people picker and sign-in links. Run from `contract::run`.

use crate::store::NewUser;
use crate::store::sqlite::Db;

pub async fn run(open: &impl Fn() -> Db) {
    search_people_matches_prefix_and_substring_and_skips_deactivated(open).await;
    welcome_links_store_a_hash_replace_unused_ones_and_use_once(open).await;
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

async fn welcome_links_store_a_hash_replace_unused_ones_and_use_once(open: &impl Fn() -> Db) {
    let db = open();
    let (ann, ben) = db
        .write(|tx| {
            Ok((
                tx.create_user(&new_user("ann", "Ann"))?,
                tx.create_user(&new_user("ben", "Ben"))?,
            ))
        })
        .await
        .unwrap();
    let (h1, h2, h3) = ([1u8; 32], [2u8; 32], [3u8; 32]);
    db.write(move |tx| {
        tx.replace_welcome_link(ann, &h1, 100, 1000)?;
        tx.replace_welcome_link(ben, &h3, 100, 1000)
    })
    .await
    .unwrap();
    let link = db
        .read(move |tx| tx.welcome_link(&h1))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (link.user_id, link.created_at, link.expires_at, link.used_at),
        (ann, 100, 1000, None)
    );
    assert!(
        db.read(|tx| tx.welcome_link(&[9u8; 32]))
            .await
            .unwrap()
            .is_none()
    );

    // A second link for ann deletes her unused first one and leaves ben's alone.
    db.write(move |tx| tx.replace_welcome_link(ann, &h2, 200, 2000))
        .await
        .unwrap();
    assert!(
        db.read(move |tx| tx.welcome_link(&h1))
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        db.read(move |tx| tx.welcome_link(&h3))
            .await
            .unwrap()
            .is_some()
    );
    let second = db
        .read(move |tx| tx.welcome_link(&h2))
        .await
        .unwrap()
        .unwrap();

    // Using marks it once; a second use reports false and keeps the first time.
    let id = second.id;
    assert!(
        db.write(move |tx| tx.use_welcome_link(id, 300))
            .await
            .unwrap()
    );
    assert!(
        !db.write(move |tx| tx.use_welcome_link(id, 400))
            .await
            .unwrap()
    );
    let used = db
        .read(move |tx| tx.welcome_link(&h2))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(used.used_at, Some(300));

    // A used link stays as a record when a newer one is made.
    let h4 = [4u8; 32];
    db.write(move |tx| tx.replace_welcome_link(ann, &h4, 500, 5000))
        .await
        .unwrap();
    assert!(
        db.read(move |tx| tx.welcome_link(&h2))
            .await
            .unwrap()
            .is_some()
    );
}
