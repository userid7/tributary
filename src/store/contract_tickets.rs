//! Port contract tests for tickets (SPEC section 17). Run from `contract::run` against every adapter.

use crate::domain::{PageId, SpaceId, UserId};
use crate::store::sqlite::Db;
use crate::store::{
    CategoryFilter, EpicFilter, EpicProgress, FieldKind, LinkKind, NewSpace, NewTicketEvent,
    NewUser, PageKind, PageWrite, Priority, SearchQuery, StatusCategory, TicketQuery, TicketRow,
    TicketSort, TicketType, Tx,
};

pub async fn run(open: &impl Fn() -> Db) {
    ticket_pages_stay_out_of_the_tree_and_the_title_rule(open).await;
    settings_prefix_and_numbers(open).await;
    statuses_and_deleting_with_a_fallback(open).await;
    rows_labels_events_lists_and_purge(open).await;
    custom_fields_values_and_filters(open).await;
    list_rows_carry_fields_epic_key_and_progress(open).await;
    flow_tickets_are_live_tickets_with_their_status_changes(open).await;
    links_between_tickets(open).await;
    saved_filters_belong_to_a_person_and_a_space(open).await;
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

async fn settings_prefix_and_numbers(open: &impl Fn() -> Db) {
    let db = open();
    let (_user, space) = seed(&db).await;
    db.write(move |tx| {
        let s = tx.ticket_settings(space)?;
        assert!(!s.enabled && s.prefix.is_none() && s.next_number == 1);
        tx.set_tickets_enabled(space, true)?;
        tx.set_ticket_prefix(space, "ENG")?;
        assert_eq!(tx.space_by_ticket_prefix("ENG")?, Some(space));
        assert_eq!(tx.space_by_ticket_prefix("OPS")?, None);
        assert_eq!(tx.take_ticket_number(space)?, 1);
        assert_eq!(tx.take_ticket_number(space)?, 2);
        let s = tx.ticket_settings(space)?;
        assert!(s.enabled);
        assert_eq!(s.prefix.as_deref(), Some("ENG"));
        assert_eq!(s.next_number, 3);
        let other = tx.create_space(&NewSpace {
            key: "ops".into(),
            name: "Ops".into(),
            created_at: 100,
        })?;
        assert!(matches!(
            tx.set_ticket_prefix(other, "ENG"),
            Err(crate::domain::Error::Invalid(_))
        ));
        Ok(())
    })
    .await
    .expect("settings");
}

async fn statuses_and_deleting_with_a_fallback(open: &impl Fn() -> Db) {
    let db = open();
    let (user, space) = seed(&db).await;
    db.write(move |tx| {
        tx.set_tickets_enabled(space, true)?;
        tx.set_ticket_prefix(space, "ENG")?;
        let todo = tx.add_ticket_status(space, "To do", StatusCategory::Todo, 0)?;
        let doing = tx.add_ticket_status(space, "Doing", StatusCategory::InProgress, 1)?;
        let done = tx.add_ticket_status(space, "Done", StatusCategory::Done, 2)?;
        assert!(matches!(
            tx.add_ticket_status(space, "DOING", StatusCategory::Todo, 3),
            Err(crate::domain::Error::Invalid(_))
        ));
        tx.update_ticket_status(doing, "In flight", StatusCategory::InProgress)?;
        tx.set_ticket_status_order(&[done, doing, todo])?;
        let names: Vec<String> = tx
            .ticket_statuses(space)?
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(names, ["Done", "In flight", "To do"]);

        let page = tx.save_page_kind(&write(space, user, "One", "x"), PageKind::Ticket)?;
        let number = tx.take_ticket_number(space)?;
        tx.insert_ticket(&row(page.id, space, number, doing))?;
        tx.delete_ticket_status(doing, todo)?;
        assert_eq!(tx.ticket(page.id)?.expect("ticket").status_id, todo);
        assert_eq!(tx.tickets_in_status(todo)?, vec![page.id]);
        assert_eq!(tx.ticket_statuses(space)?.len(), 2);
        Ok(())
    })
    .await
    .expect("statuses");
}

fn row(page: PageId, space: SpaceId, number: i64, status: i64) -> TicketRow {
    TicketRow {
        page_id: page,
        space_id: space,
        number,
        kind: TicketType::Task,
        status_id: status,
        assignee_id: None,
        priority: Priority::Medium,
        due: None,
        points: None,
        sprint_id: None,
        epic_id: None,
        rank: 1.0,
        resolved_at: None,
        external_key: None,
    }
}

async fn rows_labels_events_lists_and_purge(open: &impl Fn() -> Db) {
    let db = open();
    let (user, space) = seed(&db).await;
    db.write(move |tx| {
        tx.set_tickets_enabled(space, true)?;
        tx.set_ticket_prefix(space, "ENG")?;
        let todo = tx.add_ticket_status(space, "To do", StatusCategory::Todo, 0)?;
        let done = tx.add_ticket_status(space, "Done", StatusCategory::Done, 1)?;
        let mut ids = Vec::new();
        for (i, title) in ["Alpha", "Beta", "Gamma"].into_iter().enumerate() {
            let page = tx.save_page_kind(&write(space, user, title, "x"), PageKind::Ticket)?;
            let n = tx.take_ticket_number(space)?;
            let mut r = row(page.id, space, n, if i == 2 { done } else { todo });
            r.rank = tx.bottom_rank(space, r.status_id)?;
            r.priority = if i == 0 {
                Priority::High
            } else {
                Priority::Low
            };
            r.points = (i == 1).then_some(2.5);
            r.external_key = (i == 1).then(|| "PROJ-9".to_string());
            tx.insert_ticket(&r)?;
            ids.push(page.id);
        }
        // by number and key
        assert_eq!(tx.ticket_by_number(space, 2)?.expect("2").page_id, ids[1]);
        assert_eq!(tx.ticket_by_key("ENG", 3)?.expect("3").page_id, ids[2]);
        assert!(tx.ticket_by_key("ENG", 9)?.is_none());
        let ext = tx.ticket_external_keys(space)?;
        assert_eq!(ext.len(), 1);
        assert_eq!(
            (ext[0].key.as_str(), ext[0].number, ext[0].live),
            ("PROJ-9", 2, true)
        );
        assert_eq!(ext[0].kind, TicketType::Task);
        assert!(tx.bottom_rank(space, todo)? > 1.0);

        // neighbours skip the card being moved; the column renumbers in rank order
        let (r0, r1) = (1024.0, 2048.0);
        assert_eq!(tx.neighbour_rank(space, todo, r0, true, ids[0])?, Some(r1));
        assert_eq!(tx.neighbour_rank(space, todo, r0, true, ids[1])?, None);
        assert_eq!(tx.neighbour_rank(space, todo, r1, false, ids[1])?, Some(r0));
        assert_eq!(tx.neighbour_rank(space, todo, r0, false, ids[1])?, None);
        let mut a = tx.ticket(ids[0])?.expect("alpha");
        a.rank = 3.0;
        tx.save_ticket(&a)?;
        let mut b = tx.ticket(ids[1])?.expect("beta");
        b.rank = 3.0 + 1e-12;
        tx.save_ticket(&b)?;
        tx.renumber_column(space, todo)?;
        assert_eq!(tx.ticket(ids[0])?.expect("alpha").rank, 1024.0);
        assert_eq!(tx.ticket(ids[1])?.expect("beta").rank, 2048.0);
        assert_eq!(
            tx.ticket(ids[2])?.expect("gamma").rank,
            r0,
            "other column untouched"
        );

        // labels: sorted, de-duplicated, replaced
        tx.set_ticket_labels(ids[0], &["web".into(), "api".into(), "web".into()])?;
        assert_eq!(tx.ticket_labels(ids[0])?, ["api", "web"]);
        tx.set_ticket_labels(ids[0], &["api".into()])?;
        assert_eq!(tx.ticket_labels(ids[0])?, ["api"]);

        // events come back oldest first
        for (at, new) in [(10, "a"), (20, "b")] {
            tx.add_ticket_event(&NewTicketEvent {
                page_id: ids[0],
                at,
                actor_id: Some(user),
                actor_via: None,
                field: "points".into(),
                old: None,
                new: Some(new.into()),
            })?;
        }
        let ev = tx.ticket_events(ids[0])?;
        assert_eq!(ev.len(), 2);
        assert_eq!(ev[0].new.as_deref(), Some("a"));
        assert_eq!(ev[0].actor_username.as_deref(), Some("alice"));

        // lists
        let q = |f: &dyn Fn(&mut TicketQuery)| {
            let mut q = TicketQuery {
                space_ids: vec![space],
                status_ids: vec![],
                category: None,
                assignee: None,
                types: vec![],
                label: None,
                priorities: vec![],
                sprint: None,
                epic: None,
                parent: None,
                fields: vec![],
                text: None,
                sort: TicketSort::Key,
                descending: false,
                limit: 50,
                offset: 0,
            };
            f(&mut q);
            q
        };
        let keys =
            |tx: &mut dyn Tx, q: &TicketQuery| -> Result<Vec<String>, crate::domain::Error> {
                Ok(tx.list_tickets(q)?.iter().map(|t| t.key()).collect())
            };
        assert_eq!(keys(tx, &q(&|_| {}))?, ["ENG-1", "ENG-2", "ENG-3"]);
        assert_eq!(
            keys(tx, &q(&|q| q.descending = true))?,
            ["ENG-3", "ENG-2", "ENG-1"]
        );
        assert_eq!(
            keys(tx, &q(&|q| q.category = Some(CategoryFilter::Open)))?,
            ["ENG-1", "ENG-2"]
        );
        assert_eq!(keys(tx, &q(&|q| q.label = Some("api".into())))?, ["ENG-1"]);
        assert_eq!(
            keys(tx, &q(&|q| q.priorities = vec![Priority::High]))?,
            ["ENG-1"]
        );
        assert_eq!(keys(tx, &q(&|q| q.text = Some("BET".into())))?, ["ENG-2"]);
        assert_eq!(keys(tx, &q(&|q| q.text = Some("%".into())))?.len(), 0);
        assert_eq!(
            keys(
                tx,
                &q(&|q| {
                    q.limit = 1;
                    q.offset = 1;
                })
            )?,
            ["ENG-2"]
        );
        assert_eq!(
            keys(
                tx,
                &q(&|q| {
                    q.sort = TicketSort::Points;
                    q.descending = true;
                })
            )?[0],
            "ENG-2"
        );
        assert_eq!(keys(tx, &q(&|q| q.assignee = Some(Some(user))))?.len(), 0);
        assert_eq!(keys(tx, &q(&|q| q.assignee = Some(None)))?.len(), 3);

        // parent and epic links
        tx.set_page_parent(ids[1], Some(ids[0]))?;
        let mut sub = tx.ticket(ids[1])?.expect("sub");
        sub.kind = TicketType::Subtask;
        sub.epic_id = Some(ids[2]);
        tx.save_ticket(&sub)?;
        assert_eq!(tx.subtask_ids(ids[0])?, vec![ids[1]]);
        assert!(tx.ticket_has_dependents(ids[0])?);
        assert!(tx.ticket_has_dependents(ids[2])?);
        assert!(!tx.ticket_has_dependents(ids[1])?);
        tx.set_page_parent(ids[1], None)?;
        assert!(tx.subtask_ids(ids[0])?.is_empty());

        // a trashed ticket leaves lookups and lists; purge removes its rows and clears epic_id
        tx.delete_subtree(space, ids[2], user, 50)?;
        assert!(tx.ticket(ids[2])?.is_none());
        assert!(tx.ticket_by_key("ENG", 3)?.is_none());
        assert_eq!(keys(tx, &q(&|_| {}))?, ["ENG-1", "ENG-2"]);
        let trash = tx.list_trash(space)?;
        assert_eq!(trash.len(), 1);
        assert_eq!(
            trash[0].key.as_deref(),
            Some("ENG-3"),
            "the trash shows the key"
        );
        tx.purge_subtree(space, ids[2])?;
        assert_eq!(tx.ticket(ids[1])?.expect("sub").epic_id, None);
        assert_eq!(tx.take_ticket_number(space)?, 4, "numbers are never reused");
        Ok(())
    })
    .await
    .expect("rows");
}

async fn custom_fields_values_and_filters(open: &impl Fn() -> Db) {
    let db = open();
    let (user, space) = seed(&db).await;
    db.write(move |tx| {
        tx.set_tickets_enabled(space, true)?;
        tx.set_ticket_prefix(space, "ENG")?;
        let todo = tx.add_ticket_status(space, "To do", StatusCategory::Todo, 0)?;
        let team = tx.add_ticket_field(
            space,
            "Team",
            FieldKind::Select,
            &["core".into(), "web".into()],
            1,
        )?;
        let note = tx.add_ticket_field(space, "Note", FieldKind::Text, &[], 0)?;
        let fields = tx.ticket_fields(space)?;
        assert_eq!(
            fields.iter().map(|f| f.id).collect::<Vec<_>>(),
            [note, team],
            "by position"
        );
        assert_eq!(fields[1].options, ["core", "web"]);
        assert_eq!(fields[1].kind, FieldKind::Select);
        tx.update_ticket_field(team, "Squad", &["core".into()])?;
        assert_eq!(tx.ticket_fields(space)?[1].name, "Squad");
        tx.set_ticket_field_order(&[team, note])?;
        assert_eq!(tx.ticket_fields(space)?[0].id, team);

        let mut pages = Vec::new();
        for title in ["One", "Two"] {
            let page = tx.save_page_kind(&write(space, user, title, "x"), PageKind::Ticket)?;
            let n = tx.take_ticket_number(space)?;
            tx.insert_ticket(&row(page.id, space, n, todo))?;
            pages.push(page.id);
        }
        tx.set_ticket_field_value(pages[0], team, Some("core"))?;
        tx.set_ticket_field_value(pages[0], note, Some("a"))?;
        tx.set_ticket_field_value(pages[0], note, Some("b"))?;
        tx.set_ticket_field_value(pages[1], note, Some("b"))?;
        assert_eq!(
            tx.ticket_field_values(pages[0])?,
            [(team, "core".to_string()), (note, "b".to_string())]
        );
        assert_eq!(tx.field_used_values(note)?, ["b"]);
        let q = |field: i64, value: &str| TicketQuery {
            space_ids: vec![space],
            status_ids: vec![],
            category: None,
            assignee: None,
            types: vec![],
            label: None,
            priorities: vec![],
            sprint: None,
            epic: None,
            parent: None,
            fields: vec![(field, value.to_string())],
            text: None,
            sort: TicketSort::Key,
            descending: false,
            limit: 10,
            offset: 0,
        };
        assert_eq!(tx.list_tickets(&q(note, "b"))?.len(), 2);
        assert_eq!(tx.list_tickets(&q(team, "core"))?.len(), 1);
        assert_eq!(tx.list_tickets(&q(team, "web"))?.len(), 0);

        tx.set_ticket_field_value(pages[1], note, None)?;
        assert_eq!(tx.delete_ticket_field(note)?, 1);
        assert_eq!(
            tx.ticket_field_values(pages[0])?,
            [(team, "core".to_string())]
        );
        assert_eq!(tx.ticket_fields(space)?.len(), 1);
        Ok(())
    })
    .await
    .expect("custom fields");
}

async fn list_rows_carry_fields_epic_key_and_progress(open: &impl Fn() -> Db) {
    let db = open();
    let (user, space) = seed(&db).await;
    db.write(move |tx| {
        tx.set_tickets_enabled(space, true)?;
        tx.set_ticket_prefix(space, "ENG")?;
        let todo = tx.add_ticket_status(space, "To do", StatusCategory::Todo, 0)?;
        let done = tx.add_ticket_status(space, "Done", StatusCategory::Done, 1)?;
        let a = tx.add_ticket_field(space, "Alpha", FieldKind::Text, &[], 0)?;
        let b = tx.add_ticket_field(space, "Beta", FieldKind::Text, &[], 1)?;
        let mut ids = Vec::new();
        // 0 empty epic, 1 epic with children, 2..=5 its children, 6 a loose ticket
        for i in 0..7 {
            let page =
                tx.save_page_kind(&write(space, user, &format!("T{i}"), "x"), PageKind::Ticket)?;
            let n = tx.take_ticket_number(space)?;
            let mut r = row(
                page.id,
                space,
                n,
                if i == 3 || i == 4 { done } else { todo },
            );
            r.kind = if i < 2 {
                TicketType::Epic
            } else {
                TicketType::Task
            };
            r.epic_id = if (2..=5).contains(&i) {
                Some(ids[1])
            } else {
                None
            };
            r.points = match i {
                2 => Some(3.0),
                3 => Some(5.0),
                4 => Some(8.0), // trashed below
                _ => None,
            };
            tx.insert_ticket(&r)?;
            ids.push(page.id);
        }
        tx.set_ticket_field_value(ids[6], b, Some("two"))?;
        tx.set_ticket_field_value(ids[6], a, Some("one"))?;
        tx.delete_subtree(space, ids[4], user, 200)?;

        let q = TicketQuery {
            space_ids: vec![space],
            status_ids: vec![],
            category: None,
            assignee: None,
            types: vec![],
            label: None,
            priorities: vec![],
            sprint: None,
            epic: None,
            parent: None,
            fields: vec![],
            text: None,
            sort: TicketSort::Key,
            descending: false,
            limit: 50,
            offset: 0,
        };
        let rows = tx.list_tickets(&q)?;
        assert_eq!(rows.len(), 6, "the trashed child is not listed");
        let by = |k: &str| rows.iter().find(|r| r.key() == k).expect(k);
        assert_eq!(
            by("ENG-1").progress,
            Some(EpicProgress::default()),
            "no children: 0 of 0"
        );
        assert_eq!(
            by("ENG-2").progress,
            Some(EpicProgress {
                total: 3,
                done: 1,
                total_points: 8.0,
                done_points: 5.0
            }),
            "trashed child out, null points count 0"
        );
        assert_eq!(by("ENG-3").progress, None, "only epics carry progress");
        assert_eq!(by("ENG-3").epic_key.as_deref(), Some("ENG-2"));
        assert_eq!(by("ENG-2").epic_key, None);
        assert_eq!(
            by("ENG-7").fields,
            [(a, "one".to_string()), (b, "two".to_string())],
            "by field position"
        );
        assert!(by("ENG-3").fields.is_empty());

        let mut none = q.clone();
        none.epic = Some(EpicFilter::None);
        let keys: Vec<_> = tx.list_tickets(&none)?.iter().map(|t| t.key()).collect();
        assert_eq!(keys, ["ENG-1", "ENG-2", "ENG-7"]);
        let mut one = q;
        one.epic = Some(EpicFilter::Id(ids[1]));
        assert_eq!(tx.list_tickets(&one)?.len(), 3);
        Ok(())
    })
    .await
    .expect("list rows");
}

async fn flow_tickets_are_live_tickets_with_their_status_changes(open: &impl Fn() -> Db) {
    let db = open();
    let (user, space) = seed(&db).await;
    let flow = db
        .write(move |tx| {
            tx.set_tickets_enabled(space, true)?;
            tx.set_ticket_prefix(space, "ENG")?;
            let todo = tx.add_ticket_status(space, "To do", StatusCategory::Todo, 0)?;
            let done = tx.add_ticket_status(space, "Done", StatusCategory::Done, 1)?;
            let mut pages = Vec::new();
            for (i, title) in ["Alpha", "Beta", "Gamma"].into_iter().enumerate() {
                let mut w = write(space, user, title, "x");
                w.now = 200 + i as i64;
                let page = tx.save_page_kind(&w, PageKind::Ticket)?;
                let n = tx.take_ticket_number(space)?;
                tx.insert_ticket(&row(page.id, space, n, if i == 0 { done } else { todo }))?;
                pages.push(page.id);
            }
            let event = |page: PageId, at: i64, field: &str, old: &str, new: &str| NewTicketEvent {
                page_id: page,
                at,
                actor_id: Some(user),
                actor_via: None,
                field: field.into(),
                old: Some(old.into()),
                new: Some(new.into()),
            };
            tx.add_ticket_event(&event(pages[0], 300, "status", "To do", "Done"))?;
            tx.add_ticket_event(&event(pages[0], 250, "status", "To do", "To do"))?;
            // Other fields are not status changes, and a trashed ticket is not listed at all.
            tx.add_ticket_event(&event(pages[0], 260, "priority", "low", "high"))?;
            tx.add_ticket_event(&event(pages[2], 300, "status", "To do", "Done"))?;
            tx.set_deleted(pages[2], Some(user), 400)?;
            tx.flow_tickets(space)
        })
        .await
        .expect("flow tickets");
    assert_eq!(flow.len(), 2, "the trashed ticket is left out");
    assert_eq!((flow[0].created_at, flow[0].status.as_str()), (200, "Done"));
    let moves: Vec<_> = flow[0]
        .events
        .iter()
        .map(|e| (e.at, e.old.as_deref(), e.new.as_deref()))
        .collect();
    assert_eq!(
        moves,
        [
            (250, Some("To do"), Some("To do")),
            (300, Some("To do"), Some("Done"))
        ],
        "status changes only, oldest first"
    );
    assert_eq!(
        (flow[1].created_at, flow[1].status.as_str()),
        (201, "To do")
    );
    assert!(flow[1].events.is_empty());
}

async fn links_between_tickets(open: &impl Fn() -> Db) {
    let db = open();
    let (user, space) = seed(&db).await;
    db.write(move |tx| {
        tx.set_tickets_enabled(space, true)?;
        tx.set_ticket_prefix(space, "ENG")?;
        let todo = tx.add_ticket_status(space, "To do", StatusCategory::Todo, 0)?;
        let done = tx.add_ticket_status(space, "Done", StatusCategory::Done, 1)?;
        let mut ids = Vec::new();
        for title in ["Alpha", "Beta", "Gamma"] {
            let page = tx.save_page_kind(&write(space, user, title, "x"), PageKind::Ticket)?;
            let n = tx.take_ticket_number(space)?;
            tx.insert_ticket(&row(page.id, space, n, todo))?;
            ids.push(page.id);
        }
        let (a, b, c) = (ids[0], ids[1], ids[2]);
        let q = TicketQuery {
            space_ids: vec![space],
            status_ids: vec![],
            category: None,
            assignee: None,
            types: vec![],
            label: None,
            priorities: vec![],
            sprint: None,
            epic: None,
            parent: None,
            fields: vec![],
            text: None,
            sort: TicketSort::Key,
            descending: false,
            limit: 50,
            offset: 0,
        };
        let blocked = |tx: &mut dyn Tx| -> Result<Vec<Vec<String>>, crate::domain::Error> {
            Ok(tx
                .list_tickets(&q)?
                .into_iter()
                .map(|t| t.blocked_by)
                .collect())
        };

        tx.add_ticket_link(a, b, LinkKind::Blocks, user, 10)?;
        tx.add_ticket_link(c, b, LinkKind::Relates, user, 11)?;
        assert!(tx.has_ticket_link(a, b, LinkKind::Blocks)?);
        assert!(!tx.has_ticket_link(b, a, LinkKind::Blocks)?);
        // the same link twice and a link to itself are refused by the table
        assert!(
            tx.add_ticket_link(a, b, LinkKind::Blocks, user, 12)
                .is_err()
        );
        assert!(
            tx.add_ticket_link(a, a, LinkKind::Relates, user, 12)
                .is_err()
        );

        // both ends see it, oldest first
        let of_b = tx.ticket_links(b)?;
        assert_eq!(of_b.len(), 2);
        assert_eq!(
            (of_b[0].from, of_b[0].to, of_b[0].kind, of_b[0].created_at),
            (a, b, LinkKind::Blocks, 10)
        );
        assert_eq!(tx.ticket_links(a)?.len(), 1);
        assert_eq!(blocked(tx)?, [vec![], vec!["ENG-1".to_string()], vec![]]);

        // a done blocker stops blocking; a done ticket shows nothing
        let mut ra = tx.ticket(a)?.expect("alpha");
        ra.status_id = done;
        tx.save_ticket(&ra)?;
        assert!(blocked(tx)?.iter().all(Vec::is_empty));
        ra.status_id = todo;
        tx.save_ticket(&ra)?;
        assert_eq!(blocked(tx)?[1], ["ENG-1"]);

        // a trashed ticket hides its links on the other side, restoring brings them back
        tx.delete_subtree(space, a, user, 20)?;
        assert_eq!(tx.ticket_links(b)?.len(), 1);
        assert!(
            tx.ticket_links(a)?.len() == 1,
            "its own links stay readable"
        );
        assert!(blocked(tx)?.iter().all(Vec::is_empty));
        tx.restore_subtree(space, a)?;
        assert_eq!(tx.ticket_links(b)?.len(), 2);
        assert_eq!(blocked(tx)?[1], ["ENG-1"]);

        // removing reports whether anything went
        assert!(tx.remove_ticket_link(a, b, LinkKind::Blocks)?);
        assert!(!tx.remove_ticket_link(a, b, LinkKind::Blocks)?);
        assert_eq!(tx.ticket_links(b)?.len(), 1);

        // purging a ticket takes its links with it
        tx.delete_subtree(space, c, user, 30)?;
        tx.purge_subtree(space, c)?;
        assert!(tx.ticket_links(b)?.is_empty());
        Ok(())
    })
    .await
    .expect("links");
}

async fn saved_filters_belong_to_a_person_and_a_space(open: &impl Fn() -> Db) {
    let db = open();
    let (alice, eng) = seed(&db).await;
    db.write(move |tx| {
        let bob = tx.create_user(&NewUser {
            username: "bob".into(),
            display_name: "Bob".into(),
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
        let mine = tx.add_saved_filter(alice, eng, "My bugs", "type=bug&assignee=me", 10)?;
        tx.add_saved_filter(alice, eng, "Blocked", "label=blocked", 11)?;
        // another person and another space may use the same name; the same person may not, whatever the case
        tx.add_saved_filter(bob, eng, "My bugs", "type=bug", 12)?;
        tx.add_saved_filter(alice, hr, "My bugs", "type=bug", 13)?;
        assert!(
            tx.add_saved_filter(alice, eng, "my BUGS", "x=1", 14)
                .is_err()
        );

        let list = tx.saved_filters(alice, eng)?;
        assert_eq!(
            list.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
            ["Blocked", "My bugs"],
            "by name"
        );
        assert_eq!(list[1].query, "type=bug&assignee=me");
        assert_eq!(tx.saved_filters(bob, eng)?.len(), 1);
        assert_eq!(tx.saved_filters(alice, hr)?.len(), 1);

        // another person's filter, or another space's, is not found
        assert!(tx.saved_filter(alice, eng, mine)?.is_some());
        assert!(tx.saved_filter(bob, eng, mine)?.is_none());
        assert!(tx.saved_filter(alice, hr, mine)?.is_none());

        tx.rename_saved_filter(mine, "Bugs for me")?;
        assert_eq!(
            tx.saved_filter(alice, eng, mine)?.expect("renamed").name,
            "Bugs for me"
        );
        assert!(tx.rename_saved_filter(mine, "Blocked").is_err());
        tx.delete_saved_filter(mine)?;
        assert!(tx.saved_filter(alice, eng, mine)?.is_none());
        assert_eq!(tx.saved_filters(alice, eng)?.len(), 1);
        Ok(())
    })
    .await
    .expect("saved filters");
}
