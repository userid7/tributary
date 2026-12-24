mod api;
mod assets;
mod cli;
mod domain;
mod export;
mod import;
mod mcp;
mod store;

fn main() {
    std::process::exit(cli::run());
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    fn collect_files(dir: &Path, ext: &str, out: &mut Vec<std::path::PathBuf>) {
        for entry in
            std::fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                collect_files(&path, ext, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some(ext) {
                out.push(path);
            }
        }
    }

    fn has_inline_script(html: &str) -> bool {
        let lower = html.to_ascii_lowercase();
        let mut rest = lower.as_str();
        while let Some(pos) = rest.find("<script") {
            let after = &rest[pos + "<script".len()..];
            let is_tag = after
                .as_bytes()
                .first()
                .is_some_and(|b| b.is_ascii_whitespace() || *b == b'>');
            if !is_tag {
                rest = after;
                continue;
            }
            let Some(end) = after.find('>') else {
                return true;
            };
            let attrs = &after[..end];
            let has_src = attrs
                .split_ascii_whitespace()
                .any(|tok| tok == "src" || tok.starts_with("src="));
            if !has_src {
                return true;
            }
            rest = &after[end + 1..];
        }
        false
    }

    fn has_inline_style_attr(src: &str) -> bool {
        let bytes = src.as_bytes();
        let mut i = 0;
        while i + 5 < bytes.len() {
            let preceded_by_ws = i == 0 || bytes[i - 1].is_ascii_whitespace();
            if preceded_by_ws && bytes[i..].starts_with(b"style") {
                let after = &bytes[i + 5..];
                if after.starts_with(b"=\"")
                    || after.starts_with(b"='")
                    || after.starts_with(b"={")
                    || after.starts_with(b":")
                {
                    return true;
                }
            }
            i += 1;
        }
        false
    }

    #[test]
    fn domain_imports_no_io_crates() {
        let domain_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/domain");
        let mut files = Vec::new();
        collect_files(&domain_dir, "rs", &mut files);
        assert!(!files.is_empty(), "expected files under src/domain");

        let forbidden = ["rusqlite", "axum", "rmcp", "tokio", "zstd"];
        for file in files {
            let content = std::fs::read_to_string(&file).expect("read domain file");
            for crate_name in forbidden {
                assert!(
                    !content.contains(crate_name),
                    "{} must not reference `{crate_name}`",
                    file.display()
                );
            }
        }
    }

    #[test]
    fn frontend_has_no_inline_scripts_or_inline_styles_under_csp() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let index_path = root.join("web/dist/index.html");
        let index_html = std::fs::read_to_string(&index_path).expect("read web/dist/index.html");
        assert!(
            !has_inline_script(&index_html),
            "{} must not contain an inline <script> without src",
            index_path.display()
        );
        assert!(
            !index_html.to_ascii_lowercase().contains("<style")
                && !has_inline_style_attr(&index_html),
            "{} must not contain inline styles",
            index_path.display()
        );

        let web_src = root.join("web/src");
        let mut svelte_files = Vec::new();
        collect_files(&web_src, "svelte", &mut svelte_files);
        assert!(
            !svelte_files.is_empty(),
            "expected .svelte files under web/src"
        );

        for file in svelte_files {
            let content = std::fs::read_to_string(&file).expect("read svelte file");
            assert!(
                !has_inline_style_attr(&content),
                "{} must not contain an inline style attribute or style directive",
                file.display()
            );
        }

        // Guard self-checks so the detectors cannot silently turn into no-ops.
        assert!(has_inline_script("<script>alert(1)</script>"));
        assert!(!has_inline_script(
            r#"<script type="module" crossorigin src="/assets/app.js"></script>"#
        ));
        assert!(has_inline_style_attr(r#"<div style="color: red">"#));
        assert!(has_inline_style_attr(r#"<div style={styles}>"#));
        assert!(has_inline_style_attr(r#"<div style:color={c}>"#));
        assert!(!has_inline_style_attr("<style>.x { color: red; }</style>"));
    }
}
