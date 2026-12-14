mod api;
mod assets;
mod cli;
mod domain;
mod store;

fn main() {
    std::process::exit(cli::run());
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    fn collect_rs_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("read src/domain") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                collect_rs_files(&path, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }

    #[test]
    fn domain_imports_no_io_crates() {
        let domain_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/domain");
        let mut files = Vec::new();
        collect_rs_files(&domain_dir, &mut files);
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
}
