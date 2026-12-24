//! Writes a `domain::export::SpaceExport` as a zip stream or a folder, reading attachment bytes
//! from the blob store. Sync std I/O: callers run it inside `spawn_blocking`.

pub mod zip;

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;

use crate::domain::export::{Content, SpaceExport};
use crate::store::blobs::FsBlobs;

/// Calls `f` for every file in the export, and returns the paths whose attachment is missing
/// from the blob store (left out; the rest still goes through).
fn each_file(
    export: &SpaceExport,
    blobs: &FsBlobs,
    mut f: impl FnMut(&str, &mut dyn Read) -> io::Result<()>,
) -> io::Result<Vec<String>> {
    let mut missing = Vec::new();
    for e in &export.entries {
        match &e.content {
            Content::Text(t) => f(&e.path, &mut t.as_bytes())?,
            Content::Blob(sha) => match blobs.open(sha)? {
                Some((mut file, _)) => f(&e.path, &mut file)?,
                None => missing.push(e.path.clone()),
            },
        }
    }
    Ok(missing)
}

/// Streams the archive into `out`. Returns the sink and the attachments that were missing.
pub fn write_zip<W: Write>(
    out: W,
    export: &SpaceExport,
    blobs: &FsBlobs,
    unix_secs: i64,
) -> io::Result<(W, Vec<String>)> {
    let mut z = zip::ZipWriter::new(out, unix_secs);
    let mut buf = vec![0u8; 64 * 1024];
    let missing = each_file(export, blobs, |path, r| {
        z.start(path)?;
        loop {
            let n = r.read(&mut buf)?;
            if n == 0 {
                break;
            }
            z.write(&buf[..n])?;
        }
        z.end()
    })?;
    Ok((z.finish()?, missing))
}

/// Writes the vault into `dir` (made if needed). Returns the missing attachments.
pub fn write_dir(dir: &Path, export: &SpaceExport, blobs: &FsBlobs) -> io::Result<Vec<String>> {
    each_file(export, blobs, |path, r| {
        let to = dir.join(path);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        io::copy(r, &mut File::create(to)?).map(|_| ())
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::domain::attachments::attach;
    use crate::domain::auth::{Client, create_user};
    use crate::domain::export::export_space;
    use crate::domain::pages::{create_page, delete_page};
    use crate::domain::spaces::create_space;
    use crate::domain::tickets::{NewTicket, create_ticket, set_settings};
    use crate::domain::users::Actor;
    use crate::import::obsidian::{ImportConfig, import_vault};
    use crate::store::block_on;
    use crate::store::sqlite::Db;

    fn web() -> Client {
        Client::web(None)
    }

    /// `(title, parent title, body)` of every live page of the space, by title.
    fn pages(db: &Db, key: &'static str) -> BTreeMap<String, (Option<String>, String)> {
        block_on(db.read(move |tx| {
            let id = tx
                .space_for(crate::domain::UserId(0), true, key)?
                .unwrap()
                .space
                .id;
            let tree = tx.tree(id)?;
            let mut out = BTreeMap::new();
            for n in &tree {
                let parent = n
                    .parent_id
                    .and_then(|p| tree.iter().find(|x| x.id == p))
                    .map(|p| p.title.clone());
                let body = tx.page(n.id)?.unwrap().body;
                out.insert(n.title.clone(), (parent, body));
            }
            Ok(out)
        }))
        .unwrap()
    }

    /// Drops our front matter block, the way a reader of the vault would.
    fn without_front_matter(body: &str) -> &str {
        body.strip_prefix("---\n")
            .and_then(|rest| rest.split_once("\n---\n\n"))
            .map_or(body, |(_, text)| text)
    }

    #[test]
    fn an_exported_space_imports_back_with_the_same_titles_tree_and_bodies() {
        let root = std::env::temp_dir().join(format!("trib-export-trip-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let blobs = FsBlobs::new(root.join("files"));
        let mut w = blobs.begin().unwrap();
        w.write(b"png bytes").unwrap();
        let (sha, size) = w.finish().unwrap();

        let db = Db::open_in_memory().unwrap();
        let (alice, tagged) = (sha.clone(), sha.clone());
        let plan = block_on(db.write(move |tx| {
            let id = create_user(tx, "alice", "Alice", "correct horse battery", true, 1)?;
            let a = tx.user(id)?.unwrap();
            create_space(tx, &a, "src", "Source", &web(), 1)?;
            create_space(tx, &a, "dst", "Target", &web(), 1)?;
            let home = create_page(
                tx,
                &a,
                "src",
                None,
                "Home",
                "Start at [[Guide]].\n\n## Part\n\ntext",
                "",
                &web(),
                2,
            )?
            .page
            .id;
            let body = format!("Guide text with [[Deep]] and ![pic](/files/{tagged}/pic.png)");
            let guide = create_page(tx, &a, "src", Some(home), "Guide", &body, "", &web(), 3)?
                .page
                .id;
            create_page(
                tx,
                &a,
                "src",
                Some(guide),
                "Deep",
                "Deep text",
                "",
                &web(),
                4,
            )?;
            create_page(
                tx,
                &a,
                "src",
                None,
                "Notes",
                "Back to [[Home]].",
                "",
                &web(),
                5,
            )?;
            let gone = create_page(tx, &a, "src", None, "Gone", "trashed", "", &web(), 6)?
                .page
                .id;
            delete_page(tx, &a, "src", gone, &web(), 7)?;
            attach(tx, &a, "src", guide, "pic.png", &tagged, size, &web(), 8)?;
            set_settings(tx, &a, "src", Some(true), None, &web(), 9)?;
            create_ticket(
                tx,
                &a,
                "src",
                NewTicket {
                    title: "Fix it".into(),
                    markdown: "See [[Home]].".into(),
                    ..Default::default()
                },
                &web(),
                10,
            )?;
            export_space(tx, Actor::User(&a), "src", &web(), 11)
        }))
        .unwrap();
        let _ = alice;

        let vault = root.join("vault");
        assert!(write_dir(&vault, &plan, &blobs).unwrap().is_empty());
        assert_eq!(
            fs::read(vault.join("attachments/pic.png")).unwrap(),
            b"png bytes"
        );
        assert!(vault.join("Home/Guide/Deep.md").is_file());
        assert!(!vault.join("Gone.md").exists());

        block_on(import_vault(
            &db,
            &blobs,
            ImportConfig {
                vault_dir: &vault,
                space_key: "dst",
                as_user: Some("alice"),
                max_upload_bytes: 25 * 1024 * 1024,
                now: 20,
            },
        ))
        .unwrap();

        let (src, dst) = (pages(&db, "src"), pages(&db, "dst"));
        // Every page comes back with its parent and its text. Tickets come back as pages under "tickets".
        for (title, (parent, body)) in &src {
            let (got_parent, got_body) = &dst[title];
            assert_eq!(got_parent, parent, "parent of {title}");
            assert_eq!(without_front_matter(got_body), body, "body of {title}");
        }
        assert!(!dst.contains_key("Gone"));
        let (parent, body) = &dst["SRC-1 Fix it"];
        assert_eq!(parent.as_deref(), Some("tickets"));
        assert!(
            body.contains("key: \"SRC-1\"") && body.trim_end().ends_with("See [[Home]]."),
            "{body}"
        );
        assert_eq!(
            dst.len(),
            src.len() + 2,
            "plus the tickets folder page and the ticket"
        );

        // The attachment came along and is the same bytes.
        let attached = block_on(db.read(|tx| {
            let id = tx
                .space_for(crate::domain::UserId(0), true, "dst")?
                .unwrap()
                .space
                .id;
            let guide = tx
                .tree(id)?
                .into_iter()
                .find(|n| n.title == "Guide")
                .unwrap();
            tx.attachments(guide.id, false)
        }))
        .unwrap();
        assert_eq!(attached.len(), 1);
        assert_eq!(attached[0].sha256, sha);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_missing_blob_is_reported_and_the_rest_still_written() {
        use crate::domain::export::{Content, Entry};
        let root = std::env::temp_dir().join(format!("trib-export-missing-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let export = SpaceExport {
            key: "x".into(),
            entries: vec![
                Entry {
                    path: "A.md".into(),
                    content: Content::Text("a".into()),
                },
                Entry {
                    path: "attachments/gone.bin".into(),
                    content: Content::Blob("c".repeat(64)),
                },
            ],
        };
        let blobs = FsBlobs::new(root.join("files"));
        let (zip, missing) = write_zip(Vec::new(), &export, &blobs, 0).unwrap();
        assert_eq!(missing, ["attachments/gone.bin"]);
        let files = zip::reader::read_back(&zip);
        assert_eq!(files, [("A.md".to_string(), b"a".to_vec())]);
        assert_eq!(
            write_dir(&root.join("v"), &export, &blobs).unwrap(),
            missing
        );
        let _ = fs::remove_dir_all(&root);
    }
}
