//! HTML rendering: comrak's default output plus our callouts, wiki links and heading ids.

use std::fmt::{self, Write};

use comrak::html::{ChildRendering, Context, format_document_with_formatter, format_node_default};
use comrak::nodes::{CalloutFold, Node, NodeCallout, NodeValue};
use comrak::options::Plugins;

use super::mentions::{excluded_lines, is_excluded_node, scan_text_mentions};
use super::{Heading, WikiLink, collect_headings, heading_slug, options, parse};

/// Looks a link target up. Return the page URL, or `None` when the page does not exist
/// OR the caller may not see its space: both render identically, so nothing leaks.
pub trait LinkResolver {
    fn resolve(&self, space_key: Option<&str>, title: &str) -> Option<String>;
}

impl<F: Fn(Option<&str>, &str) -> Option<String>> LinkResolver for F {
    fn resolve(&self, space_key: Option<&str>, title: &str) -> Option<String> {
        self(space_key, title)
    }
}

/// Checks whether a candidate lowercase username exists in the database.
pub trait MentionResolver {
    fn exists(&self, username: &str) -> bool;
}

impl<F: Fn(&str) -> bool> MentionResolver for F {
    fn exists(&self, username: &str) -> bool {
        self(username)
    }
}

struct State<'r> {
    resolver: &'r dyn LinkResolver,
    mentions: &'r dyn MentionResolver,
    excluded: Vec<bool>,
    headings: Vec<Heading>,
    next_heading: usize,
}

pub fn render(md: &str, resolver: &dyn LinkResolver) -> String {
    render_with_mentions(md, resolver, &|_: &str| false)
}

pub fn render_with_mentions(
    md: &str,
    resolver: &dyn LinkResolver,
    mentions: &dyn MentionResolver,
) -> String {
    let excluded = excluded_lines(md);
    parse(md, |root| {
        let state = State {
            resolver,
            mentions,
            excluded,
            headings: collect_headings(root),
            next_heading: 0,
        };
        let mut out = String::new();
        let plugins = Plugins::default();
        format_document_with_formatter(root, &options(), &mut out, &plugins, formatter, state)
            .expect("writing to a String cannot fail");
        out
    })
}

fn formatter<'a>(
    cx: &mut Context<State<'_>>,
    node: Node<'a>,
    entering: bool,
) -> Result<ChildRendering, fmt::Error> {
    match &node.data().value {
        NodeValue::Heading(h) => {
            if entering {
                let anchor = cx.user.headings[cx.user.next_heading].anchor.clone();
                cx.user.next_heading += 1;
                cx.cr()?;
                write!(cx, "<h{} id=\"", h.level)?;
                cx.escape(&anchor)?;
                cx.write_str("\">")?;
                // `# Title ^id`: keep the block anchor too
                for c in node.children() {
                    if let NodeValue::BlockId(b) = &c.data().value {
                        cx.write_str("<a id=\"^")?;
                        cx.escape(&b.name)?;
                        cx.write_str("\"></a>")?;
                    }
                }
            } else {
                writeln!(cx, "</h{}>", h.level)?;
            }
            Ok(ChildRendering::HTML)
        }
        NodeValue::Callout(c) => {
            let has_title = node
                .first_child()
                .is_some_and(|ch| matches!(ch.data().value, NodeValue::CalloutTitle));
            if entering {
                open_callout(cx, c)?;
                if !has_title {
                    cx.write_str(&format!("<{0} class=\"callout-title\">", title_tag(c)))?;
                    cx.escape(&known_title(c))?;
                    cx.write_str(&format!(
                        "</{}>\n<div class=\"callout-content\">\n",
                        title_tag(c)
                    ))?;
                }
            } else {
                cx.cr()?;
                cx.write_str("</div>\n")?;
                cx.write_str(if c.fold == CalloutFold::None {
                    "</div>\n"
                } else {
                    "</details>\n"
                })?;
            }
            Ok(ChildRendering::HTML)
        }
        NodeValue::CalloutTitle => {
            let NodeValue::Callout(c) = &node.parent().expect("title has a callout").data().value
            else {
                unreachable!("CalloutTitle is always inside a Callout");
            };
            let tag = title_tag(c);
            if entering {
                write!(cx, "<{tag} class=\"callout-title\">")?;
            } else {
                write!(cx, "</{tag}>\n<div class=\"callout-content\">\n")?;
            }
            Ok(ChildRendering::HTML)
        }
        NodeValue::WikiLink(w) => {
            if entering {
                wiki_link(cx, &WikiLink::parse(&w.url, &node.collect_text()))?;
            }
            Ok(ChildRendering::Skip)
        }
        // A task box carries the source line of its `[ ]`, so the page view can tick it without guessing which
        // box in the HTML is which line of the Markdown (code blocks and nested lists included).
        NodeValue::TaskItem(t) => {
            let in_list = node
                .parent()
                .is_some_and(|p| matches!(p.data().value, NodeValue::List(_)));
            if entering {
                if in_list {
                    cx.cr()?;
                    cx.write_str("<li class=\"task-list-item\">")?;
                }
                write!(
                    cx,
                    "<input type=\"checkbox\" class=\"task-list-item-checkbox\" data-line=\"{}\"",
                    t.symbol_sourcepos.start.line
                )?;
                if t.symbol.is_some() {
                    cx.write_str(" checked=\"\"")?;
                }
                cx.write_str(" disabled=\"\" /> ")?;
            } else if in_list {
                cx.write_str("</li>\n")?;
            }
            Ok(ChildRendering::HTML)
        }
        NodeValue::Text(text) => {
            if entering && !is_excluded_node(node, &cx.user.excluded) {
                let matches = scan_text_mentions(text.as_ref());
                if matches.iter().any(|m| cx.user.mentions.exists(&m.username)) {
                    let mut last = 0;
                    for m in matches {
                        if cx.user.mentions.exists(&m.username) {
                            cx.escape(&text[last..m.start])?;
                            cx.write_str("<span class=\"mention\" data-username=\"")?;
                            cx.escape(&m.username)?;
                            cx.write_str("\">@")?;
                            cx.escape(&m.username)?;
                            cx.write_str("</span>")?;
                            last = m.end;
                        }
                    }
                    cx.escape(&text[last..])?;
                    return Ok(ChildRendering::Skip);
                }
            }
            format_node_default(cx, node, entering)
        }
        _ => format_node_default(cx, node, entering),
    }
}

fn wiki_link(cx: &mut Context<State<'_>>, link: &WikiLink) -> fmt::Result {
    if link.space_key.is_none()
        && link.title.is_empty()
        && (link.heading.is_some() || link.block.is_some())
    {
        let fragment = match (&link.heading, &link.block) {
            (Some(h), _) => format!("#{}", heading_slug(h)),
            (_, Some(b)) => format!("#^{b}"),
            _ => String::new(),
        };
        let shown = link
            .label
            .as_deref()
            .or(link.heading.as_deref())
            .map(String::from)
            .unwrap_or_else(|| format!("^{}", link.block.as_deref().unwrap_or_default()));
        cx.write_str("<a class=\"wikilink\" href=\"")?;
        cx.escape_href(&fragment)?;
        cx.write_str("\">")?;
        cx.escape(&shown)?;
        return cx.write_str("</a>");
    }
    let shown = link
        .label
        .clone()
        .unwrap_or_else(|| match (&link.heading, &link.block) {
            (Some(h), _) => format!("{} > {h}", link.title),
            _ => link.title.clone(),
        });
    match cx
        .user
        .resolver
        .resolve(link.space_key.as_deref(), &link.title)
    {
        Some(base) => {
            let fragment = match (&link.heading, &link.block) {
                (Some(h), _) => format!("#{}", heading_slug(h)),
                (_, Some(b)) => format!("#^{b}"),
                _ => String::new(),
            };
            cx.write_str("<a class=\"wikilink\" href=\"")?;
            cx.escape_href(&format!("{base}{fragment}"))?;
            cx.write_str("\">")?;
            cx.escape(&shown)?;
            cx.write_str("</a>")
        }
        None => {
            cx.write_str("<span class=\"wikilink wikilink-missing\" data-title=\"")?;
            cx.escape(&link.title)?;
            if let Some(k) = &link.space_key {
                cx.write_str("\" data-space=\"")?;
                cx.escape(k)?;
            }
            cx.write_str("\">")?;
            cx.escape(&shown)?;
            cx.write_str("</span>")
        }
    }
}

fn open_callout(cx: &mut Context<State<'_>>, c: &NodeCallout) -> fmt::Result {
    cx.cr()?;
    let (look, _) = look(&c.callout_type);
    let kind = if is_known(&c.callout_type) {
        &c.callout_type
    } else {
        "note"
    };
    match c.fold {
        CalloutFold::None => writeln!(
            cx,
            "<div class=\"callout callout-{look}\" data-callout=\"{kind}\">"
        ),
        CalloutFold::Expanded => writeln!(
            cx,
            "<details class=\"callout callout-{look}\" data-callout=\"{kind}\" open>"
        ),
        CalloutFold::Collapsed => writeln!(
            cx,
            "<details class=\"callout callout-{look}\" data-callout=\"{kind}\">"
        ),
    }
}

fn title_tag(c: &NodeCallout) -> &'static str {
    if c.fold == CalloutFold::None {
        "div"
    } else {
        "summary"
    }
}

/// Title word when the author gave none. Unknown types read "Note".
fn known_title(c: &NodeCallout) -> String {
    if is_known(&c.callout_type) {
        c.default_title()
    } else {
        "Note".into()
    }
}

fn is_known(t: &str) -> bool {
    look(t).1
}

/// DESIGN.md 5.7: every Obsidian type and alias maps onto one of five looks.
/// Returns (look, known). Unknown types use the note look.
fn look(t: &str) -> (&'static str, bool) {
    match t {
        "note" | "info" | "todo" | "abstract" | "summary" | "tldr" | "quote" | "cite" => {
            ("note", true)
        }
        "tip" | "hint" | "success" | "check" | "done" | "example" => ("tip", true),
        "question" | "help" | "faq" | "important" => ("important", true),
        "warning" | "attention" => ("warning", true),
        "danger" | "error" | "failure" | "fail" | "missing" | "bug" | "caution" => {
            ("caution", true)
        }
        _ => ("note", false),
    }
}
