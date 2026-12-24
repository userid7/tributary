//! Search quality benchmark (SPEC section 10, Quality target). Test support only.
//! Builds a fixed corpus through the real `create_page` path, runs every query through the
//! same domain `search` the API uses, and prints top-1 and top-3 hit rates.
//! Run: `cargo test search_bench -- --nocapture`. Export for the load test:
//! `TRIB_BENCH_EXPORT=corpus.jsonl cargo test export_corpus` (also writes corpus.jsonl.queries.json).
//! `TRIB_BENCH_PAGES=10000` makes a bigger export; the benchmark itself always uses 2,400.

mod corpus;
mod hand;
mod queries;

use crate::domain::auth::{Client, create_user};
use crate::domain::pages::create_page;
use crate::domain::search::search;
use crate::store::sqlite::Db;
use crate::store::{NewSpace, block_on};
use corpus::{PageSpec, SPACES};
use queries::QUERIES;

/// Floors are counts out of `QUERIES.len()`, set to the results after ticket 05. Queries are scored on what the
/// reader sees: `search` includes the partial-match fallback, and a spelling suggestion is followed once.
const FLOOR_TOP1: usize = 74;
const FLOOR_TOP3: usize = 78;

async fn seeded_db(pages: Vec<PageSpec>) -> (Db, crate::store::User) {
    let db = Db::open_in_memory().unwrap();
    let admin = db
        .write(|tx| {
            let id = create_user(tx, "admin", "Admin", "correct horse battery", true, 1)?;
            for (key, name) in SPACES {
                tx.create_space(&NewSpace {
                    key: (*key).into(),
                    name: (*name).into(),
                    created_at: 1,
                })?;
            }
            tx.user(id).map(|u| u.unwrap())
        })
        .await
        .unwrap();
    let actor = admin.clone();
    db.write(move |tx| {
        for (i, p) in pages.iter().enumerate() {
            create_page(
                tx,
                &actor,
                p.space,
                None,
                &p.title,
                &p.markdown,
                "",
                &Client::web(None),
                10 + i as i64,
            )?;
        }
        Ok(())
    })
    .await
    .unwrap();
    (db, admin)
}

#[test]
fn corpus_is_large_and_deterministic() {
    let a = corpus::build();
    let b = corpus::build();
    assert!(a.len() >= 2000);
    assert!(
        a.iter()
            .zip(&b)
            .all(|(x, y)| x.title == y.title && x.markdown == y.markdown)
    );
    assert!(QUERIES.len() >= 50);
    for (_, q, title) in QUERIES {
        assert!(
            a.iter().any(|p| p.title == *title),
            "query {q:?} expects a missing page {title:?}"
        );
    }
}

#[test]
fn export_corpus() {
    let Ok(path) = std::env::var("TRIB_BENCH_EXPORT") else {
        return;
    };
    // TRIB_BENCH_PAGES sets the page count (default 2,400); the load test check uses 10,000.
    let pages = std::env::var("TRIB_BENCH_PAGES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(corpus::TOTAL_PAGES);
    let mut out = String::new();
    for p in corpus::build_sized(pages) {
        let line =
            serde_json::json!({ "space": p.space, "title": p.title, "markdown": p.markdown });
        out.push_str(&format!("{line}\n"));
    }
    std::fs::write(&path, out).unwrap();
    // Queries for the load test's search step sit next to the corpus.
    let qs: Vec<&str> = QUERIES.iter().map(|q| q.1).collect();
    std::fs::write(
        format!("{path}.queries.json"),
        serde_json::to_string(&qs).unwrap(),
    )
    .unwrap();
}

#[test]
fn search_bench_scores_stay_above_floor() {
    block_on(async {
        let (db, admin) = seeded_db(corpus::build()).await;
        // kind -> (queries, top1, top3)
        let mut per_kind: Vec<(&str, usize, usize, usize)> = Vec::new();
        let (mut top1, mut top3) = (0, 0);
        let mut misses = Vec::new();
        for (kind, q, expected) in QUERIES {
            let (actor, query) = (admin.clone(), (*q).to_string());
            let mut res = db
                .read(move |tx| search(tx, &actor, &query, None, Some(10), None))
                .await
                .unwrap();
            // A reader who gets a "Search for X instead?" line clicks it: score what that shows.
            if let Some(suggested) = res.suggestion.take() {
                let actor = admin.clone();
                res = db
                    .read(move |tx| search(tx, &actor, &suggested, None, Some(10), None))
                    .await
                    .unwrap();
            }
            let titles: Vec<&str> = res.results.iter().map(|r| r.title.as_str()).collect();
            let rank = titles.iter().position(|t| t == expected);
            let (h1, h3) = (rank == Some(0), rank.is_some_and(|r| r < 3));
            top1 += h1 as usize;
            top3 += h3 as usize;
            if !per_kind.iter().any(|k| k.0 == *kind) {
                per_kind.push((kind, 0, 0, 0));
            }
            let k = per_kind.iter_mut().find(|k| k.0 == *kind).unwrap();
            k.1 += 1;
            k.2 += h1 as usize;
            k.3 += h3 as usize;
            if !h3 || !h1 {
                misses.push(format!(
                    "  [{kind}] {q:?}: expected {expected:?} at rank {}; first was {:?}",
                    rank.map_or("none in top 10".into(), |r| (r + 1).to_string()),
                    titles.first()
                ));
            }
        }
        let n = QUERIES.len();
        println!(
            "\nsearch benchmark: {n} queries, {} pages",
            corpus::build().len()
        );
        println!("{:<14} {:>4} {:>6} {:>6}", "kind", "n", "top1", "top3");
        for (kind, n, t1, t3) in &per_kind {
            println!("{kind:<14} {n:>4} {t1:>6} {t3:>6}");
        }
        println!(
            "{:<14} {n:>4} {top1:>6} {top3:>6}   ({:.0}% first, {:.0}% top 3)",
            "ALL",
            100.0 * top1 as f64 / n as f64,
            100.0 * top3 as f64 / n as f64
        );
        println!("misses (not first):\n{}", misses.join("\n"));
        assert!(
            top1 >= FLOOR_TOP1,
            "top-1 hits fell to {top1}, floor {FLOOR_TOP1}"
        );
        assert!(
            top3 >= FLOOR_TOP3,
            "top-3 hits fell to {top3}, floor {FLOOR_TOP3}"
        );
    });
}
