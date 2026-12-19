//! Extract candidate `@username` mentions from Markdown outside code, front matter,
//! math/comment blocks, and link URLs.

use std::collections::HashSet;

use comrak::nodes::{Node, NodeValue};

use super::parse;

pub(super) struct MentionMatch {
    pub start: usize,
    pub end: usize,
    pub username: String,
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn is_username_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-'
}

/// Scans a plain text segment for `@username` tokens matching the `users.username` rule
/// (2..=32 ASCII alphanumeric/dash characters, case-insensitive), bounded by start of text or a
/// non-word character before `@` and end of text or a non-word character after the username.
pub(super) fn scan_text_mentions(text: &str) -> Vec<MentionMatch> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let Some(rel) = text[i..].find('@') else {
            break;
        };
        let at = i + rel;
        if at > 0 && text[..at].chars().next_back().is_some_and(is_word_char) {
            i = at + 1;
            continue;
        }
        let start = at + 1;
        let len = bytes[start..]
            .iter()
            .take_while(|&&b| is_username_byte(b))
            .count();
        let end = start + len;
        if (2..=32).contains(&len) && !text[end..].chars().next().is_some_and(is_word_char) {
            out.push(MentionMatch {
                start: at,
                end,
                username: text[start..end].to_ascii_lowercase(),
            });
        }
        i = end.max(at + 1);
    }

    out
}

/// Marks 0-based line indices that lie inside `$$` or `%%` blocks (including multiline blocks
/// containing blank lines that comrak may split into paragraphs), skipping front matter and
/// fenced code blocks.
pub(super) fn excluded_lines(md: &str) -> Vec<bool> {
    let mut out = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let mut special: Option<&str> = None;
    let mut in_front = false;

    for (idx, line) in md.split_inclusive('\n').enumerate() {
        let bare = line.trim_end_matches(['\r', '\n']);
        let trimmed = bare.trim_start();

        if idx == 0 && bare == "---" {
            in_front = true;
            out.push(true);
            continue;
        }
        if in_front {
            if bare == "---" || bare == "..." {
                in_front = false;
            }
            out.push(true);
            continue;
        }

        if let Some((fchar, flen)) = fence {
            let count = trimmed.chars().take_while(|&c| c == fchar).count();
            if count >= flen && trimmed[count..].trim().is_empty() {
                fence = None;
            }
            out.push(true);
            continue;
        }
        if let Some(marker) = special {
            if trimmed.trim() == marker {
                special = None;
            }
            out.push(true);
            continue;
        }

        let quote_stripped = trimmed.trim_start_matches(['>', ' ']);
        if let Some((fchar, flen)) = fence_open(quote_stripped) {
            fence = Some((fchar, flen));
            out.push(true);
            continue;
        }
        if quote_stripped.trim() == "$$" {
            special = Some("$$");
            out.push(true);
            continue;
        }
        if quote_stripped.trim() == "%%" {
            special = Some("%%");
            out.push(true);
            continue;
        }

        out.push(false);
    }

    out
}

fn fence_open(s: &str) -> Option<(char, usize)> {
    let first = s.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let count = s.bytes().take_while(|&b| b == first as u8).count();
    if count < 3 {
        return None;
    }
    if first == '`' && s[count..].contains('`') {
        return None;
    }
    Some((first, count))
}

pub(super) fn is_url_link(node: Node<'_>, url: &str) -> bool {
    let text = node.collect_text();
    text == url
        || url.strip_prefix("http://").is_some_and(|u| u == text)
        || url.strip_prefix("https://").is_some_and(|u| u == text)
        || url.strip_prefix("mailto:").is_some_and(|u| u == text)
        || text.starts_with("http://")
        || text.starts_with("https://")
}

pub(super) fn is_excluded_node(node: Node<'_>, excluded: &[bool]) -> bool {
    let line = node.data().sourcepos.start.line;
    if line > 0 && excluded.get(line - 1).copied().unwrap_or(false) {
        return true;
    }
    node.ancestors().any(is_protected_container)
}

fn is_protected_container(node: Node<'_>) -> bool {
    match &node.data().value {
        NodeValue::FrontMatter(_)
        | NodeValue::CodeBlock(_)
        | NodeValue::Code(_)
        | NodeValue::Math(_)
        | NodeValue::HtmlBlock(_)
        | NodeValue::HtmlInline(_)
        | NodeValue::WikiLink(_)
        | NodeValue::Image(_) => true,
        NodeValue::Link(link) => is_url_link(node, &link.url),
        _ => false,
    }
}

/// Extracts deduplicated lowercase candidate usernames in document order.
pub fn mentions(md: &str) -> Vec<String> {
    let excluded = excluded_lines(md);
    parse(md, |root| {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        collect_mentions(root, &excluded, &mut seen, &mut out);
        out
    })
}

fn collect_mentions(
    node: Node<'_>,
    excluded: &[bool],
    seen: &mut HashSet<String>,
    out: &mut Vec<String>,
) {
    if is_protected_container(node) {
        return;
    }
    if let NodeValue::Text(ref text) = node.data().value {
        let line = node.data().sourcepos.start.line;
        if line > 0 && excluded.get(line - 1).copied().unwrap_or(false) {
            return;
        }
        for m in scan_text_mentions(text.as_ref()) {
            if seen.insert(m.username.clone()) {
                out.push(m.username);
            }
        }
        return;
    }
    for child in node.children() {
        collect_mentions(child, excluded, seen, out);
    }
}
