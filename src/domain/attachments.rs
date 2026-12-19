//! Attachments (SPEC sections 6, 7 and 8). Sync and I/O free: the file bytes are stored by the
//! API (`store::blobs`) and arrive here as a hash and a size; the caller passes `now`.

use serde_json::json;

use crate::domain::auth::Client;
use crate::domain::pages::visible_page;
use crate::domain::spaces::{self, Role};
use crate::domain::{Error, PageId, Result};
use crate::store::{Attachment, NewAttachment, NewAuditEvent, Page, Tx, User};

pub const FILENAME_MAX_CHARS: usize = 200;

/// True for exactly 64 lowercase hex digits. Checked before any hash reaches a path or a query.
pub fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Keeps the name the person chose, minus any folder part and control characters.
pub fn clean_filename(raw: &str) -> Result<String> {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let name: String = base.chars().filter(|c| !c.is_control()).collect();
    let name = name.trim();
    if name.is_empty() || name == "." || name == ".." {
        return Err(Error::Invalid("Give the file a name."));
    }
    if name.chars().count() > FILENAME_MAX_CHARS {
        return Err(Error::Invalid(
            "The file name can be at most 200 characters.",
        ));
    }
    Ok(name.to_string())
}

/// From the extension only; the bytes are never inspected. Unknown means `application/octet-stream`.
pub fn mime_for(filename: &str) -> &'static str {
    let ext = filename
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "txt" | "log" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "json" => "application/json",
        "zip" => "application/zip",
        "gz" | "tgz" => "application/gzip",
        "mp4" => "video/mp4",
        "mp3" => "audio/mpeg",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        _ => "application/octet-stream",
    }
}

/// Shown in the browser: images (not SVG, which can carry script) and PDF. Everything else downloads.
pub fn is_inline(mime: &str) -> bool {
    (mime.starts_with("image/") && mime != "image/svg+xml") || mime == "application/pdf"
}

/// Percent-encodes a filename for a URL path segment or query parameter.
pub fn encode_filename(filename: &str) -> String {
    let mut out = String::with_capacity(filename.len());
    for b in filename.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `/files/<sha256>/<filename>` with the name percent-encoded.
pub fn file_url(sha256: &str, filename: &str) -> String {
    format!("/files/{sha256}/{}", encode_filename(filename))
}

/// `/files/<sha256>/<filename>` with the name percent-encoded.
pub fn file_path(a: &Attachment) -> String {
    file_url(&a.sha256, &a.filename)
}

fn live_page(tx: &mut dyn Tx, actor: &User, key: &str, id: PageId, min: Role) -> Result<Page> {
    let view = spaces::require_role(tx, actor, key, min)?;
    tx.page(id)?
        .filter(|p| p.space_id == view.space.id)
        .ok_or(Error::NotFound)
}

/// Editors and above. Run before the body is read, so a viewer is refused without sending the file.
/// Returns the cleaned file name.
pub fn prepare_upload(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    page: PageId,
    filename: &str,
) -> Result<String> {
    live_page(tx, actor, key, page, Role::Editor)?;
    clean_filename(filename)
}

#[allow(clippy::too_many_arguments)]
fn audit(
    tx: &mut dyn Tx,
    actor: &User,
    client: &Client,
    now: i64,
    action: &str,
    page: &Page,
    id: i64,
    filename: &str,
    size: i64,
) -> Result<()> {
    tx.audit(&NewAuditEvent {
        at: now,
        actor_id: Some(actor.id),
        actor_via: Some(client.label()),
        actor_client: client.agent.clone(),
        space_id: Some(page.space_id),
        action: action.into(),
        target_type: Some("attachment".into()),
        target_id: Some(id),
        detail: json!({ "title": filename, "page_id": page.id.0, "size": size }).to_string(),
        ip: client.ip.clone(),
    })
}

/// Editors and above. Records a file already stored under `sha256` as an attachment of the page
/// and audits `attachment.uploaded`. The same bytes on another row share one blob.
#[allow(clippy::too_many_arguments)]
pub fn attach(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    page_id: PageId,
    filename: &str,
    sha256: &str,
    size: u64,
    client: &Client,
    now: i64,
) -> Result<Attachment> {
    let page = live_page(tx, actor, key, page_id, Role::Editor)?;
    let filename = clean_filename(filename)?;
    let size = i64::try_from(size).map_err(|_| Error::Invalid("The file is too large."))?;
    let id = tx.add_attachment(&NewAttachment {
        page_id,
        sha256: sha256.to_string(),
        mime: mime_for(&filename).to_string(),
        filename: filename.clone(),
        size,
        uploaded_by: actor.id,
        uploaded_via: client.via.clone(),
        created_at: now,
    })?;
    audit(
        tx,
        actor,
        client,
        now,
        "attachment.uploaded",
        &page,
        id,
        &filename,
        size,
    )?;
    tx.attachment(page_id, id)?.ok_or(Error::NotFound)
}

/// Viewers and above; the deleted ones (`trashed`) only for space admins, like page trash. Newest first.
pub fn list_attachments(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    page_id: PageId,
    trashed: bool,
) -> Result<Vec<Attachment>> {
    let min = if trashed { Role::Admin } else { Role::Viewer };
    live_page(tx, actor, key, page_id, min)?;
    tx.attachments(page_id, trashed)
}

/// Viewers and above, by page id alone (the MCP tool). Live attachments, newest first.
pub fn list_attachments_by_page(
    tx: &mut dyn Tx,
    actor: &User,
    page_id: PageId,
) -> Result<Vec<Attachment>> {
    visible_page(tx, actor, page_id)?;
    tx.attachments(page_id, false)
}

#[allow(clippy::too_many_arguments)]
fn set_deleted(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    page_id: PageId,
    id: i64,
    client: &Client,
    now: i64,
    delete: bool,
) -> Result<Attachment> {
    // Editors delete to trash; only space admins restore, like page trash (SPEC section 8).
    let min = if delete { Role::Editor } else { Role::Admin };
    let page = live_page(tx, actor, key, page_id, min)?;
    let a = tx.attachment(page_id, id)?.ok_or(Error::NotFound)?;
    if !tx.set_attachment_deleted(page_id, id, delete.then_some(now))? {
        return Err(Error::NotFound);
    }
    let action = if delete {
        "attachment.deleted"
    } else {
        "attachment.restored"
    };
    audit(
        tx,
        actor,
        client,
        now,
        action,
        &page,
        id,
        &a.filename,
        a.size,
    )?;
    tx.attachment(page_id, id)?.ok_or(Error::NotFound)
}

/// Editors and above. Moves a live attachment to the trash; the stored file stays (other rows
/// may share it). Audits `attachment.deleted`.
pub fn delete_attachment(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    page_id: PageId,
    id: i64,
    client: &Client,
    now: i64,
) -> Result<Attachment> {
    set_deleted(tx, actor, key, page_id, id, client, now, true)
}

/// Space admins. Brings an attachment back from the trash. Audits `attachment.restored`.
pub fn restore_attachment(
    tx: &mut dyn Tx,
    actor: &User,
    key: &str,
    page_id: PageId,
    id: i64,
    client: &Client,
    now: i64,
) -> Result<Attachment> {
    set_deleted(tx, actor, key, page_id, id, client, now, false)
}

/// The attachment `GET /files/<sha256>/...` may serve to this person, or `NotFound`: a malformed
/// hash, no such file, a deleted file or page or space, and no role are all the same answer.
pub fn visible_file(tx: &mut dyn Tx, actor: &User, sha256: &str) -> Result<Attachment> {
    if !is_sha256_hex(sha256) {
        return Err(Error::NotFound);
    }
    tx.visible_attachment(sha256, actor.id, actor.is_site_admin)?
        .ok_or(Error::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::auth::create_user;
    use crate::domain::pages::create_page;
    use crate::store::sqlite::Db;
    use crate::store::{NewSpace, block_on};

    const SHA: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    #[test]
    fn filenames_lose_folders_and_control_characters() {
        assert_eq!(clean_filename("..\\..\\etc/passwd").unwrap(), "passwd");
        assert_eq!(
            clean_filename("a/b/Q3 report.pdf").unwrap(),
            "Q3 report.pdf"
        );
        assert_eq!(clean_filename("na\u{0}me\n.txt").unwrap(), "name.txt");
        assert_eq!(clean_filename(" .gitignore ").unwrap(), ".gitignore");
        for bad in ["", "   ", ".", "..", "dir/", "\u{7}"] {
            assert!(clean_filename(bad).is_err(), "{bad:?}");
        }
        assert!(clean_filename(&"a".repeat(201)).is_err());
    }

    #[test]
    fn mime_comes_from_the_extension_and_only_safe_types_are_inline() {
        assert_eq!(mime_for("a.PNG"), "image/png");
        assert_eq!(mime_for("a.pdf"), "application/pdf");
        assert_eq!(mime_for("a.svg"), "image/svg+xml");
        assert_eq!(mime_for("noext"), "application/octet-stream");
        assert_eq!(mime_for("a.html"), "application/octet-stream");
        assert!(is_inline("image/png") && is_inline("application/pdf"));
        assert!(!is_inline("image/svg+xml") && !is_inline("application/zip"));
        assert!(!is_inline("text/html"));
    }

    #[test]
    fn urls_are_percent_encoded() {
        let mut a = sample();
        a.filename = "Q3 réport (1).pdf".into();
        assert_eq!(
            file_path(&a),
            format!("/files/{SHA}/Q3%20r%C3%A9port%20%281%29.pdf")
        );
    }

    fn sample() -> Attachment {
        Attachment {
            id: 1,
            page_id: PageId(1),
            sha256: SHA.into(),
            filename: "a.txt".into(),
            mime: "text/plain".into(),
            size: 5,
            uploaded_by: crate::domain::UserId(1),
            uploader_username: "u".into(),
            uploader_display_name: "U".into(),
            uploaded_via: None,
            created_at: 1,
            deleted_at: None,
        }
    }

    /// Space `eng` with a page; ed edits, vw views, nobody has no role. Returns the page id too.
    async fn world() -> (Db, User, User, User, User, PageId) {
        let db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            let mut users = Vec::new();
            for name in ["ed", "vw", "nobody", "ad"] {
                let id = create_user(tx, name, name, "correct horse battery", false, 1)?;
                users.push(tx.user(id)?.unwrap());
            }
            let eng = tx.create_space(&NewSpace {
                key: "eng".into(),
                name: "Eng".into(),
                created_at: 1,
            })?;
            tx.set_user_role(eng, users[0].id, Role::Editor)?;
            tx.set_user_role(eng, users[1].id, Role::Viewer)?;
            tx.set_user_role(eng, users[3].id, Role::Admin)?;
            let page = create_page(
                tx,
                &users[0],
                "eng",
                None,
                "Home",
                "hi",
                "",
                &Client::default(),
                2,
            )?
            .page
            .id;
            Ok((
                users.remove(0),
                users.remove(0),
                users.remove(0),
                users.remove(0),
                page,
            ))
        })
        .await
        .map(|(ed, vw, no, ad, page)| (db, ed, vw, no, ad, page))
        .unwrap()
    }

    #[test]
    fn upload_list_delete_restore_with_roles_and_audit() {
        block_on(async {
            let (db, ed, vw, nobody, ad, page) = world().await;
            let (e, v, n) = (ed.clone(), vw.clone(), nobody.clone());
            db.write(move |tx| {
                let key = Client::key(None, "agent-1".into());
                // viewer: 403, no role: 404
                assert!(matches!(
                    attach(tx, &v, "eng", page, "a.txt", SHA, 5, &Client::default(), 3),
                    Err(Error::RoleTooLow)
                ));
                assert!(matches!(
                    attach(tx, &n, "eng", page, "a.txt", SHA, 5, &Client::default(), 3),
                    Err(Error::NotFound)
                ));
                let a = attach(tx, &e, "eng", page, "../a b.txt", SHA, 5, &key, 3)?;
                assert_eq!(
                    (a.filename.as_str(), a.mime.as_str()),
                    ("a b.txt", "text/plain")
                );
                assert_eq!(a.uploaded_via.as_deref(), Some("agent-1"));
                assert_eq!(a.uploader_username, "ed");
                let b = attach(tx, &e, "eng", page, "b.txt", SHA, 5, &Client::default(), 4)?;

                // viewers list, newest first; the trash list is for space admins
                let ids = |l: Vec<Attachment>| l.iter().map(|x| x.id).collect::<Vec<_>>();
                assert_eq!(
                    ids(list_attachments(tx, &v, "eng", page, false)?),
                    [b.id, a.id]
                );
                assert!(matches!(
                    list_attachments(tx, &v, "eng", page, true),
                    Err(Error::RoleTooLow)
                ));
                assert!(matches!(
                    list_attachments(tx, &n, "eng", page, false),
                    Err(Error::NotFound)
                ));
                assert_eq!(ids(list_attachments_by_page(tx, &v, page)?), [b.id, a.id]);
                assert!(matches!(
                    list_attachments_by_page(tx, &n, page),
                    Err(Error::NotFound)
                ));

                // delete to trash, restore
                assert!(matches!(
                    delete_attachment(tx, &v, "eng", page, a.id, &Client::default(), 5),
                    Err(Error::RoleTooLow)
                ));
                delete_attachment(tx, &e, "eng", page, a.id, &Client::default(), 5)?;
                assert!(matches!(
                    delete_attachment(tx, &e, "eng", page, a.id, &Client::default(), 6),
                    Err(Error::NotFound)
                ));
                assert_eq!(ids(list_attachments(tx, &v, "eng", page, false)?), [b.id]);
                assert!(matches!(
                    list_attachments(tx, &e, "eng", page, true),
                    Err(Error::RoleTooLow)
                ));
                assert_eq!(ids(list_attachments(tx, &ad, "eng", page, true)?), [a.id]);
                assert!(visible_file(tx, &n, SHA).is_err());
                assert_eq!(visible_file(tx, &v, SHA)?.id, b.id);
                assert!(matches!(
                    restore_attachment(tx, &e, "eng", page, a.id, &Client::default(), 7),
                    Err(Error::RoleTooLow)
                ));
                restore_attachment(tx, &ad, "eng", page, a.id, &Client::default(), 7)?;
                assert_eq!(
                    ids(list_attachments(tx, &v, "eng", page, false)?),
                    [b.id, a.id]
                );

                // a row id of another page is not found
                assert!(matches!(
                    delete_attachment(tx, &e, "eng", PageId(999), a.id, &Client::default(), 8),
                    Err(Error::NotFound)
                ));

                let actions: Vec<_> = tx
                    .audit_events(20)?
                    .into_iter()
                    .filter(|x| x.event.action.starts_with("attachment."))
                    .map(|x| (x.event.action, x.event.space_id.is_some()))
                    .collect();
                assert_eq!(
                    actions,
                    [
                        ("attachment.restored".into(), true),
                        ("attachment.deleted".into(), true),
                        ("attachment.uploaded".into(), true),
                        ("attachment.uploaded".into(), true),
                    ]
                );
                Ok(())
            })
            .await
            .unwrap();
        });
    }

    #[test]
    fn files_need_a_role_a_live_page_and_a_real_hash() {
        block_on(async {
            let (db, ed, vw, nobody, _ad, page) = world().await;
            db.write(move |tx| {
                attach(tx, &ed, "eng", page, "a.txt", SHA, 5, &Client::default(), 3)?;
                assert!(visible_file(tx, &vw, SHA).is_ok());
                assert!(matches!(
                    visible_file(tx, &nobody, SHA),
                    Err(Error::NotFound)
                ));
                for bad in [
                    "",
                    "abc",
                    &SHA.to_uppercase(),
                    "../../etc/passwd",
                    &"0".repeat(64),
                ] {
                    assert!(
                        matches!(visible_file(tx, &vw, bad), Err(Error::NotFound)),
                        "{bad}"
                    );
                }
                // trashing the page hides the file; restoring the page brings it back
                crate::domain::pages::delete_page(tx, &ed, "eng", page, &Client::default(), 4)?;
                assert!(matches!(visible_file(tx, &vw, SHA), Err(Error::NotFound)));
                assert!(matches!(
                    list_attachments_by_page(tx, &vw, page),
                    Err(Error::NotFound)
                ));
                Ok(())
            })
            .await
            .unwrap();
        });
    }
}
