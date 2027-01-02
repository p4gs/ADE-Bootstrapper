//! Builds the two file sets: from two directories, or from two git revisions.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::compare::{Content, FileSet};

/// Reads every `.rs` file under `root`, skipping `.git` and `target`.
/// Files that cannot be read are kept as `Unreadable`, never dropped.
pub fn read_dir(root: &Path) -> Result<FileSet, String> {
    let mut out = FileSet::new();
    walk(root, root, &mut out).map_err(|e| format!("{}: {e}", root.display()))?;
    Ok(out)
}

fn walk(root: &Path, dir: &Path, out: &mut FileSet) -> std::io::Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if name != ".git" && name != "target" {
                walk(root, &path, out)?;
            }
            continue;
        }
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        let content = match fs::read(&path) {
            Ok(bytes) => Content::Bytes(bytes),
            Err(e) => Content::Unreadable(e.to_string()),
        };
        out.insert(rel, content);
    }
    Ok(())
}

fn git(repo: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(out.stdout)
}

/// `(path, blob id)` for every regular `.rs` file at `rev`.
fn rust_blobs(repo: &Path, rev: &str) -> Result<BTreeSet<(String, String)>, String> {
    let raw = git(repo, &["ls-tree", "-r", "-z", "--full-tree", rev])?;
    let mut out = BTreeSet::new();
    for entry in raw.split(|b| *b == 0).filter(|e| !e.is_empty()) {
        let entry = String::from_utf8_lossy(entry);
        let Some((meta, path)) = entry.split_once('\t') else {
            continue;
        };
        let meta: Vec<&str> = meta.split(' ').collect();
        // Regular files only: skip symlinks (120000) and submodules (commit).
        if meta.len() == 3 && meta[1] == "blob" && meta[0] != "120000" && path.ends_with(".rs") {
            out.insert((path.to_string(), meta[2].to_string()));
        }
    }
    Ok(out)
}

/// Reads the `.rs` files that differ between the merge base of `base` and
/// `head`, and `head`: the same view a pull request diff shows.
pub fn read_git(repo: &Path, base: &str, head: &str) -> Result<(FileSet, FileSet), String> {
    let merge_base = git(repo, &["merge-base", base, head])?;
    let merge_base = String::from_utf8_lossy(&merge_base).trim().to_string();
    let old = rust_blobs(repo, &merge_base)?;
    let new = rust_blobs(repo, head)?;
    // Same path and same blob on both sides: unchanged, so not read at all.
    let read_changed = |list: &BTreeSet<(String, String)>, other: &BTreeSet<(String, String)>| {
        let mut set = FileSet::new();
        for (path, oid) in list.difference(other) {
            let bytes = git(repo, &["cat-file", "blob", oid])?;
            set.insert(path.clone(), Content::Bytes(bytes));
        }
        Ok::<FileSet, String>(set)
    };
    Ok((read_changed(&old, &new)?, read_changed(&new, &old)?))
}
