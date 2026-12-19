//! Markdown core: normalise on save, render to HTML, extract wiki links and headings.
//! Pure functions over `&str`. comrak (safe mode) does the parsing; see SPEC section 7.
// Headings and the wiki link fields beyond title and space are used by later tickets (24, 28).
#![allow(dead_code, unused_imports)]

mod mentions;
mod normalise;
mod plain_mention;
mod render;
#[cfg(test)]
mod tests;

use comrak::nodes::{Node, NodeValue};
use comrak::{Anchorizer, Arena, Options, parse_document};

pub use mentions::mentions;
pub use normalise::normalise;
pub use plain_mention::{has_plain_mention, link_first_mention};
pub use render::{LinkResolver, MentionResolver, render, render_with_mentions};

/// A `[[...]]` link as written. `title` and `space_key` identify the target page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiLink {
    pub space_key: Option<String>,
    pub title: String,
    pub heading: Option<String>,
    pub block: Option<String>,
    pub label: Option<String>,
}

/// A heading for the "On this page" list. `anchor` equals the `id` that `render` emits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub level: u8,
    pub text: String,
    pub anchor: String,
}

/// Every wiki link outside code, in document order.
pub fn wiki_links(md: &str) -> Vec<WikiLink> {
    parse(md, |root| {
        root.descendants()
            .filter_map(|n| match &n.data().value {
                NodeValue::WikiLink(w) => Some(WikiLink::parse(&w.url, &n.collect_text())),
                _ => None,
            })
            .collect()
    })
}

/// Every heading in document order, with the unique anchor `render` gives it.
pub fn headings(md: &str) -> Vec<Heading> {
    parse(md, collect_headings)
}

/// True when `md` contains raw HTML blocks or inline HTML tags that safe-mode `render` drops.
pub fn has_raw_html(md: &str) -> bool {
    parse(md, |root| {
        root.descendants().any(|n| {
            matches!(
                n.data().value,
                NodeValue::HtmlBlock(_) | NodeValue::HtmlInline(_)
            )
        })
    })
}

fn collect_headings(root: Node<'_>) -> Vec<Heading> {
    let mut anchorizer = Anchorizer::new();
    root.descendants()
        .filter_map(|n| match &n.data().value {
            NodeValue::Heading(h) => {
                let text = n.collect_text().trim().to_string();
                let anchor = anchorizer.anchorize(&text);
                Some(Heading {
                    level: h.level,
                    text,
                    anchor,
                })
            }
            _ => None,
        })
        .collect()
}

/// Anchor for `[[Page#Heading]]`: the same slug `render` gives an unduplicated heading.
fn heading_slug(text: &str) -> String {
    Anchorizer::new().anchorize(text.trim())
}

/// comrak options shared by every entry point, so all of them see the same tree.
fn options() -> Options<'static> {
    let mut o = Options::default();
    let e = &mut o.extension;
    e.table = true;
    e.strikethrough = true;
    e.tasklist = true;
    e.autolink = true;
    e.footnotes = true;
    e.inline_footnotes = true;
    e.highlight = true;
    e.math_dollars = true;
    e.ofm_callouts = true;
    e.ofm_comments = true;
    e.ofm_block_ids = true;
    e.wikilinks_title_after_pipe = true;
    e.front_matter_delimiter = Some("---".into());
    o // render.unsafe_ stays false: raw HTML is dropped
}

fn parse<R>(md: &str, f: impl FnOnce(Node<'_>) -> R) -> R {
    let arena = Arena::new();
    f(parse_document(&arena, md, &options()))
}

impl WikiLink {
    /// `url` is comrak's target part (before `|`); `shown` is the text it displays.
    fn parse(url: &str, shown: &str) -> Self {
        let (target, block) = match url.split_once("#^") {
            Some((t, b)) => (t, Some(b.to_string())),
            None => (url, None),
        };
        let (target, heading) = match (&block, target.split_once('#')) {
            (None, Some((t, h))) => (t, Some(h.trim().to_string())),
            _ => (target, None),
        };
        let (space_key, title) = match target.split_once(':') {
            Some((k, t)) if is_space_key(k) && !t.starts_with(char::is_whitespace) => {
                (Some(k.to_string()), t)
            }
            _ => (None, target),
        };
        WikiLink {
            space_key,
            title: title.trim().to_string(),
            heading: heading.filter(|h| !h.is_empty()),
            block,
            label: (shown != url).then(|| shown.to_string()),
        }
    }
}

/// Space keys are `[a-z0-9-]{2,32}` (SPEC section 6).
fn is_space_key(k: &str) -> bool {
    (2..=32).contains(&k.len())
        && k.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
