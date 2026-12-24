//! The plain text of a page as a reader sees it: the text that comment quotes are matched in.

use comrak::nodes::{Node, NodeValue};

use super::parse;

/// Rendered text with Markdown marks gone, blocks separated by a space and every run of
/// whitespace collapsed to one space. Front matter and raw HTML are left out.
pub fn plain_text(md: &str) -> String {
    parse(md, |root| {
        let mut out = String::new();
        walk(root, &mut out);
        collapse(&out)
    })
}

/// Whitespace runs to one space, ends trimmed (what the page view does to a selection).
pub fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn walk(node: Node<'_>, out: &mut String) {
    let value = &node.data().value;
    match value {
        NodeValue::Text(t) => out.push_str(t),
        NodeValue::Code(c) => out.push_str(&c.literal),
        NodeValue::CodeBlock(c) => {
            out.push(' ');
            out.push_str(&c.literal);
            out.push(' ');
        }
        NodeValue::SoftBreak | NodeValue::LineBreak => out.push(' '),
        NodeValue::FrontMatter(_) | NodeValue::HtmlBlock(_) | NodeValue::HtmlInline(_) => {}
        v => {
            let block = v.block();
            if block {
                out.push(' ');
            }
            for child in node.children() {
                walk(child, out);
            }
            if block {
                out.push(' ');
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_go_and_blocks_stay_apart() {
        let md = "---\ntitle: x\n---\n\n# Head\n\nSome **bold** and `code` text,\nsecond line.\n\n- item one\n- [ ] task two\n\n```\nlet a = 1;\n```\n";
        assert_eq!(
            plain_text(md),
            "Head Some bold and code text, second line. item one task two let a = 1;"
        );
        assert_eq!(plain_text("wor**ld**"), "world");
    }
}
