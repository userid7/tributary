//! Find Markdown sections by heading anchor and compute their byte ranges.

use comrak::nodes::{Node, NodeValue};
use comrak::{Anchorizer, Arena, parse_document};

use super::{Heading, options};

/// Byte ranges of one heading section in a Markdown document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub level: u8,
    pub text: String,
    pub anchor: String,
    /// Byte offset where the heading line starts.
    pub heading_start: usize,
    /// First byte after the heading line (or after both lines of a setext heading).
    pub body_start: usize,
    /// Start of the next heading of the same or higher level (`level <= self.level`), or `md.len()`.
    pub end: usize,
}

/// Every section in document order, matching `headings(md)` anchors.
pub fn sections(md: &str) -> Vec<Section> {
    let arena = Arena::new();
    let root = parse_document(&arena, md, &options());
    collect_sections(md, root)
}

/// Finds a section by its heading anchor (same id as `headings(md)` and rendered HTML).
pub fn find_section(md: &str, anchor: &str) -> Option<Section> {
    sections(md).into_iter().find(|s| s.anchor == anchor)
}

pub(super) fn collect_headings_from_root(root: Node<'_>) -> Vec<Heading> {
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

fn collect_sections(md: &str, root: Node<'_>) -> Vec<Section> {
    let line_starts = compute_line_starts(md);
    let mut anchorizer = Anchorizer::new();
    let mut raw = Vec::new();

    for n in root.descendants() {
        if let NodeValue::Heading(h) = &n.data().value {
            let text = n.collect_text().trim().to_string();
            let anchor = anchorizer.anchorize(&text);
            // A heading inside a callout, quote or list is not a page section: splicing it would cut its container.
            if !n
                .parent()
                .is_some_and(|p| matches!(p.data().value, NodeValue::Document))
            {
                continue;
            }
            let sp = n.data().sourcepos;
            let heading_start = line_start(&line_starts, md.len(), sp.start.line);
            let body_start = line_after(&line_starts, md.len(), sp.end.line);
            raw.push((h.level, text, anchor, heading_start, body_start));
        }
    }

    let mut out = Vec::with_capacity(raw.len());
    for (i, (level, text, anchor, heading_start, body_start)) in raw.iter().enumerate() {
        let end = raw[i + 1..]
            .iter()
            .find(|(next_level, ..)| *next_level <= *level)
            .map(|(_, _, _, next_start, _)| *next_start)
            .unwrap_or(md.len());
        out.push(Section {
            level: *level,
            text: text.clone(),
            anchor: anchor.clone(),
            heading_start: *heading_start,
            body_start: *body_start,
            end,
        });
    }
    out
}

fn compute_line_starts(md: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    for (i, b) in md.bytes().enumerate() {
        if b == b'\n' {
            starts.push(i + 1);
        }
    }
    starts
}

fn line_start(starts: &[usize], len: usize, line_1based: usize) -> usize {
    if line_1based == 0 {
        return 0;
    }
    starts.get(line_1based - 1).copied().unwrap_or(len)
}

fn line_after(starts: &[usize], len: usize, line_1based: usize) -> usize {
    starts.get(line_1based).copied().unwrap_or(len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::markdown::headings;

    #[test]
    fn atx_levels_nesting_and_last_section_runs_to_end() {
        let md = "\
Intro text.

# Top

Top body.

## Sub A

Sub A body.

### Nested

Nested body.

## Sub B

Sub B body.

# Next Top

Last line";

        let all = sections(md);
        let anchors: Vec<_> = all.iter().map(|s| s.anchor.as_str()).collect();
        assert_eq!(anchors, vec!["top", "sub-a", "nested", "sub-b", "next-top"]);

        let top = find_section(md, "top").unwrap();
        assert_eq!(top.level, 1);
        assert_eq!(top.text, "Top");
        assert_eq!(
            &md[top.heading_start..top.end],
            "# Top\n\nTop body.\n\n## Sub A\n\nSub A body.\n\n### Nested\n\nNested body.\n\n## Sub B\n\nSub B body.\n\n"
        );
        assert_eq!(
            &md[top.body_start..top.end],
            "\nTop body.\n\n## Sub A\n\nSub A body.\n\n### Nested\n\nNested body.\n\n## Sub B\n\nSub B body.\n\n"
        );

        // h3 inside h2 belongs to h2's section; the next h2 ends it.
        let sub_a = find_section(md, "sub-a").unwrap();
        assert_eq!(sub_a.level, 2);
        assert_eq!(
            &md[sub_a.heading_start..sub_a.end],
            "## Sub A\n\nSub A body.\n\n### Nested\n\nNested body.\n\n"
        );

        // h1 ends an h2 section.
        let sub_b = find_section(md, "sub-b").unwrap();
        assert_eq!(
            &md[sub_b.heading_start..sub_b.end],
            "## Sub B\n\nSub B body.\n\n"
        );

        // Last section runs to the end of text (even without trailing newline).
        let next_top = find_section(md, "next-top").unwrap();
        assert_eq!(next_top.end, md.len());
        assert_eq!(
            &md[next_top.heading_start..next_top.end],
            "# Next Top\n\nLast line"
        );
        assert_eq!(&md[next_top.body_start..next_top.end], "\nLast line");
    }

    #[test]
    fn setext_headings_skip_both_heading_lines() {
        let md = "\
Main Title
==========

Intro body.

Subsection
----------

Sub body.

## ATX Sibling

Sibling body.
";
        let main = find_section(md, "main-title").unwrap();
        assert_eq!(main.level, 1);
        assert_eq!(main.text, "Main Title");
        assert_eq!(
            &md[main.heading_start..main.body_start],
            "Main Title\n==========\n"
        );
        assert_eq!(main.end, md.len());

        let sub = find_section(md, "subsection").unwrap();
        assert_eq!(sub.level, 2);
        assert_eq!(
            &md[sub.heading_start..sub.body_start],
            "Subsection\n----------\n"
        );
        assert_eq!(&md[sub.body_start..sub.end], "\nSub body.\n\n");

        let atx = find_section(md, "atx-sibling").unwrap();
        assert_eq!(
            &md[atx.heading_start..atx.end],
            "## ATX Sibling\n\nSibling body.\n"
        );
    }

    #[test]
    fn duplicate_titles_get_suffixed_anchors_matching_headings() {
        let md = "# Intro\n\nFirst.\n\n## Setup\n\nOne.\n\n## Setup\n\nTwo.\n";
        let all = sections(md);
        assert_eq!(
            all.iter().map(|s| s.anchor.as_str()).collect::<Vec<_>>(),
            vec!["intro", "setup", "setup-1"]
        );
        assert_eq!(
            headings(md)
                .into_iter()
                .map(|h| h.anchor)
                .collect::<Vec<_>>(),
            vec!["intro", "setup", "setup-1"]
        );
        let s1 = find_section(md, "setup").unwrap();
        let s2 = find_section(md, "setup-1").unwrap();
        assert_eq!(&md[s1.heading_start..s1.end], "## Setup\n\nOne.\n\n");
        assert_eq!(&md[s2.heading_start..s2.end], "## Setup\n\nTwo.\n");
    }

    #[test]
    fn headings_inside_callouts_and_lists_are_not_sections_but_keep_anchor_order() {
        let md = "# Setup\n\n> [!NOTE]\n> ## Setup\n> inside\n\n- ## Item\n\n## Setup\n\nbody\n";
        let all = sections(md);
        assert_eq!(
            all.iter().map(|s| s.anchor.as_str()).collect::<Vec<_>>(),
            vec!["setup", "setup-2"]
        );
        let top = find_section(md, "setup").unwrap();
        assert_eq!(
            &md[top.heading_start..top.end],
            "# Setup\n\n> [!NOTE]\n> ## Setup\n> inside\n\n- ## Item\n\n## Setup\n\nbody\n"
        );
    }

    #[test]
    fn headings_in_code_fences_and_front_matter_are_not_sections() {
        let md = "\
---
title: Demo
# x
---

# Real One

```markdown
# not a heading
```

~~~
## also not a heading
~~~

## Real Two

Done.

# Real Three

End.
";
        let all = sections(md);
        assert_eq!(
            all.iter().map(|s| s.anchor.as_str()).collect::<Vec<_>>(),
            vec!["real-one", "real-two", "real-three"]
        );
        let one = find_section(md, "real-one").unwrap();
        assert_eq!(&md[one.heading_start..one.body_start], "# Real One\n");
        assert_eq!(
            &md[one.body_start..one.end],
            "\n```markdown\n# not a heading\n```\n\n~~~\n## also not a heading\n~~~\n\n## Real Two\n\nDone.\n\n"
        );
        let two = find_section(md, "real-two").unwrap();
        assert_eq!(&md[two.heading_start..two.end], "## Real Two\n\nDone.\n\n");
        let three = find_section(md, "real-three").unwrap();
        assert_eq!(
            &md[three.heading_start..three.end],
            "# Real Three\n\nEnd.\n"
        );
        assert!(find_section(md, "x").is_none());
        assert!(find_section(md, "not-a-heading").is_none());
    }

    #[test]
    fn unicode_heading_text_maps_bytes_accurately() {
        let md = "Préambule café 🚀\n\n# Café & Résumé\n\nBody with émoji 🎉.\n\n# Next\n\nEnd.\n";
        let all = sections(md);
        assert_eq!(all.len(), 2);
        let cafe = &all[0];
        assert_eq!(cafe.text, "Café & Résumé");
        assert_eq!(
            &md[cafe.heading_start..cafe.body_start],
            "# Café & Résumé\n"
        );
        assert_eq!(&md[cafe.body_start..cafe.end], "\nBody with émoji 🎉.\n\n");
        assert_eq!(cafe.anchor, headings(md)[0].anchor);
    }
}
