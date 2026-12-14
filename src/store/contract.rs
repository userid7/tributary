use crate::domain::{Error, SpaceId, UserId};
use crate::store::sqlite::Db;
use crate::store::{NewSpace, NewUser, PageWrite, Saved, Tx};

pub fn run(open: impl Fn() -> Db) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime");

    rt.block_on(async {
        migrate_twice_is_noop(&open).await;
        read_rejects_write(&open).await;
        write_rolls_back_on_err(&open).await;
        save_and_read_page(&open).await;
        stale_base_version_returns_conflict_and_changes_nothing(&open).await;
        set_deleted_hides_page_from_page_and_tree(&open).await;
    });
}

async fn seed_user_and_space(db: &Db) -> (UserId, SpaceId) {
    db.write(|tx| {
        let user = tx.create_user(&NewUser {
            username: "alice".into(),
            display_name: "Alice".into(),
            password_hash: "hash".into(),
            is_site_admin: true,
            created_at: 100,
        })?;
        let space = tx.create_space(&NewSpace {
            key: "eng".into(),
            name: "Engineering".into(),
            created_at: 100,
        })?;
        Ok((user, space))
    })
    .await
    .expect("seed user and space")
}

fn new_page(space_id: SpaceId, actor_id: UserId, title: &str, body: &str) -> PageWrite {
    PageWrite {
        id: None,
        space_id,
        parent_id: None,
        position: 0,
        slug: title.to_lowercase().replace(' ', "-"),
        title: title.into(),
        body: body.into(),
        base_version: None,
        actor_id,
        via: Some("test".into()),
        summary: "initial".into(),
        now: 100,
    }
}

async fn migrate_twice_is_noop(open: &impl Fn() -> Db) {
    let db = open();
    db.migrate().expect("first migrate");
    db.migrate().expect("second migrate");
    let (_user, _space) = seed_user_and_space(&db).await;
}

async fn read_rejects_write(open: &impl Fn() -> Db) {
    let db = open();
    let err = db
        .read(|tx| {
            tx.create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                created_at: 100,
            })
        })
        .await
        .expect_err("write inside read must fail");

    assert!(
        matches!(err, Error::Storage(_)),
        "expected Storage error, got {err:?}"
    );
}

async fn write_rolls_back_on_err(open: &impl Fn() -> Db) {
    let db = open();
    let (user, space) = seed_user_and_space(&db).await;

    let err = db
        .write(move |tx| {
            let _saved = tx.save_page(&new_page(space, user, "Draft", "hello"))?;
            Err::<Saved, _>(Error::Invalid("abort"))
        })
        .await
        .expect_err("closure returned Err");
    assert!(matches!(err, Error::Invalid("abort")));

    let tree = db.read(move |tx| tx.tree(space)).await.unwrap();
    assert!(tree.is_empty(), "rolled back write must leave no rows");

    // Re-inserting the same title succeeds because the previous write rolled back.
    let saved = db
        .write(move |tx| tx.save_page(&new_page(space, user, "Draft", "hello")))
        .await
        .expect("re-insert after rollback");
    assert_eq!(saved.version, 1);
}

async fn save_and_read_page(open: &impl Fn() -> Db) {
    let db = open();
    let (user, space) = seed_user_and_space(&db).await;

    let saved = db
        .write(move |tx: &mut dyn Tx| tx.save_page(&new_page(space, user, "Home", "# Welcome")))
        .await
        .expect("save v1");
    assert_eq!(saved.version, 1);

    let page = db
        .read(move |tx| tx.page(saved.id))
        .await
        .expect("read page")
        .expect("page exists");
    assert_eq!(page.id, saved.id);
    assert_eq!(page.space_id, space);
    assert_eq!(page.title, "Home");
    assert_eq!(page.slug, "home");
    assert_eq!(page.body, "# Welcome");
    assert_eq!(page.version, 1);
    assert_eq!(page.created_by, user);
    assert_eq!(page.updated_by, user);
    assert_eq!(page.updated_via.as_deref(), Some("test"));

    let updated = db
        .write(move |tx| {
            tx.save_page(&PageWrite {
                id: Some(saved.id),
                space_id: space,
                parent_id: None,
                position: 0,
                slug: "home-v2".into(),
                title: "Home v2".into(),
                body: "# Updated".into(),
                base_version: Some(1),
                actor_id: user,
                via: None,
                summary: "edit".into(),
                now: 200,
            })
        })
        .await
        .expect("save v2");
    assert_eq!(updated.id, saved.id);
    assert_eq!(updated.version, 2);

    let page2 = db.read(move |tx| tx.page(saved.id)).await.unwrap().unwrap();
    assert_eq!(page2.title, "Home v2");
    assert_eq!(page2.body, "# Updated");
    assert_eq!(page2.version, 2);
    assert_eq!(page2.updated_at, 200);
    assert_eq!(page2.updated_via, None);
}

async fn stale_base_version_returns_conflict_and_changes_nothing(open: &impl Fn() -> Db) {
    let db = open();
    let (user, space) = seed_user_and_space(&db).await;

    let v1 = db
        .write(move |tx| tx.save_page(&new_page(space, user, "Doc", "v1")))
        .await
        .unwrap();
    let v2 = db
        .write(move |tx| {
            tx.save_page(&PageWrite {
                id: Some(v1.id),
                space_id: space,
                parent_id: None,
                position: 0,
                slug: "doc".into(),
                title: "Doc".into(),
                body: "v2".into(),
                base_version: Some(1),
                actor_id: user,
                via: None,
                summary: "update".into(),
                now: 200,
            })
        })
        .await
        .unwrap();
    assert_eq!(v2.version, 2);

    let err = db
        .write(move |tx| {
            tx.save_page(&PageWrite {
                id: Some(v1.id),
                space_id: space,
                parent_id: None,
                position: 0,
                slug: "stale".into(),
                title: "Stale Title".into(),
                body: "stale body".into(),
                base_version: Some(1),
                actor_id: user,
                via: None,
                summary: "stale".into(),
                now: 300,
            })
        })
        .await
        .expect_err("stale base_version must conflict");

    assert!(
        matches!(err, Error::Conflict { current: 2 }),
        "expected Conflict {{ current: 2 }}, got {err:?}"
    );

    let page = db
        .read(move |tx| tx.page(v1.id))
        .await
        .unwrap()
        .expect("page still exists");
    assert_eq!(page.title, "Doc");
    assert_eq!(page.body, "v2");
    assert_eq!(page.version, 2);
}

async fn set_deleted_hides_page_from_page_and_tree(open: &impl Fn() -> Db) {
    let db = open();
    let (user, space) = seed_user_and_space(&db).await;

    let (p1, p2) = db
        .write(move |tx| {
            let p1 = tx.save_page(&new_page(space, user, "Keep", "keep"))?;
            let p2 = tx.save_page(&new_page(space, user, "Trash", "trash"))?;
            Ok((p1.id, p2.id))
        })
        .await
        .unwrap();

    db.write(move |tx| tx.set_deleted(p2, Some(user), 300))
        .await
        .expect("soft delete p2");

    let missing = db.read(move |tx| tx.page(p2)).await.unwrap();
    assert!(missing.is_none(), "deleted page must be hidden from page()");

    let kept = db.read(move |tx| tx.page(p1)).await.unwrap();
    assert!(kept.is_some());

    let tree = db.read(move |tx| tx.tree(space)).await.unwrap();
    assert_eq!(tree.len(), 1);
    assert_eq!(tree[0].id, p1);
    assert_eq!(tree[0].title, "Keep");
}
