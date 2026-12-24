//! Taking a page out: the Markdown file a person downloads (SPEC, writing extras). Pure.

use crate::domain::pages::{PageView, page_path};
use crate::domain::templates::date_of;

/// A file for `Content-Disposition: attachment`.
pub struct Download {
    /// The title made safe for a file name, with `.md`.
    pub filename: String,
    pub body: String,
}

/// `YYYY-MM-DDTHH:MM:SSZ` for a unix time.
fn iso(at: i64) -> String {
    let secs = at.rem_euclid(86_400);
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        date_of(at),
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// Characters a file system or a header would trip on become `-`.
pub fn file_name(title: &str) -> String {
    let safe: String = title
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    let safe = safe.trim().trim_matches('.');
    format!("{}.md", if safe.is_empty() { "page" } else { safe })
}

/// The stored Markdown with a small front matter block in front: title, space, version, updated and url.
/// A page that already starts with its own front matter gets the missing keys added to that block.
pub fn markdown_download(view: &PageView, base_url: &str) -> Download {
    let p = &view.page;
    let url = format!(
        "{}{}",
        base_url.trim_end_matches('/'),
        page_path(&view.space_key, p.id, &p.slug)
    );
    let ours = [
        ("title", serde_json::to_string(&p.title).unwrap_or_default()),
        ("space", view.space_key.clone()),
        ("version", p.version.to_string()),
        ("updated", iso(p.updated_at)),
        ("url", url),
    ];
    let own = p
        .body
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---"));
    let body = match own {
        Some((block, after)) => {
            let have = |key: &str| block.lines().any(|l| l.starts_with(&format!("{key}:")));
            let added: String = ours
                .iter()
                .filter(|(k, _)| !have(k))
                .map(|(k, v)| format!("{k}: {v}\n"))
                .collect();
            format!("---\n{added}{block}\n---{after}")
        }
        None => {
            let head: String = ours.iter().map(|(k, v)| format!("{k}: {v}\n")).collect();
            format!("---\n{head}---\n\n{}", p.body)
        }
    };
    Download {
        filename: file_name(&p.title),
        body,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_drop_what_a_path_would_trip_on() {
        assert_eq!(file_name("Deploy guide"), "Deploy guide.md");
        assert_eq!(file_name("a/b: c?"), "a-b- c-.md");
        assert_eq!(file_name("  ..  "), "page.md");
        assert_eq!(file_name("Café"), "Café.md");
    }

    #[test]
    fn times_are_iso_utc() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(1_798_156_800 + 3_661), "2026-12-25T01:01:01Z");
    }
}
