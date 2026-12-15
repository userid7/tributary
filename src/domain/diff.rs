//! Text diff for the save-conflict screen and (later) version history (SPEC section 9).
//! Pure: two strings in, plain data out. The API serialises it; the client renders it as text.

use std::time::Duration;

use serde::Serialize;
use similar::{ChangeTag, TextDiff};

/// SPEC section 9: past this the diff gets coarser instead of slower.
pub const TIMEOUT: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Op {
    Equal,
    Insert,
    Delete,
}

impl From<ChangeTag> for Op {
    fn from(t: ChangeTag) -> Self {
        match t {
            ChangeTag::Equal => Op::Equal,
            ChangeTag::Insert => Op::Insert,
            ChangeTag::Delete => Op::Delete,
        }
    }
}

/// A run of text in the inline view. Joining every `equal` and `delete` span gives the old
/// text; joining every `equal` and `insert` span gives the new text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Span {
    pub op: Op,
    pub text: String,
}

/// One line of the raw view, without its newline. `old_no` and `new_no` are 1-based line
/// numbers, absent on the side where the line does not exist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub op: Op,
    pub text: String,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diff {
    pub inline: Vec<Span>,
    pub lines: Vec<Line>,
}

/// Word-level spans (adjacent runs with the same op are merged) and a line diff.
pub fn diff(old: &str, new: &str) -> Diff {
    let mut cfg = TextDiff::configure();
    cfg.timeout(TIMEOUT);

    let mut inline: Vec<Span> = Vec::new();
    for c in cfg.diff_words(old, new).iter_all_changes() {
        let op = Op::from(c.tag());
        match inline.last_mut() {
            Some(last) if last.op == op => last.text.push_str(c.value()),
            _ => inline.push(Span {
                op,
                text: c.value().into(),
            }),
        }
    }

    let lines = cfg
        .diff_lines(old, new)
        .iter_all_changes()
        .map(|c| Line {
            op: c.tag().into(),
            text: c.value().trim_end_matches(['\n', '\r']).into(),
            old_no: c.old_index().map(|i| i as u32 + 1),
            new_no: c.new_index().map(|i| i as u32 + 1),
        })
        .collect();
    Diff { inline, lines }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rebuild(d: &Diff, keep: Op) -> String {
        d.inline
            .iter()
            .filter(|s| s.op == Op::Equal || s.op == keep)
            .map(|s| s.text.as_str())
            .collect()
    }

    #[test]
    fn inline_spans_rebuild_both_sides_and_merge_runs() {
        let (a, b) = ("the quick brown fox", "the slow brown dog");
        let d = diff(a, b);
        assert_eq!(rebuild(&d, Op::Delete), a);
        assert_eq!(rebuild(&d, Op::Insert), b);
        assert!(d.inline.windows(2).all(|w| w[0].op != w[1].op));
        assert!(
            d.inline
                .iter()
                .any(|s| s.op == Op::Insert && s.text == "slow")
        );
    }

    #[test]
    fn lines_carry_numbers_and_no_newlines() {
        let d = diff("a\nb\nc\n", "a\nB\nc\nd\n");
        let got: Vec<_> = d
            .lines
            .iter()
            .map(|l| (l.op, l.text.as_str(), l.old_no, l.new_no))
            .collect();
        assert_eq!(
            got,
            vec![
                (Op::Equal, "a", Some(1), Some(1)),
                (Op::Delete, "b", Some(2), None),
                (Op::Insert, "B", None, Some(2)),
                (Op::Equal, "c", Some(3), Some(3)),
                (Op::Insert, "d", None, Some(4)),
            ]
        );
    }

    #[test]
    fn empty_and_identical_inputs() {
        assert_eq!(
            diff("", ""),
            Diff {
                inline: vec![],
                lines: vec![]
            }
        );
        let d = diff("", "new\ntext");
        assert!(d.inline.iter().all(|s| s.op == Op::Insert));
        assert_eq!(d.lines.len(), 2);
        let d = diff("old", "");
        assert!(d.inline.iter().all(|s| s.op == Op::Delete));
        let same = diff("same\nthing", "same\nthing");
        assert!(same.inline.iter().all(|s| s.op == Op::Equal));
        assert!(same.lines.iter().all(|l| l.op == Op::Equal));
    }

    #[test]
    fn unicode_and_markup_stay_text() {
        let (a, b) = ("café 日本語 <b>x</b>", "café 日本 <script>x</script>");
        let d = diff(a, b);
        assert_eq!(rebuild(&d, Op::Delete), a);
        assert_eq!(rebuild(&d, Op::Insert), b);
        let json = serde_json::to_string(&d).unwrap();
        assert!(json.contains(r#""op":"insert""#));
    }

    #[test]
    fn huge_input_returns_within_budget_and_stays_consistent() {
        let a: String = (0..20000).map(|i| format!("w{i} ")).collect();
        let b: String = (0..20000).map(|i| format!("v{} ", i * 7 % 20000)).collect();
        let t = std::time::Instant::now();
        let d = diff(&a, &b);
        assert!(t.elapsed() < Duration::from_secs(2));
        assert_eq!(rebuild(&d, Op::Delete), a);
        assert_eq!(rebuild(&d, Op::Insert), b);
    }
}
