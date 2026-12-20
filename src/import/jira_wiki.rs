//! Jira wiki markup to Markdown (SPEC section 17.7). Pure functions over `&str`, no I/O.
//!
//! Converted: `h1.` to `h6.` headings, `*bold*`, `_italic_`, `-strike-`, `{{monospace}}`,
//! `{code}` and `{code:lang}` blocks, `{noformat}`, `{quote}` and `bq.`, `*` and `#` lists (nested
//! by repeated characters), `[text|url]` links and `||header||` / `|cell|` tables. Anything else
//! (colours, panels, `[[PROJ-1]]`, `[~user]`, underline, ...) stays as written.

/// Converts Jira wiki text to Markdown. Line endings become `\n`; the result has no leading or
/// trailing blank lines.
pub fn to_markdown(src: &str) -> String {
    let src = src.replace("\r\n", "\n").replace('\r', "\n");
    let mut blocks: Vec<String> = Vec::new();
    for seg in split_code(&src) {
        let text = match seg {
            Segment::Text(t) => convert_text(t),
            Segment::Code { lang, body } => fence(&lang, body),
        };
        let text = text.trim_matches('\n');
        if !text.trim().is_empty() {
            blocks.push(text.to_string());
        }
    }
    blocks.join("\n\n")
}

enum Segment<'a> {
    Text(&'a str),
    Code { lang: String, body: &'a str },
}

/// The earliest `{code}`, `{code:...}`, `{noformat}` or `{noformat:...}` in `s`: where it starts,
/// its name, and the index just after the `}` that ends the tag.
fn next_open(s: &str) -> Option<(usize, &'static str, usize)> {
    let mut best: Option<(usize, &'static str, usize)> = None;
    for name in ["code", "noformat"] {
        let needle = format!("{{{name}");
        let mut from = 0;
        while let Some(rel) = s[from..].find(&needle) {
            let start = from + rel;
            let after = start + needle.len();
            match s[after..].chars().next() {
                Some('}') | Some(':') => {
                    if let Some(close) = s[after..].find('}') {
                        let end = after + close + 1;
                        if best.is_none_or(|(b, _, _)| start < b) {
                            best = Some((start, name, end));
                        }
                        break;
                    }
                    break;
                }
                _ => from = after,
            }
        }
    }
    best
}

fn split_code(src: &str) -> Vec<Segment<'_>> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < src.len() {
        let Some((rel_start, name, rel_end)) = next_open(&src[pos..]) else {
            break;
        };
        let (start, header_end) = (pos + rel_start, pos + rel_end);
        let closer = format!("{{{name}}}");
        let Some(rel) = src[header_end..].find(&closer) else {
            break;
        };
        let body_end = header_end + rel;
        if start > pos {
            out.push(Segment::Text(&src[pos..start]));
        }
        // `{code:java|title=x}` -> the text between the name and the closing brace.
        let params = &src[start + 1 + name.len()..header_end - 1];
        let lang = if name == "code" {
            code_lang(params)
        } else {
            String::new()
        };
        out.push(Segment::Code {
            lang,
            body: &src[header_end..body_end],
        });
        pos = body_end + closer.len();
    }
    if pos < src.len() {
        out.push(Segment::Text(&src[pos..]));
    }
    out
}

/// `:java` or `:java|title=x` gives `java`; `:title=x` and no parameter give nothing.
fn code_lang(params: &str) -> String {
    let first = params
        .strip_prefix(':')
        .unwrap_or("")
        .split('|')
        .next()
        .unwrap_or("")
        .trim();
    let ok = !first.is_empty()
        && first
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '#' | '-' | '_' | '.'));
    if ok {
        first.to_lowercase()
    } else {
        String::new()
    }
}

/// A fenced block long enough that the body cannot close it.
fn fence(lang: &str, body: &str) -> String {
    let body = body.strip_prefix('\n').unwrap_or(body).trim_end();
    let mut longest = 0;
    let mut run = 0;
    for c in body.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let ticks = "`".repeat((longest + 1).max(3));
    format!("{ticks}{lang}\n{body}\n{ticks}")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Para,
    List,
    Table,
    Heading,
    Quote,
}

/// Collects output lines and puts one blank line wherever the kind of block changes.
struct Emitter {
    out: Vec<String>,
    last: Option<Kind>,
}

impl Emitter {
    fn line(&mut self, kind: Kind, s: String) {
        if self.last.is_some_and(|p| p != kind) {
            self.out.push(String::new());
        }
        self.out.push(s);
        self.last = Some(kind);
    }

    fn blank(&mut self) {
        if self.last.is_some() {
            self.out.push(String::new());
            self.last = None;
        }
    }
}

fn convert_text(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut em = Emitter {
        out: Vec::new(),
        last: None,
    };
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim_end();
        let t = line.trim_start();
        if t.is_empty() {
            em.blank();
            i += 1;
            continue;
        }
        if let Some(rest) = t.strip_prefix("{quote}") {
            let mut inner: Vec<&str> = Vec::new();
            i += 1;
            if let Some(single) = rest.strip_suffix("{quote}") {
                inner.push(single);
            } else {
                if !rest.trim().is_empty() {
                    inner.push(rest);
                }
                while i < lines.len() {
                    let l = lines[i].trim_end();
                    i += 1;
                    if let Some(before) = l.strip_suffix("{quote}") {
                        if !before.trim().is_empty() {
                            inner.push(before);
                        }
                        break;
                    }
                    inner.push(l);
                }
            }
            let md = convert_text(&inner.join("\n"));
            for l in md.lines() {
                let l = if l.is_empty() {
                    ">".to_string()
                } else {
                    format!("> {l}")
                };
                em.line(Kind::Quote, l);
            }
            continue;
        }
        if let Some(rest) = t.strip_prefix("bq.")
            && (rest.is_empty() || rest.starts_with(' '))
        {
            em.line(Kind::Quote, format!("> {}", inline(rest.trim())));
            i += 1;
            continue;
        }
        if let Some((level, rest)) = heading(t) {
            em.line(
                Kind::Heading,
                format!("{} {}", "#".repeat(level), inline(rest)),
            );
            i += 1;
            continue;
        }
        if t.starts_with('|') {
            let start = i;
            while i < lines.len() && lines[i].trim().starts_with('|') {
                i += 1;
            }
            for l in table(&lines[start..i]) {
                em.line(Kind::Table, l);
            }
            continue;
        }
        if let Some((marks, rest)) = list_marker(t) {
            let indent: String = marks[..marks.len() - 1]
                .chars()
                .map(|c| if c == '*' { "  " } else { "   " })
                .collect();
            let bullet = if marks.ends_with('*') { "-" } else { "1." };
            em.line(Kind::List, format!("{indent}{bullet} {}", inline(rest)));
            i += 1;
            continue;
        }
        em.line(Kind::Para, inline(t));
        i += 1;
    }
    em.out.join("\n")
}

/// `h2. Title` gives `(2, "Title")`.
fn heading(t: &str) -> Option<(usize, &str)> {
    let b = t.as_bytes();
    if b.len() >= 3 && b[0] == b'h' && (b'1'..=b'6').contains(&b[1]) && b[2] == b'.' {
        let rest = &t[3..];
        if rest.is_empty() || rest.starts_with(' ') {
            return Some(((b[1] - b'0') as usize, rest.trim()));
        }
    }
    None
}

/// `**# text` gives `("**#", "text")`: one or more `*` or `#` and a space.
fn list_marker(t: &str) -> Option<(&str, &str)> {
    let n = t.chars().take_while(|c| matches!(c, '*' | '#')).count();
    if n == 0 {
        return None;
    }
    let rest = &t[n..];
    if rest.starts_with(' ') || rest.starts_with('\t') {
        Some((&t[..n], rest.trim()))
    } else {
        None
    }
}

/// Rows of a Jira table as a Markdown table. The first row is the header when it starts with
/// `||`; otherwise the header is empty.
fn table(rows: &[&str]) -> Vec<String> {
    let parsed: Vec<(bool, Vec<String>)> = rows
        .iter()
        .map(|r| {
            let header = r.trim().starts_with("||");
            (header, split_cells(r.trim(), header))
        })
        .collect();
    let cols = parsed
        .iter()
        .map(|(_, c)| c.len())
        .max()
        .unwrap_or(1)
        .max(1);
    let render = |cells: &[String]| {
        let mut parts: Vec<String> = cells.iter().map(|c| cell(c)).collect();
        parts.resize(cols, String::new());
        format!("| {} |", parts.join(" | "))
    };
    let mut out = Vec::new();
    let body_from = if parsed[0].0 {
        out.push(render(&parsed[0].1));
        1
    } else {
        out.push(render(&[]));
        0
    };
    out.push(format!("|{}", " --- |".repeat(cols)));
    for (_, cells) in &parsed[body_from..] {
        out.push(render(cells));
    }
    out
}

/// Inline conversion of one cell, with pipes escaped for Markdown.
fn cell(s: &str) -> String {
    let md = inline(s);
    let mut out = String::with_capacity(md.len());
    let mut prev = ' ';
    for c in md.chars() {
        if c == '|' && prev != '\\' {
            out.push('\\');
        }
        out.push(c);
        prev = c;
    }
    out
}

/// Splits `||a||b||` or `|a|b|` at delimiters outside `[...]` and `{{...}}`, so `[text|url]`
/// stays whole.
fn split_cells(row: &str, header: bool) -> Vec<String> {
    let c: Vec<char> = row.chars().collect();
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut i = if header && c.starts_with(&['|', '|']) {
        2
    } else {
        1
    };
    let (mut depth, mut mono) = (0usize, false);
    while i < c.len() {
        match c[i] {
            '[' if !mono => depth += 1,
            ']' if !mono => depth = depth.saturating_sub(1),
            '{' if c.get(i + 1) == Some(&'{') && !mono => {
                mono = true;
                cur.push_str("{{");
                i += 2;
                continue;
            }
            '}' if c.get(i + 1) == Some(&'}') && mono => {
                mono = false;
                cur.push_str("}}");
                i += 2;
                continue;
            }
            '|' if depth == 0 && !mono => {
                cells.push(cur.trim().to_string());
                cur.clear();
                i += if header && c.get(i + 1) == Some(&'|') {
                    2
                } else {
                    1
                };
                continue;
            }
            _ => {}
        }
        cur.push(c[i]);
        i += 1;
    }
    if !cur.trim().is_empty() {
        cells.push(cur.trim().to_string());
    }
    cells
}

fn find_seq(c: &[char], from: usize, needle: &[char]) -> Option<usize> {
    (from..c.len().saturating_sub(needle.len() - 1)).find(|&j| c[j..].starts_with(needle))
}

fn mono(code: &str) -> String {
    if code.contains('`') {
        format!("`` {code} ``")
    } else {
        format!("`{code}`")
    }
}

/// `*bold*`, `_italic_`, `-strike-`, `{{mono}}` and links inside one line of text.
fn inline(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < c.len() {
        if let Some((md, next)) = construct(&c, i) {
            out.push_str(&md);
            i = next;
        } else {
            out.push(c[i]);
            i += 1;
        }
    }
    out
}

/// The Markdown for the construct that starts at `c[i]` and the index just after it, if one does.
fn construct(c: &[char], i: usize) -> Option<(String, usize)> {
    let text = |from: usize, to: usize| c[from..to].iter().collect::<String>();
    match c[i] {
        '\\' if i + 1 < c.len() => Some((text(i, i + 2), i + 2)),
        '{' if c.get(i + 1) == Some(&'{') => {
            let end = find_seq(c, i + 2, &['}', '}'])?;
            (end > i + 2).then(|| (mono(&text(i + 2, end)), end + 2))
        }
        // `[[PROJ-1]]` is not Jira markup; it stays for the key rewriting.
        '[' if c.get(i + 1) == Some(&'[') => {
            let end = find_seq(c, i + 2, &[']', ']'])?;
            Some((text(i, end + 2), end + 2))
        }
        '[' => {
            let end = c[i + 1..].iter().position(|&x| x == ']')? + i + 1;
            Some((link(&text(i + 1, end))?, end + 1))
        }
        m @ ('*' | '_' | '-') => {
            let end = emphasis_end(c, i)?;
            let inner = inline(&text(i + 1, end));
            let md = match m {
                '*' => format!("**{inner}**"),
                '_' => format!("*{inner}*"),
                _ => format!("~~{inner}~~"),
            };
            Some((md, end + 1))
        }
        _ => None,
    }
}

/// The closing marker of an emphasis that opens at `c[i]`: the opener follows a space or
/// punctuation (a word character before it, as in `snake_case`, means no), the text does not
/// start or end with a space, and the closer is not followed by a word character.
fn emphasis_end(c: &[char], i: usize) -> Option<usize> {
    let m = c[i];
    let open_ok = match i.checked_sub(1).map(|p| c[p]) {
        None => true,
        Some(p) if m == '-' => p.is_whitespace() || p == '(',
        Some(p) => !p.is_alphanumeric() && p != m && p != '\\',
    };
    let next = *c.get(i + 1)?;
    if !open_ok || next.is_whitespace() || next == m {
        return None;
    }
    ((i + 2)..c.len()).find(|&j| {
        c[j] == m
            && !c[j - 1].is_whitespace()
            && c.get(j + 1).is_none_or(|n| !n.is_alphanumeric() && *n != m)
    })
}

/// `text|url` or `text|url|tooltip` gives `[text](url)`; a bare address gives `<address>`.
fn link(inner: &str) -> Option<String> {
    let mut parts = inner.splitn(3, '|');
    let text = parts.next().unwrap_or("").trim();
    match parts.next() {
        Some(url) => {
            let url = url.trim();
            if url.is_empty() || url.contains(char::is_whitespace) {
                return None;
            }
            let url = url.replace('(', "%28").replace(')', "%29");
            let text = if text.is_empty() { &url } else { text };
            Some(format!("[{}]({url})", inline(text)))
        }
        None => {
            let bare = ["http://", "https://", "ftp://", "mailto:"]
                .iter()
                .any(|p| text.starts_with(p));
            (bare && !text.contains(char::is_whitespace)).then(|| format!("<{text}>"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::to_markdown as md;

    #[test]
    fn headings_one_to_six() {
        assert_eq!(md("h1. Title"), "# Title");
        assert_eq!(md("h3. Third *bold*"), "### Third **bold**");
        assert_eq!(md("h6. Six"), "###### Six");
        // Not a heading: no space, level 7, mid-line.
        assert_eq!(md("h1.Title"), "h1.Title");
        assert_eq!(md("h7. no"), "h7. no");
        assert_eq!(md("see h1. here"), "see h1. here");
    }

    #[test]
    fn emphasis_and_monospace() {
        assert_eq!(md("a *bold* b"), "a **bold** b");
        assert_eq!(md("a _italic_ b"), "a *italic* b");
        assert_eq!(md("a -gone- b"), "a ~~gone~~ b");
        assert_eq!(md("run {{ls -la}} now"), "run `ls -la` now");
        assert_eq!(md("*_both_*"), "***both***");
        assert_eq!(md("(*bold*)."), "(**bold**).");
    }

    #[test]
    fn emphasis_needs_word_boundaries() {
        assert_eq!(md("snake_case_name stays"), "snake_case_name stays");
        assert_eq!(md("2026-12-20 and a-b-c"), "2026-12-20 and a-b-c");
        assert_eq!(md("2 * 3 * 4"), "2 * 3 * 4");
        assert_eq!(md("an *open star"), "an *open star");
        assert_eq!(md("--flag and - dash -"), "--flag and - dash -");
    }

    #[test]
    fn monospace_is_not_formatted_inside() {
        assert_eq!(md("{{a_b_c *x*}}"), "`a_b_c *x*`");
        assert_eq!(md("{{a`b}}"), "`` a`b ``");
    }

    #[test]
    fn code_blocks_with_and_without_language() {
        assert_eq!(
            md("before\n{code:java}\nint *x* = 1;\n{code}\nafter"),
            "before\n\n```java\nint *x* = 1;\n```\n\nafter"
        );
        assert_eq!(md("{code}\nplain\n{code}"), "```\nplain\n```");
        assert_eq!(
            md("{code:title=Foo.java|borderStyle=solid}\nx\n{code}"),
            "```\nx\n```"
        );
        assert_eq!(md("{code:title=a|language=xml}\nx\n{code}"), "```\nx\n```");
        assert_eq!(
            md("{code:SQL|title=q}\nselect 1\n{code}"),
            "```sql\nselect 1\n```"
        );
    }

    #[test]
    fn noformat_and_longer_fences() {
        assert_eq!(
            md("{noformat}\n_raw_ *text*\n{noformat}"),
            "```\n_raw_ *text*\n```"
        );
        assert_eq!(
            md("{code}\nuse ``` inside\n{code}"),
            "````\nuse ``` inside\n````"
        );
        // An unclosed block stays as text.
        assert_eq!(md("{code}\nnever closed"), "{code}\nnever closed");
    }

    #[test]
    fn quotes() {
        assert_eq!(md("bq. one line"), "> one line");
        assert_eq!(md("{quote}\nfirst\nsecond\n{quote}"), "> first\n> second");
        assert_eq!(md("{quote}inline *q*{quote}"), "> inline **q**");
        assert_eq!(md("x\n{quote}\nq\n{quote}\ny"), "x\n\n> q\n\ny");
        assert_eq!(md("{quote}\none\n\ntwo\n{quote}"), "> one\n>\n> two");
    }

    #[test]
    fn lists_nest_by_repeated_characters() {
        assert_eq!(md("* a\n* b\n** c\n* d"), "- a\n- b\n  - c\n- d");
        assert_eq!(md("# one\n# two\n## sub"), "1. one\n1. two\n   1. sub");
        assert_eq!(md("* a\n*# b\n*# c"), "- a\n  1. b\n  1. c");
        assert_eq!(md("# a\n#* b"), "1. a\n   - b");
        // A bold word at the start of a line is not a list item.
        assert_eq!(md("*bold* start"), "**bold** start");
        assert_eq!(md("para\n* item\nafter"), "para\n\n- item\n\nafter");
    }

    #[test]
    fn links() {
        assert_eq!(
            md("[docs|https://example.com/a]"),
            "[docs](https://example.com/a)"
        );
        assert_eq!(md("[https://example.com]"), "<https://example.com>");
        assert_eq!(
            md("[*bold* text|https://x.y/z(1)|tip]"),
            "[**bold** text](https://x.y/z%281%29)"
        );
        // Not links.
        assert_eq!(md("[just text]"), "[just text]");
        assert_eq!(md("[a|two words]"), "[a|two words]");
        assert_eq!(md("[~jdoe] asked"), "[~jdoe] asked");
    }

    #[test]
    fn wiki_style_ticket_links_are_left_for_key_rewriting() {
        assert_eq!(
            md("blocked by [[PROJ-12]] and PROJ-13"),
            "blocked by [[PROJ-12]] and PROJ-13"
        );
        assert_eq!(md("[[PROJ-12|label]]"), "[[PROJ-12|label]]");
    }

    #[test]
    fn tables() {
        assert_eq!(
            md("||Name||Count||\n|apples|3|\n|pears|[x|https://e.com]|"),
            "| Name | Count |\n| --- | --- |\n| apples | 3 |\n| pears | [x](https://e.com) |"
        );
        // No header row: an empty header is added.
        assert_eq!(md("|a|b|"), "|  |  |\n| --- | --- |\n| a | b |");
        // Short rows are padded; a pipe inside monospace is escaped.
        assert_eq!(
            md("||h1||h2||\n|{{a|b}}|"),
            "| h1 | h2 |\n| --- | --- |\n| `a\\|b` |  |"
        );
        assert_eq!(
            md("intro\n||h||\n|c|\noutro"),
            "intro\n\n| h |\n| --- |\n| c |\n\noutro"
        );
    }

    #[test]
    fn unknown_markup_and_plain_text_stay() {
        assert_eq!(
            md("{color:red}red{color} +under+ ^sup^ {panel}x{panel}"),
            "{color:red}red{color} +under+ ^sup^ {panel}x{panel}"
        );
        assert_eq!(md("plain text"), "plain text");
        assert_eq!(md(""), "");
        assert_eq!(md("\\*not bold\\*"), "\\*not bold\\*");
    }

    #[test]
    fn crlf_blank_lines_and_paragraphs() {
        assert_eq!(md("a\r\nb\r\n\r\n\r\nc"), "a\nb\n\nc");
        assert_eq!(md("\n\n h2. T \n\n"), "## T");
    }

    #[test]
    fn a_realistic_description() {
        let src = "h2. Steps\n# Open the *login* page\n# Press {{Enter}}\n\nExpected: see [the guide|https://wiki.example.com/g].\n\n{code:bash}\ncurl -s http://localhost\n{code}\n";
        let want = "## Steps\n\n1. Open the **login** page\n1. Press `Enter`\n\nExpected: see [the guide](https://wiki.example.com/g).\n\n```bash\ncurl -s http://localhost\n```";
        assert_eq!(md(src), want);
    }
}
