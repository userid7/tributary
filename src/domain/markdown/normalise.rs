//! Undo editor escaping of wiki and Obsidian syntax and collapse blank-line runs.
//! Ported from the M0 prototype. Line-based: fenced code, `$$` math and `%%` comment blocks, inline code spans
//! and a leading front matter block are copied verbatim.

pub fn normalise(md: &str) -> String {
    let md = md.replace("\r\n", "\n");
    let mut out = String::with_capacity(md.len());
    let mut fence: Option<&str> = None;
    let mut in_front = false;
    for (n, line) in md.split_inclusive('\n').enumerate() {
        let t = line.trim_start();
        let bare = line.trim_end();
        if n == 0 && bare == "---" {
            in_front = true;
            out.push_str(line);
            continue;
        }
        if in_front {
            if bare == "---" || bare == "..." {
                in_front = false;
            }
            out.push_str(line);
            continue;
        }
        if fence.is_none() && t.trim().is_empty() && (out.is_empty() || out.ends_with("\n\n")) {
            continue; // blank-line run, or leading blank line
        }
        if let Some(f) = fence {
            // `$$` and `%%` blocks close on a line of exactly that marker; code fences on a prefix
            let closes = if f.len() == 2 {
                t.trim() == f
            } else {
                t.starts_with(f)
            };
            if closes {
                fence = None;
            }
            out.push_str(line);
            continue;
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = Some(&t[..3]);
            out.push_str(line);
            continue;
        }
        // Obsidian math and comment blocks: opened by a line of just `$$` or `%%`.
        if t.trim() == "$$" || t.trim() == "%%" {
            fence = Some(&t[..2]);
            out.push_str(line);
            continue;
        }
        out.push_str(&unescape_line(line));
    }
    let end = out.trim_end().len();
    out.truncate(end);
    out.push('\n');
    out
}

/// Unescape one prose line, leaving backtick code spans untouched.
fn unescape_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut prose = String::new();
    let mut rest = line;
    while let Some(i) = rest.find('`') {
        let run = rest[i..].bytes().take_while(|&b| b == b'`').count();
        let ticks = &rest[i..i + run];
        prose.push_str(&rest[..i]);
        let after = &rest[i + run..];
        match after.find(ticks) {
            Some(j) => {
                out.push_str(&unescape_prose(
                    &std::mem::take(&mut prose),
                    out.is_empty(),
                    false,
                ));
                out.push_str(&rest[i..i + run + j + run]);
                rest = &after[j + run..];
            }
            None => {
                prose.push_str(&rest[i..i + run]);
                rest = after;
            }
        }
    }
    prose.push_str(rest);
    out.push_str(&unescape_prose(&prose, out.is_empty(), true));
    out
}

fn unescape_prose(s: &str, line_start: bool, line_end: bool) -> String {
    let mut l = s
        .replace(r"\[\[", "[[")
        .replace(r"\]\]", "]]")
        .replace(r"\]]", "]]")
        .replace(r"\=\=", "==")
        .replace(r"\%\%", "%%")
        .replace(r"\^\[", "^[");
    // inline footnote close: "^[note\]"
    if let Some(i) = l.find("^[")
        && let Some(j) = l[i..].find(r"\]")
    {
        l.replace_range(i + j..i + j + 2, "]");
    }
    // math: only unescape when the dollars come in pairs
    if l.matches(r"\$").count() >= 2 {
        l = l.replace(r"\$", "$");
    }
    // trailing block id: "text \^abc"
    let trimmed = l.trim_end();
    if let Some(i) = trimmed.rfind(r"\^") {
        let id = &trimmed[i + 2..];
        if line_end && !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            l.replace_range(i..i + 1, "");
        }
    }
    // callout marker: "> \[!NOTE]" at any quote depth
    if line_start
        && let Some(i) = l.find(r"\[!")
        && l[..i].contains('>')
        && l[..i].chars().all(|c| c == '>' || c == ' ')
    {
        l.replace_range(i..i + 2, "[");
        if let Some(j) = l[i..].find(r"\]") {
            l.replace_range(i + j..i + j + 2, "]");
        }
    }
    l
}
