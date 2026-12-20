//! Port contract tests for tickets (SPEC section 17). Run from `contract::run` against every adapter.

use crate::domain::{PageId, SpaceId, UserId};
use crate::store::sqlite::Db;
use crate::store::{NewSpace, NewUser, PageKind, PageWrite, SearchQuery};

pub async fn run(open: &impl Fn() -> Db) {
    ticket_pages_stay_out_of_the_tree_and_the_title_rule(open).await;
}

async fn seed(db: &Db) -> (UserId, SpaceId) {
    db.write(|tx| {
        let user = tx.create_user(&NewUser {
            username: "alice".into(),
            display_name: "Alice".into(),
            password_hash: "hash".into(),
            is_site_admin: true,
            must_change_password: false,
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
    .expect("seed")
}

fn write(space: SpaceId, actor: UserId, title: &str, body: &str) -> PageWrite {
    PageWrite {
        id: None,
        space_id: space,
        parent_id: None,
        position: 0,
        slug: title.to_lowercase().replace(' ', "-"),
        title: title.into(),
        body: body.into(),
        base_version: None,
        actor_id: actor,
        via: None,
        summary: String::new(),
        now: 100,
    }
}

async fn ticket_pages_stay_out_of_the_tree_and_the_title_rule(open: &impl Fn() -> Db) {
    let db = open();
    let (user, space) = seed(&db).await;
    let (page, t1, t2) = db
        .write(move |tx| {
            let page = tx.save_page(&write(space, user, "Login bug", "plain"))?;
            let t1 = tx.save_page_kind(
                &write(space, user, "Login bug", "zebrafish one"),
                PageKind::Ticket,
            )?;
            let t2 = tx.save_page_kind(
                &write(space, user, "Login bug", "zebrafish two"),
                PageKind::Ticket,
            )?;
            Ok((page.id, t1.id, t2.id))
        })
        .await
        .expect("two tickets may share a title with a page");
    assert_ne!(t1, t2);

    let (tree, by_title, kind1, kind_page): (Vec<PageId>, Option<PageId>, PageKind, PageKind) = db
        .read(move |tx| {
            Ok((
                tx.tree(space)?.into_iter().map(|n| n.id).collect(),
                tx.page_by_title(space, "Login bug")?.map(|n| n.id),
                tx.page(t1)?.expect("ticket page").kind,
                tx.page(page)?.expect("page").kind,
            ))
        })
        .await
        .unwrap();
    assert_eq!(tree, vec![page], "tickets are not in the tree");
    assert_eq!(by_title, Some(page), "title lookup finds the page only");
    assert_eq!(kind1, PageKind::Ticket);
    assert_eq!(kind_page, PageKind::Page);

    // They stay in full-text search.
    let hits = db
        .read(move |tx| {
            tx.search(&SearchQuery {
                user_id: user,
                site_admin: true,
                fts_expr: "\"zebrafish\"".into(),
                space_key: None,
                limit: 10,
                offset: 0,
                partial_terms: Vec::new(),
            })
        })
        .await
        .unwrap();
    assert_eq!(hits.len(), 2);

    // A page may not take another page's title; the rule still holds for pages.
    let err = db
        .write(move |tx| tx.save_page(&write(space, user, "Login bug", "again")))
        .await
        .expect_err("duplicate page title");
    assert!(matches!(err, crate::domain::Error::Invalid(_)));
}
