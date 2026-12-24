use crate::domain::{CommentId, Error, PageId, SpaceId, UserId};
use crate::store::sqlite::Db;
use crate::store::{
    AuditQuery, CommentSearchQuery, NewAttachment, NewAuditEvent, NewComment, NewGroup, NewSpace,
    NewUser, PageWrite, RecentQuery, Saved, SearchQuery, Session, TitleQuery, Tx, UserQuery,
    UserStatusFilter,
};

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
        page_version_returns_each_saved_body(&open).await;
        list_versions_orders_newest_first_and_paginates(&open).await;
        set_deleted_hides_page_from_page_and_tree(&open).await;
        template_flag_marks_lists_and_follows_the_page(&open).await;
        comment_anchor_and_resolved_state_round_trip(&open).await;
        title_lookup_ancestors_and_links(&open).await;
        move_page_updates_parent_and_keeps_positions_dense(&open).await;
        users_login_state_and_sessions(&open).await;
        audit_is_append_only_and_newest_first(&open).await;
        spaces_roles_and_visibility(&open).await;
        space_members_admins_and_details(&open).await;
        profile_password_and_other_sessions(&open).await;
        users_list_search_filter_cursor_and_summary(&open).await;
        site_admin_flag_and_delete_all_sessions(&open).await;
        groups_membership_and_effective_roles(&open).await;
        audit_query_filters_and_cursor(&open).await;
        search_visibility_ranking_and_live_index(&open).await;
        search_vocab_lookups(&open).await;
        recent_changes_respects_visibility_soft_deletes_and_cursor(&open).await;
        recent_changes_filtered_supports_space_and_since(&open).await;
        backlinks_enforces_visibility_and_live_pages(&open).await;
        mentioned_in_enforces_visibility_exclusions_and_plain_text(&open).await;
        page_trash_subtree_list_restore_and_purge(&open).await;
        space_delete_list_and_restore(&open).await;
        api_tokens_store_only_the_hash_and_track_use(&open).await;
        find_titles_respects_visibility_ordering_and_parent_path(&open).await;
        attachments_rows_trash_and_visibility(&open).await;
        comments_crud_soft_delete_and_search(&open).await;
        watches_are_idempotent_counted_and_filtered_by_visibility(&open).await;
        notifications_fan_out_collapse_inbox_and_visibility(&open).await;
        notifications_direct_recipients_and_precedence(&open).await;
        notifications_carry_others_count_and_comment_snippet(&open).await;
        users_by_names_and_space_mention_targets(&open).await;
        space_people_filters_prefix_orders_can_see_first_and_skips_deactivated(&open).await;
        super::contract_people::run(&open).await;
        super::contract_tickets::run(&open).await;
    });
}

async fn seed_user_and_space(db: &Db) -> (UserId, SpaceId) {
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
                must_change_password: false,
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

async fn page_version_returns_each_saved_body(open: &impl Fn() -> Db) {
    let db = open();
    let (user, space) = seed_user_and_space(&db).await;
    let v1 = db
        .write(move |tx| tx.save_page(&new_page(space, user, "Doc", "first body")))
        .await
        .unwrap();
    db.write(move |tx| {
        tx.save_page(&PageWrite {
            id: Some(v1.id),
            base_version: Some(1),
            body: "second body".into(),
            ..new_page(space, user, "Doc", "")
        })
    })
    .await
    .unwrap();
    let id = v1.id;
    let (one, two, three) = db
        .read(move |tx| {
            Ok((
                tx.page_version(id, 1)?,
                tx.page_version(id, 2)?,
                tx.page_version(id, 3)?,
            ))
        })
        .await
        .unwrap();
    let one = one.expect("version 1");
    assert_eq!(
        (
            one.body.as_str(),
            one.author_id,
            one.author_name.as_str(),
            one.summary.as_str()
        ),
        ("first body", user, "Alice", "initial")
    );
    assert_eq!(two.expect("version 2").body, "second body");
    assert!(three.is_none());
}

async fn list_versions_orders_newest_first_and_paginates(open: &impl Fn() -> Db) {
    let db = open();
    let (alice, space) = seed_user_and_space(&db).await;
    let bob = db
        .write(|tx| {
            tx.create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })
        })
        .await
        .unwrap();

    let id = db
        .write(move |tx| {
            let p1 = tx.save_page(&new_page(space, alice, "Doc", "v1"))?;
            tx.save_page(&PageWrite {
                id: Some(p1.id),
                base_version: Some(1),
                actor_id: bob,
                via: Some("Claude Code".into()),
                summary: "second edit".into(),
                now: 200,
                ..new_page(space, bob, "Doc", "v2")
            })?;
            tx.save_page(&PageWrite {
                id: Some(p1.id),
                base_version: Some(2),
                actor_id: alice,
                via: None,
                summary: "third edit".into(),
                now: 300,
                ..new_page(space, alice, "Doc v3", "v3")
            })?;
            Ok(p1.id)
        })
        .await
        .unwrap();

    let first_two = db
        .read(move |tx| tx.list_versions(id, None, 2))
        .await
        .unwrap();
    assert_eq!(first_two.len(), 2);
    assert_eq!(
        (
            first_two[0].version,
            first_two[0].title.as_str(),
            first_two[0].author_name.as_str(),
            first_two[0].via.as_deref(),
            first_two[0].summary.as_str(),
            first_two[0].created_at,
        ),
        (3, "Doc v3", "Alice", None, "third edit", 300)
    );
    assert_eq!(
        (
            first_two[1].version,
            first_two[1].author_name.as_str(),
            first_two[1].via.as_deref(),
            first_two[1].summary.as_str(),
            first_two[1].created_at,
        ),
        (2, "Bob", Some("Claude Code"), "second edit", 200)
    );

    let older = db
        .read(move |tx| tx.list_versions(id, Some(2), 2))
        .await
        .unwrap();
    assert_eq!(older.len(), 1);
    assert_eq!(older[0].version, 1);
    assert_eq!(older[0].author_name, "Alice");
    assert_eq!(older[0].summary, "initial");

    assert!(
        db.read(move |tx| tx.list_versions(id, Some(1), 2))
            .await
            .unwrap()
            .is_empty()
    );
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

async fn template_flag_marks_lists_and_follows_the_page(open: &impl Fn() -> Db) {
    let db = open();
    let (user, space) = seed_user_and_space(&db).await;
    let (b, a, gone) = db
        .write(move |tx| {
            let b = tx.save_page(&new_page(space, user, "beta", "B body"))?.id;
            let a = tx.save_page(&new_page(space, user, "Alpha", "A body"))?.id;
            let gone = tx.save_page(&new_page(space, user, "Gone", "G body"))?.id;
            Ok((b, a, gone))
        })
        .await
        .unwrap();

    // Nothing is a template until marked; an unknown id is not found.
    assert!(
        db.read(move |tx| tx.template_pages(space))
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        !db.write(move |tx| tx.set_template(PageId(9999), true))
            .await
            .unwrap()
    );
    for id in [b, a, gone] {
        assert!(db.write(move |tx| tx.set_template(id, true)).await.unwrap());
    }
    db.write(move |tx| tx.set_deleted(gone, Some(user), 300))
        .await
        .unwrap();

    // Listed by title without regard to case, live pages only, with their bodies.
    let list = db.read(move |tx| tx.template_pages(space)).await.unwrap();
    assert_eq!(
        list.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(),
        ["Alpha", "beta"]
    );
    assert_eq!(list[0].body, "A body");

    // The page and the tree carry the flag, and it can be cleared.
    assert!(
        db.read(move |tx| tx.page(a))
            .await
            .unwrap()
            .unwrap()
            .template
    );
    let tree = db.read(move |tx| tx.tree(space)).await.unwrap();
    assert!(tree.iter().all(|n| n.template));
    assert!(db.write(move |tx| tx.set_template(a, false)).await.unwrap());
    assert!(
        !db.read(move |tx| tx.page(a))
            .await
            .unwrap()
            .unwrap()
            .template
    );
    assert_eq!(
        db.read(move |tx| tx.template_pages(space))
            .await
            .unwrap()
            .len(),
        1
    );
}

async fn comment_anchor_and_resolved_state_round_trip(open: &impl Fn() -> Db) {
    let db = open();
    let (user, space) = seed_user_and_space(&db).await;
    let page = db
        .write(move |tx| Ok(tx.save_page(&new_page(space, user, "Runbook", "steps"))?.id))
        .await
        .unwrap();
    let anchor = r#"{"quote":"steps","prefix":"","suffix":""}"#;
    let (anchored, plain) = db
        .write(move |tx| {
            let mk = |anchor: Option<String>, now| NewComment {
                page_id: page,
                parent_id: None,
                author_id: user,
                via: None,
                body: "why".into(),
                anchor,
                now,
            };
            Ok((
                tx.add_comment(&mk(Some(anchor.into()), 200))?,
                tx.add_comment(&mk(None, 210))?,
            ))
        })
        .await
        .unwrap();

    let list = db.read(move |tx| tx.comments(page)).await.unwrap();
    assert_eq!(list[0].anchor.as_deref(), Some(anchor));
    assert_eq!((list[0].resolved_at, list[0].resolved_by), (None, None));
    assert_eq!(list[1].anchor, None);

    // Resolve stores who and when; reopening clears both; a missing or deleted comment answers false.
    assert!(
        db.write(move |tx| tx.set_comment_resolved(anchored, Some((user, 300))))
            .await
            .unwrap()
    );
    let one = db
        .read(move |tx| tx.comment(anchored))
        .await
        .unwrap()
        .unwrap();
    assert_eq!((one.resolved_at, one.resolved_by), (Some(300), Some(user)));
    assert!(
        db.write(move |tx| tx.set_comment_resolved(anchored, None))
            .await
            .unwrap()
    );
    let one = db
        .read(move |tx| tx.comment(anchored))
        .await
        .unwrap()
        .unwrap();
    assert_eq!((one.resolved_at, one.resolved_by), (None, None));
    assert!(
        !db.write(move |tx| tx.set_comment_resolved(CommentId(9999), None))
            .await
            .unwrap()
    );
    db.write(move |tx| tx.delete_comment(plain, 400))
        .await
        .unwrap();
    assert!(
        !db.write(move |tx| tx.set_comment_resolved(plain, Some((user, 500))))
            .await
            .unwrap()
    );
}

async fn users_login_state_and_sessions(open: &impl Fn() -> Db) {
    let db = open();
    let (alice, _space) = seed_user_and_space(&db).await;

    let (found, missing, by_id) = db
        .write(move |tx| {
            Ok((
                tx.user_by_name("alice")?,
                tx.user_by_name("nobody")?,
                tx.user(alice)?,
            ))
        })
        .await
        .unwrap();
    let found = found.expect("alice by name");
    assert_eq!(found.id, alice);
    assert_eq!(found.display_name, "Alice");
    assert!(found.is_site_admin);
    assert_eq!((found.failed_logins, found.locked_until), (0, None));
    assert!(missing.is_none());
    assert_eq!(by_id, Some(found));

    db.write(move |tx| tx.set_login_state(alice, 3, Some(500)))
        .await
        .unwrap();
    let u = db.read(move |tx| tx.user(alice)).await.unwrap().unwrap();
    assert_eq!((u.failed_logins, u.locked_until), (3, Some(500)));

    db.write(move |tx| tx.set_deactivated(alice, Some(600)))
        .await
        .unwrap();
    let u = db.read(move |tx| tx.user(alice)).await.unwrap().unwrap();
    assert_eq!(u.deactivated_at, Some(600));

    let hash = [7u8; 32];
    let s = Session {
        id_hash: hash,
        user_id: alice,
        created_at: 10,
        expires_at: 20,
    };
    let s2 = s.clone();
    db.write(move |tx| tx.create_session(&s2)).await.unwrap();
    assert_eq!(db.read(move |tx| tx.session(&hash)).await.unwrap(), Some(s));
    db.write(move |tx| tx.delete_session(&hash)).await.unwrap();
    assert_eq!(db.read(move |tx| tx.session(&hash)).await.unwrap(), None);
}

async fn audit_is_append_only_and_newest_first(open: &impl Fn() -> Db) {
    let db = open();
    let (alice, _space) = seed_user_and_space(&db).await;
    let event = |at: i64, action: &str, actor: Option<UserId>, ip: Option<&str>| NewAuditEvent {
        space_id: None,
        at,
        actor_id: actor,
        actor_via: actor.is_none().then(|| "cli".to_string()),
        actor_client: None,
        action: action.into(),
        target_type: Some("user".into()),
        target_id: Some(alice.0),
        detail: "{}".into(),
        ip: ip.map(String::from),
    };
    let (a, b) = (
        event(1, "user.created", None, None),
        event(2, "auth.login", Some(alice), Some("10.0.0.1")),
    );
    let (a2, b2) = (a.clone(), b.clone());
    db.write(move |tx| {
        tx.audit(&a2)?;
        tx.audit(&b2)
    })
    .await
    .unwrap();

    let events = db.read(|tx| tx.audit_events(10)).await.unwrap();
    assert_eq!(
        events.iter().map(|e| e.event.clone()).collect::<Vec<_>>(),
        vec![b, a]
    );
    assert_eq!(db.read(|tx| tx.audit_events(1)).await.unwrap().len(), 1);
}

// ---- spaces: roles and visibility ----

pub async fn spaces_roles_and_visibility(open: &impl Fn() -> Db) {
    use crate::domain::spaces::Role;
    let db = open();
    let (alice, eng) = seed_user_and_space(&db).await;
    let bob = db
        .write(|tx| {
            let bob = tx.create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            tx.create_space(&NewSpace {
                key: "ops".into(),
                name: "operations".into(),
                created_at: 100,
            })?;
            Ok(bob)
        })
        .await
        .unwrap();

    assert!(db.read(|tx| tx.space_key_taken("eng")).await.unwrap());
    assert!(!db.read(|tx| tx.space_key_taken("nope")).await.unwrap());
    let dup = db
        .write(|tx| {
            tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Again".into(),
                created_at: 1,
            })
        })
        .await;
    assert!(matches!(dup, Err(Error::Invalid(_))), "key is unique");

    // No roles yet: bob sees nothing, a site admin sees everything, ordered by name ignoring case.
    assert!(
        db.read(move |tx| tx.spaces_for(bob, false))
            .await
            .unwrap()
            .is_empty()
    );
    let all = db.read(move |tx| tx.spaces_for(alice, true)).await.unwrap();
    let keys: Vec<_> = all.iter().map(|v| v.space.key.as_str()).collect();
    assert_eq!(keys, ["eng", "ops"]);
    assert!(all.iter().all(|v| v.role == Role::Admin));

    // A direct role is replaced, not duplicated.
    db.write(move |tx| {
        tx.set_user_role(eng, bob, Role::Viewer)?;
        tx.set_user_role(eng, bob, Role::Editor)
    })
    .await
    .unwrap();
    let mine = db.read(move |tx| tx.spaces_for(bob, false)).await.unwrap();
    assert_eq!(mine.len(), 1);
    assert_eq!((mine[0].space.id, mine[0].role), (eng, Role::Editor));

    // space_for: role, hidden space and empty key.
    let v = db
        .read(move |tx| tx.space_for(bob, false, "eng"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(v.role, Role::Editor);
    assert!(
        db.read(move |tx| tx.space_for(bob, false, "ops"))
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        db.read(move |tx| tx.space_for(bob, false, ""))
            .await
            .unwrap()
            .is_none()
    );
}

async fn space_members_admins_and_details(open: &impl Fn() -> Db) {
    use crate::domain::spaces::Role;
    let db = open();
    let (alice, eng) = seed_user_and_space(&db).await;
    let bob = db
        .write(|tx| {
            tx.create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })
        })
        .await
        .unwrap();

    // Nobody holds a role row yet: no admins, no members. The site admin flag does not count.
    assert_eq!(
        db.read(move |tx| tx.space_admin_count(eng)).await.unwrap(),
        0
    );
    assert!(
        db.read(move |tx| tx.space_members(eng))
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        db.read(move |tx| tx.user_role(eng, bob)).await.unwrap(),
        None
    );

    db.write(move |tx| {
        tx.set_user_role(eng, alice, Role::Admin)?;
        tx.set_user_role(eng, bob, Role::Viewer)
    })
    .await
    .unwrap();
    assert_eq!(
        db.read(move |tx| tx.space_admin_count(eng)).await.unwrap(),
        1
    );
    assert_eq!(
        db.read(move |tx| tx.user_role(eng, bob)).await.unwrap(),
        Some(Role::Viewer)
    );
    let members = db.read(move |tx| tx.space_members(eng)).await.unwrap();
    let got: Vec<_> = members
        .iter()
        .map(|m| (m.username.as_str(), m.direct, m.role, m.groups.len()))
        .collect();
    assert_eq!(
        got,
        [
            ("alice", Some(Role::Admin), Role::Admin, 0),
            ("bob", Some(Role::Viewer), Role::Viewer, 0)
        ]
    );

    // A deactivated user is neither a member nor an admin.
    db.write(move |tx| tx.set_deactivated(alice, Some(5)))
        .await
        .unwrap();
    assert_eq!(
        db.read(move |tx| tx.space_admin_count(eng)).await.unwrap(),
        0
    );
    assert_eq!(
        db.read(move |tx| tx.space_members(eng))
            .await
            .unwrap()
            .len(),
        1
    );
    db.write(move |tx| tx.set_deactivated(alice, None))
        .await
        .unwrap();

    // Removing a role row reports whether there was one.
    assert!(
        db.write(move |tx| tx.remove_user_role(eng, bob))
            .await
            .unwrap()
    );
    assert!(
        !db.write(move |tx| tx.remove_user_role(eng, bob))
            .await
            .unwrap()
    );
    assert_eq!(
        db.read(move |tx| tx.user_role(eng, bob)).await.unwrap(),
        None
    );

    db.write(move |tx| tx.update_space(eng, "Platform", "All the plumbing"))
        .await
        .unwrap();
    let v = db
        .read(move |tx| tx.space_for(alice, true, "eng"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (
            v.space.name.as_str(),
            v.space.description.as_str(),
            v.space.key.as_str()
        ),
        ("Platform", "All the plumbing", "eng")
    );
}

async fn profile_password_and_other_sessions(open: &impl Fn() -> Db) {
    let db = open();
    let (alice, _space) = seed_user_and_space(&db).await;
    let session = |n: u8, user: UserId| Session {
        id_hash: [n; 32],
        user_id: user,
        created_at: 1,
        expires_at: 1000,
    };

    let bob = db
        .write(move |tx| {
            let bob = tx.create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            for n in 1..=3 {
                tx.create_session(&session(n, alice))?;
            }
            tx.create_session(&session(9, bob))?;
            tx.set_profile(alice, "Alice A", Some("alice@example.com"))?;
            tx.set_password(alice, "new-hash", true)?;
            Ok(bob)
        })
        .await
        .unwrap();

    let u = db.read(move |tx| tx.user(alice)).await.unwrap().unwrap();
    assert_eq!(
        (
            u.display_name.as_str(),
            u.email.as_deref(),
            u.password_hash.as_str()
        ),
        ("Alice A", Some("alice@example.com"), "new-hash")
    );
    assert!(u.must_change_password);

    let ended = db
        .write(move |tx| {
            tx.set_password(alice, "newer-hash", false)?;
            tx.set_profile(alice, "Alice A", None)?;
            tx.delete_other_sessions(alice, &[2; 32])
        })
        .await
        .unwrap();
    assert_eq!(ended, 2);
    let (kept, gone, bobs, u) = db
        .read(move |tx| {
            Ok((
                tx.session(&[2; 32])?,
                tx.session(&[1; 32])?,
                tx.session(&[9; 32])?,
                tx.user(alice)?.unwrap(),
            ))
        })
        .await
        .unwrap();
    assert!(
        kept.is_some() && gone.is_none(),
        "only the kept session survives"
    );
    assert!(bobs.is_some(), "other users keep their sessions");
    assert!(!u.must_change_password && u.email.is_none());
    let _ = bob;
}

async fn users_list_search_filter_cursor_and_summary(open: &impl Fn() -> Db) {
    let db = open();
    let (alice, bob, carol, dave) = db
        .write(|tx| {
            let new = |u: &str, d: &str, admin: bool, temp: bool, at: i64| NewUser {
                username: u.into(),
                display_name: d.into(),
                password_hash: "hash".into(),
                is_site_admin: admin,
                must_change_password: temp,
                created_at: at,
            };
            let carol = tx.create_user(&new("carol", "Carol Chen", false, true, 10))?;
            let alice = tx.create_user(&new("alice", "Alice Admin", true, false, 20))?;
            let dave = tx.create_user(&new("dave-100", "Dave 100%", false, false, 30))?;
            let bob = tx.create_user(&new("bob", "Bob Builder", false, true, 40))?;
            tx.set_deactivated(carol, Some(99))?;
            tx.audit(&NewAuditEvent {
                space_id: None,
                at: 200,
                actor_id: Some(alice),
                actor_via: Some("web".into()),
                actor_client: None,
                action: "auth.login".into(),
                target_type: Some("user".into()),
                target_id: Some(alice.0),
                detail: "{}".into(),
                ip: None,
            })?;
            tx.audit(&NewAuditEvent {
                space_id: None,
                at: 350,
                actor_id: Some(alice),
                actor_via: Some("web".into()),
                actor_client: None,
                action: "auth.login".into(),
                target_type: Some("user".into()),
                target_id: Some(alice.0),
                detail: "{}".into(),
                ip: None,
            })?;
            tx.audit(&NewAuditEvent {
                space_id: None,
                at: 500,
                actor_id: Some(alice),
                actor_via: Some("web".into()),
                actor_client: None,
                action: "auth.logout".into(),
                target_type: Some("user".into()),
                target_id: Some(alice.0),
                detail: "{}".into(),
                ip: None,
            })?;
            Ok((alice, bob, carol, dave))
        })
        .await
        .unwrap();

    let names = |rows: &[crate::store::UserSummary]| -> Vec<String> {
        rows.iter().map(|u| u.username.clone()).collect()
    };

    // Stable order by username ascending and cursor pagination across pages.
    let p1 = db
        .read(|tx| {
            tx.list_users(&UserQuery {
                search: None,
                status: UserStatusFilter::All,
                after_username: None,
                limit: 2,
            })
        })
        .await
        .unwrap();
    assert_eq!(names(&p1), ["alice", "bob"]);
    assert_eq!(p1[0].last_login_at, Some(350));
    assert_eq!(p1[1].last_login_at, None);
    assert!(p1[1].must_change_password);

    let p2 = db
        .read(|tx| {
            tx.list_users(&UserQuery {
                search: None,
                status: UserStatusFilter::All,
                after_username: Some("bob".into()),
                limit: 2,
            })
        })
        .await
        .unwrap();
    assert_eq!(names(&p2), ["carol", "dave-100"]);
    assert_eq!(p2[0].deactivated_at, Some(99));

    let p3 = db
        .read(|tx| {
            tx.list_users(&UserQuery {
                search: None,
                status: UserStatusFilter::All,
                after_username: Some("dave-100".into()),
                limit: 2,
            })
        })
        .await
        .unwrap();
    assert!(p3.is_empty());

    // Search by display name or username, escaping LIKE wildcards, combined with status.
    let active_c = db
        .read(|tx| {
            tx.list_users(&UserQuery {
                search: Some("c".into()),
                status: UserStatusFilter::Active,
                after_username: None,
                limit: 10,
            })
        })
        .await
        .unwrap();
    assert_eq!(names(&active_c), ["alice"]);

    let deactivated_c = db
        .read(|tx| {
            tx.list_users(&UserQuery {
                search: Some("CHEN".into()),
                status: UserStatusFilter::Deactivated,
                after_username: None,
                limit: 10,
            })
        })
        .await
        .unwrap();
    assert_eq!(names(&deactivated_c), ["carol"]);

    let literal_pct = db
        .read(|tx| {
            tx.list_users(&UserQuery {
                search: Some("100%".into()),
                status: UserStatusFilter::All,
                after_username: None,
                limit: 10,
            })
        })
        .await
        .unwrap();
    assert_eq!(names(&literal_pct), ["dave-100"]);

    // user_summary_by_name and user_groups.
    let (summary, missing, groups) = db
        .read(move |tx| {
            Ok((
                tx.user_summary_by_name("alice")?,
                tx.user_summary_by_name("nobody")?,
                tx.user_groups(bob)?,
            ))
        })
        .await
        .unwrap();
    let summary = summary.expect("alice summary");
    assert_eq!(
        (summary.id, summary.created_at, summary.last_login_at),
        (alice, 20, Some(350))
    );
    assert!(missing.is_none());
    assert!(groups.is_empty());
    let _ = (carol, dave);
}

async fn site_admin_flag_and_delete_all_sessions(open: &impl Fn() -> Db) {
    let db = open();
    let (alice, _space) = seed_user_and_space(&db).await;
    let bob = db
        .write(|tx| {
            tx.create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })
        })
        .await
        .unwrap();

    assert_eq!(db.read(|tx| tx.active_site_admin_count()).await.unwrap(), 1);
    db.write(move |tx| tx.set_site_admin(bob, true))
        .await
        .unwrap();
    assert!(
        db.read(move |tx| tx.user(bob))
            .await
            .unwrap()
            .unwrap()
            .is_site_admin
    );
    assert_eq!(db.read(|tx| tx.active_site_admin_count()).await.unwrap(), 2);

    // Deactivated site admins are excluded from active_site_admin_count.
    db.write(move |tx| tx.set_deactivated(bob, Some(200)))
        .await
        .unwrap();
    assert_eq!(db.read(|tx| tx.active_site_admin_count()).await.unwrap(), 1);

    db.write(move |tx| {
        for n in 1..=2 {
            tx.create_session(&Session {
                id_hash: [n; 32],
                user_id: bob,
                created_at: 1,
                expires_at: 1000,
            })?;
        }
        tx.create_session(&Session {
            id_hash: [9; 32],
            user_id: alice,
            created_at: 1,
            expires_at: 1000,
        })
    })
    .await
    .unwrap();

    let ended = db.write(move |tx| tx.delete_sessions(bob)).await.unwrap();
    assert_eq!(ended, 2);
    assert!(
        db.read(move |tx| tx.session(&[1; 32]))
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        db.read(move |tx| tx.session(&[2; 32]))
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        db.read(move |tx| tx.session(&[9; 32]))
            .await
            .unwrap()
            .is_some()
    );
}

async fn audit_query_filters_and_cursor(open: &impl Fn() -> Db) {
    let db = open();
    let (alice, eng) = seed_user_and_space(&db).await;
    let (_bob, ops) = db
        .write(move |tx| {
            let bob = tx.create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob Builder".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let ops = tx.create_space(&NewSpace {
                key: "ops".into(),
                name: "Operations".into(),
                created_at: 100,
            })?;
            tx.audit(&NewAuditEvent {
                at: 100,
                actor_id: None,
                actor_via: Some("cli".into()),
                actor_client: None,
                space_id: None,
                action: "user.created".into(),
                target_type: Some("user".into()),
                target_id: Some(bob.0),
                detail: r#"{"username":"bob"}"#.into(),
                ip: None,
            })?;
            tx.audit(&NewAuditEvent {
                at: 200,
                actor_id: Some(alice),
                actor_via: Some("web".into()),
                actor_client: None,
                space_id: Some(eng),
                action: "space.role_granted".into(),
                target_type: Some("space".into()),
                target_id: Some(eng.0),
                detail: r#"{"user":"bob","before":null,"after":"viewer"}"#.into(),
                ip: Some("198.51.100.1".into()),
            })?;
            tx.audit(&NewAuditEvent {
                at: 300,
                actor_id: Some(alice),
                actor_via: Some("web".into()),
                actor_client: None,
                space_id: Some(ops),
                action: "space.updated".into(),
                target_type: Some("space".into()),
                target_id: Some(ops.0),
                detail: r#"{"key":"ops"}"#.into(),
                ip: Some("198.51.100.2".into()),
            })?;
            tx.audit(&NewAuditEvent {
                at: 400,
                actor_id: Some(bob),
                actor_via: Some("web".into()),
                actor_client: None,
                space_id: None,
                action: "auth.login".into(),
                target_type: Some("user".into()),
                target_id: Some(bob.0),
                detail: "{}".into(),
                ip: Some("198.51.100.3".into()),
            })?;
            tx.audit(&NewAuditEvent {
                at: 500,
                actor_id: Some(bob),
                actor_via: Some("web".into()),
                actor_client: None,
                space_id: None,
                action: "auth.login_failed".into(),
                target_type: Some("user".into()),
                target_id: Some(bob.0),
                detail: r#"{"username":"bob","reason":"wrong_password"}"#.into(),
                ip: Some("198.51.100.3".into()),
            })?;
            Ok((bob, ops))
        })
        .await
        .unwrap();

    // Newest first by id and cursor paging.
    let p1 = db
        .read(|tx| {
            tx.query_audit(&AuditQuery {
                limit: 2,
                ..Default::default()
            })
        })
        .await
        .unwrap();
    assert_eq!(
        p1.iter()
            .map(|e| e.event.event.action.as_str())
            .collect::<Vec<_>>(),
        ["auth.login_failed", "auth.login"]
    );
    assert_eq!(p1[0].actor_username.as_deref(), Some("bob"));
    assert_eq!(p1[0].actor_display_name.as_deref(), Some("Bob Builder"));
    assert_eq!(p1[0].target_label.as_deref(), Some("bob"));

    let p2 = db
        .read({
            let before = p1.last().unwrap().event.id;
            move |tx| {
                tx.query_audit(&AuditQuery {
                    before_id: Some(before),
                    limit: 2,
                    ..Default::default()
                })
            }
        })
        .await
        .unwrap();
    assert_eq!(
        p2.iter()
            .map(|e| e.event.event.action.as_str())
            .collect::<Vec<_>>(),
        ["space.updated", "space.role_granted"]
    );
    assert_eq!(p2[0].space_key.as_deref(), Some("ops"));
    assert_eq!(p2[1].space_key.as_deref(), Some("eng"));
    assert_eq!(p2[1].target_label.as_deref(), Some("eng"));

    // Exact action does not match prefix-overlapping action (`auth.login` != `auth.login_failed`).
    let exact = db
        .read(|tx| {
            tx.query_audit(&AuditQuery {
                action: Some("auth.login".into()),
                limit: 10,
                ..Default::default()
            })
        })
        .await
        .unwrap();
    assert_eq!(exact.len(), 1);
    assert_eq!(exact[0].event.event.action, "auth.login");

    // Prefix action matches the whole category.
    let prefix = db
        .read(|tx| {
            tx.query_audit(&AuditQuery {
                action: Some("auth.".into()),
                limit: 10,
                ..Default::default()
            })
        })
        .await
        .unwrap();
    assert_eq!(prefix.len(), 2);

    // Combined actor + space + date range filters.
    let combined = db
        .read(move |tx| {
            tx.query_audit(&AuditQuery {
                action: Some("space".into()),
                actor_id: Some(alice),
                space_id: Some(eng),
                from: Some(150),
                to: Some(250),
                limit: 10,
                ..Default::default()
            })
        })
        .await
        .unwrap();
    assert_eq!(combined.len(), 1);
    assert_eq!(combined[0].event.event.action, "space.role_granted");

    // CLI actor_via filter.
    let cli = db
        .read(|tx| {
            tx.query_audit(&AuditQuery {
                actor_via: Some("cli".into()),
                limit: 10,
                ..Default::default()
            })
        })
        .await
        .unwrap();
    assert_eq!(cli.len(), 1);
    assert_eq!(cli[0].event.event.action, "user.created");

    // space_id_by_key resolves spaces (and unknown returns None).
    assert_eq!(
        db.read(|tx| tx.space_id_by_key("eng")).await.unwrap(),
        Some(eng)
    );
    assert_eq!(
        db.read(|tx| tx.space_id_by_key("ops")).await.unwrap(),
        Some(ops)
    );
    assert_eq!(
        db.read(|tx| tx.space_id_by_key("nope")).await.unwrap(),
        None
    );
}

async fn groups_membership_and_effective_roles(open: &impl Fn() -> Db) {
    use crate::domain::spaces::Role;
    let db = open();
    let (_alice, eng) = seed_user_and_space(&db).await;
    let (bob, cy, ops) = db
        .write(|tx| {
            let bob = tx.create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let cy = tx.create_user(&NewUser {
                username: "cy".into(),
                display_name: "Cy".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let ops = tx.create_space(&NewSpace {
                key: "ops".into(),
                name: "Operations".into(),
                created_at: 100,
            })?;
            Ok((bob, cy, ops))
        })
        .await
        .unwrap();

    // Create groups, enforce unique name ignoring case among live groups.
    let (g_plat, g_leads) = db
        .write(|tx| {
            let p = tx.create_group(&NewGroup {
                name: "Platform".into(),
                description: "Core".into(),
                created_at: 10,
            })?;
            let l = tx.create_group(&NewGroup {
                name: "leads".into(),
                description: String::new(),
                created_at: 11,
            })?;
            Ok((p, l))
        })
        .await
        .unwrap();

    let dup = db
        .write(|tx| {
            tx.create_group(&NewGroup {
                name: "PLATFORM".into(),
                description: String::new(),
                created_at: 12,
            })
        })
        .await;
    assert!(matches!(dup, Err(Error::Invalid(_))));
    assert!(
        db.read(|tx| tx.group_by_name("platform"))
            .await
            .unwrap()
            .is_some()
    );

    // Rename: case-only rename works; collision with another live group fails.
    assert!(
        db.write(move |tx| tx.rename_group(g_leads, "Leads"))
            .await
            .unwrap()
    );
    let collision = db
        .write(move |tx| tx.rename_group(g_leads, "platform"))
        .await;
    assert!(matches!(collision, Err(Error::Invalid(_))));

    // Add & remove members (idempotent add, ordered by username).
    let added = db
        .write(move |tx| {
            let a1 = tx.add_group_member(g_plat, bob)?;
            let a2 = tx.add_group_member(g_plat, bob)?;
            let a3 = tx.add_group_member(g_plat, cy)?;
            let a4 = tx.add_group_member(g_leads, bob)?;
            Ok((a1, a2, a3, a4))
        })
        .await
        .unwrap();
    assert_eq!(added, (true, false, true, true));

    let members = db.read(move |tx| tx.group_members(g_plat)).await.unwrap();
    let names: Vec<_> = members.iter().map(|m| m.username.as_str()).collect();
    assert_eq!(names, ["bob", "cy"]);

    let list = db.read(|tx| tx.list_groups()).await.unwrap();
    let summary: Vec<_> = list
        .iter()
        .map(|g| (g.group.name.as_str(), g.member_count))
        .collect();
    assert_eq!(summary, [("Leads", 1), ("Platform", 2)]);

    // Effective role is the highest of direct role and every live group role.
    db.write(move |tx| {
        tx.set_user_role(eng, bob, Role::Viewer)?;
        tx.set_group_role(eng, g_plat, Role::Editor)?;
        tx.set_group_role(eng, g_leads, Role::Admin)?;
        tx.set_group_role(ops, g_plat, Role::Viewer)?;
        Ok(())
    })
    .await
    .unwrap();

    assert_eq!(
        db.read(move |tx| tx.group_role(eng, g_leads))
            .await
            .unwrap(),
        Some(Role::Admin)
    );
    assert_eq!(
        db.read(move |tx| tx.space_for(bob, false, "eng"))
            .await
            .unwrap()
            .unwrap()
            .role,
        Role::Admin
    );
    assert_eq!(
        db.read(move |tx| tx.space_admin_count(eng)).await.unwrap(),
        1
    );
    let space_groups = db.read(move |tx| tx.space_groups(eng)).await.unwrap();
    assert_eq!(
        space_groups
            .iter()
            .map(|g| (g.name.as_str(), g.role))
            .collect::<Vec<_>>(),
        [("Leads", Role::Admin), ("Platform", Role::Editor)]
    );
    let g_spaces = db.read(move |tx| tx.group_spaces(g_plat)).await.unwrap();
    assert_eq!(
        g_spaces
            .iter()
            .map(|s| (s.space.key.as_str(), s.role))
            .collect::<Vec<_>>(),
        [("eng", Role::Editor), ("ops", Role::Viewer)]
    );

    // Removing a membership stops that group's role from counting immediately.
    assert!(
        db.write(move |tx| tx.remove_group_member(g_leads, bob))
            .await
            .unwrap()
    );
    assert!(
        !db.write(move |tx| tx.remove_group_member(g_leads, bob))
            .await
            .unwrap()
    );
    assert_eq!(
        db.read(move |tx| tx.space_for(bob, false, "eng"))
            .await
            .unwrap()
            .unwrap()
            .role,
        Role::Editor
    );
    assert_eq!(
        db.read(move |tx| tx.space_admin_count(eng)).await.unwrap(),
        0
    );

    // Soft-deleting a group stops its roles from counting and allows reusing its name.
    assert!(
        db.write(move |tx| tx.soft_delete_group(g_plat, 500))
            .await
            .unwrap()
    );
    assert!(
        !db.write(move |tx| tx.soft_delete_group(g_plat, 501))
            .await
            .unwrap()
    );
    assert!(db.read(move |tx| tx.group(g_plat)).await.unwrap().is_none());
    assert!(
        db.read(|tx| tx.group_by_name("Platform"))
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        db.read(move |tx| tx.space_for(bob, false, "eng"))
            .await
            .unwrap()
            .unwrap()
            .role,
        Role::Viewer
    );
    assert!(
        db.read(move |tx| tx.space_for(bob, false, "ops"))
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        db.read(move |tx| tx.space_for(cy, false, "eng"))
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        db.read(move |tx| tx.user_groups(bob))
            .await
            .unwrap()
            .is_empty()
    );

    // Reusing deleted group's name works, and removing a group role reports whether one existed.
    let reused = db
        .write(|tx| {
            tx.create_group(&NewGroup {
                name: "Platform".into(),
                description: String::new(),
                created_at: 600,
            })
        })
        .await
        .unwrap();
    assert_ne!(reused, g_plat);
    assert!(
        db.write(move |tx| tx.remove_group_role(eng, g_leads))
            .await
            .unwrap()
    );
    assert!(
        !db.write(move |tx| tx.remove_group_role(eng, g_leads))
            .await
            .unwrap()
    );
}

async fn title_lookup_ancestors_and_links(open: &impl Fn() -> Db) {
    let db = open();
    let (user, space) = seed_user_and_space(&db).await;
    let (a, b, c) = db
        .write(move |tx| {
            let a = tx.save_page(&new_page(space, user, "A", "a"))?.id;
            let mut w = new_page(space, user, "B", "b");
            w.parent_id = Some(a);
            let b = tx.save_page(&w)?.id;
            let mut w = new_page(space, user, "C", "c");
            w.parent_id = Some(b);
            let c = tx.save_page(&w)?.id;
            Ok((a, b, c))
        })
        .await
        .unwrap();

    let found = db
        .read(move |tx| tx.page_by_title(space, "B"))
        .await
        .unwrap();
    assert_eq!(found.map(|n| n.id), Some(b));
    assert!(
        db.read(move |tx| tx.page_by_title(space, "b"))
            .await
            .unwrap()
            .is_none()
    );

    let up = db.read(move |tx| tx.ancestors(c)).await.unwrap();
    assert_eq!(up.iter().map(|n| n.id).collect::<Vec<_>>(), vec![a, b]);
    assert!(db.read(move |tx| tx.ancestors(a)).await.unwrap().is_empty());

    db.write(move |tx| tx.set_links(c, &[a, b])).await.unwrap();
    db.write(move |tx| tx.set_links(c, &[b, b])).await.unwrap();
    assert_eq!(db.read(move |tx| tx.linked_from(b)).await.unwrap(), vec![c]);
    assert!(
        db.read(move |tx| tx.linked_from(a))
            .await
            .unwrap()
            .is_empty()
    );

    db.write(move |tx| tx.set_deleted(b, None, 5))
        .await
        .unwrap();
    assert!(
        db.read(move |tx| tx.page_by_title(space, "B"))
            .await
            .unwrap()
            .is_none()
    );
}

async fn move_page_updates_parent_and_keeps_positions_dense(open: &impl Fn() -> Db) {
    use crate::domain::PageId;

    let db = open();
    let (user, eng) = seed_user_and_space(&db).await;
    let (ops, a, b, c, a1, a2, a1a, del, other) = db
        .write(move |tx| {
            let ops = tx.create_space(&NewSpace {
                key: "ops".into(),
                name: "Operations".into(),
                created_at: 100,
            })?;
            let mk =
                |tx: &mut dyn Tx, sp: SpaceId, parent: Option<PageId>, pos: i64, title: &str| {
                    let mut w = new_page(sp, user, title, title);
                    w.parent_id = parent;
                    w.position = pos;
                    tx.save_page(&w).map(|s| s.id)
                };
            let a = mk(tx, eng, None, 0, "A")?;
            let b = mk(tx, eng, None, 1, "B")?;
            let c = mk(tx, eng, None, 2, "C")?;
            let a1 = mk(tx, eng, Some(a), 0, "A1")?;
            let a2 = mk(tx, eng, Some(a), 1, "A2")?;
            let a1a = mk(tx, eng, Some(a1), 0, "A1a")?;
            let del = mk(tx, eng, Some(b), 0, "Del")?;
            tx.set_deleted(del, Some(user), 110)?;
            let other = mk(tx, ops, None, 0, "Other")?;
            Ok((ops, a, b, c, a1, a2, a1a, del, other))
        })
        .await
        .unwrap();

    // Move A1 under top level at position 1 (between A and B).
    db.write(move |tx| tx.move_page(a1, None, 1))
        .await
        .expect("move A1 to root pos 1");

    let tree = db.read(move |tx| tx.tree(eng)).await.unwrap();
    let roots: Vec<_> = tree
        .iter()
        .filter(|n| n.parent_id.is_none())
        .map(|n| (n.id, n.position))
        .collect();
    assert_eq!(roots, vec![(a, 0), (a1, 1), (b, 2), (c, 3)]);
    let a_kids: Vec<_> = tree
        .iter()
        .filter(|n| n.parent_id == Some(a))
        .map(|n| (n.id, n.position))
        .collect();
    assert_eq!(a_kids, vec![(a2, 0)]);

    // Moving does not create a new page version.
    let moved = db.read(move |tx| tx.page(a1)).await.unwrap().unwrap();
    assert_eq!(moved.version, 1);
    assert_eq!(moved.parent_id, None);
    assert_eq!(moved.position, 1);

    // Ancestors reflect the new hierarchy.
    let up = db.read(move |tx| tx.ancestors(a1a)).await.unwrap();
    assert_eq!(up.iter().map(|n| n.id).collect::<Vec<_>>(), vec![a1]);
    assert!(
        db.read(move |tx| tx.ancestors(a1))
            .await
            .unwrap()
            .is_empty()
    );

    // Reorder within same parent: move C from pos 3 to pos 0 at root.
    db.write(move |tx| tx.move_page(c, None, 0)).await.unwrap();
    let tree = db.read(move |tx| tx.tree(eng)).await.unwrap();
    let roots: Vec<_> = tree
        .iter()
        .filter(|n| n.parent_id.is_none())
        .map(|n| (n.id, n.position))
        .collect();
    assert_eq!(roots, vec![(c, 0), (a, 1), (a1, 2), (b, 3)]);

    // Move B under A1 with large position clamps to end (after A1a).
    db.write(move |tx| tx.move_page(b, Some(a1), 99))
        .await
        .unwrap();
    let tree = db.read(move |tx| tx.tree(eng)).await.unwrap();
    let roots: Vec<_> = tree
        .iter()
        .filter(|n| n.parent_id.is_none())
        .map(|n| (n.id, n.position))
        .collect();
    assert_eq!(roots, vec![(c, 0), (a, 1), (a1, 2)]);
    let a1_kids: Vec<_> = tree
        .iter()
        .filter(|n| n.parent_id == Some(a1))
        .map(|n| (n.id, n.position))
        .collect();
    assert_eq!(a1_kids, vec![(a1a, 0), (b, 1)]);

    // Refuses missing/deleted pages, self, descendants, cross-space parents, negative position, and read-only tx.
    assert!(matches!(
        db.write(move |tx| tx.move_page(del, None, 0)).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        db.write(move |tx| tx.move_page(PageId(9999), None, 0))
            .await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        db.write(move |tx| tx.move_page(a1, Some(a1), 0)).await,
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        db.write(move |tx| tx.move_page(a1, Some(b), 0)).await,
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        db.write(move |tx| tx.move_page(a1, Some(other), 0)).await,
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        db.write(move |tx| tx.move_page(a1, Some(del), 0)).await,
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        db.write(move |tx| tx.move_page(a1, None, -1)).await,
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        db.read(move |tx| tx.move_page(a1, None, 0)).await,
        Err(Error::Storage(_))
    ));
    let _ = ops;
}

async fn recent_changes_respects_visibility_soft_deletes_and_cursor(open: &impl Fn() -> Db) {
    use crate::domain::spaces::Role;
    let db = open();
    let (alice, eng) = seed_user_and_space(&db).await;
    let (bob, carol, ops, hr, g_eng) = db
        .write(move |tx| {
            let bob = tx.create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let carol = tx.create_user(&NewUser {
                username: "carol".into(),
                display_name: "Carol".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let ops = tx.create_space(&NewSpace {
                key: "ops".into(),
                name: "Operations".into(),
                created_at: 100,
            })?;
            let hr = tx.create_space(&NewSpace {
                key: "hr".into(),
                name: "HR".into(),
                created_at: 100,
            })?;
            let g_eng = tx.create_group(&NewGroup {
                name: "Eng Readers".into(),
                description: String::new(),
                created_at: 100,
            })?;
            tx.add_group_member(g_eng, bob)?;
            tx.set_group_role(eng, g_eng, Role::Viewer)?;
            tx.set_user_role(ops, bob, Role::Editor)?;
            Ok((bob, carol, ops, hr, g_eng))
        })
        .await
        .unwrap();

    // Create pages across eng, ops, and hr (including updates, same-timestamp tie-break, and soft delete).
    let (p_eng1, p_ops1, p_ops2, p_hr1) = db
        .write(move |tx| {
            let mut w1 = new_page(eng, alice, "Runbook", "v1");
            w1.now = 100;
            w1.via = Some("Claude Code".into());
            w1.summary = "init runbook".into();
            let p_eng1 = tx.save_page(&w1)?.id;

            let mut w2 = new_page(ops, bob, "Alerts", "v1");
            w2.now = 200;
            w2.via = None;
            w2.summary = "initial alerts".into();
            let p_ops1 = tx.save_page(&w2)?.id;

            // Update Alerts to v2 at t=300: only the newest version (v2) should appear.
            tx.save_page(&PageWrite {
                id: Some(p_ops1),
                space_id: ops,
                parent_id: None,
                position: 0,
                slug: "alerts-v2".into(),
                title: "Alerts v2".into(),
                body: "v2".into(),
                base_version: Some(1),
                actor_id: alice,
                via: Some("Codex".into()),
                summary: "add paging".into(),
                now: 300,
            })?;

            // Same timestamp t=300 on another visible page, and a hidden page in hr at t=400.
            let mut w3 = new_page(ops, bob, "OnCall", "v1");
            w3.now = 300;
            w3.via = None;
            w3.summary = "rotation".into();
            let p_ops2 = tx.save_page(&w3)?.id;

            let mut w4 = new_page(hr, alice, "Salaries", "secret");
            w4.now = 400;
            w4.via = None;
            w4.summary = "private".into();
            let p_hr1 = tx.save_page(&w4)?.id;

            // Soft-deleted page in eng must never appear.
            let mut w5 = new_page(eng, alice, "Trashed", "bye");
            w5.now = 500;
            let p_trashed = tx.save_page(&w5)?.id;
            tx.set_deleted(p_trashed, Some(alice), 501)?;

            Ok((p_eng1, p_ops1, p_ops2, p_hr1))
        })
        .await
        .unwrap();

    // Carol has no roles anywhere: sees nothing.
    let carol_rows = db
        .read(move |tx| {
            tx.recent_changes(&RecentQuery {
                user_id: carol,
                site_admin: false,
                before: None,
                limit: 10,
            })
        })
        .await
        .unwrap();
    assert!(carol_rows.is_empty());

    // Bob sees eng (via group) and ops (direct), never hr or trashed.
    // Ordered by updated_at DESC, page_id DESC: (300, p_ops2), (300, p_ops1), (100, p_eng1).
    let bob_rows = db
        .read(move |tx| {
            tx.recent_changes(&RecentQuery {
                user_id: bob,
                site_admin: false,
                before: None,
                limit: 10,
            })
        })
        .await
        .unwrap();
    let bob_ids: Vec<PageId> = bob_rows.iter().map(|c| c.page_id).collect();
    assert_eq!(bob_ids, vec![p_ops2, p_ops1, p_eng1]);
    assert_eq!(bob_rows[1].title, "Alerts v2");
    assert_eq!(bob_rows[1].slug, "alerts-v2");
    assert_eq!(bob_rows[1].space_key, "ops");
    assert_eq!(bob_rows[1].space_name, "Operations");
    assert_eq!(bob_rows[1].version, 2);
    assert_eq!(bob_rows[1].actor_display_name, "Alice");
    assert_eq!(bob_rows[1].via.as_deref(), Some("Codex"));
    assert_eq!(bob_rows[1].at, 300);
    assert_eq!(bob_rows[1].summary, "add paging");

    // Keyset cursor at (300, p_ops2) continues seamlessly with (300, p_ops1), (100, p_eng1).
    let bob_page2 = db
        .read(move |tx| {
            tx.recent_changes(&RecentQuery {
                user_id: bob,
                site_admin: false,
                before: Some((300, p_ops2)),
                limit: 10,
            })
        })
        .await
        .unwrap();
    assert_eq!(
        bob_page2.iter().map(|c| c.page_id).collect::<Vec<_>>(),
        vec![p_ops1, p_eng1]
    );

    // Site admin sees hr too.
    let alice_rows = db
        .read(move |tx| {
            tx.recent_changes(&RecentQuery {
                user_id: alice,
                site_admin: true,
                before: None,
                limit: 10,
            })
        })
        .await
        .unwrap();
    assert_eq!(
        alice_rows.iter().map(|c| c.page_id).collect::<Vec<_>>(),
        vec![p_hr1, p_ops2, p_ops1, p_eng1]
    );

    // Soft-deleting the group stops eng from appearing for bob immediately.
    db.write(move |tx| tx.soft_delete_group(g_eng, 600))
        .await
        .unwrap();
    let bob_after_group_delete = db
        .read(move |tx| {
            tx.recent_changes(&RecentQuery {
                user_id: bob,
                site_admin: false,
                before: None,
                limit: 10,
            })
        })
        .await
        .unwrap();
    assert_eq!(
        bob_after_group_delete
            .iter()
            .map(|c| c.page_id)
            .collect::<Vec<_>>(),
        vec![p_ops2, p_ops1]
    );

    // Deactivated site admin sees nothing.
    db.write(move |tx| tx.set_deactivated(alice, Some(700)))
        .await
        .unwrap();
    let deactivated_rows = db
        .read(move |tx| {
            tx.recent_changes(&RecentQuery {
                user_id: alice,
                site_admin: true,
                before: None,
                limit: 10,
            })
        })
        .await
        .unwrap();
    assert!(deactivated_rows.is_empty());
}

async fn recent_changes_filtered_supports_space_and_since(open: &impl Fn() -> Db) {
    use crate::domain::spaces::Role;
    let db = open();
    let (alice, eng) = seed_user_and_space(&db).await;
    let (bob, p_eng1, p_ops1, p_ops2, _p_hr1) = db
        .write(move |tx| {
            let bob = tx.create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let ops = tx.create_space(&NewSpace {
                key: "ops".into(),
                name: "Operations".into(),
                created_at: 100,
            })?;
            let hr = tx.create_space(&NewSpace {
                key: "hr".into(),
                name: "HR".into(),
                created_at: 100,
            })?;
            tx.set_user_role(eng, bob, Role::Viewer)?;
            tx.set_user_role(ops, bob, Role::Viewer)?;

            let mut w1 = new_page(eng, alice, "Eng One", "body");
            w1.now = 100;
            let p_eng1 = tx.save_page(&w1)?.id;

            let mut w2 = new_page(ops, alice, "Ops Old", "body");
            w2.now = 150;
            let p_ops1 = tx.save_page(&w2)?.id;

            let mut w3 = new_page(ops, alice, "Ops New", "body");
            w3.now = 300;
            let p_ops2 = tx.save_page(&w3)?.id;

            let mut w4 = new_page(hr, alice, "HR Secret", "body");
            w4.now = 400;
            let p_hr1 = tx.save_page(&w4)?.id;
            Ok((bob, p_eng1, p_ops1, p_ops2, p_hr1))
        })
        .await
        .unwrap();

    // Filter to space=ops: ignores eng and hr.
    let ops_all = db
        .read(move |tx| {
            tx.recent_changes_filtered(
                &RecentQuery {
                    user_id: bob,
                    site_admin: false,
                    before: None,
                    limit: 10,
                },
                Some("ops"),
                None,
            )
        })
        .await
        .unwrap();
    assert_eq!(
        ops_all.iter().map(|c| c.page_id).collect::<Vec<_>>(),
        vec![p_ops2, p_ops1]
    );

    // Filter to since=200 across visible spaces: returns only ops2 (at=300), never hr (at=400).
    let since_200 = db
        .read(move |tx| {
            tx.recent_changes_filtered(
                &RecentQuery {
                    user_id: bob,
                    site_admin: false,
                    before: None,
                    limit: 10,
                },
                None,
                Some(200),
            )
        })
        .await
        .unwrap();
    assert_eq!(
        since_200.iter().map(|c| c.page_id).collect::<Vec<_>>(),
        vec![p_ops2]
    );

    // Filter to space=ops AND since=150 (inclusive): returns both ops2 and ops1.
    let ops_since = db
        .read(move |tx| {
            tx.recent_changes_filtered(
                &RecentQuery {
                    user_id: bob,
                    site_admin: false,
                    before: None,
                    limit: 10,
                },
                Some("ops"),
                Some(150),
            )
        })
        .await
        .unwrap();
    assert_eq!(
        ops_since.iter().map(|c| c.page_id).collect::<Vec<_>>(),
        vec![p_ops2, p_ops1]
    );

    // Filter to hidden space hr returns empty for bob.
    let hidden = db
        .read(move |tx| {
            tx.recent_changes_filtered(
                &RecentQuery {
                    user_id: bob,
                    site_admin: false,
                    before: None,
                    limit: 10,
                },
                Some("hr"),
                None,
            )
        })
        .await
        .unwrap();
    assert!(hidden.is_empty());
    let _ = p_eng1;
}

async fn search_vocab_lookups(open: &impl Fn() -> Db) {
    let db = open();
    let (alice, eng) = seed_user_and_space(&db).await;
    let (has_dep, has_depx, has_none, near, short, gone) = db
        .write(move |tx| {
            let a = tx
                .save_page(&new_page(
                    eng,
                    alice,
                    "Deploy Guide",
                    "deployment deployment rollback",
                ))?
                .id;
            tx.sync_search_index(a)?;
            let b = tx
                .save_page(&new_page(eng, alice, "Deploys", "deployment notes"))?
                .id;
            tx.sync_search_index(b)?;
            let c = tx.save_page(&new_page(eng, alice, "Old", "ghostword"))?.id;
            tx.sync_search_index(c)?;
            tx.set_deleted(c, Some(alice), 200)?;
            Ok((
                tx.vocab_has_prefix("deplo")?,
                tx.vocab_has_prefix("deploymnet")?,
                tx.vocab_has_prefix("")?,
                tx.vocab_candidates('d', 10, 10)?,
                tx.vocab_candidates('r', 1, 3)?,
                tx.vocab_has_prefix("ghostword")?,
            ))
        })
        .await
        .unwrap();
    assert!(has_dep && !has_depx && !has_none && !gone);
    // "deployment" is in two pages; length and first letter filter the list.
    assert_eq!(near, vec![("deployment".to_string(), 2)]);
    assert!(short.is_empty());
}

async fn search_visibility_ranking_and_live_index(open: &impl Fn() -> Db) {
    use crate::domain::spaces::Role;
    let db = open();
    let (alice, eng) = seed_user_and_space(&db).await;
    let (bob, carol, hr, body_match, title_match, hr_page, deleted_page) = db
        .write(move |tx| {
            let bob = tx.create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let carol = tx.create_user(&NewUser {
                username: "carol".into(),
                display_name: "Carol".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let hr = tx.create_space(&NewSpace {
                key: "hr".into(),
                name: "Human Resources".into(),
                created_at: 100,
            })?;
            tx.set_user_role(eng, bob, Role::Viewer)?;
            let g = tx.create_group(&NewGroup {
                name: "People".into(),
                description: String::new(),
                created_at: 100,
            })?;
            tx.add_group_member(g, carol)?;
            tx.set_group_role(hr, g, Role::Viewer)?;

            let body_match = tx
                .save_page(&new_page(
                    eng,
                    alice,
                    "Checklist",
                    "deploy deploy deploy steps for production",
                ))?
                .id;
            tx.sync_search_index(body_match)?;
            let title_match = tx
                .save_page(&new_page(eng, alice, "Deploy Guide", "overview"))?
                .id;
            tx.sync_search_index(title_match)?;
            let hr_page = tx
                .save_page(&new_page(hr, alice, "Deploy Payroll", "private deploy"))?
                .id;
            tx.sync_search_index(hr_page)?;
            let deleted_page = tx
                .save_page(&new_page(eng, alice, "Old Deploy", "deprecated deploy"))?
                .id;
            tx.sync_search_index(deleted_page)?;
            tx.set_deleted(deleted_page, Some(alice), 200)?;
            tx.sync_search_index(deleted_page)?;
            Ok((
                bob,
                carol,
                hr,
                body_match,
                title_match,
                hr_page,
                deleted_page,
            ))
        })
        .await
        .unwrap();

    // Bob only has a role in eng: hr's page and the deleted page must never appear.
    let bob_hits = db
        .read(move |tx| {
            tx.search(&SearchQuery {
                user_id: bob,
                site_admin: false,
                fts_expr: "\"deploy\"*".into(),
                space_key: None,
                limit: 20,
                offset: 0,
                partial_terms: Vec::new(),
            })
        })
        .await
        .unwrap();
    let bob_ids: Vec<_> = bob_hits.iter().map(|h| h.page_id).collect();
    assert_eq!(bob_ids, vec![title_match, body_match]);
    assert_eq!(bob_hits[0].space_key, "eng");
    assert_eq!(bob_hits[0].space_name, "Engineering");
    assert!(bob_hits[0].title_marked.contains('\u{E000}'));
    assert!(bob_hits[1].snippet.contains('\u{E000}'));
    assert!(!bob_ids.contains(&hr_page));
    assert!(!bob_ids.contains(&deleted_page));

    // Filtering to hr as bob returns nothing.
    let bob_hr = db
        .read(move |tx| {
            tx.search(&SearchQuery {
                user_id: bob,
                site_admin: false,
                fts_expr: "\"deploy\"*".into(),
                space_key: Some("hr".into()),
                limit: 20,
                offset: 0,
                partial_terms: Vec::new(),
            })
        })
        .await
        .unwrap();
    assert!(bob_hr.is_empty());

    // Carol sees hr via group membership, and never eng.
    let carol_hits = db
        .read(move |tx| {
            tx.search(&SearchQuery {
                user_id: carol,
                site_admin: false,
                fts_expr: "\"deploy\"*".into(),
                space_key: None,
                limit: 20,
                offset: 0,
                partial_terms: Vec::new(),
            })
        })
        .await
        .unwrap();
    assert_eq!(
        carol_hits.iter().map(|h| h.page_id).collect::<Vec<_>>(),
        vec![hr_page]
    );

    // Site admin sees both spaces and can filter by space key.
    let admin_all = db
        .read(move |tx| {
            tx.search(&SearchQuery {
                user_id: alice,
                site_admin: true,
                fts_expr: "\"deploy\"*".into(),
                space_key: None,
                limit: 20,
                offset: 0,
                partial_terms: Vec::new(),
            })
        })
        .await
        .unwrap();
    assert_eq!(admin_all.len(), 3);
    let admin_hr = db
        .read(move |tx| {
            tx.search(&SearchQuery {
                user_id: alice,
                site_admin: true,
                fts_expr: "\"deploy\"*".into(),
                space_key: Some("hr".into()),
                limit: 20,
                offset: 0,
                partial_terms: Vec::new(),
            })
        })
        .await
        .unwrap();
    assert_eq!(
        admin_hr.iter().map(|h| h.page_id).collect::<Vec<_>>(),
        vec![hr_page]
    );

    // Deactivated users see nothing.
    db.write(move |tx| tx.set_deactivated(bob, Some(300)))
        .await
        .unwrap();
    let bob_deactivated = db
        .read(move |tx| {
            tx.search(&SearchQuery {
                user_id: bob,
                site_admin: false,
                fts_expr: "\"deploy\"*".into(),
                space_key: None,
                limit: 20,
                offset: 0,
                partial_terms: Vec::new(),
            })
        })
        .await
        .unwrap();
    assert!(bob_deactivated.is_empty());
    let _ = hr;
}

async fn backlinks_enforces_visibility_and_live_pages(open: &impl Fn() -> Db) {
    use crate::domain::spaces::Role;
    use crate::store::PageRef;
    let db = open();
    let (alice, eng) = seed_user_and_space(&db).await;
    let (bob, carol, hr, g_eng, target, from_eng, from_hr, from_deleted) = db
        .write(move |tx| {
            let bob = tx.create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let carol = tx.create_user(&NewUser {
                username: "carol".into(),
                display_name: "Carol".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let hr = tx.create_space(&NewSpace {
                key: "hr".into(),
                name: "HR".into(),
                created_at: 100,
            })?;
            let g_eng = tx.create_group(&NewGroup {
                name: "Eng Readers".into(),
                description: String::new(),
                created_at: 100,
            })?;
            tx.add_group_member(g_eng, bob)?;
            tx.set_group_role(eng, g_eng, Role::Viewer)?;
            tx.set_user_role(hr, carol, Role::Viewer)?;

            let target = tx.save_page(&new_page(eng, alice, "Target", "t"))?.id;
            let from_eng = tx.save_page(&new_page(eng, alice, "Eng Note", "e"))?.id;
            let from_hr = tx.save_page(&new_page(hr, alice, "HR Note", "h"))?.id;
            let from_deleted = tx.save_page(&new_page(eng, alice, "Gone Note", "g"))?.id;
            tx.set_links(from_eng, &[target])?;
            tx.set_links(from_hr, &[target])?;
            tx.set_links(from_deleted, &[target])?;
            tx.set_deleted(from_deleted, Some(alice), 200)?;
            Ok((
                bob,
                carol,
                hr,
                g_eng,
                target,
                from_eng,
                from_hr,
                from_deleted,
            ))
        })
        .await
        .unwrap();

    // Bob only sees eng (via group); HR and deleted pages are excluded.
    let bob_links = db
        .read(move |tx| tx.backlinks(target, bob, false))
        .await
        .unwrap();
    assert_eq!(
        bob_links,
        vec![PageRef {
            id: from_eng,
            space_key: "eng".into(),
            title: "Eng Note".into(),
            slug: "eng-note".into(),
        }]
    );

    // Carol only has a role in hr: sees HR Note, never Eng Note.
    let carol_links = db
        .read(move |tx| tx.backlinks(target, carol, false))
        .await
        .unwrap();
    assert_eq!(
        carol_links,
        vec![PageRef {
            id: from_hr,
            space_key: "hr".into(),
            title: "HR Note".into(),
            slug: "hr-note".into(),
        }]
    );

    // A user with no roles sees no backlinks.
    let dave = db
        .write(|tx| {
            tx.create_user(&NewUser {
                username: "dave".into(),
                display_name: "Dave".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })
        })
        .await
        .unwrap();
    assert!(
        db.read(move |tx| tx.backlinks(target, dave, false))
            .await
            .unwrap()
            .is_empty()
    );

    // Site admin sees both live visible spaces, ordered by title.
    let alice_links = db
        .read(move |tx| tx.backlinks(target, alice, true))
        .await
        .unwrap();
    assert_eq!(
        alice_links,
        vec![
            PageRef {
                id: from_eng,
                space_key: "eng".into(),
                title: "Eng Note".into(),
                slug: "eng-note".into(),
            },
            PageRef {
                id: from_hr,
                space_key: "hr".into(),
                title: "HR Note".into(),
                slug: "hr-note".into(),
            },
        ]
    );

    // Updating links on from_eng removes the backlink.
    db.write(move |tx| tx.set_links(from_eng, &[]))
        .await
        .unwrap();
    assert!(
        db.read(move |tx| tx.backlinks(target, bob, false))
            .await
            .unwrap()
            .is_empty()
    );

    // Re-add link; soft-deleting the group removes bob's visibility, and deactivated alice sees none.
    db.write(move |tx| {
        tx.set_links(from_eng, &[target])?;
        tx.soft_delete_group(g_eng, 300)
    })
    .await
    .unwrap();
    assert!(
        db.read(move |tx| tx.backlinks(target, bob, false))
            .await
            .unwrap()
            .is_empty()
    );

    db.write(move |tx| tx.set_deactivated(alice, Some(400)))
        .await
        .unwrap();
    assert!(
        db.read(move |tx| tx.backlinks(target, alice, true))
            .await
            .unwrap()
            .is_empty()
    );
    let _ = (hr, from_deleted);
}

async fn mentioned_in_enforces_visibility_exclusions_and_plain_text(open: &impl Fn() -> Db) {
    use crate::domain::spaces::Role;
    use crate::store::PageRef;
    let db = open();
    let (alice, eng) = seed_user_and_space(&db).await;
    let (bob, carol, dave, hr, g_eng, target, m_eng, m_hr) = db
        .write(move |tx| {
            let bob = tx.create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let carol = tx.create_user(&NewUser {
                username: "carol".into(),
                display_name: "Carol".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let dave = tx.create_user(&NewUser {
                username: "dave".into(),
                display_name: "Dave".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let hr = tx.create_space(&NewSpace {
                key: "hr".into(),
                name: "HR".into(),
                created_at: 100,
            })?;
            let g_eng = tx.create_group(&NewGroup {
                name: "Eng Readers".into(),
                description: String::new(),
                created_at: 100,
            })?;
            tx.add_group_member(g_eng, bob)?;
            tx.set_group_role(eng, g_eng, Role::Viewer)?;
            tx.set_user_role(hr, carol, Role::Viewer)?;

            // Target repeats its own title in its body (must exclude self).
            let target = tx
                .save_page(&new_page(eng, alice, "Deploy Guide", "Deploy Guide docs"))?
                .id;
            // Visible plain mention (case-insensitive) without a link.
            let m_eng = tx
                .save_page(&new_page(
                    eng,
                    alice,
                    "Eng Note",
                    "Read deploy guide first.",
                ))?
                .id;
            // Visible only in HR.
            let m_hr = tx
                .save_page(&new_page(hr, alice, "HR Note", "See Deploy Guide."))?
                .id;
            // Already links to target (excluded via page_links).
            let linked = tx
                .save_page(&new_page(eng, alice, "Linked", "See [[Deploy Guide]]."))?
                .id;
            tx.set_links(linked, &[target])?;
            // Deleted page (excluded).
            let deleted = tx
                .save_page(&new_page(eng, alice, "Gone", "Deploy Guide here"))?
                .id;
            tx.set_deleted(deleted, Some(alice), 200)?;
            // False FTS hits: inside [[...]], inside code, or non-phrase word order.
            tx.save_page(&new_page(
                eng,
                alice,
                "Link Only",
                "See [[Deploy Guide]] or `Deploy Guide`.",
            ))?;
            tx.save_page(&new_page(
                eng,
                alice,
                "Wrong Order",
                "This Guide helps you Deploy.",
            ))?;
            tx.save_page(&new_page(
                eng,
                alice,
                "Plural Only",
                "Read Deploy Guides today.",
            ))?;

            Ok((bob, carol, dave, hr, g_eng, target, m_eng, m_hr))
        })
        .await
        .unwrap();

    let bob_hits = db
        .read(move |tx| tx.mentioned_in(target, "Deploy Guide", bob, false))
        .await
        .unwrap();
    assert_eq!(
        bob_hits,
        vec![PageRef {
            id: m_eng,
            space_key: "eng".into(),
            title: "Eng Note".into(),
            slug: "eng-note".into(),
        }]
    );

    let carol_hits = db
        .read(move |tx| tx.mentioned_in(target, "Deploy Guide", carol, false))
        .await
        .unwrap();
    assert_eq!(
        carol_hits,
        vec![PageRef {
            id: m_hr,
            space_key: "hr".into(),
            title: "HR Note".into(),
            slug: "hr-note".into(),
        }]
    );

    assert!(
        db.read(move |tx| tx.mentioned_in(target, "Deploy Guide", dave, false))
            .await
            .unwrap()
            .is_empty()
    );

    let admin_hits = db
        .read(move |tx| tx.mentioned_in(target, "Deploy Guide", alice, true))
        .await
        .unwrap();
    assert_eq!(
        admin_hits,
        vec![
            PageRef {
                id: m_eng,
                space_key: "eng".into(),
                title: "Eng Note".into(),
                slug: "eng-note".into(),
            },
            PageRef {
                id: m_hr,
                space_key: "hr".into(),
                title: "HR Note".into(),
                slug: "hr-note".into(),
            },
        ]
    );

    // Limit 20 ordered by title.
    db.write(move |tx| {
        for i in 0..25 {
            let title = format!("Batch {i:02}");
            tx.save_page(&new_page(eng, alice, &title, "Mentions Deploy Guide here."))?;
        }
        Ok(())
    })
    .await
    .unwrap();
    let limited = db
        .read(move |tx| tx.mentioned_in(target, "Deploy Guide", bob, false))
        .await
        .unwrap();
    assert_eq!(limited.len(), 20);
    assert_eq!(limited[0].title, "Batch 00");
    assert_eq!(limited[19].title, "Batch 19");

    // Soft-deleted group, soft-deleted space, and deactivated user hide mentions.
    db.write(move |tx| {
        tx.soft_delete_group(g_eng, 300)?;
        tx.soft_delete_space(hr, alice, 300)
    })
    .await
    .unwrap();
    assert!(
        db.read(move |tx| tx.mentioned_in(target, "Deploy Guide", bob, false))
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        db.read(move |tx| tx.mentioned_in(target, "Deploy Guide", carol, false))
            .await
            .unwrap()
            .is_empty()
    );

    db.write(move |tx| tx.set_deactivated(alice, Some(400)))
        .await
        .unwrap();
    assert!(
        db.read(move |tx| tx.mentioned_in(target, "Deploy Guide", alice, true))
            .await
            .unwrap()
            .is_empty()
    );
}

async fn page_trash_subtree_list_restore_and_purge(open: &impl Fn() -> Db) {
    use crate::domain::spaces::Role;
    let db = open();
    let (alice, eng) = seed_user_and_space(&db).await;
    let (ops, root_a, b, b1, c, sib) = db
        .write(move |tx| {
            let ops = tx.create_space(&NewSpace {
                key: "ops".into(),
                name: "Operations".into(),
                created_at: 100,
            })?;
            tx.set_user_role(eng, alice, Role::Admin)?;
            let mk =
                |tx: &mut dyn Tx, sp: SpaceId, parent: Option<PageId>, pos: i64, title: &str| {
                    let mut w = new_page(sp, alice, title, title);
                    w.parent_id = parent;
                    w.position = pos;
                    let id = tx.save_page(&w)?.id;
                    tx.sync_search_index(id)?;
                    Ok::<PageId, Error>(id)
                };
            let root_a = mk(tx, eng, None, 0, "Root A")?;
            let sib = mk(tx, eng, None, 1, "Sibling")?;
            let b = mk(tx, eng, Some(root_a), 0, "Child B")?;
            let c = mk(tx, eng, Some(root_a), 1, "Child C")?;
            let b1 = mk(tx, eng, Some(b), 0, "Grandchild B1")?;
            // Link from B1 to Sibling and from Sibling to B.
            tx.set_links(b1, &[sib])?;
            tx.set_links(sib, &[b])?;
            Ok((ops, root_a, b, b1, c, sib))
        })
        .await
        .unwrap();

    // Delete B first (moves B + B1 together under one trash root).
    let del_b = db
        .write(move |tx| tx.delete_subtree(eng, b, alice, 200))
        .await
        .unwrap();
    assert_eq!(del_b.id, b);
    assert_eq!(del_b.title, "Child B");
    assert_eq!(del_b.deleted_ids.len(), 2);
    assert!(del_b.deleted_ids.contains(&b));
    assert!(del_b.deleted_ids.contains(&b1));

    // Remaining live child C under Root A was renumbered to position 0, and B1 backlink stopped counting.
    let tree = db.read(move |tx| tx.tree(eng)).await.unwrap();
    let a_kids: Vec<_> = tree
        .iter()
        .filter(|n| n.parent_id == Some(root_a))
        .map(|n| (n.id, n.position))
        .collect();
    assert_eq!(a_kids, vec![(c, 0)]);
    assert!(
        db.read(move |tx| tx.linked_from(sib))
            .await
            .unwrap()
            .is_empty()
    );

    // Delete Root A at 201 -> only live subtree (Root A + C) joins A's trash root; B stays separate!
    let del_a = db
        .write(move |tx| tx.delete_subtree(eng, root_a, alice, 201))
        .await
        .unwrap();
    assert_eq!(del_a.deleted_ids.len(), 2);
    assert!(del_a.deleted_ids.contains(&root_a));
    assert!(del_a.deleted_ids.contains(&c));

    // Trash lists both roots newest first (A at 201, B at 200), with child_count = 1 each.
    let trash = db.read(move |tx| tx.list_trash(eng)).await.unwrap();
    assert_eq!(trash.len(), 2);
    assert_eq!(trash[0].id, root_a);
    assert_eq!(trash[0].child_count, 1);
    assert_eq!(trash[0].deleted_by, Some(alice));
    assert_eq!(trash[0].deleted_by_name.as_deref(), Some("Alice"));
    assert_eq!(trash[1].id, b);
    assert_eq!(trash[1].child_count, 1);

    // Non-root trashed children (C, B1), live pages (sib), and foreign spaces (ops) return NotFound on restore/purge.
    assert!(matches!(
        db.write(move |tx| tx.restore_subtree(eng, b1)).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        db.write(move |tx| tx.restore_subtree(ops, root_a)).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        db.write(move |tx| tx.purge_subtree(eng, c)).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        db.write(move |tx| tx.purge_subtree(eng, sib)).await,
        Err(Error::NotFound)
    ));

    // Read-only tx rejects trash writes.
    assert!(matches!(
        db.read(move |tx| tx.delete_subtree(eng, sib, alice, 250))
            .await,
        Err(Error::Storage(_))
    ));
    assert!(matches!(
        db.read(move |tx| tx.restore_subtree(eng, root_a)).await,
        Err(Error::Storage(_))
    ));
    assert!(matches!(
        db.read(move |tx| tx.purge_subtree(eng, root_a)).await,
        Err(Error::Storage(_))
    ));

    // Restore B while its parent Root A is still in trash -> B + B1 restore to top level at end of siblings!
    let res_b = db
        .write(move |tx| tx.restore_subtree(eng, b))
        .await
        .unwrap();
    assert_eq!(res_b.parent_id, None);
    assert!(res_b.restored_to_top_level);
    assert_eq!(res_b.restored_ids.len(), 2);
    let tree = db.read(move |tx| tx.tree(eng)).await.unwrap();
    let roots: Vec<_> = tree
        .iter()
        .filter(|n| n.parent_id.is_none())
        .map(|n| (n.id, n.position))
        .collect();
    assert_eq!(roots, vec![(sib, 0), (b, 1)]);
    assert_eq!(
        db.read(move |tx| tx.linked_from(sib)).await.unwrap(),
        vec![b1]
    );

    // Restore Root A, move B back under Root A, delete B, then restore B -> B restores under live Root A!
    let res_a = db
        .write(move |tx| tx.restore_subtree(eng, root_a))
        .await
        .unwrap();
    assert_eq!(res_a.parent_id, None);
    assert!(!res_a.restored_to_top_level);
    db.write(move |tx| tx.move_page(b, Some(root_a), 99))
        .await
        .unwrap();
    db.write(move |tx| tx.delete_subtree(eng, b, alice, 300))
        .await
        .unwrap();
    let res_b2 = db
        .write(move |tx| tx.restore_subtree(eng, b))
        .await
        .unwrap();
    assert_eq!(res_b2.parent_id, Some(root_a));
    assert!(!res_b2.restored_to_top_level);
    let tree = db.read(move |tx| tx.tree(eng)).await.unwrap();
    let a_kids: Vec<_> = tree
        .iter()
        .filter(|n| n.parent_id == Some(root_a))
        .map(|n| (n.id, n.position))
        .collect();
    assert_eq!(a_kids, vec![(c, 0), (b, 1)]);

    // Title collision refuses restore without partial writes.
    db.write(move |tx| tx.delete_subtree(eng, b, alice, 350))
        .await
        .unwrap();
    let dup_b = db
        .write(move |tx| tx.save_page(&new_page(eng, alice, "Child B", "new")))
        .await
        .unwrap()
        .id;
    assert!(matches!(
        db.write(move |tx| tx.restore_subtree(eng, b)).await,
        Err(Error::Invalid(_))
    ));
    assert!(db.read(move |tx| tx.page(b)).await.unwrap().is_none());
    db.write(move |tx| tx.delete_subtree(eng, dup_b, alice, 360))
        .await
        .unwrap();
    db.write(move |tx| tx.purge_subtree(eng, dup_b))
        .await
        .unwrap();

    // Separately trashed child B under A survives A's purge (its parent_id becomes NULL), and purging B removes versions & links.
    db.write(move |tx| tx.delete_subtree(eng, root_a, alice, 400))
        .await
        .unwrap();
    let purged_a = db
        .write(move |tx| tx.purge_subtree(eng, root_a))
        .await
        .unwrap();
    assert_eq!(purged_a.title, "Root A");
    assert_eq!(purged_a.child_count, 1);
    assert!(
        db.read(move |tx| tx.page_version(root_a, 1))
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        db.read(move |tx| tx.page_version(c, 1))
            .await
            .unwrap()
            .is_none()
    );
    let trash_left = db.read(move |tx| tx.list_trash(eng)).await.unwrap();
    assert_eq!(trash_left.len(), 1);
    assert_eq!(trash_left[0].id, b);

    // Purging B removes B, B1, and links from Sibling -> B.
    let purged_b = db.write(move |tx| tx.purge_subtree(eng, b)).await.unwrap();
    assert_eq!(purged_b.child_count, 1);
    assert!(
        db.read(move |tx| tx.list_trash(eng))
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        db.read(move |tx| tx.page_version(b1, 1))
            .await
            .unwrap()
            .is_none()
    );
}

async fn space_delete_list_and_restore(open: &impl Fn() -> Db) {
    use crate::domain::spaces::Role;
    let db = open();
    let (alice, eng) = seed_user_and_space(&db).await;
    let ops = db
        .write(move |tx| {
            let ops = tx.create_space(&NewSpace {
                key: "ops".into(),
                name: "Operations".into(),
                created_at: 100,
            })?;
            tx.set_user_role(eng, alice, Role::Admin)?;
            let live = tx.save_page(&new_page(eng, alice, "Deploy", "canary rollout"))?;
            let gone = tx.save_page(&new_page(eng, alice, "Old", "old guide"))?;
            tx.delete_subtree(eng, gone.id, alice, 150)?;
            let ops_page =
                tx.save_page(&new_page(ops, alice, "Ops Home", "links to [[eng:Deploy]]"))?;
            tx.set_links(ops_page.id, &[live.id])?;
            Ok(ops)
        })
        .await
        .unwrap();
    let _ = ops;

    // Soft-delete eng; read-only tx rejects writes.
    assert!(matches!(
        db.read(move |tx| tx.soft_delete_space(eng, alice, 200))
            .await,
        Err(Error::Storage(_))
    ));
    assert!(
        db.write(move |tx| tx.soft_delete_space(eng, alice, 200))
            .await
            .unwrap()
    );
    assert!(matches!(
        db.read(|tx| tx.restore_space("eng")).await,
        Err(Error::Storage(_))
    ));
    assert!(
        !db.write(move |tx| tx.soft_delete_space(eng, alice, 201))
            .await
            .unwrap(),
        "second soft-delete returns false"
    );

    // Hidden from spaces_for, space_for (even site admin), search, recent_changes, and backlinks.
    assert_eq!(
        db.read(move |tx| tx.spaces_for(alice, true))
            .await
            .unwrap()
            .into_iter()
            .map(|v| v.space.key)
            .collect::<Vec<_>>(),
        vec!["ops"]
    );
    assert!(
        db.read(move |tx| tx.space_for(alice, true, "eng"))
            .await
            .unwrap()
            .is_none()
    );
    assert!(db.read(|tx| tx.space_key_taken("eng")).await.unwrap());
    assert!(
        db.read(move |tx| {
            tx.search(&SearchQuery {
                user_id: alice,
                site_admin: true,
                fts_expr: "\"canary\"".into(),
                space_key: None,
                limit: 10,
                offset: 0,
                partial_terms: Vec::new(),
            })
        })
        .await
        .unwrap()
        .is_empty()
    );
    let recent = db
        .read(move |tx| {
            tx.recent_changes(&RecentQuery {
                user_id: alice,
                site_admin: true,
                before: None,
                limit: 10,
            })
        })
        .await
        .unwrap();
    assert!(recent.iter().all(|c| c.space_key != "eng"));

    // Listed in deleted spaces with live page count and deleter name.
    let deleted = db.read(|tx| tx.list_deleted_spaces()).await.unwrap();
    assert_eq!(deleted.len(), 1);
    assert_eq!(deleted[0].key, "eng");
    assert_eq!(deleted[0].deleted_at, 200);
    assert_eq!(deleted[0].deleted_by, Some(alice));
    assert_eq!(deleted[0].deleted_by_name.as_deref(), Some("Alice"));
    assert_eq!(deleted[0].page_count, 1);

    // Restoring missing or live space returns None.
    assert!(
        db.write(|tx| tx.restore_space("nope"))
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        db.write(|tx| tx.restore_space("ops"))
            .await
            .unwrap()
            .is_none()
    );

    // Restore brings space, live pages, page trash, and roles back.
    let restored = db
        .write(|tx| tx.restore_space("eng"))
        .await
        .unwrap()
        .expect("restored space");
    assert_eq!(restored.space.id, eng);
    assert_eq!(restored.deleted_at, 200);
    assert!(
        db.read(|tx| tx.list_deleted_spaces())
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        db.read(move |tx| tx.space_for(alice, false, "eng"))
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(db.read(move |tx| tx.tree(eng)).await.unwrap().len(), 1);
    assert_eq!(
        db.read(move |tx| tx.list_trash(eng)).await.unwrap().len(),
        1
    );
    assert_eq!(
        db.read(move |tx| tx.user_role(eng, alice)).await.unwrap(),
        Some(Role::Admin)
    );
    assert_eq!(
        db.read(move |tx| {
            tx.search(&SearchQuery {
                user_id: alice,
                site_admin: true,
                fts_expr: "\"canary\"".into(),
                space_key: None,
                limit: 10,
                offset: 0,
                partial_terms: Vec::new(),
            })
        })
        .await
        .unwrap()
        .len(),
        1
    );
}

async fn api_tokens_store_only_the_hash_and_track_use(open: &impl Fn() -> Db) {
    let db = open();
    let (alice, _) = seed_user_and_space(&db).await;
    let a = db
        .write(move |tx| tx.create_token(alice, "Claude Code", &[1; 32], 10))
        .await
        .unwrap();
    let second = db
        .write(move |tx| tx.create_token(alice, "Codex", &[2; 32], 20))
        .await
        .unwrap();
    assert_eq!(
        (a.last_used_at, a.revoked_at, &a.client_last_seen),
        (None, None, &None)
    );

    // Newest first.
    let live = db.read(move |tx| tx.live_tokens(alice)).await.unwrap();
    assert_eq!(
        live.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
        ["Codex", "Claude Code"]
    );
    assert_eq!(
        db.read(|tx| tx.token_by_hash(&[1; 32])).await.unwrap(),
        Some(a.clone())
    );
    assert_eq!(
        db.read(|tx| tx.token_by_hash(&[9; 32])).await.unwrap(),
        None
    );

    let id = a.id;
    db.write(move |tx| {
        tx.touch_token(id, 50)?;
        tx.set_token_client(id, "claude-code")?;
        tx.revoke_token(id, 60)
    })
    .await
    .unwrap();
    let got = db.read(move |tx| tx.token(id)).await.unwrap().unwrap();
    assert_eq!(
        (
            got.last_used_at,
            got.revoked_at,
            got.client_last_seen.as_deref()
        ),
        (Some(50), Some(60), Some("claude-code"))
    );
    // Revoked keys leave the live list but stay findable by hash.
    let live = db.read(move |tx| tx.live_tokens(alice)).await.unwrap();
    assert_eq!(live, vec![second]);
    assert!(
        db.read(|tx| tx.token_by_hash(&[1; 32]))
            .await
            .unwrap()
            .unwrap()
            .revoked_at
            .is_some()
    );
}

async fn find_titles_respects_visibility_ordering_and_parent_path(open: &impl Fn() -> Db) {
    use crate::domain::spaces::Role;
    let db = open();
    let (alice, eng) = seed_user_and_space(&db).await;
    let (bob, carol, exact, prefix, shorter, contains, child, hr_page, body_only) = db
        .write(move |tx| {
            let bob = tx.create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let carol = tx.create_user(&NewUser {
                username: "carol".into(),
                display_name: "Carol".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let hr = tx.create_space(&NewSpace {
                key: "hr".into(),
                name: "Human Resources".into(),
                created_at: 100,
            })?;
            tx.set_user_role(eng, bob, Role::Viewer)?;
            let g = tx.create_group(&NewGroup {
                name: "People".into(),
                description: String::new(),
                created_at: 100,
            })?;
            tx.add_group_member(g, carol)?;
            tx.set_group_role(hr, g, Role::Viewer)?;

            let parent = tx.save_page(&new_page(eng, alice, "Guides", "guides"))?.id;
            let contains = tx
                .save_page(&PageWrite {
                    now: 500,
                    ..new_page(eng, alice, "How to deploy", "notes")
                })?
                .id;
            let prefix = tx
                .save_page(&PageWrite {
                    now: 100,
                    ..new_page(eng, alice, "Deployment checklist", "notes")
                })?
                .id;
            let shorter = tx
                .save_page(&PageWrite {
                    now: 100,
                    ..new_page(eng, alice, "Deploy run", "notes")
                })?
                .id;
            let exact = tx
                .save_page(&PageWrite {
                    now: 50,
                    ..new_page(eng, alice, "Deploy", "notes")
                })?
                .id;
            let child = tx
                .save_page(&PageWrite {
                    parent_id: Some(parent),
                    now: 400,
                    ..new_page(eng, alice, "Staging deploy plan", "notes")
                })?
                .id;
            let body_only = tx
                .save_page(&new_page(eng, alice, "Runbook", "deploy staging every day"))?
                .id;
            let hr_page = tx
                .save_page(&new_page(hr, alice, "Deploy Payroll", "secret"))?
                .id;
            let deleted = tx.save_page(&new_page(eng, alice, "Deploy Old", "old"))?.id;
            tx.set_deleted(deleted, Some(alice), 200)?;

            Ok((
                bob, carol, exact, prefix, shorter, contains, child, hr_page, body_only,
            ))
        })
        .await
        .unwrap();

    // Bob only sees eng, never hr or deleted, and body-only matches are excluded.
    let bob_hits = db
        .read(move |tx| {
            tx.find_titles(&TitleQuery {
                user_id: bob,
                site_admin: false,
                query: "deploy".into(),
                fts_expr: "\"deploy\"*".into(),
                limit: 8,
            })
        })
        .await
        .unwrap();
    let bob_ids: Vec<_> = bob_hits.iter().map(|h| h.page_id).collect();
    assert_eq!(bob_ids, vec![exact, shorter, prefix, contains, child]);
    assert!(!bob_ids.contains(&hr_page));
    assert!(!bob_ids.contains(&body_only));

    // Parent path is populated top-first for nested hits and empty for top-level hits.
    assert!(bob_hits[0].parent_path.is_empty());
    assert_eq!(bob_hits[4].parent_path, vec!["Guides".to_string()]);
    assert_eq!(bob_hits[4].space_key, "eng");
    assert_eq!(bob_hits[4].space_name, "Engineering");

    // Carol sees hr via group membership only.
    let carol_hits = db
        .read(move |tx| {
            tx.find_titles(&TitleQuery {
                user_id: carol,
                site_admin: false,
                query: "deploy".into(),
                fts_expr: "\"deploy\"*".into(),
                limit: 8,
            })
        })
        .await
        .unwrap();
    assert_eq!(
        carol_hits.iter().map(|h| h.page_id).collect::<Vec<_>>(),
        vec![hr_page]
    );

    // Multi-word with prefix on last word matches nested child and populates full parent_path.
    let multi = db
        .read(move |tx| {
            tx.find_titles(&TitleQuery {
                user_id: bob,
                site_admin: false,
                query: "staging dep".into(),
                fts_expr: "\"staging\" \"dep\"*".into(),
                limit: 8,
            })
        })
        .await
        .unwrap();
    assert_eq!(multi.len(), 1);
    assert_eq!(multi[0].page_id, child);

    // A smaller limit keeps the same order whether or not enough titles start with the query.
    for (limit, want) in [
        (3, vec![exact, shorter, prefix]),
        (4, vec![exact, shorter, prefix, contains]),
    ] {
        let hits = db
            .read(move |tx| {
                tx.find_titles(&TitleQuery {
                    user_id: bob,
                    site_admin: false,
                    query: "deploy".into(),
                    fts_expr: "\"deploy\"*".into(),
                    limit,
                })
            })
            .await
            .unwrap();
        assert_eq!(hits.iter().map(|h| h.page_id).collect::<Vec<_>>(), want);
    }

    // Deactivated users see nothing.
    db.write(move |tx| tx.set_deactivated(bob, Some(999)))
        .await
        .unwrap();
    let deact = db
        .read(move |tx| {
            tx.find_titles(&TitleQuery {
                user_id: bob,
                site_admin: false,
                query: "deploy".into(),
                fts_expr: "\"deploy\"*".into(),
                limit: 8,
            })
        })
        .await
        .unwrap();
    assert!(deact.is_empty());
}

async fn attachments_rows_trash_and_visibility(open: &impl Fn() -> Db) {
    use crate::domain::spaces::Role;
    let db = open();
    let (alice, eng) = seed_user_and_space(&db).await;
    let (bob, carol, group_member, page, other_page) = db
        .write(move |tx| {
            let mut ids = Vec::new();
            for name in ["bob", "carol", "gina"] {
                ids.push(tx.create_user(&NewUser {
                    username: name.into(),
                    display_name: name.to_uppercase(),
                    password_hash: "hash".into(),
                    is_site_admin: false,
                    must_change_password: false,
                    created_at: 100,
                })?);
            }
            let hr = tx.create_space(&NewSpace {
                key: "hr".into(),
                name: "HR".into(),
                created_at: 100,
            })?;
            let g = tx.create_group(&NewGroup {
                name: "Readers".into(),
                description: String::new(),
                created_at: 100,
            })?;
            tx.add_group_member(g, ids[2])?;
            tx.set_group_role(eng, g, Role::Viewer)?;
            tx.set_user_role(eng, ids[0], Role::Viewer)?;
            tx.set_user_role(hr, ids[1], Role::Viewer)?;
            let page = tx.save_page(&new_page(eng, alice, "Doc", "d"))?.id;
            let other = tx.save_page(&new_page(hr, alice, "HR Doc", "h"))?.id;
            Ok((ids[0], ids[1], ids[2], page, other))
        })
        .await
        .unwrap();

    let sha = "a".repeat(64);
    let new = move |page, name: &str, sha: &str, at| NewAttachment {
        page_id: page,
        sha256: sha.into(),
        filename: name.into(),
        mime: "text/plain".into(),
        size: 5,
        uploaded_by: alice,
        uploaded_via: Some("agent".into()),
        created_at: at,
    };
    let (s1, n1, n2) = (
        sha.clone(),
        new(page, "one.txt", &sha, 10),
        new(page, "two.txt", &sha, 11),
    );
    let (first, second) = db
        .write(move |tx| Ok((tx.add_attachment(&n1)?, tx.add_attachment(&n2)?)))
        .await
        .unwrap();
    assert_ne!(first, second, "same bytes, two rows");

    // one row, the uploader's name and via, newest first, live only
    let listed = db
        .read(move |tx| tx.attachments(page, false))
        .await
        .unwrap();
    assert_eq!(
        listed.iter().map(|a| a.id).collect::<Vec<_>>(),
        [second, first]
    );
    assert_eq!(listed[0].uploader_username, "alice");
    assert_eq!(listed[0].uploader_display_name, "Alice");
    assert_eq!(listed[0].uploaded_via.as_deref(), Some("agent"));
    assert_eq!(listed[0].deleted_at, None);
    assert!(
        db.read(move |tx| tx.attachments(other_page, false))
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        db.read(move |tx| tx.attachment(other_page, first))
            .await
            .unwrap()
            .is_none()
    );

    // visibility: bob (direct role), gina (group role) and a site admin see it; carol (other space) does not
    let s = s1.clone();
    let seen = db
        .read(move |tx| {
            Ok([
                tx.visible_attachment(&s, bob, false)?.map(|a| a.id),
                tx.visible_attachment(&s, group_member, false)?
                    .map(|a| a.id),
                tx.visible_attachment(&s, alice, true)?.map(|a| a.id),
                tx.visible_attachment(&s, carol, false)?.map(|a| a.id),
                tx.visible_attachment(&"b".repeat(64), bob, false)?
                    .map(|a| a.id),
            ])
        })
        .await
        .unwrap();
    assert_eq!(seen, [Some(second), Some(second), Some(second), None, None]);

    // trash one row: the other still serves the file; trash both: nobody sees it
    let s = s1.clone();
    let after = db
        .write(move |tx| {
            assert!(tx.set_attachment_deleted(page, second, Some(20))?);
            assert!(
                !tx.set_attachment_deleted(page, second, Some(21))?,
                "already in the trash"
            );
            assert!(
                !tx.set_attachment_deleted(other_page, first, Some(21))?,
                "wrong page"
            );
            let still = tx.visible_attachment(&s, bob, false)?.map(|a| a.id);
            tx.set_attachment_deleted(page, first, Some(22))?;
            let gone = tx.visible_attachment(&s, bob, false)?;
            Ok((
                still,
                gone,
                tx.attachments(page, true)?,
                tx.attachments(page, false)?,
            ))
        })
        .await
        .unwrap();
    assert_eq!(after.0, Some(first));
    assert!(after.1.is_none());
    assert_eq!(
        after.2.iter().map(|a| a.id).collect::<Vec<_>>(),
        [second, first]
    );
    assert_eq!(after.2[0].deleted_at, Some(20));
    assert!(after.3.is_empty());

    // restore; then a deleted page, a deleted space and a deactivated user hide it
    let s = s1.clone();
    let steps = db
        .write(move |tx| {
            assert!(tx.set_attachment_deleted(page, first, None)?);
            assert!(
                !tx.set_attachment_deleted(page, first, None)?,
                "already live"
            );
            let restored = tx.visible_attachment(&s, bob, false)?.is_some();
            tx.set_deleted(page, Some(alice), 30)?;
            let page_gone = tx.visible_attachment(&s, bob, false)?.is_none();
            Ok((restored, page_gone))
        })
        .await
        .unwrap();
    assert_eq!(steps, (true, true));
    let s = s1.clone();
    let rest = db
        .write(move |tx| {
            let page2 = tx.save_page(&new_page(eng, alice, "Doc 2", "d"))?.id;
            tx.add_attachment(&new(page2, "x.txt", &s, 40))?;
            let live = tx.visible_attachment(&s, bob, false)?.is_some();
            tx.set_deactivated(bob, Some(41))?;
            let deactivated = tx.visible_attachment(&s, bob, false)?.is_none();
            tx.soft_delete_space(eng, alice, 42)?;
            let space_gone = tx.visible_attachment(&s, alice, true)?.is_none();
            Ok((live, deactivated, space_gone))
        })
        .await
        .unwrap();
    assert_eq!(rest, (true, true, true));
}

async fn comments_crud_soft_delete_and_search(open: &impl Fn() -> Db) {
    use crate::domain::CommentId;
    use crate::domain::spaces::Role;

    let db = open();
    let (alice, eng) = seed_user_and_space(&db).await;
    let (bob, carol, hr_page, eng_page, gone_page, c1, c2, c3, hr_c) = db
        .write(move |tx| {
            let bob = tx.create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let carol = tx.create_user(&NewUser {
                username: "carol".into(),
                display_name: "Carol".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let hr = tx.create_space(&NewSpace {
                key: "hr".into(),
                name: "HR".into(),
                created_at: 100,
            })?;
            let g_hr = tx.create_group(&NewGroup {
                name: "HR Group".into(),
                description: String::new(),
                created_at: 100,
            })?;
            tx.add_group_member(g_hr, carol)?;
            tx.set_group_role(hr, g_hr, Role::Viewer)?;
            tx.set_user_role(eng, bob, Role::Viewer)?;

            let eng_page = tx.save_page(&new_page(eng, alice, "Runbook", "steps"))?.id;
            let gone_page = tx.save_page(&new_page(eng, alice, "Gone", "old steps"))?.id;
            let hr_page = tx.save_page(&new_page(hr, alice, "Payroll", "secret"))?.id;

            let c1 = tx.add_comment(&NewComment {
                page_id: eng_page,
                parent_id: None,
                author_id: alice,
                via: Some("Claude Code".into()),
                body: "first deploy note".into(),
                anchor: None,
                now: 200,
            })?;
            let c2 = tx.add_comment(&NewComment {
                page_id: eng_page,
                parent_id: Some(c1),
                author_id: bob,
                via: None,
                body: "reply deploy check".into(),
                anchor: None,
                now: 210,
            })?;
            let c3 = tx.add_comment(&NewComment {
                page_id: gone_page,
                parent_id: None,
                author_id: alice,
                via: None,
                body: "comment on deleted deploy page".into(),
                anchor: None,
                now: 220,
            })?;
            tx.set_deleted(gone_page, Some(alice), 225)?;
            let hr_c = tx.add_comment(&NewComment {
                page_id: hr_page,
                parent_id: None,
                author_id: alice,
                via: None,
                body: "private deploy payroll".into(),
                anchor: None,
                now: 230,
            })?;
            Ok((bob, carol, hr_page, eng_page, gone_page, c1, c2, c3, hr_c))
        })
        .await
        .unwrap();

    // comments() returns rows oldest first, with author details and via.
    let list = db.read(move |tx| tx.comments(eng_page)).await.unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].id, c1);
    assert_eq!(list[0].via.as_deref(), Some("Claude Code"));
    assert_eq!(list[0].author_username, "alice");
    assert_eq!(list[1].id, c2);
    assert_eq!(list[1].parent_id, Some(c1));

    // update_comment updates body + edited_at and updates comments_fts.
    let updated = db
        .write(move |tx| tx.update_comment(c2, "updated rollback reply", 240))
        .await
        .unwrap();
    assert!(updated);
    let got_c2 = db
        .read(move |tx| tx.comment(c2))
        .await
        .unwrap()
        .expect("live comment");
    assert_eq!(got_c2.body, "updated rollback reply");
    assert_eq!(got_c2.edited_at, Some(240));

    // search_comments respects visibility, excludes deleted pages and missing spaces.
    let bob_deploy = db
        .read(move |tx| {
            tx.search_comments(&CommentSearchQuery {
                user_id: bob,
                site_admin: false,
                fts_expr: "\"deploy\"*".into(),
                space_key: None,
                limit: 10,
            })
        })
        .await
        .unwrap();
    assert_eq!(
        bob_deploy
            .iter()
            .map(|h| h.comment_id)
            .collect::<Vec<CommentId>>(),
        vec![c1]
    );
    assert_eq!(bob_deploy[0].page_id, eng_page);
    assert_eq!(bob_deploy[0].space_key, "eng");
    assert_eq!(bob_deploy[0].page_title, "Runbook");
    assert_eq!(bob_deploy[0].slug, "runbook");
    assert!(bob_deploy[0].snippet.contains('\u{E000}'));

    let bob_rollback = db
        .read(move |tx| {
            tx.search_comments(&CommentSearchQuery {
                user_id: bob,
                site_admin: false,
                fts_expr: "\"rollback\"*".into(),
                space_key: None,
                limit: 10,
            })
        })
        .await
        .unwrap();
    assert_eq!(
        bob_rollback
            .iter()
            .map(|h| h.comment_id)
            .collect::<Vec<_>>(),
        vec![c2]
    );

    // Carol sees hr via group only.
    let carol_hits = db
        .read(move |tx| {
            tx.search_comments(&CommentSearchQuery {
                user_id: carol,
                site_admin: false,
                fts_expr: "\"deploy\"*".into(),
                space_key: None,
                limit: 10,
            })
        })
        .await
        .unwrap();
    assert_eq!(
        carol_hits.iter().map(|h| h.comment_id).collect::<Vec<_>>(),
        vec![hr_c]
    );

    // Soft-deleting c1 hides it from comment() and search_comments(), keeps it in comments().
    assert!(
        db.write(move |tx| tx.delete_comment(c1, 250))
            .await
            .unwrap()
    );
    assert!(
        !db.write(move |tx| tx.delete_comment(c1, 251))
            .await
            .unwrap()
    );
    assert!(
        !db.write(move |tx| tx.update_comment(c1, "nope", 252))
            .await
            .unwrap()
    );
    assert!(db.read(move |tx| tx.comment(c1)).await.unwrap().is_none());
    let list_after = db.read(move |tx| tx.comments(eng_page)).await.unwrap();
    assert_eq!(list_after.len(), 2);
    assert_eq!(list_after[0].deleted_at, Some(250));

    let bob_after_del = db
        .read(move |tx| {
            tx.search_comments(&CommentSearchQuery {
                user_id: bob,
                site_admin: false,
                fts_expr: "\"deploy\"*".into(),
                space_key: None,
                limit: 10,
            })
        })
        .await
        .unwrap();
    assert!(bob_after_del.is_empty());

    // Deactivated users see nothing.
    db.write(move |tx| tx.set_deactivated(carol, Some(260)))
        .await
        .unwrap();
    let carol_deact = db
        .read(move |tx| {
            tx.search_comments(&CommentSearchQuery {
                user_id: carol,
                site_admin: false,
                fts_expr: "\"deploy\"*".into(),
                space_key: None,
                limit: 10,
            })
        })
        .await
        .unwrap();
    assert!(carol_deact.is_empty());

    // Purging a page with threaded comments clears parent_id and cleans comments + comments_fts.
    db.write(move |tx| {
        tx.set_deleted(eng_page, Some(alice), 270)?;
        tx.purge_subtree(eng, eng_page)?;
        Ok(())
    })
    .await
    .unwrap();
    assert!(
        db.read(move |tx| tx.comments(eng_page))
            .await
            .unwrap()
            .is_empty()
    );

    let _ = (hr_page, gone_page, c3);
}

/// Alice (site admin, from `seed_user_and_space`), plus bob (viewer in eng), carol (no role)
/// and a second space `hr` with one page. Returns (alice, bob, carol, eng page, hr page).
async fn seed_watchers(
    db: &Db,
) -> (
    UserId,
    UserId,
    UserId,
    crate::domain::PageId,
    crate::domain::PageId,
) {
    use crate::domain::spaces::Role;
    let (alice, eng) = seed_user_and_space(db).await;
    db.write(move |tx| {
        let mut ids = Vec::new();
        for name in ["bob", "carol"] {
            ids.push(tx.create_user(&NewUser {
                username: name.into(),
                display_name: name.to_uppercase(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?);
        }
        let hr = tx.create_space(&NewSpace {
            key: "hr".into(),
            name: "HR".into(),
            created_at: 100,
        })?;
        tx.set_user_role(eng, ids[0], Role::Viewer)?;
        let page = tx.save_page(&new_page(eng, alice, "Doc", "d"))?.id;
        let other = tx.save_page(&new_page(hr, alice, "HR Doc", "h"))?.id;
        Ok((alice, ids[0], ids[1], page, other))
    })
    .await
    .unwrap()
}

async fn watches_are_idempotent_counted_and_filtered_by_visibility(open: &impl Fn() -> Db) {
    let db = open();
    let (alice, bob, carol, page, hr_page) = seed_watchers(&db).await;

    // Watching twice is one row; unwatching a page you do not watch is fine.
    db.write(move |tx| {
        tx.watch(bob, page)?;
        tx.watch(bob, page)?;
        tx.watch(alice, page)?;
        tx.unwatch(carol, page)
    })
    .await
    .unwrap();
    let state = db.read(move |tx| tx.watch_state(page, bob)).await.unwrap();
    assert_eq!((state.count, state.you), (2, true));
    let state = db
        .read(move |tx| tx.watch_state(page, carol))
        .await
        .unwrap();
    assert_eq!((state.count, state.you), (2, false));

    // A deactivated watcher is not counted.
    db.write(move |tx| tx.set_deactivated(alice, Some(200)))
        .await
        .unwrap();
    let state = db.read(move |tx| tx.watch_state(page, bob)).await.unwrap();
    assert_eq!(state.count, 1);
    db.write(move |tx| tx.set_deactivated(alice, None))
        .await
        .unwrap();

    // Watched pages: by title, only where the user still has a role.
    db.write(move |tx| {
        tx.watch(alice, hr_page)?;
        tx.watch(bob, hr_page)?; // bob has no role in hr: never listed
        Ok(())
    })
    .await
    .unwrap();
    let titles = |v: Vec<crate::store::WatchedPage>| {
        v.into_iter()
            .map(|w| (w.title, w.space_key))
            .collect::<Vec<_>>()
    };
    let admin = db
        .read(move |tx| tx.watched_pages(alice, true))
        .await
        .unwrap();
    assert_eq!(
        titles(admin),
        [("Doc".into(), "eng".into()), ("HR Doc".into(), "hr".into())]
    );
    let viewer = db
        .read(move |tx| tx.watched_pages(bob, false))
        .await
        .unwrap();
    assert_eq!(titles(viewer), [("Doc".into(), "eng".into())]);

    // A trashed page and a deleted space drop out; the row stays.
    db.write(move |tx| tx.set_deleted(page, Some(alice), 300))
        .await
        .unwrap();
    let viewer = db
        .read(move |tx| tx.watched_pages(bob, false))
        .await
        .unwrap();
    assert!(viewer.is_empty());
    let admin = db
        .read(move |tx| tx.watched_pages(alice, true))
        .await
        .unwrap();
    assert_eq!(titles(admin), [("HR Doc".into(), "hr".into())]);
    db.write(move |tx| {
        let hr = tx.space_for(alice, true, "hr")?.unwrap().space.id;
        tx.soft_delete_space(hr, alice, 400)
    })
    .await
    .unwrap();
    assert!(
        db.read(move |tx| tx.watched_pages(alice, true))
            .await
            .unwrap()
            .is_empty()
    );

    // Unwatch removes the row.
    db.write(move |tx| tx.unwatch(alice, hr_page))
        .await
        .unwrap();
    let state = db
        .read(move |tx| tx.watch_state(hr_page, alice))
        .await
        .unwrap();
    assert_eq!((state.count, state.you), (1, false));
}

async fn notifications_fan_out_collapse_inbox_and_visibility(open: &impl Fn() -> Db) {
    use crate::store::{FanOut, InboxQuery, NoticeKind};
    let db = open();
    let (alice, bob, carol, doc, hr_doc) = seed_watchers(&db).await;
    let edit = move |page, actor, version, via: Option<&str>, now| FanOut {
        kind: NoticeKind::Edit,
        page,
        comment: None,
        version: Some(version),
        actor,
        via: via.map(String::from),
        now,
        direct: Vec::new(),
    };
    let inbox = |db: &Db, user, admin, unread_only, before, limit| {
        let (db, q) = (
            db.clone(),
            InboxQuery {
                user,
                site_admin: admin,
                unread_only,
                before,
                limit,
            },
        );
        async move { db.read(move |tx| tx.notifications(&q)).await.unwrap() }
    };

    // bob (viewer), carol (no role) and alice (the actor) watch the doc; bob also watches an
    // hr page he cannot see.
    db.write(move |tx| {
        for (u, p) in [(bob, doc), (carol, doc), (alice, doc), (bob, hr_doc)] {
            tx.watch(u, p)?;
        }
        Ok(())
    })
    .await
    .unwrap();

    // One recipient: bob. Not the actor, not carol (no role), nothing for the hr page.
    let n = db
        .write(move |tx| tx.fan_out(&edit(doc, alice, 2, Some("Claude Code"), 200)))
        .await
        .unwrap();
    assert_eq!(n, 1);
    let rows = inbox(&db, bob, false, false, None, 50).await;
    assert_eq!(rows.len(), 1);
    let r = &rows[0];
    assert_eq!(
        (r.kind, r.version, r.comment),
        (NoticeKind::Edit, Some(2), None)
    );
    assert_eq!(
        (r.title.as_str(), r.space_key.as_str(), r.slug.as_str()),
        ("Doc", "eng", "doc")
    );
    assert_eq!(
        (
            r.actor_username.as_str(),
            r.actor_display_name.as_str(),
            r.via.as_deref()
        ),
        ("alice", "Alice", Some("Claude Code"))
    );
    assert_eq!((r.created_at, r.read_at), (200, None));
    assert!(inbox(&db, carol, false, false, None, 50).await.is_empty());
    assert!(inbox(&db, alice, true, false, None, 50).await.is_empty());

    // The second edit collapses into the same unread row.
    let n = db
        .write(move |tx| tx.fan_out(&edit(doc, alice, 3, None, 210)))
        .await
        .unwrap();
    assert_eq!(n, 1);
    let rows = inbox(&db, bob, false, false, None, 50).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, r.id);
    assert_eq!(
        (rows[0].version, rows[0].via.clone(), rows[0].created_at),
        (Some(3), None, 210)
    );
    assert_eq!(
        db.read(move |tx| tx.unread_count(bob, false))
            .await
            .unwrap(),
        1
    );

    // Marking read: someone else's id and an unknown id change nothing; the owner's id does.
    let id = r.id;
    let changed = db
        .write(move |tx| {
            Ok((
                tx.mark_read(carol, Some(&[id]), 220)?,
                tx.mark_read(bob, Some(&[id + 1000]), 220)?,
                tx.mark_read(bob, Some(&[]), 220)?,
                tx.mark_read(bob, Some(&[id]), 220)?,
                tx.mark_read(bob, Some(&[id]), 221)?,
            ))
        })
        .await
        .unwrap();
    assert_eq!(changed, (0, 0, 0, 1, 0));
    assert_eq!(
        db.read(move |tx| tx.unread_count(bob, false))
            .await
            .unwrap(),
        0
    );

    // After it is read, the next edit inserts a new row. Newest first, unread filter, cursor.
    db.write(move |tx| tx.fan_out(&edit(doc, alice, 4, None, 230)))
        .await
        .unwrap();
    let rows = inbox(&db, bob, false, false, None, 50).await;
    assert_eq!(
        rows.iter().map(|n| n.version).collect::<Vec<_>>(),
        [Some(4), Some(3)]
    );
    assert_eq!(rows[1].read_at, Some(220));
    assert_eq!(inbox(&db, bob, false, true, None, 50).await.len(), 1);
    let first = inbox(&db, bob, false, false, None, 1).await;
    assert_eq!(first[0].version, Some(4));
    let older = inbox(
        &db,
        bob,
        false,
        false,
        Some((first[0].created_at, first[0].id)),
        1,
    )
    .await;
    assert_eq!(
        older.iter().map(|n| n.version).collect::<Vec<_>>(),
        [Some(3)]
    );

    // Visibility is read on every call: a lost role, a trashed page and a deleted space all
    // empty the inbox and the count, and nothing comes back as unread by itself.
    db.write(move |tx| {
        let eng = tx.space_for(alice, true, "eng")?.unwrap().space.id;
        tx.remove_user_role(eng, bob)
    })
    .await
    .unwrap();
    assert!(inbox(&db, bob, false, false, None, 50).await.is_empty());
    assert_eq!(
        db.read(move |tx| tx.unread_count(bob, false))
            .await
            .unwrap(),
        0
    );
    db.write(move |tx| {
        let eng = tx.space_for(alice, true, "eng")?.unwrap().space.id;
        tx.set_user_role(eng, bob, crate::domain::spaces::Role::Viewer)
    })
    .await
    .unwrap();
    assert_eq!(inbox(&db, bob, false, false, None, 50).await.len(), 2);
    db.write(move |tx| tx.set_deleted(doc, Some(alice), 300))
        .await
        .unwrap();
    assert!(inbox(&db, bob, false, false, None, 50).await.is_empty());
    assert_eq!(
        db.read(move |tx| tx.unread_count(bob, false))
            .await
            .unwrap(),
        0
    );

    // Mark all read, including rows that are hidden right now.
    let n = db
        .write(move |tx| tx.mark_read(bob, None, 310))
        .await
        .unwrap();
    assert_eq!(n, 1);
}

async fn notifications_direct_recipients_and_precedence(open: &impl Fn() -> Db) {
    use crate::domain::spaces::Role;
    use crate::store::{FanOut, InboxQuery, NoticeKind};
    let db = open();
    let (alice, bob, carol, doc, _hr_doc) = seed_watchers(&db).await;
    let (dave, cid) = db
        .write(move |tx| {
            let dave = tx.create_user(&NewUser {
                username: "dave".into(),
                display_name: "Dave".into(),
                password_hash: "hash".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            })?;
            let gid = tx.create_group(&NewGroup {
                name: "Writers".into(),
                description: String::new(),
                created_at: 100,
            })?;
            tx.add_group_member(gid, dave)?;
            let eng = tx.space_for(alice, true, "eng")?.unwrap().space.id;
            tx.set_group_role(eng, gid, Role::Editor)?;
            tx.watch(bob, doc)?;
            let cid = tx.add_comment(&NewComment {
                page_id: doc,
                parent_id: None,
                author_id: alice,
                via: None,
                body: "hi".into(),
                anchor: None,
                now: 150,
            })?;
            Ok((dave, cid))
        })
        .await
        .unwrap();

    let inbox = |db: &Db, user, admin| {
        let (db, q) = (
            db.clone(),
            InboxQuery {
                user,
                site_admin: admin,
                unread_only: false,
                before: None,
                limit: 50,
            },
        );
        async move { db.read(move |tx| tx.notifications(&q)).await.unwrap() }
    };

    // bob watches (Comment) and is in direct twice (Reply and Comment): gets one Reply.
    // dave does not watch, has role via live group: gets Reply.
    // alice (actor) and carol (no role) get nothing.
    let n = db
        .write(move |tx| {
            tx.fan_out(&FanOut {
                kind: NoticeKind::Comment,
                page: doc,
                comment: Some(cid),
                version: None,
                actor: alice,
                via: Some("Claude Code".into()),
                now: 200,
                direct: vec![
                    (dave, NoticeKind::Reply),
                    (bob, NoticeKind::Comment),
                    (bob, NoticeKind::Reply),
                    (alice, NoticeKind::Reply),
                    (carol, NoticeKind::Reply),
                ],
            })
        })
        .await
        .unwrap();
    assert_eq!(n, 2);

    let bob_rows = inbox(&db, bob, false).await;
    assert_eq!(bob_rows.len(), 1);
    assert_eq!(
        (
            bob_rows[0].kind,
            bob_rows[0].comment,
            bob_rows[0].version,
            bob_rows[0].via.as_deref()
        ),
        (NoticeKind::Reply, Some(cid), None, Some("Claude Code"))
    );
    let dave_rows = inbox(&db, dave, false).await;
    assert_eq!(dave_rows.len(), 1);
    assert_eq!(
        (dave_rows[0].kind, dave_rows[0].comment),
        (NoticeKind::Reply, Some(cid))
    );
    assert!(inbox(&db, alice, true).await.is_empty());
    assert!(inbox(&db, carol, false).await.is_empty());

    // Deactivated direct recipient gets nothing.
    db.write(move |tx| tx.set_deactivated(dave, Some(205)))
        .await
        .unwrap();
    let n = db
        .write(move |tx| {
            tx.fan_out(&FanOut {
                kind: NoticeKind::Comment,
                page: doc,
                comment: Some(cid),
                version: None,
                actor: alice,
                via: None,
                now: 206,
                direct: vec![(dave, NoticeKind::Reply)],
            })
        })
        .await
        .unwrap();
    assert_eq!(n, 1); // bob only (as watcher Comment)
    db.write(move |tx| tx.set_deactivated(dave, None))
        .await
        .unwrap();
    assert_eq!(inbox(&db, dave, false).await.len(), 1);

    // Edit collapsing still works when comment/reply rows exist, and skips a recipient whose
    // direct kind on that edit is greater (Mention > Edit).
    db.write(move |tx| {
        tx.fan_out(&FanOut {
            kind: NoticeKind::Edit,
            page: doc,
            comment: None,
            version: Some(2),
            actor: alice,
            via: None,
            now: 210,
            direct: Vec::new(),
        })
    })
    .await
    .unwrap();
    let n = db
        .write(move |tx| {
            tx.fan_out(&FanOut {
                kind: NoticeKind::Edit,
                page: doc,
                comment: None,
                version: Some(3),
                actor: alice,
                via: None,
                now: 220,
                direct: vec![(bob, NoticeKind::Mention)],
            })
        })
        .await
        .unwrap();
    assert_eq!(n, 1); // bob got Mention, did not collapse v2 Edit
    let bob_rows = inbox(&db, bob, false).await;
    assert_eq!(
        bob_rows
            .iter()
            .map(|r| (r.kind, r.version))
            .collect::<Vec<_>>(),
        [
            (NoticeKind::Mention, Some(3)),
            (NoticeKind::Edit, Some(2)),
            (NoticeKind::Comment, None),
            (NoticeKind::Reply, None),
        ]
    );

    let n = db
        .write(move |tx| {
            tx.fan_out(&FanOut {
                kind: NoticeKind::Edit,
                page: doc,
                comment: None,
                version: Some(4),
                actor: alice,
                via: None,
                now: 230,
                direct: Vec::new(),
            })
        })
        .await
        .unwrap();
    assert_eq!(n, 1);
    let bob_rows = inbox(&db, bob, false).await;
    assert_eq!(
        bob_rows
            .iter()
            .map(|r| (r.kind, r.version))
            .collect::<Vec<_>>(),
        [
            (NoticeKind::Edit, Some(4)),
            (NoticeKind::Mention, Some(3)),
            (NoticeKind::Comment, None),
            (NoticeKind::Reply, None),
        ]
    );

    // If direct has a lower kind than watcher_kind, a watcher gets watcher_kind (not two rows)
    // and a non-watcher gets the direct kind.
    let n = db
        .write(move |tx| {
            tx.fan_out(&FanOut {
                kind: NoticeKind::Reply,
                page: doc,
                comment: Some(cid),
                version: None,
                actor: alice,
                via: None,
                now: 240,
                direct: vec![(bob, NoticeKind::Comment), (dave, NoticeKind::Comment)],
            })
        })
        .await
        .unwrap();
    assert_eq!(n, 2);
    assert_eq!(inbox(&db, bob, false).await[0].kind, NoticeKind::Reply);
    assert_eq!(inbox(&db, dave, false).await[0].kind, NoticeKind::Comment);
}

async fn users_by_names_and_space_mention_targets(open: &impl Fn() -> Db) {
    use crate::domain::spaces::Role;
    let db = open();
    let (alice, bob, carol, dave, erin, eng) = db
        .write(|tx| {
            let new_u = |name: &str, admin: bool| NewUser {
                username: name.into(),
                display_name: name.to_uppercase(),
                password_hash: "h".into(),
                is_site_admin: admin,
                must_change_password: false,
                created_at: 100,
            };
            let alice = tx.create_user(&new_u("alice", true))?;
            let bob = tx.create_user(&new_u("bob", false))?;
            let carol = tx.create_user(&new_u("carol", false))?;
            let dave = tx.create_user(&new_u("dave", false))?;
            let erin = tx.create_user(&new_u("erin", false))?;
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 100,
            })?;
            tx.set_user_role(eng, bob, Role::Viewer)?;
            let live_g = tx.create_group(&NewGroup {
                name: "Team".into(),
                description: String::new(),
                created_at: 100,
            })?;
            tx.add_group_member(live_g, carol)?;
            tx.set_group_role(eng, live_g, Role::Editor)?;
            let dead_g = tx.create_group(&NewGroup {
                name: "Old".into(),
                description: String::new(),
                created_at: 100,
            })?;
            tx.add_group_member(dead_g, erin)?;
            tx.set_group_role(eng, dead_g, Role::Viewer)?;
            tx.soft_delete_group(dead_g, 110)?;
            tx.set_user_role(eng, dave, Role::Editor)?;
            tx.set_deactivated(dave, Some(120))?;
            Ok((alice, bob, carol, dave, erin, eng))
        })
        .await
        .unwrap();

    // Empty slice is a no-op.
    assert!(
        db.read(|tx| tx.users_by_names(&[]))
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        db.read(move |tx| tx.space_mention_targets(eng, &[]))
            .await
            .unwrap()
            .is_empty()
    );

    let names: Vec<String> = ["alice", "bob", "carol", "dave", "erin", "ghost"]
        .into_iter()
        .map(String::from)
        .collect();
    let users = db
        .read({
            let names = names.clone();
            move |tx| tx.users_by_names(&names)
        })
        .await
        .unwrap();
    let mut got_names: Vec<_> = users.iter().map(|u| u.username.as_str()).collect();
    got_names.sort();
    // Includes deactivated dave; excludes unknown ghost.
    assert_eq!(got_names, ["alice", "bob", "carol", "dave", "erin"]);

    let targets = db
        .read(move |tx| tx.space_mention_targets(eng, &names))
        .await
        .unwrap();
    let by_id: std::collections::HashMap<_, _> = targets
        .into_iter()
        .map(|t| (t.user_id, (t.username, t.can_see)))
        .collect();
    assert_eq!(by_id.get(&alice).map(|v| v.1), Some(true)); // site admin
    assert_eq!(by_id.get(&bob).map(|v| v.1), Some(true)); // direct role
    assert_eq!(by_id.get(&carol).map(|v| v.1), Some(true)); // live group
    assert_eq!(by_id.get(&dave).map(|v| v.1), Some(false)); // deactivated
    assert_eq!(by_id.get(&erin).map(|v| v.1), Some(false)); // deleted group only
}

async fn space_people_filters_prefix_orders_can_see_first_and_skips_deactivated(
    open: &impl Fn() -> Db,
) {
    use crate::domain::spaces::Role;
    let db = open();
    let eng = db
        .write(|tx| {
            let new_u = |username: &str, display_name: &str, admin: bool| NewUser {
                username: username.into(),
                display_name: display_name.into(),
                password_hash: "h".into(),
                is_site_admin: admin,
                must_change_password: false,
                created_at: 100,
            };
            let _aaron = tx.create_user(&new_u("aaron", "Aaron Outsider", false))?;
            let _alice = tx.create_user(&new_u("alice", "Alice Admin", true))?;
            let bob = tx.create_user(&new_u("bob", "Albie Viewer", false))?;
            let carol = tx.create_user(&new_u("carol", "Carol Group", false))?;
            let dave = tx.create_user(&new_u("dave", "Al Deactivated", false))?;
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 100,
            })?;
            tx.set_user_role(eng, bob, Role::Viewer)?;
            let g = tx.create_group(&NewGroup {
                name: "Eng".into(),
                description: String::new(),
                created_at: 100,
            })?;
            tx.add_group_member(g, carol)?;
            tx.set_group_role(eng, g, Role::Editor)?;
            tx.set_deactivated(dave, Some(105))?;
            Ok(eng)
        })
        .await
        .unwrap();

    // Prefix "al" (case-insensitive): matches alice (username & display), bob ("Albie Viewer"),
    // excludes aaron, carol, and deactivated dave; alice and bob can_see=true.
    let hits = db
        .read(move |tx| tx.space_people(eng, Some("AL"), 8))
        .await
        .unwrap();
    let summary: Vec<_> = hits
        .iter()
        .map(|p| (p.username.as_str(), p.can_see))
        .collect();
    assert_eq!(summary, [("alice", true), ("bob", true)]);

    // Empty query: all active users, can_see=true first (alice, bob, carol), then aaron.
    let all = db
        .read(move |tx| tx.space_people(eng, None, 8))
        .await
        .unwrap();
    let all_summary: Vec<_> = all
        .iter()
        .map(|p| (p.username.as_str(), p.can_see))
        .collect();
    assert_eq!(
        all_summary,
        [
            ("alice", true),
            ("bob", true),
            ("carol", true),
            ("aaron", false)
        ]
    );
    // Respects limit.
    let limited = db
        .read(move |tx| tx.space_people(eng, None, 2))
        .await
        .unwrap();
    assert_eq!(limited.len(), 2);
}

async fn notifications_carry_others_count_and_comment_snippet(open: &impl Fn() -> Db) {
    use crate::domain::spaces::Role;
    use crate::store::{FanOut, InboxQuery, NoticeKind};
    let db = open();
    let (alice, bob, carol, dave, eng, doc) = db
        .write(|tx| {
            let new_u = |name: &str| NewUser {
                username: name.into(),
                display_name: name.to_uppercase(),
                password_hash: "h".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 100,
            };
            let alice = tx.create_user(&new_u("alice"))?;
            let bob = tx.create_user(&new_u("bob"))?;
            let carol = tx.create_user(&new_u("carol"))?;
            let dave = tx.create_user(&new_u("dave"))?;
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Engineering".into(),
                created_at: 100,
            })?;
            for u in [alice, bob, carol, dave] {
                tx.set_user_role(eng, u, Role::Editor)?;
            }
            let doc = tx.save_page(&new_page(eng, alice, "Doc", "v1"))?.id;
            tx.watch(dave, doc)?;
            Ok((alice, bob, carol, dave, eng, doc))
        })
        .await
        .unwrap();

    // Save v2 (alice), v3 (carol), v4 (bob) -> dave's collapsed edit has shown actor bob and
    // 2 distinct other actors (alice, carol) across versions 2..=4.
    db.write(move |tx| {
        for (base, ver, actor, text, ts) in [
            (1u32, 2u32, alice, "v2", 200),
            (2u32, 3u32, carol, "v3", 210),
            (3u32, 4u32, bob, "v4", 220),
        ] {
            tx.save_page(&PageWrite {
                id: Some(doc),
                space_id: eng,
                parent_id: None,
                position: 0,
                slug: "doc".into(),
                title: "Doc".into(),
                body: text.into(),
                base_version: Some(base),
                actor_id: actor,
                via: None,
                summary: String::new(),
                now: ts,
            })?;
            tx.fan_out(&FanOut {
                kind: NoticeKind::Edit,
                page: doc,
                comment: None,
                version: Some(ver),
                actor,
                via: None,
                now: ts,
                direct: Vec::new(),
            })?;
        }
        Ok(())
    })
    .await
    .unwrap();

    let rows = db
        .read(move |tx| {
            tx.notifications(&InboxQuery {
                user: dave,
                site_admin: false,
                unread_only: false,
                before: None,
                limit: 50,
            })
        })
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].edit_count, 3);
    assert_eq!(rows[0].from_version, Some(2));
    assert_eq!(rows[0].version, Some(4));
    assert_eq!(rows[0].others_count, 2);
    assert_eq!(rows[0].snippet, None);

    // Comment with CRLF and LF line breaks over 140 chars is flattened and truncated to 140 chars,
    // and clearing it to NULL when the comment is soft-deleted.
    let long_body = format!("First line\r\nSecond line\n{}", "x".repeat(150));
    let expected_snippet: String = format!("First line Second line {}", "x".repeat(150))
        .chars()
        .take(140)
        .collect();
    assert_eq!(expected_snippet.chars().count(), 140);

    let cid = db
        .write(move |tx| {
            let cid = tx.add_comment(&NewComment {
                page_id: doc,
                parent_id: None,
                author_id: alice,
                via: None,
                body: long_body,
                anchor: None,
                now: 250,
            })?;
            tx.fan_out(&FanOut {
                kind: NoticeKind::Comment,
                page: doc,
                comment: Some(cid),
                version: None,
                actor: alice,
                via: None,
                now: 250,
                direct: vec![(bob, NoticeKind::Mention)],
            })?;
            Ok(cid)
        })
        .await
        .unwrap();

    let dave_rows = db
        .read(move |tx| {
            tx.notifications(&InboxQuery {
                user: dave,
                site_admin: false,
                unread_only: false,
                before: None,
                limit: 50,
            })
        })
        .await
        .unwrap();
    assert_eq!(dave_rows[0].kind, NoticeKind::Comment);
    assert_eq!(dave_rows[0].others_count, 0);
    assert_eq!(
        dave_rows[0].snippet.as_deref(),
        Some(expected_snippet.as_str())
    );

    let bob_rows = db
        .read(move |tx| {
            tx.notifications(&InboxQuery {
                user: bob,
                site_admin: false,
                unread_only: false,
                before: None,
                limit: 50,
            })
        })
        .await
        .unwrap();
    assert_eq!(bob_rows[0].kind, NoticeKind::Mention);
    assert_eq!(bob_rows[0].others_count, 0);
    assert_eq!(
        bob_rows[0].snippet.as_deref(),
        Some(expected_snippet.as_str())
    );

    // Soft-deleting the comment turns snippet into None.
    db.write(move |tx| tx.delete_comment(cid, 300))
        .await
        .unwrap();
    let dave_after_delete = db
        .read(move |tx| {
            tx.notifications(&InboxQuery {
                user: dave,
                site_admin: false,
                unread_only: false,
                before: None,
                limit: 50,
            })
        })
        .await
        .unwrap();
    assert_eq!(dave_after_delete[0].snippet, None);
}
