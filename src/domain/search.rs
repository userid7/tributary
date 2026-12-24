//! Full-text search across pages in visible spaces (SPEC sections 8 and 10).
//! Sync and I/O free.

use crate::domain::tickets::{self, TicketRef};
use crate::domain::{CommentId, PageId, Result};
use crate::store::{CommentSearchQuery, RecentQuery, SearchQuery, TitleHit, TitleQuery, Tx, User};

pub const DEFAULT_LIMIT: u32 = 20;
pub const MAX_LIMIT: u32 = 50;
pub const SWITCH_LIMIT: u32 = 8;
pub const COMMENT_SEARCH_LIMIT: u32 = 20;
/// Maximum elapsed time spent on page search before skipping the comment query so the
/// 100 ms p95 search budget (SPEC section 2) is preserved.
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
    /// Set when the page is a ticket.
    pub ticket: Option<TicketRef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchPage {
    pub results: Vec<SearchResult>,
    pub has_more: bool,
    /// Set only when nothing matched the words as typed (not even partly) and a close spelling
    /// would. The results stay empty: the reader chooses to search for it.
    pub suggestion: Option<String>,
    /// True when no page has every word and these are pages with most of them.
    pub partial: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentSearchResult {
    pub comment_id: CommentId,
    pub page_id: PageId,
    pub space_key: String,
    pub page_title: String,
    pub slug: String,
    pub snippet: HighlightedText,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchWithComments {
    pub pages: SearchPage,
    pub comments: Vec<CommentSearchResult>,
}

impl SearchPage {
    fn empty() -> Self {
        Self {
            results: Vec::new(),
            has_more: false,
            suggestion: None,
            partial: false,
        }
    }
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

/// The alphanumeric words of `raw` (at most `MAX_QUERY_TERMS`), in order.
fn tokenize(raw: &str) -> Vec<&str> {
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
    terms
}

/// One quoted word; a prefix match when it is the last word or was cut to a stem.
fn term_expr(term: &str, last: bool, stemming: bool) -> String {
    let stem = if stemming { stem(term) } else { None };
    let star = if last || stem.is_some() { "*" } else { "" };
    format!("\"{}\"{star}", stem.unwrap_or(term))
}

fn build_expr(raw: &str, stemming: bool) -> Option<String> {
    let terms = tokenize(raw);
    let last = terms.len().checked_sub(1)?;
    Some(
        terms
            .iter()
            .enumerate()
            .map(|(i, t)| term_expr(t, i == last, stemming))
            .collect::<Vec<_>>()
            .join(" "),
    )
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

/// A snippet as plain text (review2 n8): Markdown syntax is removed and the words stay. Per line:
/// code fence lines, table separator rows and rules go; heading `#`, quote `>`, list bullets, task
/// boxes and table pipes go. Inline: backticks, `**`, `__`, `~~`, a single `*` or `_` that opens or
/// closes a word, `[text](url)` (the text stays), `![alt](url)` and `[[Title]]`. Whitespace runs
/// shrink to one space. Markers are single characters that are never dropped, so highlight ranges
/// computed afterwards still line up.
/// shortcut: `__` is dropped even in `__init__`, a link cut by the snippet window leaves its tail,
/// and the text of a code block is treated as prose; upgrade by parsing the Markdown if any of
/// these shows up in real snippets.
fn strip_markdown(marked: &str) -> String {
    let c: Vec<char> = marked.chars().collect();
    let mut drop = vec![false; c.len()];
    let mut start = 0;
    for line in c.split(|ch| *ch == '\n') {
        strip_line(line, &mut drop[start..start + line.len()]);
        start += line.len() + 1;
    }
    strip_inline(&c, &mut drop);
    let mut out = String::with_capacity(marked.len());
    for ch in c.iter().zip(&drop).filter(|(_, d)| !**d).map(|(ch, _)| *ch) {
        let ch = if ch.is_whitespace() { ' ' } else { ch };
        if ch != ' ' || !(out.is_empty() || out.ends_with(' ')) {
            out.push(ch);
        }
    }
    out.truncate(out.trim_end().len());
    out
}

fn is_mark(ch: char) -> bool {
    ch == MARK_START || ch == MARK_END
}

/// Marks the line-level syntax of one line for removal.
fn strip_line(l: &[char], drop: &mut [bool]) {
    let Some(first) = l.iter().position(|ch| !ch.is_whitespace()) else {
        return;
    };
    let last = l
        .iter()
        .rposition(|ch| !ch.is_whitespace())
        .unwrap_or(first);
    let rest = &l[first..];
    // A code fence, a table separator (`|---|:--:|`) or a rule (`---`): the whole line goes.
    let fence = rest.starts_with(&['`', '`', '`']) || rest.starts_with(&['~', '~', '~']);
    let rule = rest.contains(&'-')
        && rest
            .iter()
            .all(|ch| matches!(ch, '|' | '-' | ':' | ' ' | '\t'));
    if fence || rule {
        for (d, ch) in drop.iter_mut().zip(l) {
            *d = !is_mark(*ch);
        }
        return;
    }
    // A table row: the pipes go, the cell text stays.
    if l[first] == '|' || l[last] == '|' {
        for (d, ch) in drop.iter_mut().zip(l) {
            *d |= *ch == '|';
        }
        return;
    }
    let mut at = first;
    while l.get(at) == Some(&'>') {
        drop[at] = true;
        at += 1;
        while l.get(at) == Some(&' ') {
            at += 1;
        }
    }
    let hashes = l[at..].iter().take_while(|ch| **ch == '#').count();
    if (1..=6).contains(&hashes) && l.get(at + hashes).is_none_or(|ch| ch.is_whitespace()) {
        drop[at..at + hashes].fill(true);
        return;
    }
    let digits = l[at..].iter().take_while(|ch| ch.is_ascii_digit()).count();
    let marker = match l.get(at + digits) {
        Some('-' | '*' | '+') if digits == 0 => 1,
        Some('.' | ')') if digits > 0 => digits + 1,
        _ => return,
    };
    if l.get(at + marker) != Some(&' ') {
        return;
    }
    drop[at..at + marker].fill(true);
    let boxed = at + marker + l[at + marker..].iter().take_while(|ch| **ch == ' ').count();
    if let Some(['[', ' ' | 'x' | 'X', ']']) = l.get(boxed..boxed + 3) {
        drop[boxed..boxed + 3].fill(true);
    }
}

/// The nearest character on one side of `i` that is not a highlight marker.
fn beside(c: &[char], i: usize, before: bool) -> Option<char> {
    if before {
        c[..i].iter().rev().copied().find(|ch| !is_mark(*ch))
    } else {
        c[i + 1..].iter().copied().find(|ch| !is_mark(*ch))
    }
}

/// Marks inline syntax for removal: code ticks, emphasis, links, images and wiki link brackets.
fn strip_inline(c: &[char], drop: &mut [bool]) {
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if ch == ']' && c.get(i + 1) == Some(&'(') {
            let end = match c[i + 2..].iter().position(|&x| x == ')' || x == '\n') {
                Some(p) if c[i + 2 + p] == ')' => i + 3 + p,
                Some(p) => i + 2 + p,
                None => c.len(),
            };
            drop[i..end].fill(true);
            if let Some(open) = c[..i].iter().rposition(|&x| x == '[' || x == '\n')
                && c[open] == '['
            {
                drop[open] = true;
                if open > 0 && c[open - 1] == '!' {
                    drop[open - 1] = true;
                }
            }
            i = end;
            continue;
        }
        if matches!(ch, '*' | '_' | '~' | '[' | ']') && c.get(i + 1) == Some(&ch) {
            drop[i] = true;
            drop[i + 1] = true;
            i += 2;
            continue;
        }
        if matches!(ch, '*' | '_') {
            // A lone one that starts or ends a word is emphasis; `snake_case` and `2*3` stay.
            let (prev, next) = (beside(c, i, true), beside(c, i, false));
            let space = |x: Option<char>| x.is_none_or(char::is_whitespace);
            let opens = space(prev) && !space(next);
            let closes =
                !space(prev) && (space(next) || next.is_some_and(|x| x.is_ascii_punctuation()));
            drop[i] |= opens || closes;
        }
        drop[i] |= ch == '`';
        i += 1;
    }
}

/// `extract_highlights` for a page or comment snippet, as plain text.
fn snippet_highlights(marked: &str) -> HighlightedText {
    extract_highlights(&strip_markdown(marked))
}

/// Searches live pages in spaces visible to `actor`. Title matches rank first.
/// Deactivated users and empty/punctuation-only queries return no results.
/// When no page has every word, falls back to pages with most of them; with nothing at all, to a spelling suggestion.
#[cfg(test)]
pub fn search(
    tx: &mut dyn Tx,
    actor: &User,
    query: &str,
    space_key: Option<&str>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<SearchPage> {
    search_with(tx, actor, query, space_key, limit, offset, true)
}

/// `search` with `suggest` false to skip the "did you mean" lookup. Search never rewrites the query.
/// A query that is exactly a ticket key (`ENG-42`) puts that ticket first.
pub fn search_with(
    tx: &mut dyn Tx,
    actor: &User,
    query: &str,
    space_key: Option<&str>,
    limit: Option<u32>,
    offset: Option<u32>,
    suggest: bool,
) -> Result<SearchPage> {
    let mut page = search_pages(tx, actor, query, space_key, limit, offset, suggest)?;
    if offset.unwrap_or(0) == 0
        && let Some(hit) = ticket_hit(tx, actor, query, space_key)?
    {
        page.results.retain(|r| r.id != hit.id);
        page.results.insert(0, hit);
        let max = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT) as usize;
        page.has_more |= page.results.len() > max;
        page.results.truncate(max);
    }
    let ids: Vec<PageId> = page.results.iter().map(|r| r.id).collect();
    let refs = tickets::ticket_refs(tx, &ids)?;
    for r in &mut page.results {
        r.ticket = refs.get(&r.id).cloned();
    }
    Ok(page)
}

/// The ticket whose key is `query`, when the actor can see it (and it is in `space_key`, if given).
fn ticket_hit(
    tx: &mut dyn Tx,
    actor: &User,
    query: &str,
    space_key: Option<&str>,
) -> Result<Option<SearchResult>> {
    if actor.deactivated_at.is_some() || tickets::parse_key(query).is_none() {
        return Ok(None);
    }
    let Ok((view, row)) = tickets::find_by_key(tx, actor, query) else {
        return Ok(None);
    };
    if space_key.is_some_and(|k| !k.trim().eq_ignore_ascii_case(&view.space.key)) {
        return Ok(None);
    }
    let Some(page) = tx.page(row.page_id)? else {
        return Ok(None);
    };
    let updated_by = tx
        .user(page.updated_by)?
        .map(|u| u.display_name)
        .unwrap_or_default();
    Ok(Some(SearchResult {
        id: page.id,
        slug: page.slug,
        title: page.title,
        title_ranges: Vec::new(),
        space_key: view.space.key,
        space_name: view.space.name,
        snippet: HighlightedText {
            text: strip_markdown(&page.body.chars().take(1000).collect::<String>())
                .chars()
                .take(160)
                .collect(),
            ranges: Vec::new(),
        },
        version: page.version,
        updated_by,
        updated_via: page.updated_via,
        updated_at: page.updated_at,
        ticket: None,
    }))
}

fn search_pages(
    tx: &mut dyn Tx,
    actor: &User,
    query: &str,
    space_key: Option<&str>,
    limit: Option<u32>,
    offset: Option<u32>,
    suggest: bool,
) -> Result<SearchPage> {
    if actor.deactivated_at.is_some() {
        return Ok(SearchPage::empty());
    }
    let Some(fts_expr) = fts_search_query(query) else {
        return Ok(SearchPage::empty());
    };
    let args = Args {
        actor,
        space_key: space_key
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase),
        limit: limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT),
        offset: offset.unwrap_or(0),
    };

    let mut page = run(tx, &args, fts_expr, Vec::new())?;
    // Fallbacks run only for a first page with no hits, so a normal search costs nothing extra.
    if !page.results.is_empty() || args.offset > 0 {
        return Ok(page);
    }
    if let Some(p) = partial_fallback(tx, &args, query)? {
        return Ok(p);
    }
    // Only when the typed words found nothing at all: offer a spelling, never apply it.
    if suggest {
        page.suggestion = spelling_suggestion(tx, &args, query)?;
    }
    Ok(page)
}

/// Runs `search_with` for pages and, on the first page (`offset == 0`), also queries live
/// comments on live pages in visible spaces (one indexed FTS query, at most 20 rows).
pub fn search_with_comments(
    tx: &mut dyn Tx,
    actor: &User,
    query: &str,
    space_key: Option<&str>,
    limit: Option<u32>,
    offset: Option<u32>,
    suggest: bool,
) -> Result<SearchWithComments> {
    if offset.unwrap_or(0) > 0 || actor.deactivated_at.is_some() {
        let pages = search_with(tx, actor, query, space_key, limit, offset, suggest)?;
        return Ok(SearchWithComments {
            pages,
            comments: Vec::new(),
        });
    }
    let Some(fts_expr) = fts_search_query(query) else {
        return Ok(SearchWithComments {
            pages: SearchPage::empty(),
            comments: Vec::new(),
        });
    };
    let space_filter = space_key
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);
    let comment_limit = limit
        .unwrap_or(COMMENT_SEARCH_LIMIT)
        .clamp(1, COMMENT_SEARCH_LIMIT);
    let hits = tx.search_comments(&CommentSearchQuery {
        user_id: actor.id,
        site_admin: actor.is_site_admin,
        fts_expr,
        space_key: space_filter,
        limit: comment_limit,
    })?;
    // A comment that has the words as typed counts as a hit: no suggestion then.
    let pages = search_with(
        tx,
        actor,
        query,
        space_key,
        limit,
        offset,
        suggest && hits.is_empty(),
    )?;
    let comments = hits
        .into_iter()
        .map(|h| CommentSearchResult {
            comment_id: h.comment_id,
            page_id: h.page_id,
            space_key: h.space_key,
            page_title: h.page_title,
            slug: h.slug,
            snippet: snippet_highlights(&h.snippet),
        })
        .collect();
    Ok(SearchWithComments { pages, comments })
}

struct Args<'a> {
    actor: &'a User,
    space_key: Option<String>,
    limit: u32,
    offset: u32,
}

fn run(
    tx: &mut dyn Tx,
    args: &Args,
    fts_expr: String,
    partial_terms: Vec<String>,
) -> Result<SearchPage> {
    let limit = args.limit;
    let mut hits = tx.search(&SearchQuery {
        user_id: args.actor.id,
        site_admin: args.actor.is_site_admin,
        fts_expr,
        space_key: args.space_key.clone(),
        limit: limit + 1,
        offset: args.offset,
        partial_terms,
    })?;
    let has_more = hits.len() > limit as usize;
    hits.truncate(limit as usize);

    let results = hits
        .into_iter()
        .map(|h| {
            let title_hl = extract_highlights(&h.title_marked);
            let snippet = snippet_highlights(&h.snippet);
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
                ticket: None,
            }
        })
        .collect();

    Ok(SearchPage {
        results,
        has_more,
        ..SearchPage::empty()
    })
}

/// Spelling variants tried per word, best first. Each try costs one search, on zero-hit queries only.
const CORRECTION_TRIES: usize = 3;
/// Words shorter than this are never corrected: too many words are one edit away.
const MIN_CORRECTABLE: usize = 3;

/// Edit distance counting a swap of two neighbouring letters as one edit (optimal string alignment).
fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

/// Close words for a misspelt lowercase word, nearest first, then the one in most pages.
/// shortcut: the first letter must be right (it keeps the word list lookup small); a typo in the
/// first letter gets no correction. Upgrade by also probing the other likely first letters.
fn near_words(tx: &mut dyn Tx, word: &str) -> Result<Vec<String>> {
    let len = word.chars().count();
    let Some(first) = word.chars().next().filter(|_| len >= MIN_CORRECTABLE) else {
        return Ok(Vec::new());
    };
    let max = if len <= 4 { 1 } else { 2 };
    let mut found: Vec<(usize, u32, String)> = tx
        .vocab_candidates(first, len - max, len + max)?
        .into_iter()
        .filter(|(term, _)| term != word)
        .filter_map(|(term, docs)| {
            let d = edit_distance(word, &term);
            (d <= max).then_some((d, docs, term))
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
    Ok(found
        .into_iter()
        .take(CORRECTION_TRIES)
        .map(|f| f.2)
        .collect())
}

/// Fixes words that are in no page and checks the result with a search. The corrected words are
/// matched exactly (no prefix, no stem), so a hit proves the suggested word itself is in a page the
/// reader can see: a word that only a hidden space has is never suggested.
fn spelling_suggestion(tx: &mut dyn Tx, args: &Args, query: &str) -> Result<Option<String>> {
    let terms = tokenize(query);
    // Per word: the word itself, or its close words when no page has it.
    let mut options: Vec<(Vec<String>, bool)> = Vec::with_capacity(terms.len());
    let mut any = false;
    for t in &terms {
        let lower = t.to_lowercase();
        let probe = stem(&lower).unwrap_or(&lower);
        let near = if tx.vocab_has_prefix(probe)? {
            Vec::new()
        } else {
            near_words(tx, &lower)?
        };
        any |= !near.is_empty();
        options.push(if near.is_empty() {
            (vec![(*t).to_string()], false)
        } else {
            (near, true)
        });
    }
    if !any {
        return Ok(None);
    }
    let last = options.len() - 1;
    for rank in 0..CORRECTION_TRIES {
        let words: Vec<&String> = options
            .iter()
            .map(|(o, _)| &o[rank.min(o.len() - 1)])
            .collect();
        let expr = options
            .iter()
            .zip(&words)
            .enumerate()
            .map(|(i, ((_, fixed), w))| {
                if *fixed {
                    format!("\"{w}\"")
                } else {
                    term_expr(w, i == last, true)
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        if !run(tx, args, expr, Vec::new())?.results.is_empty() {
            let words: Vec<&str> = words.iter().map(|w| w.as_str()).collect();
            return Ok(Some(words.join(" ")));
        }
    }
    Ok(None)
}

/// Words too common to narrow a search: English and Indonesian question and glue words.
const STOPWORDS: &[&str] = &[
    "a",
    "about",
    "am",
    "an",
    "and",
    "any",
    "are",
    "as",
    "at",
    "be",
    "been",
    "by",
    "can",
    "could",
    "did",
    "do",
    "does",
    "for",
    "from",
    "get",
    "had",
    "has",
    "have",
    "how",
    "i",
    "if",
    "in",
    "into",
    "is",
    "it",
    "its",
    "me",
    "my",
    "of",
    "on",
    "or",
    "our",
    "should",
    "so",
    "that",
    "the",
    "their",
    "them",
    "then",
    "there",
    "these",
    "this",
    "those",
    "to",
    "up",
    "us",
    "was",
    "we",
    "were",
    "what",
    "when",
    "where",
    "which",
    "who",
    "whom",
    "why",
    "will",
    "with",
    "would",
    "you",
    "your",
    "ada",
    "adalah",
    "agar",
    "akan",
    "apa",
    "atau",
    "bagaimana",
    "bisa",
    "dan",
    "dari",
    "dengan",
    "di",
    "dia",
    "ini",
    "itu",
    "juga",
    "kami",
    "kapan",
    "ke",
    "kita",
    "mana",
    "saya",
    "siapa",
    "untuk",
    "yang",
];

/// Most words an OR fallback searches (it scans one posting list per word).
const MAX_PARTIAL_WORDS: usize = 8;

/// When no page has every word: drops stopwords and shows pages with the most of the rest.
fn partial_fallback(tx: &mut dyn Tx, args: &Args, query: &str) -> Result<Option<SearchPage>> {
    let mut words: Vec<String> = Vec::new();
    for t in tokenize(query) {
        let lower = t.to_lowercase();
        if !STOPWORDS.contains(&lower.as_str()) && !words.contains(&lower) {
            words.push(lower);
        }
    }
    words.truncate(MAX_PARTIAL_WORDS);
    if words.is_empty() {
        return Ok(None);
    }
    let terms: Vec<String> = words.iter().map(|w| term_expr(w, false, true)).collect();
    let mut page = run(tx, args, terms.join(" OR "), terms)?;
    page.partial = !page.results.is_empty();
    Ok(page.partial.then_some(page))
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
    let mut hits = find_title_hits(tx, actor, query, limit)?;
    let ids: Vec<PageId> = hits.iter().map(|h| h.page_id).collect();
    let refs = tickets::ticket_refs(tx, &ids)?;
    for h in &mut hits {
        h.ticket = refs.get(&h.page_id).cloned();
    }
    Ok(hits)
}

fn find_title_hits(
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
    if let Some(hit) = ticket_title_hit(tx, actor, trimmed)? {
        let mut hits = vec![hit];
        let Some(fts_expr) = fts_query(trimmed) else {
            return Ok(hits);
        };
        let more = tx.find_titles(&TitleQuery {
            user_id: actor.id,
            site_admin: actor.is_site_admin,
            query: trimmed.to_string(),
            fts_expr,
            limit,
        })?;
        let first = hits[0].page_id;
        hits.extend(more.into_iter().filter(|h| h.page_id != first));
        hits.truncate(limit as usize);
        return Ok(hits);
    }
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
                ticket: None,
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

/// The quick switcher row for a typed ticket key.
fn ticket_title_hit(tx: &mut dyn Tx, actor: &User, typed: &str) -> Result<Option<TitleHit>> {
    if tickets::parse_key(typed).is_none() {
        return Ok(None);
    }
    let Ok((view, row)) = tickets::find_by_key(tx, actor, typed) else {
        return Ok(None);
    };
    Ok(tx.page(row.page_id)?.map(|p| TitleHit {
        page_id: p.id,
        space_key: view.space.key,
        space_name: view.space.name,
        title: p.title,
        slug: p.slug,
        parent_path: Vec::new(),
        ticket: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::auth::{Client, create_user};
    use crate::domain::pages::{create_page, update_page};
    use crate::domain::spaces::Role;
    use crate::store::User;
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

    #[test]
    fn edit_distance_counts_swaps_as_one_edit() {
        assert_eq!(edit_distance("deploy", "deploy"), 0);
        assert_eq!(edit_distance("deploymnet", "deployment"), 1);
        assert_eq!(edit_distance("monitring", "monitoring"), 1);
        assert_eq!(edit_distance("kitten", "sitting"), 3);
        assert_eq!(edit_distance("", "abc"), 3);
    }

    async fn forgiving_world() -> (Db, User, User) {
        let db = Db::open_in_memory().unwrap();
        let (alice, bob) = db
            .write(|tx| {
                let a = create_user(tx, "alice", "Alice", PW, true, 1)?;
                let b = create_user(tx, "bob", "Bob", PW, false, 1)?;
                for key in ["eng", "hr"] {
                    tx.create_space(&crate::store::NewSpace {
                        key: key.into(),
                        name: key.into(),
                        created_at: 1,
                    })?;
                }
                let eng = tx.space_id_by_key("eng")?.unwrap();
                tx.set_user_role(eng, b, Role::Viewer)?;
                Ok((tx.user(a)?.unwrap(), tx.user(b)?.unwrap()))
            })
            .await
            .unwrap();
        let a = alice.clone();
        db.write(move |tx| {
            for (space, title, body) in [
                ("eng", "Deployment guide", "rollback steps for production"),
                ("eng", "Disk alerts", "monitoring and alerting rules"),
                ("hr", "Payroll", "zephyrquartz salary table"),
            ] {
                create_page(tx, &a, space, None, title, body, "", &Client::web(None), 10)?;
            }
            Ok(())
        })
        .await
        .unwrap();
        (db, alice, bob)
    }

    #[test]
    fn zero_hit_search_suggests_a_spelling_and_never_applies_it() {
        block_on(async {
            let (db, _alice, bob) = forgiving_world().await;
            let b = bob.clone();
            let page = db
                .read(move |tx| search(tx, &b, "deploymnet", None, None, None))
                .await
                .unwrap();
            assert!(page.results.is_empty() && !page.partial);
            assert_eq!(page.suggestion.as_deref(), Some("deployment"));

            // Every word misspelt: both are fixed in the suggestion.
            let b = bob.clone();
            let page = db
                .read(move |tx| search(tx, &b, "monitring alertng", None, None, None))
                .await
                .unwrap();
            assert!(page.results.is_empty());
            assert_eq!(page.suggestion.as_deref(), Some("monitoring alerting"));

            // One good word still finds its pages (partly): shown as they are, nothing suggested.
            let b = bob.clone();
            let page = db
                .read(move |tx| search(tx, &b, "monitring alerting", None, None, None))
                .await
                .unwrap();
            assert!(page.partial && page.suggestion.is_none());
            assert_eq!(page.results[0].title, "Disk alerts");

            // Searching the suggestion finds the page, and has no suggestion of its own.
            let b = bob.clone();
            let page = db
                .read(move |tx| search(tx, &b, "deployment", None, None, None))
                .await
                .unwrap();
            assert_eq!(page.results[0].title, "Deployment guide");
            assert!(page.suggestion.is_none() && !page.partial);

            let b = bob.clone();
            let page = db
                .read(move |tx| search_with(tx, &b, "deploymnet", None, None, None, false))
                .await
                .unwrap();
            assert!(page.results.is_empty() && page.suggestion.is_none());
        });
    }

    #[test]
    fn real_words_keep_their_own_results_and_are_never_replaced() {
        block_on(async {
            let (db, alice, _bob) = forgiving_world().await;
            let a = alice.clone();
            db.write(move |tx| {
                for (title, body) in [
                    ("Review process", "Please read the notes before the review."),
                    ("Release notes", "Please check the place where files go."),
                ] {
                    create_page(tx, &a, "eng", None, title, body, "", &Client::web(None), 30)?;
                }
                Ok(())
            })
            .await
            .unwrap();
            for q in ["please", "review", "please review", "please check"] {
                let a = alice.clone();
                let page = db
                    .read(move |tx| search(tx, &a, q, None, None, None))
                    .await
                    .unwrap();
                assert!(!page.results.is_empty(), "{q}");
                assert!(page.suggestion.is_none(), "{q}");
            }
            // No page has both words: pages with one of them are shown as they are.
            let a = alice.clone();
            let page = db
                .read(move |tx| search(tx, &a, "please rollback", None, None, None))
                .await
                .unwrap();
            assert!(page.partial && page.suggestion.is_none());
        });
    }

    #[test]
    fn a_comment_hit_for_the_typed_words_stops_the_suggestion() {
        block_on(async {
            let (db, _alice, bob) = forgiving_world().await;
            let b = bob.clone();
            let page = db
                .read(move |tx| search_with_comments(tx, &b, "deploymnet", None, None, None, true))
                .await
                .unwrap();
            assert_eq!(page.pages.suggestion.as_deref(), Some("deployment"));
            let b = bob.clone();
            let id = db
                .read(move |tx| {
                    let eng = tx.space_id_by_key("eng")?.unwrap();
                    Ok(tx.page_by_title(eng, "Deployment guide")?.unwrap().id)
                })
                .await
                .unwrap();
            db.write(move |tx| {
                crate::domain::comments::create_comment(
                    tx,
                    &b,
                    "eng",
                    id,
                    None,
                    "deploymnet is the word I typed",
                    &Client::web(None),
                    20,
                )
                .map(|_| ())
            })
            .await
            .unwrap();
            let b = bob.clone();
            let page = db
                .read(move |tx| search_with_comments(tx, &b, "deploymnet", None, None, None, true))
                .await
                .unwrap();
            assert_eq!(page.comments.len(), 1);
            assert!(page.pages.suggestion.is_none());
        });
    }

    #[test]
    fn snippets_are_plain_text_and_highlights_still_line_up() {
        assert_eq!(
            strip_markdown(
                "**What to build:** `code` __bold__ [a doc](https://x.io/a_b) ![pic](p.png) [[Runbook]]"
            ),
            "What to build: code bold a doc pic Runbook"
        );
        // A link cut by the snippet window loses its tail; a bare bracket stays.
        assert_eq!(strip_markdown("see [docs](https://x.io/lo…"), "see docs");
        assert_eq!(strip_markdown("a [b] c"), "a [b] c");
        let marked = format!(
            "**{MARK_START}check{MARK_END}** [{MARK_START}this{MARK_END} one](u) 🚀 `{MARK_START}x{MARK_END}`"
        );
        let hl = snippet_highlights(&marked);
        assert_eq!(hl.text, "check this one 🚀 x");
        assert_eq!(words(&hl), ["check", "this", "x"]);
    }

    fn words(hl: &HighlightedText) -> Vec<String> {
        let utf16: Vec<u16> = hl.text.encode_utf16().collect();
        hl.ranges
            .iter()
            .map(|r| String::from_utf16(&utf16[r.start..r.end]).unwrap())
            .collect()
    }

    #[test]
    fn snippets_drop_headings_tables_list_markers_and_fences() {
        assert_eq!(
            strip_markdown("## Problem\nThe login fails.\n## Steps\n1. Open it\n2) Click"),
            "Problem The login fails. Steps Open it Click"
        );
        assert_eq!(
            strip_markdown("| a | b |\n|---|:--:|\n| 1 | 2 |"),
            "a b 1 2"
        );
        assert_eq!(
            strip_markdown("- [x] done\n- [ ] todo\n  * plain\n+ [X] again"),
            "done todo plain again"
        );
        assert_eq!(
            strip_markdown("```mermaid\nflowchart LR\n```\n---\n> quoted **text**"),
            "flowchart LR quoted text"
        );
        // Emphasis marks go; `snake_case`, `2*3` and `a - b` stay.
        assert_eq!(
            strip_markdown("*one* _two_ ~~gone~~ snake_case 2*3 a - b # not a heading"),
            "one two gone snake_case 2*3 a - b # not a heading"
        );
    }

    #[test]
    fn highlights_survive_the_removal_of_block_syntax() {
        let marked = format!(
            "## {MARK_START}Problem{MARK_END}\n| {MARK_START}login{MARK_END} | b |\n- [ ] *{MARK_START}fix{MARK_END}* it"
        );
        let hl = snippet_highlights(&marked);
        assert_eq!(hl.text, "Problem login b fix it");
        assert_eq!(words(&hl), ["Problem", "login", "fix"]);
    }

    #[test]
    fn partial_fallback_drops_stopwords_and_ranks_by_words_matched() {
        block_on(async {
            let (db, _alice, bob) = forgiving_world().await;
            let b = bob.clone();
            let page = db
                .read(move |tx| {
                    search(
                        tx,
                        &b,
                        "what is the rollback and monitoring for unicorns",
                        None,
                        None,
                        None,
                    )
                })
                .await
                .unwrap();
            assert!(page.partial && page.suggestion.is_none());
            assert_eq!(page.results.len(), 2);
            // Only stopwords: nothing to search.
            let b = bob.clone();
            let page = db
                .read(move |tx| search(tx, &b, "what is the", None, None, None))
                .await
                .unwrap();
            assert!(page.results.is_empty() && !page.partial);
        });
    }

    #[test]
    fn fallbacks_never_offer_or_use_a_word_only_a_hidden_space_has() {
        block_on(async {
            let (db, alice, bob) = forgiving_world().await;
            // Bob has no role in hr: a near-miss of its word gets nothing back, and no correction.
            for q in ["zephyrquarz", "zephyrquartz", "zephyrquarz salry"] {
                let b = bob.clone();
                let page = db
                    .read(move |tx| search(tx, &b, q, None, None, None))
                    .await
                    .unwrap();
                assert!(page.results.is_empty(), "{q}");
                assert!(page.suggestion.is_none() && !page.partial, "{q}");
            }
            // Mixed with a visible word, the partial fallback still shows only visible pages.
            let b = bob.clone();
            let page = db
                .read(move |tx| search(tx, &b, "zephyrquartz rollback", None, None, None))
                .await
                .unwrap();
            assert!(page.partial);
            assert!(page.results.iter().all(|r| r.space_key == "eng"));
            // Alice can see hr, so the same typo is suggested to her.
            let page = db
                .read(move |tx| search(tx, &alice, "zephyrquarz", None, None, None))
                .await
                .unwrap();
            assert_eq!(page.suggestion.as_deref(), Some("zephyrquartz"));
        });
    }

    #[test]
    fn comment_search_respects_visibility_live_only_and_budget_guard() {
        block_on(async {
            let (db, alice, bob) = forgiving_world().await;
            let (eng_page, deleted_page, hr_page) = db
                .read(|tx| {
                    let eng = tx.space_id_by_key("eng")?.unwrap();
                    let hr = tx.space_id_by_key("hr")?.unwrap();
                    let eng_p = tx.page_by_title(eng, "Deployment guide")?.unwrap().id;
                    let del_p = tx.page_by_title(eng, "Disk alerts")?.unwrap().id;
                    let hr_p = tx.page_by_title(hr, "Payroll")?.unwrap().id;
                    Ok((eng_p, del_p, hr_p))
                })
                .await
                .unwrap();

            let (a1, a2) = (alice.clone(), alice.clone());
            let (eng_c, gone_c) = db
                .write(move |tx| {
                    let c = Client::web(None);
                    let eng_c = crate::domain::comments::create_comment(
                        tx,
                        &a1,
                        "eng",
                        eng_page,
                        None,
                        "Check canary rollout status",
                        &c,
                        20,
                    )?;
                    let gone_c = crate::domain::comments::create_comment(
                        tx,
                        &a1,
                        "eng",
                        eng_page,
                        None,
                        "Deleted canary note",
                        &c,
                        21,
                    )?;
                    crate::domain::comments::delete_comment(
                        tx, &a1, "eng", eng_page, gone_c.id, &c, 22,
                    )?;
                    crate::domain::comments::create_comment(
                        tx,
                        &a1,
                        "eng",
                        deleted_page,
                        None,
                        "Comment on deleted canary page",
                        &c,
                        23,
                    )?;
                    crate::domain::pages::delete_page(tx, &a1, "eng", deleted_page, &c, 24)?;
                    crate::domain::comments::create_comment(
                        tx,
                        &a2,
                        "hr",
                        hr_page,
                        None,
                        "Secret canary bonus",
                        &c,
                        25,
                    )?;
                    Ok((eng_c.id, gone_c.id))
                })
                .await
                .unwrap();

            // Bob sees only live comment on live page in eng, never hr or deleted.
            let b = bob.clone();
            let res = db
                .read(move |tx| search_with_comments(tx, &b, "canary", None, None, None, false))
                .await
                .unwrap();
            assert_eq!(res.comments.len(), 1);
            assert_eq!(res.comments[0].comment_id, eng_c);
            assert_eq!(res.comments[0].page_id, eng_page);
            assert_eq!(res.comments[0].space_key, "eng");
            assert_eq!(res.comments[0].page_title, "Deployment guide");
            assert_eq!(res.comments[0].slug, "deployment-guide");
            assert!(!res.comments[0].snippet.ranges.is_empty());
            assert_ne!(res.comments[0].comment_id, gone_c);

            // Offset > 0 skips comments.
            let b = bob.clone();
            let paged = db
                .read(move |tx| search_with_comments(tx, &b, "canary", None, None, Some(10), false))
                .await
                .unwrap();
            assert!(paged.comments.is_empty());

            // Site admin sees both eng and hr comments.
            let a = alice.clone();
            let admin_res = db
                .read(move |tx| search_with_comments(tx, &a, "canary", None, None, None, false))
                .await
                .unwrap();
            assert_eq!(admin_res.comments.len(), 2);
        });
    }
}
