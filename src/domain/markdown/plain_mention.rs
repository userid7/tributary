//! Plain-text mention matching and linking outside links, code, and front matter.

use std::ops::Range;

/// Returns true if `md` contains at least one plain-text whole-word mention of `title`
/// (case-insensitive) outside existing links, code spans/blocks, comments, and front matter.
pub fn has_plain_mention(md: &str, title: &str) -> bool {
    find_first_plain_mention(md, title).is_some()
}

/// Replaces the first plain-text mention of `title` in `md` with a wiki link.
/// Uses `[[title]]` when casing matches or `[[title|as_written]]` when casing differs,
/// prefixed with `space_key:` when `target_space` is `Some`.
pub fn link_first_mention(md: &str, target_space: Option<&str>, title: &str) -> Option<String> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return None;
    }
    let range = find_first_plain_mention(md, trimmed)?;
    let as_written = &md[range.clone()];
    let target = match target_space {
        Some(space) if !space.is_empty() => format!("{space}:{trimmed}"),
        _ => trimmed.to_string(),
    };
    let replacement = if as_written == trimmed {
        format!("[[{target}]]")
    } else {
        format!("[[{target}|{as_written}]]")
    };
    let mut out = String::with_capacity(md.len() + replacement.len());
    out.push_str(&md[..range.start]);
    out.push_str(&replacement);
    out.push_str(&md[range.end..]);
    Some(out)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn find_first_plain_mention(md: &str, title: &str) -> Option<Range<usize>> {
    let needle = title.trim();
    if needle.is_empty() {
        return None;
    }
    let needle_lower: Vec<char> = needle.chars().flat_map(char::to_lowercase).collect();
    let check_start_boundary = needle.chars().next().is_some_and(is_word_char);
    let check_end_boundary = needle.chars().next_back().is_some_and(is_word_char);

    let mut fence: Option<(char, usize)> = None;
    let mut special_fence: Option<&str> = None;
    let mut in_front = false;
    let mut offset = 0usize;

    for (line_idx, line) in md.split_inclusive('\n').enumerate() {
        let line_start = offset;
        offset += line.len();
        let bare = line.trim_end_matches(['\r', '\n']);
        let trimmed = bare.trim_start();

        if line_idx == 0 && bare == "---" {
            in_front = true;
            continue;
        }
        if in_front {
            if bare == "---" || bare == "..." {
                in_front = false;
            }
            continue;
        }

        if let Some((fchar, flen)) = fence {
            let count = trimmed.chars().take_while(|&c| c == fchar).count();
            if count >= flen && trimmed[count..].trim().is_empty() {
                fence = None;
            }
            continue;
        }
        if let Some(marker) = special_fence {
            if trimmed.trim() == marker {
                special_fence = None;
            }
            continue;
        }

        let quote_stripped = trimmed.trim_start_matches(['>', ' ']);
        if let Some((fchar, flen)) = fence_open(quote_stripped) {
            fence = Some((fchar, flen));
            continue;
        }
        if quote_stripped.trim() == "$$" {
            special_fence = Some("$$");
            continue;
        }
        if quote_stripped.trim() == "%%" {
            special_fence = Some("%%");
            continue;
        }

        if let Some(range) = scan_prose_line(
            md,
            line_start,
            bare,
            &needle_lower,
            check_start_boundary,
            check_end_boundary,
        ) {
            return Some(range);
        }
    }
    None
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

fn scan_prose_line(
    full_md: &str,
    line_offset: usize,
    line: &str,
    needle_lower: &[char],
    check_start_boundary: bool,
    check_end_boundary: bool,
) -> Option<Range<usize>> {
    let mut pos = 0usize;
    let mut plain_start = 0usize;

    while pos < line.len() {
        let rest = &line[pos..];
        if let Some(skip_len) = protected_span_len(rest) {
            if pos > plain_start
                && let Some(r) = find_in_segment(
                    full_md,
                    line_offset + plain_start,
                    line_offset + pos,
                    needle_lower,
                    check_start_boundary,
                    check_end_boundary,
                )
            {
                return Some(r);
            }
            pos += skip_len;
            plain_start = pos;
        } else {
            let ch = rest.chars().next()?;
            pos += ch.len_utf8();
        }
    }

    if line.len() > plain_start {
        return find_in_segment(
            full_md,
            line_offset + plain_start,
            line_offset + line.len(),
            needle_lower,
            check_start_boundary,
            check_end_boundary,
        );
    }
    None
}

/// If `rest` begins a protected Markdown span (code span, wiki link, Markdown link/image,
/// inline comment, autolink, or URL), returns its byte length to skip.
fn protected_span_len(rest: &str) -> Option<usize> {
    let bytes = rest.as_bytes();
    if bytes[0] == b'`' {
        let ticks = bytes.iter().take_while(|&&b| b == b'`').count();
        let after = &rest[ticks..];
        if let Some(end) = find_closing_backticks(after, ticks) {
            return Some(ticks + end);
        }
        return None;
    }
    if rest.starts_with("[[")
        && let Some(end) = rest[2..].find("]]")
    {
        return Some(2 + end + 2);
    }
    if rest.starts_with("![[")
        && let Some(end) = rest[3..].find("]]")
    {
        return Some(3 + end + 2);
    }
    if rest.starts_with("%%")
        && let Some(end) = rest[2..].find("%%")
    {
        return Some(2 + end + 2);
    }
    if (rest.starts_with("![") || rest.starts_with('['))
        && !rest.starts_with("[[")
        && let Some(end) = markdown_link_len(rest)
    {
        return Some(end);
    }
    if bytes[0] == b'<'
        && let Some(gt) = rest[1..].find('>')
    {
        let inner = &rest[1..1 + gt];
        if !inner.chars().any(char::is_whitespace) && (inner.contains("://") || inner.contains('@'))
        {
            return Some(1 + gt + 1);
        }
    }
    if rest.starts_with("http://") || rest.starts_with("https://") {
        let len = rest
            .char_indices()
            .find(|&(_, c)| c.is_whitespace() || matches!(c, ')' | ']' | '>' | '"'))
            .map_or(rest.len(), |(i, _)| i);
        return Some(len);
    }
    None
}

fn find_closing_backticks(s: &str, ticks: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let run = bytes[i..].iter().take_while(|&&b| b == b'`').count();
            if run == ticks {
                return Some(i + run);
            }
            i += run;
        } else {
            i += 1;
        }
    }
    None
}

fn markdown_link_len(s: &str) -> Option<usize> {
    let start = if s.starts_with("![") { 2 } else { 1 };
    let bytes = s.as_bytes();
    let mut i = start;
    let mut depth = 1usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == b'[' {
            depth += 1;
        } else if bytes[i] == b']' {
            depth -= 1;
            if depth == 0 {
                break;
            }
        }
        i += 1;
    }
    if depth != 0 || i + 1 >= bytes.len() {
        return None;
    }
    let after_bracket = i + 1;
    if bytes[after_bracket] == b'(' {
        let mut p = after_bracket + 1;
        let mut pdepth = 1usize;
        while p < bytes.len() {
            if bytes[p] == b'\\' && p + 1 < bytes.len() {
                p += 2;
                continue;
            }
            if bytes[p] == b'(' {
                pdepth += 1;
            } else if bytes[p] == b')' {
                pdepth -= 1;
                if pdepth == 0 {
                    return Some(p + 1);
                }
            }
            p += 1;
        }
    } else if bytes[after_bracket] == b'['
        && let Some(close) = s[after_bracket + 1..].find(']')
    {
        return Some(after_bracket + 1 + close + 1);
    }
    None
}

fn find_in_segment(
    full_md: &str,
    seg_start: usize,
    seg_end: usize,
    needle_lower: &[char],
    check_start_boundary: bool,
    check_end_boundary: bool,
) -> Option<Range<usize>> {
    let seg = &full_md[seg_start..seg_end];
    for (rel_idx, _) in seg.char_indices() {
        let abs_start = seg_start + rel_idx;
        if check_start_boundary
            && full_md[..abs_start]
                .chars()
                .next_back()
                .is_some_and(is_word_char)
        {
            continue;
        }
        if let Some(rel_len) = match_case_insensitive_at(&seg[rel_idx..], needle_lower) {
            let abs_end = abs_start + rel_len;
            if check_end_boundary && full_md[abs_end..].chars().next().is_some_and(is_word_char) {
                continue;
            }
            return Some(abs_start..abs_end);
        }
    }
    None
}

fn match_case_insensitive_at(haystack: &str, needle_lower: &[char]) -> Option<usize> {
    let mut n_idx = 0usize;
    for (b_idx, hc) in haystack.char_indices() {
        for lc in hc.to_lowercase() {
            if n_idx >= needle_lower.len() || lc != needle_lower[n_idx] {
                return None;
            }
            n_idx += 1;
        }
        if n_idx == needle_lower.len() {
            return Some(b_idx + hc.len_utf8());
        }
    }
    None
}
