//! Obsidian vault importer (SPEC section 7 and 13).
//! Walks a local vault, builds a tree and link-rewriting plan in memory, stores attachments in
//! `FsBlobs`, and writes pages and attachment rows only through `domain` functions.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::domain::attachments::{self, clean_filename, file_url, mime_for};
use crate::domain::auth::Client;
use crate::domain::pages::{self, TITLE_MAX_CHARS};
use crate::domain::spaces::{self, Role};
use crate::domain::{Error, PageId, markdown};
use crate::store::blobs::FsBlobs;
use crate::store::sqlite::Db;
use crate::store::{TreeNode, Tx, User, UserQuery, UserStatusFilter, UserSummary};

const IMPORT_VIA: &str = "Obsidian import";
const IMPORT_SUMMARY: &str = "Imported from Obsidian";
const IO_CHUNK: usize = 64 * 1024;

/// One non-Markdown file found in the vault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultFile {
    pub rel_path: String,
    pub folder_rel: String,
    pub filename: String,
    pub abs_path: PathBuf,
    pub size: u64,
    pub is_canvas: bool,
    pub is_image: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagePlanState {
    Create,
    AlreadyImported { existing_id: PageId },
}

/// One planned page (either a folder page or a note) in pre-order tree sequence.
#[derive(Debug, Clone)]
pub struct PlannedPage {
    pub plan_id: usize,
    pub parent_plan_id: Option<usize>,
    pub desired_title: String,
    pub final_title: String,
    #[allow(dead_code)]
    pub rel_path: String,
    pub source_folder: String,
    pub raw_body: String,
    #[allow(dead_code)]
    pub is_folder: bool,
    pub has_dropped_html: bool,
    pub state: PagePlanState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenamedPage {
    pub old: String,
    pub new: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NoteTarget {
    plan_id: usize,
    rel_path_no_ext: String,
    basename: String,
    depth: usize,
}

/// In-memory plan of the vault's pages, files, and link lookup indexes.
#[derive(Debug, Clone)]
pub struct VaultPlan {
    pub pages: Vec<PlannedPage>,
    pub files: Vec<VaultFile>,
    pub top_imported_plan_id: Option<usize>,
    pub folder_plan_ids: HashMap<String, usize>,
    note_targets: Vec<NoteTarget>,
}

/// Stored blob metadata used when rewriting links before the DB transaction runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFile {
    pub sha256: String,
    pub size: u64,
    pub filename: String,
    pub url: String,
    pub is_image: bool,
}

/// Result of rewriting one note's Markdown body.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RewriteOutcome {
    pub body: String,
    pub referenced_files: Vec<usize>,
    pub unresolved_links: Vec<String>,
    pub note_embeds: Vec<(String, String)>,
}

/// Walks `vault_dir`, skipping `.obsidian/`, `.trash/`, dot folders, and symlinks.
pub fn scan_vault(vault_dir: &Path) -> Result<VaultPlan, String> {
    if !vault_dir.exists() {
        return Err(format!(
            "Vault directory does not exist: {}",
            vault_dir.display()
        ));
    }
    if !vault_dir.is_dir() {
        return Err(format!(
            "Vault path is not a directory: {}",
            vault_dir.display()
        ));
    }

    let mut plan = VaultPlan {
        pages: Vec::new(),
        files: Vec::new(),
        top_imported_plan_id: None,
        folder_plan_ids: HashMap::new(),
        note_targets: Vec::new(),
    };
    scan_dir(vault_dir, "", None, &mut plan)?;
    plan.files.sort_by(|a, b| {
        (a.rel_path.to_lowercase(), &a.rel_path).cmp(&(b.rel_path.to_lowercase(), &b.rel_path))
    });
    Ok(plan)
}

enum DirChild {
    Folder {
        name: String,
        abs_path: PathBuf,
        rel_path: String,
    },
    Note {
        title: String,
        abs_path: PathBuf,
        rel_path: String,
    },
}

impl DirChild {
    fn sort_key(&self) -> (String, u8, &str) {
        match self {
            DirChild::Folder { name, .. } => (name.to_lowercase(), 0, name.as_str()),
            DirChild::Note { title, .. } => (title.to_lowercase(), 1, title.as_str()),
        }
    }
}

fn subtree_has_notes(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        match e.file_type() {
            Ok(ft) if ft.is_dir() && !ft.is_symlink() && !name.starts_with('.') => {
                subtree_has_notes(&e.path())
            }
            Ok(ft) if ft.is_file() => strip_md_ext(&name).is_some(),
            _ => false,
        }
    })
}

fn scan_dir(
    abs_dir: &Path,
    rel_dir: &str,
    parent_plan_id: Option<usize>,
    plan: &mut VaultPlan,
) -> Result<(), String> {
    let entries = fs::read_dir(abs_dir)
        .map_err(|e| format!("Cannot read directory {}: {e}", abs_dir.display()))?;

    let mut folders = Vec::new();
    let mut notes = Vec::new();

    for entry in entries {
        let entry =
            entry.map_err(|e| format!("Cannot read entry in {}: {e}", abs_dir.display()))?;
        let ft = entry
            .file_type()
            .map_err(|e| format!("Cannot inspect {}: {e}", entry.path().display()))?;
        if ft.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if ft.is_dir() {
            if name.starts_with('.') {
                continue;
            }
            let rel_path = join_rel(rel_dir, &name);
            folders.push(DirChild::Folder {
                name,
                abs_path: entry.path(),
                rel_path,
            });
        } else if ft.is_file() {
            let rel_path = join_rel(rel_dir, &name);
            if let Some(stem) = strip_md_ext(&name) {
                notes.push((stem.to_string(), entry.path(), rel_path));
            } else {
                let meta = entry
                    .metadata()
                    .map_err(|e| format!("Cannot stat {}: {e}", entry.path().display()))?;
                let is_canvas = name.to_ascii_lowercase().ends_with(".canvas");
                let is_image = mime_for(&name).starts_with("image/");
                plan.files.push(VaultFile {
                    rel_path,
                    folder_rel: rel_dir.to_string(),
                    filename: name,
                    abs_path: entry.path(),
                    size: meta.len(),
                    is_canvas,
                    is_image,
                });
            }
        }
    }

    // Check folder-note convention: Folder/Folder.md becomes this folder page's body.
    let mut folder_note_body = String::new();
    let mut folder_note_rel: Option<String> = None;
    let folder_name = rel_dir.rsplit('/').next().unwrap_or("");
    if !rel_dir.is_empty()
        && let Some(pos) = notes.iter().position(|(stem, _, _)| stem == folder_name)
    {
        let (_, abs_path, rel_path) = notes.remove(pos);
        folder_note_body = read_note_utf8(&abs_path)?;
        folder_note_rel = Some(rel_path);
    }

    // If rel_dir is non-empty, register this folder as a PlannedPage before its children.
    // A folder with no notes anywhere below it (an attachments folder) gets no page of its own.
    let has_notes = folder_note_rel.is_some()
        || !notes.is_empty()
        || folders.iter().any(|f| match f {
            DirChild::Folder { abs_path, .. } => subtree_has_notes(abs_path),
            DirChild::Note { .. } => false,
        });
    let current_parent_id = if rel_dir.is_empty() || !has_notes {
        parent_plan_id
    } else {
        let plan_id = plan.pages.len();
        let desired_title = clamp_title(folder_name);
        let has_dropped_html = markdown::has_raw_html(&folder_note_body);
        if parent_plan_id.is_none() && plan.top_imported_plan_id.is_none() {
            plan.top_imported_plan_id = Some(plan_id);
        }
        plan.folder_plan_ids.insert(rel_dir.to_string(), plan_id);
        if folder_note_rel.is_some() {
            // Allow resolving both [[Folder]] and [[Folder/Folder]] to the folder page.
            plan.note_targets.push(NoteTarget {
                plan_id,
                rel_path_no_ext: rel_dir.to_string(),
                basename: folder_name.to_string(),
                depth: path_depth(rel_dir),
            });
            let nested = format!("{rel_dir}/{folder_name}");
            plan.note_targets.push(NoteTarget {
                plan_id,
                rel_path_no_ext: nested.clone(),
                basename: folder_name.to_string(),
                depth: path_depth(&nested),
            });
        }
        plan.pages.push(PlannedPage {
            plan_id,
            parent_plan_id,
            desired_title: desired_title.clone(),
            final_title: desired_title,
            rel_path: folder_note_rel.unwrap_or_else(|| rel_dir.to_string()),
            source_folder: rel_dir.to_string(),
            raw_body: folder_note_body,
            is_folder: true,
            has_dropped_html,
            state: PagePlanState::Create,
        });
        Some(plan_id)
    };

    let mut children: Vec<DirChild> = folders;
    for (title, abs_path, rel_path) in notes {
        children.push(DirChild::Note {
            title,
            abs_path,
            rel_path,
        });
    }
    children.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));

    for child in children {
        match child {
            DirChild::Folder {
                abs_path, rel_path, ..
            } => {
                scan_dir(&abs_path, &rel_path, current_parent_id, plan)?;
            }
            DirChild::Note {
                title,
                abs_path,
                rel_path,
            } => {
                let raw_body = read_note_utf8(&abs_path)?;
                let has_dropped_html = markdown::has_raw_html(&raw_body);
                let plan_id = plan.pages.len();
                let desired_title = clamp_title(&title);
                if current_parent_id.is_none() && plan.top_imported_plan_id.is_none() {
                    plan.top_imported_plan_id = Some(plan_id);
                }
                let rel_no_ext = strip_md_ext(&rel_path).unwrap_or(&rel_path).to_string();
                plan.note_targets.push(NoteTarget {
                    plan_id,
                    rel_path_no_ext: rel_no_ext.clone(),
                    basename: title,
                    depth: path_depth(&rel_no_ext),
                });
                plan.pages.push(PlannedPage {
                    plan_id,
                    parent_plan_id: current_parent_id,
                    desired_title: desired_title.clone(),
                    final_title: desired_title,
                    rel_path,
                    source_folder: rel_dir.to_string(),
                    raw_body,
                    is_folder: false,
                    has_dropped_html,
                    state: PagePlanState::Create,
                });
            }
        }
    }

    Ok(())
}

fn read_note_utf8(path: &Path) -> Result<String, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Cannot read note {}: {e}", path.display()))?;
    // Vaults written on Windows use CRLF; pages store LF.
    Ok(raw
        .strip_prefix('\u{feff}')
        .unwrap_or(&raw)
        .replace("\r\n", "\n"))
}

fn join_rel(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

fn path_depth(rel: &str) -> usize {
    rel.split('/').filter(|s| !s.is_empty()).count()
}

fn strip_md_ext(name: &str) -> Option<&str> {
    let len = name.len();
    if len > 3 && name[len - 3..].eq_ignore_ascii_case(".md") {
        Some(&name[..len - 3])
    } else {
        None
    }
}

fn clamp_title(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "Untitled".to_string();
    }
    trimmed.chars().take(TITLE_MAX_CHARS).collect()
}

fn title_with_suffix(base: &str, n: usize) -> String {
    if n <= 1 {
        return base.to_string();
    }
    let suffix = format!(" ({n})");
    let max_base = TITLE_MAX_CHARS.saturating_sub(suffix.chars().count());
    let prefix: String = base.chars().take(max_base).collect();
    format!("{}{suffix}", prefix.trim_end())
}

/// Assigns final unique titles in the target space and marks pages whose title and parent already
/// exist in `existing_tree` as `AlreadyImported`.
pub fn assign_titles(plan: &mut VaultPlan, existing_tree: &[TreeNode]) -> Vec<RenamedPage> {
    let existing_by_title: HashMap<&str, &TreeNode> = existing_tree
        .iter()
        .map(|node| (node.title.as_str(), node))
        .collect();
    let mut claimed_existing: HashSet<PageId> = HashSet::new();
    let mut taken_titles: HashSet<String> = existing_tree.iter().map(|n| n.title.clone()).collect();
    let mut plan_existing_id: Vec<Option<PageId>> = vec![None; plan.pages.len()];
    let mut renamed = Vec::new();

    for i in 0..plan.pages.len() {
        let parent_existing_id: Option<Option<PageId>> = match plan.pages[i].parent_plan_id {
            None => Some(None),
            Some(p) => plan_existing_id[p].map(Some),
        };
        let desired = plan.pages[i].desired_title.clone();

        let mut n = 1usize;
        loop {
            let cand = title_with_suffix(&desired, n);
            if let Some(expected_parent) = parent_existing_id
                && let Some(existing) = existing_by_title.get(cand.as_str())
            {
                if existing.parent_id == expected_parent && !claimed_existing.contains(&existing.id)
                {
                    claimed_existing.insert(existing.id);
                    plan_existing_id[i] = Some(existing.id);
                    plan.pages[i].final_title = cand;
                    plan.pages[i].state = PagePlanState::AlreadyImported {
                        existing_id: existing.id,
                    };
                    break;
                }
                n += 1;
                continue;
            }
            if taken_titles.contains(&cand) {
                n += 1;
                continue;
            }
            taken_titles.insert(cand.clone());
            if cand != desired {
                renamed.push(RenamedPage {
                    old: desired,
                    new: cand.clone(),
                });
            }
            plan.pages[i].final_title = cand;
            plan.pages[i].state = PagePlanState::Create;
            break;
        }
    }

    renamed
}

impl VaultPlan {
    /// Resolves a note reference like `Note` or `folder/Note` using Obsidian's rules:
    /// exact path first, else the unique note with that name, else shortest path.
    pub fn resolve_note(&self, source_folder: &str, raw_target: &str) -> Option<usize> {
        let norm = normalize_target(raw_target);
        let norm = strip_md_ext(&norm).unwrap_or(&norm);
        if norm.is_empty() {
            return None;
        }

        let rel_cand = if source_folder.is_empty() {
            None
        } else {
            resolve_relative_path(source_folder, norm)
        };

        // 1. Exact path from vault root (exact case, then case-insensitive).
        if let Some(hit) = self
            .note_targets
            .iter()
            .find(|t| t.rel_path_no_ext == norm)
            .or_else(|| {
                self.note_targets
                    .iter()
                    .find(|t| t.rel_path_no_ext.eq_ignore_ascii_case(norm))
            })
        {
            return Some(hit.plan_id);
        }

        // 1b. Exact path relative to source_folder.
        if let Some(ref rel) = rel_cand
            && let Some(hit) = self
                .note_targets
                .iter()
                .find(|t| &t.rel_path_no_ext == rel)
                .or_else(|| {
                    self.note_targets
                        .iter()
                        .find(|t| t.rel_path_no_ext.eq_ignore_ascii_case(rel))
                })
        {
            return Some(hit.plan_id);
        }

        // 2 & 3. Unique note with that name / suffix path, else shortest path.
        let mut candidates: Vec<&NoteTarget> = if !norm.contains('/') {
            let exact: Vec<_> = self
                .note_targets
                .iter()
                .filter(|t| t.basename == norm)
                .collect();
            if exact.is_empty() {
                self.note_targets
                    .iter()
                    .filter(|t| t.basename.eq_ignore_ascii_case(norm))
                    .collect()
            } else {
                exact
            }
        } else {
            let suffix = format!("/{norm}");
            let exact: Vec<_> = self
                .note_targets
                .iter()
                .filter(|t| t.rel_path_no_ext.ends_with(&suffix))
                .collect();
            if exact.is_empty() {
                let lower_suffix = suffix.to_lowercase();
                self.note_targets
                    .iter()
                    .filter(|t| t.rel_path_no_ext.to_lowercase().ends_with(&lower_suffix))
                    .collect()
            } else {
                exact
            }
        };

        candidates.sort_by(|a, b| {
            (a.depth, a.rel_path_no_ext.len(), &a.rel_path_no_ext).cmp(&(
                b.depth,
                b.rel_path_no_ext.len(),
                &b.rel_path_no_ext,
            ))
        });
        candidates.first().map(|t| t.plan_id)
    }

    /// Resolves a non-Markdown file reference in the vault using the same shortest-path rules.
    pub fn resolve_file(&self, source_folder: &str, raw_target: &str) -> Option<usize> {
        let norm = normalize_target(raw_target);
        if norm.is_empty() {
            return None;
        }

        let rel_cand = if source_folder.is_empty() {
            None
        } else {
            resolve_relative_path(source_folder, &norm)
        };

        // 1. Exact path from vault root.
        if let Some((idx, _)) = self
            .files
            .iter()
            .enumerate()
            .find(|(_, f)| f.rel_path == norm)
            .or_else(|| {
                self.files
                    .iter()
                    .enumerate()
                    .find(|(_, f)| f.rel_path.eq_ignore_ascii_case(&norm))
            })
        {
            return Some(idx);
        }

        // 1b. Exact path relative to source_folder.
        if let Some(ref rel) = rel_cand
            && let Some((idx, _)) = self
                .files
                .iter()
                .enumerate()
                .find(|(_, f)| &f.rel_path == rel)
                .or_else(|| {
                    self.files
                        .iter()
                        .enumerate()
                        .find(|(_, f)| f.rel_path.eq_ignore_ascii_case(rel))
                })
        {
            return Some(idx);
        }

        // 2 & 3. Unique filename / suffix match, else shortest path.
        let mut candidates: Vec<(usize, &VaultFile)> = if !norm.contains('/') {
            let exact: Vec<_> = self
                .files
                .iter()
                .enumerate()
                .filter(|(_, f)| f.filename == norm)
                .collect();
            if exact.is_empty() {
                self.files
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.filename.eq_ignore_ascii_case(&norm))
                    .collect()
            } else {
                exact
            }
        } else {
            let suffix = format!("/{norm}");
            let exact: Vec<_> = self
                .files
                .iter()
                .enumerate()
                .filter(|(_, f)| f.rel_path.ends_with(&suffix))
                .collect();
            if exact.is_empty() {
                let lower_suffix = suffix.to_lowercase();
                self.files
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.rel_path.to_lowercase().ends_with(&lower_suffix))
                    .collect()
            } else {
                exact
            }
        };

        candidates.sort_by(|(_, a), (_, b)| {
            (path_depth(&a.rel_path), a.rel_path.len(), &a.rel_path).cmp(&(
                path_depth(&b.rel_path),
                b.rel_path.len(),
                &b.rel_path,
            ))
        });
        candidates.first().map(|(idx, _)| *idx)
    }
}

fn normalize_target(raw: &str) -> String {
    let mut s = raw.trim().replace('\\', "/");
    while let Some(rest) = s.strip_prefix("./") {
        s = rest.to_string();
    }
    s.trim_start_matches('/').to_string()
}

fn resolve_relative_path(base_dir: &str, rel: &str) -> Option<String> {
    let mut parts: Vec<&str> = base_dir.split('/').filter(|s| !s.is_empty()).collect();
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

/// Rewrites links and embeds in `raw_body` while keeping front matter, code fences, inline code,
/// math blocks, and comments untouched.
pub fn rewrite_note_body(
    raw_body: &str,
    source_folder: &str,
    plan: &VaultPlan,
    stored_files: &HashMap<usize, StoredFile>,
) -> RewriteOutcome {
    let mut out = RewriteOutcome {
        body: String::with_capacity(raw_body.len()),
        ..Default::default()
    };
    let mut seen_files: HashSet<usize> = HashSet::new();

    let mut fence: Option<(char, usize)> = None;
    let mut special_fence: Option<&str> = None;
    let mut in_front = false;

    for (line_idx, line) in raw_body.split_inclusive('\n').enumerate() {
        let bare = line.trim_end_matches(['\r', '\n']);
        let trimmed = bare.trim_start();

        if line_idx == 0 && bare == "---" {
            in_front = true;
            out.body.push_str(line);
            continue;
        }
        if in_front {
            if bare == "---" || bare == "..." {
                in_front = false;
            }
            out.body.push_str(line);
            continue;
        }

        if let Some((fchar, flen)) = fence {
            let count = trimmed.chars().take_while(|&c| c == fchar).count();
            if count >= flen && trimmed[count..].trim().is_empty() {
                fence = None;
            }
            out.body.push_str(line);
            continue;
        }
        if let Some(marker) = special_fence {
            if trimmed.trim() == marker {
                special_fence = None;
            }
            out.body.push_str(line);
            continue;
        }

        let quote_stripped = trimmed.trim_start_matches(['>', ' ']);
        if let Some((fchar, flen)) = fence_open(quote_stripped) {
            fence = Some((fchar, flen));
            out.body.push_str(line);
            continue;
        }
        if quote_stripped.trim() == "$$" {
            special_fence = Some("$$");
            out.body.push_str(line);
            continue;
        }
        if quote_stripped.trim() == "%%" {
            special_fence = Some("%%");
            out.body.push_str(line);
            continue;
        }

        rewrite_prose_line(
            line,
            source_folder,
            plan,
            stored_files,
            &mut seen_files,
            &mut out,
        );
    }

    out
}

fn fence_open(s: &str) -> Option<(char, usize)> {
    let first = s.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let count = s.bytes().take_while(|&b| b == first as u8).count();
    if count < 3 {
        return None;
    }
    if first == '`' && s[count..].contains('`') {
        return None;
    }
    Some((first, count))
}

fn find_closing_backticks(s: &str, ticks: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let run = bytes[i..].iter().take_while(|&&b| b == b'`').count();
            if run == ticks {
                return Some(i + run);
            }
            i += run;
        } else {
            i += 1;
        }
    }
    None
}

fn rewrite_prose_line(
    line: &str,
    source_folder: &str,
    plan: &VaultPlan,
    stored_files: &HashMap<usize, StoredFile>,
    seen_files: &mut HashSet<usize>,
    out: &mut RewriteOutcome,
) {
    let mut pos = 0usize;
    while pos < line.len() {
        let rest = &line[pos..];
        let bytes = rest.as_bytes();

        if bytes[0] == b'`' {
            let ticks = bytes.iter().take_while(|&&b| b == b'`').count();
            let after = &rest[ticks..];
            if let Some(end) = find_closing_backticks(after, ticks) {
                let span_len = ticks + end;
                out.body.push_str(&rest[..span_len]);
                pos += span_len;
                continue;
            }
            out.body.push_str(&rest[..ticks]);
            pos += ticks;
            continue;
        }

        if rest.starts_with("%%")
            && let Some(end) = rest[2..].find("%%")
        {
            let span_len = 2 + end + 2;
            out.body.push_str(&rest[..span_len]);
            pos += span_len;
            continue;
        }

        if bytes[0] == b'\\' && rest.len() > 1 {
            let next_ch = rest[1..].chars().next().unwrap();
            let len = 1 + next_ch.len_utf8();
            out.body.push_str(&rest[..len]);
            pos += len;
            continue;
        }

        if rest.starts_with("![[")
            && let Some(end) = find_closing_wikilink(&rest[3..])
        {
            let raw = &rest[..3 + end + 2];
            let inner = &rest[3..3 + end];
            let rewritten = rewrite_wiki_embed(
                raw,
                inner,
                source_folder,
                plan,
                stored_files,
                seen_files,
                out,
            );
            out.body.push_str(&rewritten);
            pos += raw.len();
            continue;
        }

        if rest.starts_with("[[")
            && let Some(end) = find_closing_wikilink(&rest[2..])
        {
            let raw = &rest[..2 + end + 2];
            let inner = &rest[2..2 + end];
            let rewritten = rewrite_wiki_link(raw, inner, source_folder, plan, out);
            out.body.push_str(&rewritten);
            pos += raw.len();
            continue;
        }

        if (rest.starts_with("![") || rest.starts_with('['))
            && !rest.starts_with("[[")
            && let Some((total_len, is_image, text, dest)) = parse_md_link(rest)
        {
            let raw = &rest[..total_len];
            let rewritten = rewrite_md_link(
                raw,
                is_image,
                text,
                dest,
                source_folder,
                plan,
                stored_files,
                seen_files,
                out,
            );
            out.body.push_str(&rewritten);
            pos += total_len;
            continue;
        }

        let ch = rest.chars().next().unwrap();
        out.body.push(ch);
        pos += ch.len_utf8();
    }
}

fn find_closing_wikilink(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == b']' && bytes[i + 1] == b']' {
            return Some(i);
        }
        i += 1;
    }
    None
}

struct WikiParts<'a> {
    page_part: &'a str,
    fragment: &'a str,
    pipe_sep: &'a str,
    label: Option<&'a str>,
}

fn split_wiki_parts(inner: &str) -> WikiParts<'_> {
    let (target, pipe_sep, label) = if let Some(idx) = find_unescaped_pipe(inner) {
        if idx > 0 && inner.as_bytes()[idx - 1] == b'\\' {
            (&inner[..idx - 1], "\\|", Some(&inner[idx + 1..]))
        } else {
            (&inner[..idx], "|", Some(&inner[idx + 1..]))
        }
    } else {
        (inner, "|", None)
    };
    let (page_part, fragment) = match target.find('#') {
        Some(idx) => (&target[..idx], &target[idx..]),
        None => (target, ""),
    };
    WikiParts {
        page_part: page_part.trim(),
        fragment,
        pipe_sep,
        label,
    }
}

fn find_unescaped_pipe(s: &str) -> Option<usize> {
    s.find('|')
}

fn rewrite_wiki_link(
    raw: &str,
    inner: &str,
    source_folder: &str,
    plan: &VaultPlan,
    out: &mut RewriteOutcome,
) -> String {
    let parts = split_wiki_parts(inner);
    if parts.page_part.is_empty() {
        // Same-page heading or block link: [[#Heading]], [[#^block]].
        return raw.to_string();
    }
    let Some(plan_id) = plan.resolve_note(source_folder, parts.page_part) else {
        out.unresolved_links.push(raw.to_string());
        return raw.to_string();
    };
    let title = &plan.pages[plan_id].final_title;
    format_wikilink(title, parts.fragment, parts.pipe_sep, parts.label)
}

fn format_wikilink(title: &str, fragment: &str, pipe_sep: &str, label: Option<&str>) -> String {
    match label {
        Some(lbl) => format!("[[{title}{fragment}{pipe_sep}{lbl}]]"),
        None => format!("[[{title}{fragment}]]"),
    }
}

fn is_dimension_spec(s: &str) -> bool {
    let s = s.trim();
    if s.is_empty() {
        return false;
    }
    if s.bytes().all(|b| b.is_ascii_digit()) {
        return true;
    }
    if let Some((w, h)) = s.split_once('x') {
        return !w.is_empty()
            && !h.is_empty()
            && w.bytes().all(|b| b.is_ascii_digit())
            && h.bytes().all(|b| b.is_ascii_digit());
    }
    false
}

fn rewrite_wiki_embed(
    raw: &str,
    inner: &str,
    source_folder: &str,
    plan: &VaultPlan,
    stored_files: &HashMap<usize, StoredFile>,
    seen_files: &mut HashSet<usize>,
    out: &mut RewriteOutcome,
) -> String {
    let parts = split_wiki_parts(inner);
    if parts.page_part.is_empty() {
        let rewritten = format_wikilink("", parts.fragment, parts.pipe_sep, parts.label);
        out.note_embeds.push((raw.to_string(), rewritten.clone()));
        return rewritten;
    }

    let has_ext = parts
        .page_part
        .rsplit('/')
        .next()
        .is_some_and(|name| name.contains('.'));
    let is_md_ext = strip_md_ext(parts.page_part).is_some();

    // Notes: either .md or extensionless, or fallback if no file matches.
    if is_md_ext || !has_ext {
        if let Some(plan_id) = plan.resolve_note(source_folder, parts.page_part) {
            let title = &plan.pages[plan_id].final_title;
            let rewritten = format_wikilink(title, parts.fragment, parts.pipe_sep, parts.label);
            out.note_embeds.push((raw.to_string(), rewritten.clone()));
            return rewritten;
        }
        if is_md_ext {
            out.unresolved_links.push(raw.to_string());
            return raw.to_string();
        }
    }

    // Attachment file embed.
    if let Some(file_idx) = plan.resolve_file(source_folder, parts.page_part) {
        if seen_files.insert(file_idx) {
            out.referenced_files.push(file_idx);
        }
        let Some(stored) = stored_files.get(&file_idx) else {
            // Skipped due to upload size limit: keep as written.
            return raw.to_string();
        };
        let label = parts
            .label
            .map(str::trim)
            .filter(|l| !l.is_empty() && !(stored.is_image && is_dimension_spec(l)))
            .unwrap_or(&stored.filename);
        return if stored.is_image {
            format!("![{label}]({})", stored.url)
        } else {
            format!("[{label}]({})", stored.url)
        };
    }

    out.unresolved_links.push(raw.to_string());
    raw.to_string()
}

fn parse_md_link(s: &str) -> Option<(usize, bool, &str, &str)> {
    let is_image = s.starts_with("![");
    let text_start = if is_image { 2 } else { 1 };
    let bytes = s.as_bytes();
    let mut i = text_start;
    let mut depth = 1usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == b'[' {
            depth += 1;
        } else if bytes[i] == b']' {
            depth -= 1;
            if depth == 0 {
                break;
            }
        }
        i += 1;
    }
    if depth != 0 || i + 1 >= bytes.len() || bytes[i + 1] != b'(' {
        return None;
    }
    let text = &s[text_start..i];
    let mut p = i + 2;
    let mut pdepth = 1usize;
    while p < bytes.len() {
        if bytes[p] == b'\\' && p + 1 < bytes.len() {
            p += 2;
            continue;
        }
        if bytes[p] == b'(' {
            pdepth += 1;
        } else if bytes[p] == b')' {
            pdepth -= 1;
            if pdepth == 0 {
                let inner = &s[i + 2..p];
                return Some((p + 1, is_image, text, inner));
            }
        }
        p += 1;
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn rewrite_md_link(
    raw: &str,
    is_image: bool,
    text: &str,
    raw_dest: &str,
    source_folder: &str,
    plan: &VaultPlan,
    stored_files: &HashMap<usize, StoredFile>,
    seen_files: &mut HashSet<usize>,
    out: &mut RewriteOutcome,
) -> String {
    let dest = extract_md_dest(raw_dest);
    if dest.is_empty() || is_external_or_anchor(dest) {
        return raw.to_string();
    }

    let (path_raw, frag_raw) = match dest.find('#') {
        Some(idx) => (&dest[..idx], &dest[idx..]),
        None => (dest, ""),
    };
    let decoded_path = percent_decode(path_raw);
    let decoded_frag = if frag_raw.is_empty() {
        String::new()
    } else {
        percent_decode(frag_raw)
    };

    if !is_image && strip_md_ext(&decoded_path).is_some() {
        let Some(plan_id) = plan.resolve_note(source_folder, &decoded_path) else {
            out.unresolved_links.push(raw.to_string());
            return raw.to_string();
        };
        let title = &plan.pages[plan_id].final_title;
        let label = (!text.is_empty()).then_some(text);
        return format_wikilink(title, &decoded_frag, "|", label);
    }

    if let Some(file_idx) = plan.resolve_file(source_folder, &decoded_path) {
        if seen_files.insert(file_idx) {
            out.referenced_files.push(file_idx);
        }
        let Some(stored) = stored_files.get(&file_idx) else {
            return raw.to_string();
        };
        let label = if text.is_empty() {
            stored.filename.as_str()
        } else {
            text
        };
        return if is_image && stored.is_image {
            format!("![{label}]({})", stored.url)
        } else {
            format!("[{label}]({})", stored.url)
        };
    }

    out.unresolved_links.push(raw.to_string());
    raw.to_string()
}

fn extract_md_dest(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('<')
        && let Some(end) = rest.find('>')
    {
        return &rest[..end];
    }
    // Strip optional title separated by whitespace: `path.md "Title"`
    trimmed.split_whitespace().next().unwrap_or("")
}

fn is_external_or_anchor(dest: &str) -> bool {
    dest.starts_with('#')
        || dest.starts_with("/files/")
        || dest.contains("://")
        || dest.starts_with("mailto:")
        || dest.starts_with("tel:")
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Builds a dummy `StoredFile` map for pure link-rewriting tests without touching `FsBlobs`.
#[cfg(test)]
fn mock_stored_files(plan: &VaultPlan) -> HashMap<usize, StoredFile> {
    plan.files
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let sha = format!("{i:064x}");
            let filename = clean_filename(&f.filename).unwrap_or_else(|_| f.filename.clone());
            let url = file_url(&sha, &filename);
            (
                i,
                StoredFile {
                    sha256: sha,
                    size: f.size,
                    filename,
                    url,
                    is_image: f.is_image,
                },
            )
        })
        .collect()
}

pub struct ImportConfig<'a> {
    pub vault_dir: &'a Path,
    pub space_key: &'a str,
    pub as_user: Option<&'a str>,
    pub max_upload_bytes: u64,
    pub now: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub space_key: String,
    pub actor_username: String,
    pub pages_created: usize,
    pub already_imported: Vec<String>,
    pub renamed: Vec<RenamedPage>,
    pub unresolved_links: Vec<(String, String)>,
    pub note_embeds: Vec<(String, String, String)>,
    pub kept_files: Vec<String>,
    pub skipped_large_files: Vec<(String, u64)>,
    pub dropped_html_notes: Vec<String>,
}

impl ImportReport {
    pub fn format(&self) -> String {
        let mut out = format!(
            "Obsidian import into space \"{}\" (as {}):\n",
            self.space_key, self.actor_username
        );
        out.push_str(&format!("Pages created: {}\n", self.pages_created));
        push_list_section(&mut out, "Already imported", &self.already_imported);
        let renamed_lines: Vec<String> = self
            .renamed
            .iter()
            .map(|r| format!("{} -> {}", r.old, r.new))
            .collect();
        push_list_section(&mut out, "Renamed pages", &renamed_lines);
        let unresolved_lines: Vec<String> = self
            .unresolved_links
            .iter()
            .map(|(note, link)| format!("{note}: {link}"))
            .collect();
        push_list_section(&mut out, "Unresolved links", &unresolved_lines);
        let embed_lines: Vec<String> = self
            .note_embeds
            .iter()
            .map(|(note, raw, rewritten)| format!("{note}: {raw} -> {rewritten}"))
            .collect();
        push_list_section(&mut out, "Note embeds turned into links", &embed_lines);
        push_list_section(&mut out, "Kept files", &self.kept_files);
        let large_lines: Vec<String> = self
            .skipped_large_files
            .iter()
            .map(|(path, size)| format!("{path} ({size} bytes)"))
            .collect();
        push_list_section(&mut out, "Skipped large files", &large_lines);
        push_list_section(
            &mut out,
            "Notes with dropped HTML",
            &self.dropped_html_notes,
        );
        out
    }
}

fn push_list_section(out: &mut String, heading: &str, items: &[String]) {
    if items.is_empty() {
        out.push_str(&format!("{heading}: 0\n"));
        return;
    }
    out.push_str(&format!("{heading} ({}):\n", items.len()));
    for item in items {
        out.push_str(&format!("  - {item}\n"));
    }
}

/// Imports an Obsidian vault into an existing Tributary space.
pub async fn import_vault(
    db: &Db,
    blobs: &FsBlobs,
    cfg: ImportConfig<'_>,
) -> Result<ImportReport, String> {
    let space_key = cfg.space_key.trim().to_string();
    let as_user = cfg.as_user.map(|u| u.trim().to_string());

    let (actor, _space_id, existing_tree) = db
        .read(move |tx| {
            let actor = resolve_actor(tx, as_user.as_deref())?;
            if tx.space_for(actor.id, true, &space_key)?.is_none() {
                return Err(Error::Storage(
                    format!("Create the space first: space '{space_key}' does not exist.").into(),
                ));
            }
            let view =
                spaces::require_role(tx, &actor, &space_key, Role::Editor).map_err(
                    |e| match e {
                        Error::RoleTooLow => Error::Storage(
                            format!(
                                "User '{}' does not have editor permission in space '{space_key}'.",
                                actor.username
                            )
                            .into(),
                        ),
                        Error::NotFound => Error::Storage(
                            format!(
                                "User '{}' has no access to space '{space_key}'.",
                                actor.username
                            )
                            .into(),
                        ),
                        other => other,
                    },
                )?;
            let tree = tx.tree(view.space.id)?;
            Ok((actor, view.space.id, tree))
        })
        .await
        .map_err(format_domain_err)?;

    let mut plan = scan_vault(cfg.vault_dir)?;
    let renamed = assign_titles(&mut plan, &existing_tree);

    let StoredVaultFiles {
        stored: stored_files,
        skipped_large: skipped_large_files,
    } = store_vault_files(&plan.files, blobs, cfg.max_upload_bytes)?;

    let mut report = ImportReport {
        space_key: cfg.space_key.trim().to_string(),
        actor_username: actor.username.clone(),
        renamed,
        skipped_large_files,
        ..Default::default()
    };

    let mut rewritten_bodies = Vec::with_capacity(plan.pages.len());
    let mut first_ref_page: HashMap<usize, usize> = HashMap::new();

    for page in &plan.pages {
        let outcome = rewrite_note_body(&page.raw_body, &page.source_folder, &plan, &stored_files);
        for file_idx in &outcome.referenced_files {
            first_ref_page.entry(*file_idx).or_insert(page.plan_id);
        }
        if matches!(page.state, PagePlanState::Create) {
            report.pages_created += 1;
            for link in outcome.unresolved_links {
                report
                    .unresolved_links
                    .push((page.final_title.clone(), link));
            }
            for (raw, rewritten) in outcome.note_embeds {
                report
                    .note_embeds
                    .push((page.final_title.clone(), raw, rewritten));
            }
            if page.has_dropped_html {
                report.dropped_html_notes.push(page.final_title.clone());
            }
        } else {
            report.already_imported.push(page.final_title.clone());
        }
        rewritten_bodies.push(outcome.body);
    }

    let fallback_root_page_id: Option<PageId> = existing_tree
        .iter()
        .find(|n| n.parent_id.is_none())
        .map(|n| n.id);

    enum AttachTarget {
        PlanPage(usize),
        ExistingPage(PageId),
    }

    struct PlannedAttachment {
        file_idx: usize,
        target: AttachTarget,
        kept: bool,
    }

    let mut planned_attachments = Vec::new();
    for (file_idx, file) in plan.files.iter().enumerate() {
        if !stored_files.contains_key(&file_idx) {
            continue;
        }
        let referenced_plan = first_ref_page.get(&file_idx).copied();
        let target = match referenced_plan {
            Some(pid) => Some(AttachTarget::PlanPage(pid)),
            None => plan
                .folder_plan_ids
                .get(&file.folder_rel)
                .copied()
                .or(plan.top_imported_plan_id)
                .map(AttachTarget::PlanPage)
                .or_else(|| fallback_root_page_id.map(AttachTarget::ExistingPage)),
        };
        if let Some(target) = target {
            planned_attachments.push(PlannedAttachment {
                file_idx,
                target,
                kept: file.is_canvas || referenced_plan.is_none(),
            });
        }
    }

    let space_key = cfg.space_key.trim().to_string();
    let now = cfg.now;
    let client = Client {
        web: false,
        ip: None,
        via: Some(IMPORT_VIA.into()),
        agent: None,
    };

    let kept_indices: Vec<usize> = db
        .write(move |tx| {
            let mut resolved_ids: Vec<Option<PageId>> = vec![None; plan.pages.len()];
            let mut created_ids: Vec<PageId> = Vec::new();

            for (i, page) in plan.pages.iter().enumerate() {
                match page.state {
                    PagePlanState::AlreadyImported { existing_id } => {
                        resolved_ids[i] = Some(existing_id);
                    }
                    PagePlanState::Create => {
                        let parent_id = page.parent_plan_id.and_then(|p| resolved_ids[p]);
                        let view = pages::create_page(
                            tx,
                            &actor,
                            &space_key,
                            parent_id,
                            &page.final_title,
                            &rewritten_bodies[i],
                            IMPORT_SUMMARY,
                            &client,
                            now,
                        )?;
                        resolved_ids[i] = Some(view.page.id);
                        created_ids.push(view.page.id);
                    }
                }
            }

            let mut existing_att_cache: HashMap<PageId, HashSet<(String, String)>> = HashMap::new();
            let mut kept_added = Vec::new();
            for item in planned_attachments {
                let page_id = match item.target {
                    AttachTarget::PlanPage(pid) => match resolved_ids[pid] {
                        Some(id) => id,
                        None => continue,
                    },
                    AttachTarget::ExistingPage(id) => id,
                };
                let stored = &stored_files[&item.file_idx];
                let existing = match existing_att_cache.entry(page_id) {
                    std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                    std::collections::hash_map::Entry::Vacant(e) => {
                        let list = tx
                            .attachments(page_id, false)?
                            .into_iter()
                            .map(|a| (a.filename, a.sha256))
                            .collect();
                        e.insert(list)
                    }
                };
                let key = (stored.filename.clone(), stored.sha256.clone());
                if existing.contains(&key) {
                    continue;
                }
                attachments::attach(
                    tx,
                    &actor,
                    &space_key,
                    page_id,
                    &stored.filename,
                    &stored.sha256,
                    stored.size,
                    &client,
                    now,
                )?;
                existing.insert(key);
                if item.kept {
                    kept_added.push(item.file_idx);
                }
            }

            for pid in &created_ids {
                pages::rebuild_page_links(tx, &actor, &space_key, *pid)?;
            }

            Ok(kept_added)
        })
        .await
        .map_err(format_domain_err)?;

    for idx in kept_indices {
        report.kept_files.push(plan.files[idx].rel_path.clone());
    }

    Ok(report)
}

pub(super) fn format_domain_err(err: Error) -> String {
    match err {
        Error::Storage(inner) => inner.to_string(),
        Error::Invalid(m) => m.to_string(),
        other => format!("The import failed: {other}."),
    }
}

pub(super) fn resolve_actor(tx: &mut dyn Tx, as_user: Option<&str>) -> crate::domain::Result<User> {
    if let Some(username) = as_user {
        let user = tx
            .user_by_name(username)?
            .ok_or_else(|| Error::Storage(format!("User '{username}' does not exist.").into()))?;
        if user.deactivated_at.is_some() {
            return Err(Error::Storage(
                format!("User '{username}' is deactivated.").into(),
            ));
        }
        return Ok(user);
    }

    let mut after_username: Option<String> = None;
    let mut oldest: Option<UserSummary> = None;
    loop {
        let batch = tx.list_users(&UserQuery {
            search: None,
            status: UserStatusFilter::Active,
            after_username: after_username.clone(),
            limit: 100,
        })?;
        if batch.is_empty() {
            break;
        }
        for u in &batch {
            if u.is_site_admin
                && oldest
                    .as_ref()
                    .is_none_or(|cur| (u.created_at, u.id.0) < (cur.created_at, cur.id.0))
            {
                oldest = Some(u.clone());
            }
        }
        after_username = batch.last().map(|u| u.username.clone());
        if batch.len() < 100 {
            break;
        }
    }

    let best = oldest.ok_or_else(|| {
        Error::Storage(
            "No active site admin found. Create one first with: trib user create --site-admin <username>"
                .into(),
        )
    })?;
    tx.user(best.id)?.ok_or(Error::NotFound)
}

struct StoredVaultFiles {
    stored: HashMap<usize, StoredFile>,
    skipped_large: Vec<(String, u64)>,
}

fn store_vault_files(
    files: &[VaultFile],
    blobs: &FsBlobs,
    max_upload_bytes: u64,
) -> Result<StoredVaultFiles, String> {
    let mut stored = HashMap::new();
    let mut skipped_large = Vec::new();
    let mut buf = vec![0u8; IO_CHUNK];

    for (idx, file) in files.iter().enumerate() {
        if file.size > max_upload_bytes {
            skipped_large.push((file.rel_path.clone(), file.size));
            continue;
        }
        let filename = clean_filename(&file.filename)
            .map_err(|e| format!("Invalid filename '{}': {e}", file.rel_path))?;
        let mut src = File::open(&file.abs_path)
            .map_err(|e| format!("Cannot read file {}: {e}", file.abs_path.display()))?;
        let mut writer = blobs
            .begin()
            .map_err(|e| format!("Cannot start blob write for {}: {e}", file.rel_path))?;
        let mut exceeded = false;
        loop {
            let n = src
                .read(&mut buf)
                .map_err(|e| format!("Cannot read {}: {e}", file.abs_path.display()))?;
            if n == 0 {
                break;
            }
            if writer.size() + n as u64 > max_upload_bytes {
                exceeded = true;
                break;
            }
            writer
                .write(&buf[..n])
                .map_err(|e| format!("Cannot write blob for {}: {e}", file.rel_path))?;
        }
        if exceeded {
            skipped_large.push((file.rel_path.clone(), writer.size()));
            continue;
        }
        let (sha256, size) = writer
            .finish()
            .map_err(|e| format!("Cannot finish blob for {}: {e}", file.rel_path))?;
        let url = file_url(&sha256, &filename);
        stored.insert(
            idx,
            StoredFile {
                sha256,
                size,
                filename,
                url,
                is_image: file.is_image,
            },
        );
    }

    Ok(StoredVaultFiles {
        stored,
        skipped_large,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::SpaceId;

    fn fixture_vault() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/vault")
    }

    #[test]
    fn scan_vault_builds_tree_in_name_order_skips_dot_dirs_and_uses_folder_notes() {
        let plan = scan_vault(&fixture_vault()).expect("scan fixture vault");
        let titles: Vec<(&str, Option<&str>, bool)> = plan
            .pages
            .iter()
            .map(|p| {
                let parent = p
                    .parent_plan_id
                    .map(|id| plan.pages[id].desired_title.as_str());
                (p.desired_title.as_str(), parent, p.is_folder)
            })
            .collect();

        assert_eq!(
            titles,
            vec![
                ("Guide", None, false),
                ("Other Note", None, false),
                ("Projects", None, true),
                ("Meeting", Some("Projects"), false),
                ("Roadmap", Some("Projects"), false),
                ("Team", None, true),
                ("Meeting", Some("Team"), false),
                ("Retro", Some("Team"), false),
            ]
        );
        // `.obsidian` and `.trash` must not appear.
        assert!(!plan.pages.iter().any(|p| p.desired_title == "Deleted"));
        assert!(!plan.pages.iter().any(|p| p.desired_title.starts_with('.')));
        // Folder note body became the Projects page body.
        let projects = plan
            .pages
            .iter()
            .find(|p| p.desired_title == "Projects")
            .unwrap();
        assert!(projects.raw_body.contains("Overview of current projects"));
        // Top imported page at root is Guide.
        assert_eq!(
            plan.top_imported_plan_id
                .map(|id| plan.pages[id].desired_title.as_str()),
            Some("Guide")
        );
        // HTML detection.
        let html_pages: Vec<&str> = plan
            .pages
            .iter()
            .filter(|p| p.has_dropped_html)
            .map(|p| p.desired_title.as_str())
            .collect();
        assert_eq!(html_pages, vec!["Roadmap"]);
    }

    #[test]
    fn assign_titles_renames_duplicates_and_matches_reruns() {
        let mut plan = scan_vault(&fixture_vault()).expect("scan");
        let renamed = assign_titles(&mut plan, &[]);
        assert_eq!(
            renamed,
            vec![RenamedPage {
                old: "Meeting".into(),
                new: "Meeting (2)".into(),
            }]
        );
        let team_meeting = plan
            .pages
            .iter()
            .find(|p| p.rel_path == "Team/Meeting.md")
            .unwrap();
        assert_eq!(team_meeting.final_title, "Meeting (2)");

        // Simulate a second run where all pages already exist in the tree.
        let existing_tree: Vec<TreeNode> = plan
            .pages
            .iter()
            .map(|p| TreeNode {
                id: PageId((p.plan_id + 1) as i64),
                parent_id: p.parent_plan_id.map(|pid| PageId((pid + 1) as i64)),
                position: 0,
                slug: String::new(),
                title: p.final_title.clone(),
                template: false,
            })
            .collect();
        let mut rerun_plan = scan_vault(&fixture_vault()).expect("scan");
        let rerun_renamed = assign_titles(&mut rerun_plan, &existing_tree);
        assert!(rerun_renamed.is_empty());
        assert!(
            rerun_plan
                .pages
                .iter()
                .all(|p| matches!(p.state, PagePlanState::AlreadyImported { .. }))
        );
    }

    #[test]
    fn link_resolution_prefers_exact_then_unique_then_shortest_path() {
        let mut plan = scan_vault(&fixture_vault()).expect("scan");
        assign_titles(&mut plan, &[]);

        // Exact path wins over ambiguous bare name.
        let proj_m = plan.resolve_note("Team", "Projects/Meeting").unwrap();
        assert_eq!(plan.pages[proj_m].final_title, "Meeting");
        let team_m = plan.resolve_note("Projects", "Team/Meeting").unwrap();
        assert_eq!(plan.pages[team_m].final_title, "Meeting (2)");

        // Folder note resolves by folder name and Folder/Folder.
        let proj = plan.resolve_note("", "Projects").unwrap();
        assert_eq!(plan.pages[proj].final_title, "Projects");
        assert_eq!(plan.resolve_note("", "Projects/Projects"), Some(proj));

        // Unique name resolves across folders.
        let roadmap = plan.resolve_note("Team", "Roadmap").unwrap();
        assert_eq!(plan.pages[roadmap].final_title, "Roadmap");

        // Same-folder relative match wins for bare name in Team/.
        let same_dir = plan.resolve_note("Team", "Meeting").unwrap();
        assert_eq!(plan.pages[same_dir].rel_path, "Team/Meeting.md");

        // From vault root, shortest path picks between duplicates.
        let amb = plan.resolve_note("", "Meeting").unwrap();
        assert_eq!(plan.pages[amb].rel_path, "Team/Meeting.md");

        // Explicit shortest-path depth test: depth 2 beats depth 3.
        let tmp = std::env::temp_dir().join(format!("trib-vault-depth-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("Deep/Sub")).unwrap();
        fs::create_dir_all(tmp.join("Short")).unwrap();
        fs::write(tmp.join("Deep/Sub/Item.md"), "deep").unwrap();
        fs::write(tmp.join("Short/Item.md"), "short").unwrap();
        let depth_plan = scan_vault(&tmp).unwrap();
        let picked = depth_plan.resolve_note("", "Item").unwrap();
        assert_eq!(depth_plan.pages[picked].rel_path, "Short/Item.md");
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn rewrite_note_body_handles_all_forms_and_skips_code_and_front_matter() {
        let mut plan = scan_vault(&fixture_vault()).expect("scan");
        assign_titles(&mut plan, &[]);
        let stored = mock_stored_files(&plan);

        let guide = plan
            .pages
            .iter()
            .find(|p| p.desired_title == "Guide")
            .unwrap();
        let res = rewrite_note_body(&guide.raw_body, &guide.source_folder, &plan, &stored);

        let img_idx = plan.resolve_file("", "diagram.png").unwrap();
        let pdf_idx = plan.resolve_file("", "spec.pdf").unwrap();
        let img_url = &stored[&img_idx].url;
        let pdf_url = &stored[&pdf_idx].url;

        // Front matter and callout kept verbatim.
        assert!(
            res.body
                .starts_with("---\ntitle: Guide\ntags: [docs, onboarding]\n---")
        );
        assert!(res.body.contains("> [!warning]- Before starting"));

        // Rewritten wikilinks and markdown links.
        assert!(res.body.contains("[[Other Note]], [[Roadmap]], [[Other Note|read more]], [[Other Note#Details]], and [[Other Note#^key-point]]."));
        assert!(
            res.body
                .contains("Markdown link: [[Other Note|see other]].")
        );
        assert!(
            res.body
                .contains("Duplicate names: [[Meeting]] and [[Meeting (2)|team sync]].")
        );

        // Rewritten embeds.
        assert!(
            res.body
                .contains(&format!("Image wikilink: ![diagram.png]({img_url})"))
        );
        assert!(
            res.body
                .contains(&format!("Image markdown: ![diagram.png]({img_url})"))
        );
        assert!(
            res.body
                .contains(&format!("PDF embed: [spec.pdf]({pdf_url})"))
        );
        assert!(res.body.contains("Note embed: [[Roadmap]]"));

        // Unresolved link kept verbatim and reported.
        assert!(res.body.contains("Missing link: [[Missing Page]]"));
        assert_eq!(res.unresolved_links, vec!["[[Missing Page]]"]);
        assert_eq!(
            res.note_embeds,
            vec![("![[Projects/Roadmap]]".into(), "[[Roadmap]]".into())]
        );

        // Inline code and code fences untouched.
        assert!(res.body.contains(
            "Inline `[[Missing Code]]` and `[x](Other%20Note.md)` and `![[diagram.png]]`."
        ));
        assert!(res.body.contains(
            "```md\n[[Other Note]]\n![[diagram.png]]\n[see other](Other%20Note.md)\n```"
        ));

        // Referenced files deduplicated in first-appearance order.
        assert_eq!(res.referenced_files, vec![img_idx, pdf_idx]);
    }

    fn temp_blobs(name: &str) -> (PathBuf, FsBlobs) {
        let dir =
            std::env::temp_dir().join(format!("trib-import-blobs-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let blobs = FsBlobs::new(&dir);
        (dir, blobs)
    }

    async fn setup_db_with_space() -> (Db, User, SpaceId) {
        let db = Db::open_in_memory().unwrap();
        let (admin, space_id) = db
            .write(|tx| {
                let uid = crate::domain::auth::create_user(
                    tx,
                    "admin1",
                    "Admin One",
                    "correct horse battery",
                    true,
                    10,
                )?;
                let admin = tx.user(uid)?.unwrap();
                let sp =
                    spaces::create_space(tx, &admin, "eng", "Engineering", &Client::default(), 10)?;
                Ok((admin, sp.space.id))
            })
            .await
            .unwrap();
        (db, admin, space_id)
    }

    #[test]
    fn import_vault_creates_tree_rewrites_links_stores_attachments_and_is_safe_to_rerun() {
        crate::store::block_on(async {
            let (db, admin, space_id) = setup_db_with_space().await;
            let (blob_dir, blobs) = temp_blobs("full");

            let report = import_vault(
                &db,
                &blobs,
                ImportConfig {
                    vault_dir: &fixture_vault(),
                    space_key: "eng",
                    as_user: None,
                    max_upload_bytes: 25 * 1024 * 1024,
                    now: 100,
                },
            )
            .await
            .expect("import succeeds");

            assert_eq!(report.actor_username, "admin1");
            assert_eq!(report.pages_created, 8);
            assert!(report.already_imported.is_empty());
            assert_eq!(
                report.renamed,
                vec![RenamedPage {
                    old: "Meeting".into(),
                    new: "Meeting (2)".into(),
                }]
            );
            assert_eq!(
                report.unresolved_links,
                vec![("Guide".into(), "[[Missing Page]]".into())]
            );
            assert_eq!(
                report.note_embeds,
                vec![(
                    "Guide".into(),
                    "![[Projects/Roadmap]]".into(),
                    "[[Roadmap]]".into()
                )]
            );
            assert_eq!(
                report.kept_files,
                vec!["Board.canvas".to_string(), "Media/unused.txt".to_string()]
            );
            assert!(report.skipped_large_files.is_empty());
            assert_eq!(report.dropped_html_notes, vec!["Roadmap".to_string()]);
            assert_eq!(
                report.format(),
                "Obsidian import into space \"eng\" (as admin1):\n\
                 Pages created: 8\n\
                 Already imported: 0\n\
                 Renamed pages (1):\n  - Meeting -> Meeting (2)\n\
                 Unresolved links (1):\n  - Guide: [[Missing Page]]\n\
                 Note embeds turned into links (1):\n  - Guide: ![[Projects/Roadmap]] -> [[Roadmap]]\n\
                 Kept files (2):\n  - Board.canvas\n  - Media/unused.txt\n\
                 Skipped large files: 0\n\
                 Notes with dropped HTML (1):\n  - Roadmap\n"
            );

            // Verify DB state: tree, links, attachments, versions, via, audit.
            let admin_c = admin.clone();
            let (tree, guide, retro, roadmap, att_count, audit_count) = db
                .read(move |tx| {
                    let tree = tx.tree(space_id)?;
                    let g_id = tx.page_by_title(space_id, "Guide")?.unwrap().id;
                    let r_id = tx.page_by_title(space_id, "Retro")?.unwrap().id;
                    let rm_id = tx.page_by_title(space_id, "Roadmap")?.unwrap().id;
                    let guide = pages::get_page(tx, &admin_c, "eng", g_id)?;
                    let retro = pages::get_page(tx, &admin_c, "eng", r_id)?;
                    let roadmap = pages::get_page(tx, &admin_c, "eng", rm_id)?;
                    let v1 = tx.page_version(g_id, 1)?.unwrap();
                    assert_eq!(v1.via.as_deref(), Some("Obsidian import"));
                    assert_eq!(v1.summary, "Imported from Obsidian");

                    let mut total_atts = 0usize;
                    for n in &tree {
                        total_atts += tx.attachments(n.id, false)?.len();
                    }
                    let audits = tx.audit_events(100)?.len();
                    Ok((tree, guide, retro, roadmap, total_atts, audits))
                })
                .await
                .unwrap();

            assert_eq!(tree.len(), 8);
            assert_eq!(att_count, 4); // diagram.png (on Guide), spec.pdf (on Guide), Board.canvas (on Guide), unused.txt (on Guide: an attachments-only folder gets no page)

            // Guide has front matter kept, callout kept, rewritten links & attachments, and untouched code.
            assert!(
                guide
                    .page
                    .body
                    .starts_with("---\ntitle: Guide\ntags: [docs, onboarding]\n---")
            );
            assert!(guide.page.body.contains("> [!warning]- Before starting"));
            assert!(guide.page.body.contains("[[Other Note]], [[Roadmap]], [[Other Note|read more]], [[Other Note#Details]], and [[Other Note#^key-point]]."));
            assert!(
                guide
                    .page
                    .body
                    .contains("Markdown link: [[Other Note|see other]].")
            );
            assert!(
                guide
                    .page
                    .body
                    .contains("[[Meeting]] and [[Meeting (2)|team sync]]")
            );
            assert!(guide.page.body.contains("Note embed: [[Roadmap]]"));
            assert!(guide.page.body.contains("Inline `[[Missing Code]]`"));
            assert!(
                guide
                    .page
                    .body
                    .contains("```md\n[[Other Note]]\n![[diagram.png]]")
            );
            assert_eq!(guide.page.updated_via.as_deref(), Some("Obsidian import"));

            // Guide holds diagram.png, spec.pdf, and Board.canvas; Retro has 0 attachments even though it embeds diagram.png.
            let guide_files: Vec<&str> = guide
                .attachments
                .iter()
                .map(|a| a.filename.as_str())
                .collect();
            assert!(guide_files.contains(&"diagram.png"));
            assert!(guide_files.contains(&"spec.pdf"));
            assert!(guide_files.contains(&"Board.canvas"));
            assert!(
                guide
                    .attachments
                    .iter()
                    .all(|a| a.uploaded_via.as_deref() == Some("Obsidian import"))
            );
            assert!(retro.attachments.is_empty());

            // diagram.png blob exists once in FsBlobs and matches URL in both Guide and Retro.
            let diag = guide
                .attachments
                .iter()
                .find(|a| a.filename == "diagram.png")
                .unwrap();
            let diag_url = file_url(&diag.sha256, &diag.filename);
            assert!(
                guide
                    .page
                    .body
                    .contains(&format!("![diagram.png]({diag_url})"))
            );
            assert!(
                retro
                    .page
                    .body
                    .contains(&format!("![diagram.png]({diag_url})"))
            );
            assert!(blobs.open(&diag.sha256).unwrap().is_some());

            // An attachments-only folder gets no page; its unreferenced file goes to the first imported page.
            let media_files: Vec<&str> = guide
                .attachments
                .iter()
                .map(|a| a.filename.as_str())
                .collect();
            assert!(media_files.contains(&"unused.txt"));

            // Forward/mutual page_links were populated (Guide -> Roadmap, Projects -> Roadmap).
            let backlinks: Vec<&str> = roadmap
                .linked_from
                .iter()
                .map(|r| r.title.as_str())
                .collect();
            assert!(backlinks.contains(&"Guide"));
            assert!(backlinks.contains(&"Projects"));

            // Second run creates nothing new and reports "already imported".
            let rerun = import_vault(
                &db,
                &blobs,
                ImportConfig {
                    vault_dir: &fixture_vault(),
                    space_key: "eng",
                    as_user: None,
                    max_upload_bytes: 25 * 1024 * 1024,
                    now: 200,
                },
            )
            .await
            .expect("rerun succeeds");

            assert_eq!(rerun.pages_created, 0);
            assert_eq!(rerun.already_imported.len(), 8);
            assert!(rerun.renamed.is_empty());
            assert!(rerun.kept_files.is_empty());

            let (tree_after, att_after, audit_after) = db
                .read(move |tx| {
                    let tree = tx.tree(space_id)?;
                    let mut total_atts = 0usize;
                    for n in &tree {
                        total_atts += tx.attachments(n.id, false)?.len();
                    }
                    let audits = tx.audit_events(100)?.len();
                    Ok((tree.len(), total_atts, audits))
                })
                .await
                .unwrap();
            assert_eq!(tree_after, 8);
            assert_eq!(att_after, att_count);
            assert_eq!(audit_after, audit_count);

            let _ = fs::remove_dir_all(&blob_dir);
        });
    }

    #[test]
    fn import_requires_existing_space_and_respects_as_and_oldest_admin() {
        crate::store::block_on(async {
            let db = Db::open_in_memory().unwrap();
            db.write(|tx| {
                // Deactivated older admin should be skipped.
                let old_dead = crate::domain::auth::create_user(
                    tx,
                    "old-dead",
                    "Old Dead",
                    "correct horse battery",
                    true,
                    1,
                )?;
                tx.set_deactivated(old_dead, Some(2))?;
                // Oldest active site admin: first-admin (created_at = 5).
                let first_id = crate::domain::auth::create_user(
                    tx,
                    "first-admin",
                    "First Admin",
                    "correct horse battery",
                    true,
                    5,
                )?;
                let _newer = crate::domain::auth::create_user(
                    tx,
                    "second-admin",
                    "Second Admin",
                    "correct horse battery",
                    true,
                    20,
                )?;
                let editor_id = crate::domain::auth::create_user(
                    tx,
                    "alice",
                    "Alice",
                    "correct horse battery",
                    false,
                    15,
                )?;
                let first_admin = tx.user(first_id)?.unwrap();
                let sp =
                    spaces::create_space(tx, &first_admin, "docs", "Docs", &Client::default(), 5)?;
                tx.set_user_role(sp.space.id, editor_id, Role::Editor)?;
                Ok(())
            })
            .await
            .unwrap();

            let (blob_dir, blobs) = temp_blobs("actor");

            // Missing space produces "Create the space first: ...".
            let err = import_vault(
                &db,
                &blobs,
                ImportConfig {
                    vault_dir: &fixture_vault(),
                    space_key: "missing",
                    as_user: None,
                    max_upload_bytes: 25 * 1024 * 1024,
                    now: 50,
                },
            )
            .await
            .unwrap_err();
            assert!(err.starts_with("Create the space first:"), "{err}");

            // Tiny vault to test default oldest active site admin vs --as alice.
            let vdir =
                std::env::temp_dir().join(format!("trib-vault-actor-{}", std::process::id()));
            let _ = fs::remove_dir_all(&vdir);
            fs::create_dir_all(&vdir).unwrap();
            fs::write(vdir.join("One.md"), "hello").unwrap();

            let r1 = import_vault(
                &db,
                &blobs,
                ImportConfig {
                    vault_dir: &vdir,
                    space_key: "docs",
                    as_user: None,
                    max_upload_bytes: 25 * 1024 * 1024,
                    now: 50,
                },
            )
            .await
            .unwrap();
            assert_eq!(r1.actor_username, "first-admin");

            fs::write(vdir.join("Two.md"), "world").unwrap();
            let r2 = import_vault(
                &db,
                &blobs,
                ImportConfig {
                    vault_dir: &vdir,
                    space_key: "docs",
                    as_user: Some("alice"),
                    max_upload_bytes: 25 * 1024 * 1024,
                    now: 60,
                },
            )
            .await
            .unwrap();
            assert_eq!(r2.actor_username, "alice");

            let _ = fs::remove_dir_all(&vdir);
            let _ = fs::remove_dir_all(&blob_dir);
        });
    }

    #[test]
    fn import_skips_files_over_max_upload_limit() {
        crate::store::block_on(async {
            let (db, _admin, space_id) = setup_db_with_space().await;
            let (blob_dir, blobs) = temp_blobs("limit");
            let vdir =
                std::env::temp_dir().join(format!("trib-vault-limit-{}", std::process::id()));
            let _ = fs::remove_dir_all(&vdir);
            fs::create_dir_all(&vdir).unwrap();
            fs::write(
                vdir.join("Note.md"),
                "Big: ![[big.bin]]\nSmall: ![[small.txt]]\n",
            )
            .unwrap();
            fs::write(vdir.join("big.bin"), vec![b'x'; 200]).unwrap();
            fs::write(vdir.join("small.txt"), b"ok").unwrap();

            let report = import_vault(
                &db,
                &blobs,
                ImportConfig {
                    vault_dir: &vdir,
                    space_key: "eng",
                    as_user: None,
                    max_upload_bytes: 50,
                    now: 100,
                },
            )
            .await
            .unwrap();

            assert_eq!(report.skipped_large_files, vec![("big.bin".into(), 200)]);

            let note = db
                .read(move |tx| {
                    let id = tx.page_by_title(space_id, "Note")?.unwrap().id;
                    let page = tx.page(id)?.unwrap();
                    let atts = tx.attachments(id, false)?;
                    Ok((page.body, atts))
                })
                .await
                .unwrap();

            // Skipped large file embed stays as written; small file was uploaded and linked.
            assert!(note.0.contains("![[big.bin]]"));
            assert!(note.0.contains("[small.txt](/files/"));
            assert_eq!(note.1.len(), 1);
            assert_eq!(note.1[0].filename, "small.txt");

            let _ = fs::remove_dir_all(&vdir);
            let _ = fs::remove_dir_all(&blob_dir);
        });
    }

    #[test]
    fn report_format_includes_every_required_section() {
        let report = ImportReport {
            space_key: "eng".into(),
            actor_username: "admin1".into(),
            pages_created: 9,
            already_imported: vec!["Existing".into()],
            renamed: vec![RenamedPage {
                old: "Meeting".into(),
                new: "Meeting (2)".into(),
            }],
            unresolved_links: vec![("Guide".into(), "[[Missing Page]]".into())],
            note_embeds: vec![(
                "Guide".into(),
                "![[Projects/Roadmap]]".into(),
                "[[Roadmap]]".into(),
            )],
            kept_files: vec!["Board.canvas".into(), "Media/unused.txt".into()],
            skipped_large_files: vec![("huge.zip".into(), 30_000_000)],
            dropped_html_notes: vec!["Roadmap".into()],
        };
        let text = report.format();
        for expected in [
            "Obsidian import into space \"eng\" (as admin1):",
            "Pages created: 9",
            "Already imported (1):\n  - Existing",
            "Renamed pages (1):\n  - Meeting -> Meeting (2)",
            "Unresolved links (1):\n  - Guide: [[Missing Page]]",
            "Note embeds turned into links (1):\n  - Guide: ![[Projects/Roadmap]] -> [[Roadmap]]",
            "Kept files (2):\n  - Board.canvas\n  - Media/unused.txt",
            "Skipped large files (1):\n  - huge.zip (30000000 bytes)",
            "Notes with dropped HTML (1):\n  - Roadmap",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in:\n{text}");
        }
    }
}
