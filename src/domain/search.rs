//! Full-text search across pages in visible spaces (SPEC sections 8 and 10).
//! Sync and I/O free.

use crate::domain::{PageId, Result};
use crate::store::{RecentQuery, SearchQuery, TitleHit, TitleQuery, Tx, User};

pub const DEFAULT_LIMIT: u32 = 20;
pub const MAX_LIMIT: u32 = 50;
pub const SWITCH_LIMIT: u32 = 8;
const MAX_QUERY_TERMS: usize = 32;

pub const MARK_START: char = '\u{E000}';
pub const MARK_END: char = '\u{E001}';

/// Half-open UTF-16 code-unit range `[start, end)` inside the corresponding plain text string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightRange {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightedText {
    pub text: String,
    pub ranges: Vec<HighlightRange>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub id: PageId,
    pub slug: String,
    pub title: String,
    pub title_ranges: Vec<HighlightRange>,
    pub space_key: String,
    pub space_name: String,
    pub snippet: HighlightedText,
    pub version: u32,
    pub updated_by: String,
    pub updated_via: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchPage {
    pub results: Vec<SearchResult>,
    pub has_more: bool,
}

/// Converts raw user input into a safe FTS5 MATCH expression.
/// Each alphanumeric token is double-quoted, and the last token gets a trailing `*` prefix
/// wildcard for search-as-you-type. Empty or punctuation-only input returns `None`.
pub fn fts_query(raw: &str) -> Option<String> {
    build_expr(raw, false)
}

/// Like `fts_query`, but a word ending in a common English suffix is cut to its stem and matched as
/// a prefix, so "deploying" finds "deploy" and "deployment". Done in the query, not the index, so
/// typing half a word still works (an index stemmer turns `deploy*` into `deploi*`).
pub fn fts_search_query(raw: &str) -> Option<String> {
    build_expr(raw, true)
}

/// Cuts one common suffix when at least 4 letters stay. Not a real stemmer: it only widens the match.
fn stem(term: &str) -> Option<&str> {
    const SUFFIXES: [&str; 6] = ["ing", "ied", "ies", "ed", "es", "s"];
    let lower = term.to_ascii_lowercase();
    SUFFIXES.iter().find_map(|suf| {
        let cut = term.len().checked_sub(suf.len())?;
        (lower.ends_with(suf) && term[..cut].chars().count() >= 4).then(|| &term[..cut])
    })
}

fn build_expr(raw: &str, stemming: bool) -> Option<String> {
    let mut terms: Vec<&str> = Vec::new();
    let mut start: Option<usize> = None;

    for (idx, ch) in raw.char_indices() {
        if ch.is_alphanumeric() {
            if start.is_none() {
                start = Some(idx);
            }
        } else if let Some(s) = start.take() {
            terms.push(&raw[s..idx]);
            if terms.len() >= MAX_QUERY_TERMS {
                break;
            }
        }
    }
    if let Some(s) = start
        && terms.len() < MAX_QUERY_TERMS
    {
        terms.push(&raw[s..]);
    }

    if terms.is_empty() {
        return None;
    }

    let last = terms.len() - 1;
    let mut out = String::new();
    for (i, term) in terms.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let stem = if stemming { stem(term) } else { None };
        out.push('"');
        out.push_str(stem.unwrap_or(term));
        out.push('"');
        if i == last || stem.is_some() {
            out.push('*');
        }
    }
    Some(out)
}

/// Strips `MARK_START` / `MARK_END` markers from an FTS5 snippet or highlight string and
/// converts them into UTF-16 code-unit ranges matching JavaScript `String.prototype.slice`.
pub fn extract_highlights(marked: &str) -> HighlightedText {
    let mut text = String::with_capacity(marked.len());
    let mut ranges: Vec<HighlightRange> = Vec::new();
    let mut utf16_pos = 0usize;
    let mut open_start: Option<usize> = None;

    let push_range = |ranges: &mut Vec<HighlightRange>, start: usize, end: usize| {
        if end <= start {
            return;
        }
        if let Some(prev) = ranges.last_mut()
            && prev.end == start
        {
            prev.end = end;
            return;
        }
        ranges.push(HighlightRange { start, end });
    };

    for ch in marked.chars() {
        if ch == MARK_START {
            if open_start.is_none() {
                open_start = Some(utf16_pos);
            }
        } else if ch == MARK_END {
            if let Some(start) = open_start.take() {
                push_range(&mut ranges, start, utf16_pos);
            }
        } else {
            text.push(ch);
            utf16_pos += ch.len_utf16();
        }
    }
    if let Some(start) = open_start.take() {
        push_range(&mut ranges, start, utf16_pos);
    }

    HighlightedText { text, ranges }
}

/// Searches live pages in spaces visible to `actor`. Title matches rank first.
/// Deactivated users and empty/punctuation-only queries return no results.
pub fn search(
    tx: &mut dyn Tx,
    actor: &User,
    query: &str,
    space_key: Option<&str>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<SearchPage> {
    if actor.deactivated_at.is_some() {
        return Ok(SearchPage {
            results: Vec::new(),
            has_more: false,
        });
    }
    let Some(fts_expr) = fts_search_query(query) else {
        return Ok(SearchPage {
            results: Vec::new(),
            has_more: false,
        });
    };

    let space_key = space_key
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);
    let limit = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let offset = offset.unwrap_or(0);

    let mut hits = tx.search(&SearchQuery {
        user_id: actor.id,
        site_admin: actor.is_site_admin,
        fts_expr,
        space_key,
        limit: limit + 1,
        offset,
    })?;
    let has_more = hits.len() > limit as usize;
    hits.truncate(limit as usize);

    let results = hits
        .into_iter()
        .map(|h| {
            let title_hl = extract_highlights(&h.title_marked);
            let snippet = extract_highlights(&h.snippet);
            SearchResult {
                id: h.page_id,
                slug: h.slug,
                title: h.title,
                title_ranges: title_hl.ranges,
                space_key: h.space_key,
                space_name: h.space_name,
                snippet,
                version: h.version,
                updated_by: h.updated_by_name,
                updated_via: h.updated_via,
                updated_at: h.updated_at,
            }
        })
        .collect();

    Ok(SearchPage { results, has_more })
}

/// Finds up to `limit` live pages in spaces visible to `actor` for the quick switcher.
/// An empty/whitespace query returns recent pages across visible spaces; a non-empty query
/// matches page titles by words with prefix matching on the last word.
pub fn find_titles(
    tx: &mut dyn Tx,
    actor: &User,
    query: &str,
    limit: u32,
) -> Result<Vec<TitleHit>> {
    if actor.deactivated_at.is_some() || limit == 0 {
        return Ok(Vec::new());
    }
    let limit = limit.clamp(1, SWITCH_LIMIT);
    let trimmed = query.trim();
    if trimmed.is_empty() {
        let recent = tx.recent_changes(&RecentQuery {
            user_id: actor.id,
            site_admin: actor.is_site_admin,
            before: None,
            limit,
        })?;
        let mut hits = Vec::with_capacity(recent.len());
        for r in recent {
            let parent_path = tx
                .ancestors(r.page_id)?
                .into_iter()
                .map(|n| n.title)
                .collect();
            hits.push(TitleHit {
                page_id: r.page_id,
                space_key: r.space_key,
                space_name: r.space_name,
                title: r.title,
                slug: r.slug,
                parent_path,
            });
        }
        return Ok(hits);
    }

    let Some(fts_expr) = fts_query(trimmed) else {
        return Ok(Vec::new());
    };
    tx.find_titles(&TitleQuery {
        user_id: actor.id,
        site_admin: actor.is_site_admin,
        query: trimmed.to_string(),
        fts_expr,
        limit,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::auth::{Client, create_user};
    use crate::domain::pages::{create_page, update_page};
    use crate::domain::spaces::Role;
    use crate::store::block_on;
    use crate::store::sqlite::Db;

    const PW: &str = "correct horse battery";

    #[test]
    fn fts_search_query_cuts_common_suffixes_into_prefixes() {
        assert_eq!(
            fts_search_query("deploying to staging"),
            Some("\"deploy\"* \"to\" \"stag\"*".into())
        );
        assert_eq!(
            fts_search_query("Rotating secrets"),
            Some("\"Rotat\"* \"secret\"*".into())
        );
        // Short words, plain words and non-ASCII words are left alone.
        assert_eq!(
            fts_search_query("bus tests café"),
            Some("\"bus\" \"test\"* \"café\"*".into())
        );
        assert_eq!(fts_search_query("rollb"), Some("\"rollb\"*".into()));
        assert_eq!(fts_search_query("---"), None);
    }

    #[test]
    fn fts_query_quotes_terms_strips_syntax_and_ignores_punctuation() {
        assert_eq!(fts_query(""), None);
        assert_eq!(fts_query("   \t\n "), None);
        assert_eq!(fts_query("--- !!! ??? \"\"\" *** ()"), None);
        assert_eq!(fts_query("deploy"), Some("\"deploy\"*".into()));
        assert_eq!(
            fts_query("deploy guide"),
            Some("\"deploy\" \"guide\"*".into())
        );
        assert_eq!(
            fts_query("\"foo\" OR bar* -baz title:x"),
            Some("\"foo\" \"OR\" \"bar\" \"baz\" \"title\" \"x\"*".into())
        );
        assert_eq!(
            fts_query("<script>alert(1)</script>"),
            Some("\"script\" \"alert\" \"1\" \"script\"*".into())
        );
    }

    #[test]
    fn extract_highlights_produces_utf16_ranges_and_strips_markers() {
        let marked = format!("…{MARK_START}deploy{MARK_END} 🚀 {MARK_START}guide{MARK_END}…");
        let hl = extract_highlights(&marked);
        assert_eq!(hl.text, "…deploy 🚀 guide…");
        let utf16: Vec<u16> = hl.text.encode_utf16().collect();
        let slice = |r: &HighlightRange| String::from_utf16(&utf16[r.start..r.end]).unwrap();
        assert_eq!(hl.ranges.len(), 2);
        assert_eq!(slice(&hl.ranges[0]), "deploy");
        assert_eq!(slice(&hl.ranges[1]), "guide");

        // Unmatched or nested markers never panic and never leave markers in text.
        let malformed = format!("{MARK_START}{MARK_START}abc{MARK_END}{MARK_END}");
        let hl2 = extract_highlights(&malformed);
        assert_eq!(hl2.text, "abc");
        assert_eq!(hl2.ranges, vec![HighlightRange { start: 0, end: 3 }]);
    }

    #[test]
    fn domain_search_respects_visibility_ranking_updates_and_space_filter() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let (alice, bob, nobody) = db
                .write(|tx| {
                    let a = create_user(tx, "alice", "Alice", PW, true, 1)?;
                    let b = create_user(tx, "bob", "Bob", PW, false, 1)?;
                    let n = create_user(tx, "nobody", "Nobody", PW, false, 1)?;
                    let eng = tx.create_space(&crate::store::NewSpace {
                        key: "eng".into(),
                        name: "Engineering".into(),
                        created_at: 1,
                    })?;
                    tx.create_space(&crate::store::NewSpace {
                        key: "hr".into(),
                        name: "HR".into(),
                        created_at: 1,
                    })?;
                    tx.set_user_role(eng, b, Role::Editor)?;
                    Ok((
                        tx.user(a)?.unwrap(),
                        tx.user(b)?.unwrap(),
                        tx.user(n)?.unwrap(),
                    ))
                })
                .await
                .unwrap();

            let (a_clone, b_clone) = (alice.clone(), bob.clone());
            let p1 = db
                .write(move |tx| {
                    create_page(
                        tx,
                        &b_clone,
                        "eng",
                        None,
                        "Runbook",
                        "kubernetes kubernetes rollback notes",
                        "",
                        &Client::web(None),
                        10,
                    )
                })
                .await
                .unwrap();
            let b_clone2 = bob.clone();
            let p2 = db
                .write(move |tx| {
                    create_page(
                        tx,
                        &b_clone2,
                        "eng",
                        None,
                        "Kubernetes Overview",
                        "general architecture",
                        "",
                        &Client::web(None),
                        20,
                    )
                })
                .await
                .unwrap();
            db.write(move |tx| {
                create_page(
                    tx,
                    &a_clone,
                    "hr",
                    None,
                    "Kubernetes Hiring",
                    "private hr plan",
                    "",
                    &Client::web(None),
                    30,
                )
            })
            .await
            .unwrap();

            // Bob sees eng hits only, title match first, punctuation query returns empty.
            let bob_res = db
                .read({
                    let b = bob.clone();
                    move |tx| search(tx, &b, "kubern", None, None, None)
                })
                .await
                .unwrap();
            let ids: Vec<_> = bob_res.results.iter().map(|r| r.id).collect();
            assert_eq!(ids, vec![p2.page.id, p1.page.id]);
            assert!(!bob_res.results[0].title_ranges.is_empty());
            assert!(!bob_res.results[1].snippet.ranges.is_empty());

            // Updating a page updates the FTS index in the same transaction.
            let b_clone3 = bob.clone();
            let p1_id = p1.page.id;
            db.write(move |tx| {
                update_page(
                    tx,
                    &b_clone3,
                    "eng",
                    p1_id,
                    None,
                    "helm chart notes",
                    "updated",
                    1,
                    &Client::web(None),
                    40,
                )
            })
            .await
            .unwrap();

            let after_update = db
                .read({
                    let b = bob.clone();
                    move |tx| search(tx, &b, "rollback", None, None, None)
                })
                .await
                .unwrap();
            assert!(after_update.results.is_empty());
            let helm = db
                .read({
                    let b = bob.clone();
                    move |tx| search(tx, &b, "helm", None, None, None)
                })
                .await
                .unwrap();
            assert_eq!(helm.results.len(), 1);
            assert_eq!(helm.results[0].id, p1_id);

            // User with no roles sees nothing; raw FTS syntax never errors.
            let none_res = db
                .read(move |tx| search(tx, &nobody, "\"helm\" OR AND -", None, None, None))
                .await
                .unwrap();
            assert!(none_res.results.is_empty());

            // Site admin sees both spaces and space_key filter narrows.
            let admin_hr = db
                .read(move |tx| search(tx, &alice, "kubernetes", Some("hr"), None, None))
                .await
                .unwrap();
            assert_eq!(admin_hr.results.len(), 1);
            assert_eq!(admin_hr.results[0].space_key, "hr");
        });
    }

    #[test]
    fn domain_find_titles_returns_recent_on_empty_and_ranked_titles_on_query() {
        block_on(async {
            let db = Db::open_in_memory().unwrap();
            let (alice, bob, mut nobody) = db
                .write(|tx| {
                    let a = create_user(tx, "alice", "Alice", PW, true, 1)?;
                    let b = create_user(tx, "bob", "Bob", PW, false, 1)?;
                    let n = create_user(tx, "nobody", "Nobody", PW, false, 1)?;
                    let eng = tx.create_space(&crate::store::NewSpace {
                        key: "eng".into(),
                        name: "Engineering".into(),
                        created_at: 1,
                    })?;
                    tx.create_space(&crate::store::NewSpace {
                        key: "hr".into(),
                        name: "HR".into(),
                        created_at: 1,
                    })?;
                    tx.set_user_role(eng, b, Role::Editor)?;
                    Ok((
                        tx.user(a)?.unwrap(),
                        tx.user(b)?.unwrap(),
                        tx.user(n)?.unwrap(),
                    ))
                })
                .await
                .unwrap();

            let b1 = bob.clone();
            let root = db
                .write(move |tx| {
                    create_page(
                        tx,
                        &b1,
                        "eng",
                        None,
                        "Guides",
                        "root",
                        "",
                        &Client::web(None),
                        10,
                    )
                })
                .await
                .unwrap();
            let b2 = bob.clone();
            let child = db
                .write(move |tx| {
                    create_page(
                        tx,
                        &b2,
                        "eng",
                        Some(root.page.id),
                        "Deploy Staging",
                        "overview",
                        "",
                        &Client::web(None),
                        20,
                    )
                })
                .await
                .unwrap();
            let b3 = bob.clone();
            let exact = db
                .write(move |tx| {
                    create_page(
                        tx,
                        &b3,
                        "eng",
                        None,
                        "Deploy",
                        "exact",
                        "",
                        &Client::web(None),
                        15,
                    )
                })
                .await
                .unwrap();
            let a1 = alice.clone();
            db.write(move |tx| {
                create_page(
                    tx,
                    &a1,
                    "hr",
                    None,
                    "Deploy Payroll",
                    "secret",
                    "",
                    &Client::web(None),
                    30,
                )
            })
            .await
            .unwrap();

            // Empty query returns recent visible pages newest first, with parent_path.
            let recent = db
                .read({
                    let b = bob.clone();
                    move |tx| find_titles(tx, &b, "   ", SWITCH_LIMIT)
                })
                .await
                .unwrap();
            let recent_ids: Vec<_> = recent.iter().map(|h| h.page_id).collect();
            assert_eq!(recent_ids, vec![child.page.id, exact.page.id, root.page.id]);
            assert_eq!(recent[0].parent_path, vec!["Guides".to_string()]);

            // Title query ranks exact match before nested match, and never leaks hr.
            let matched = db
                .read({
                    let b = bob.clone();
                    move |tx| find_titles(tx, &b, "deploy", SWITCH_LIMIT)
                })
                .await
                .unwrap();
            assert_eq!(
                matched.iter().map(|h| h.page_id).collect::<Vec<_>>(),
                vec![exact.page.id, child.page.id]
            );

            // Punctuation-only query returns empty (not recent).
            let punct = db
                .read({
                    let b = bob.clone();
                    move |tx| find_titles(tx, &b, "---", SWITCH_LIMIT)
                })
                .await
                .unwrap();
            assert!(punct.is_empty());

            // Deactivated user or user without roles sees nothing.
            nobody.deactivated_at = Some(50);
            let none = db
                .read(move |tx| find_titles(tx, &nobody, "", SWITCH_LIMIT))
                .await
                .unwrap();
            assert!(none.is_empty());
        });
    }
}
