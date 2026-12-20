//! Read-only Git access for `diff`. Uses local object access (gix) only:
//! nothing is fetched, checked out, staged, committed or written. The base
//! revision's tree is read from the object database; the current side is the
//! working tree (including staged, unstaged and eligible untracked files).

use std::path::{Path, PathBuf};

/// A file from the base commit tree (blob content).
#[derive(Debug, Clone)]
pub struct BaseFile {
    /// Path relative to the scan root, slash separated.
    pub path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct BaseSnapshot {
    /// Worktree root of the repository.
    pub worktree_root: PathBuf,
    /// Full commit id of the resolved base revision.
    pub commit_id: String,
    /// Files inside the relative scan directory (`.`) that are blobs.
    pub files: Vec<BaseFile>,
    /// In-scope source blobs skipped before loading because their header size
    /// exceeds `max_file_bytes` (path relative to the scan directory, size).
    pub oversized: Vec<(String, u64)>,
    /// Number of tree entries skipped (submodules, symlinks, paths outside the scan directory).
    pub skipped: u32,
}

#[derive(Debug)]
pub enum GitError {
    NotARepository(String),
    MissingRevision(String),
    NotACommit(String),
    Read(String),
}

impl std::fmt::Display for GitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GitError::NotARepository(m) => write!(f, "not a Git worktree: {m}"),
            GitError::MissingRevision(m) => write!(f, "base revision could not be resolved: {m}"),
            GitError::NotACommit(m) => write!(f, "base revision is not a commit: {m}"),
            GitError::Read(m) => write!(f, "Git object could not be read: {m}"),
        }
    }
}

fn rel_scan_dir(repo_root: &Path, scan_root: &Path) -> Result<String, GitError> {
    let root = std::fs::canonicalize(repo_root).map_err(|e| {
        GitError::Read(format!(
            "worktree root `{}` could not be resolved: {e}",
            repo_root.display()
        ))
    })?;
    let scan = std::fs::canonicalize(scan_root).map_err(|e| {
        GitError::Read(format!(
            "path `{}` could not be resolved: {e}",
            scan_root.display()
        ))
    })?;
    let rel = scan.strip_prefix(&root).map_err(|_| {
        GitError::NotARepository(format!(
            "`{}` is not inside the repository worktree `{}`",
            scan_root.display(),
            root.display()
        ))
    })?;
    let mut parts = Vec::new();
    for c in rel.components() {
        match c {
            std::path::Component::Normal(s) => parts.push(s.to_string_lossy().into_owned()),
            _ => {
                return Err(GitError::NotARepository(format!(
                    "`{}` is outside the repository worktree",
                    scan_root.display()
                )))
            }
        }
    }
    Ok(parts.join("/"))
}

struct LoadedBaseBlob {
    data: Vec<u8>,
    oversized: Option<u64>,
}

fn load_base_blob(
    repo: &gix::Repository,
    oid: gix::ObjectId,
    full: &str,
    rev: &str,
    max_file_bytes: u64,
) -> Result<LoadedBaseBlob, GitError> {
    let header = repo.find_header(oid).map_err(|e| {
        GitError::Read(format!(
            "header for `{full}` at `{rev}` could not be read ({e})"
        ))
    })?;
    if header.size() > max_file_bytes {
        return Ok(LoadedBaseBlob {
            data: Vec::new(),
            oversized: Some(header.size()),
        });
    }
    let obj = repo.find_object(oid).map_err(|e| {
        GitError::Read(format!(
            "object for `{full}` at `{rev}` could not be read ({e})"
        ))
    })?;
    let size = obj.data.len() as u64;
    if size > max_file_bytes {
        return Ok(LoadedBaseBlob {
            data: Vec::new(),
            oversized: Some(size),
        });
    }
    Ok(LoadedBaseBlob {
        data: obj.data.clone(),
        oversized: None,
    })
}

/// Read the tree of `rev` (default `HEAD`) restricted to the scan directory.
/// `exclude_submodule` skips entries with gitlink mode; symlinks are skipped
/// as well.
pub fn read_base_snapshot(
    scan_root: &Path,
    rev: &str,
    max_file_bytes: u64,
) -> Result<BaseSnapshot, GitError> {
    let repo = gix::discover(scan_root).map_err(|e| {
        GitError::NotARepository(format!(
            "`{}` is not inside a Git worktree ({e})",
            scan_root.display()
        ))
    })?;
    let workdir = repo.workdir().map(|p| p.to_path_buf()).ok_or_else(|| {
        GitError::NotARepository(format!(
            "`{}` is a bare repository; a worktree is required",
            scan_root.display()
        ))
    })?;
    let scan_rel = rel_scan_dir(&workdir, scan_root)?;
    let spec = format!("{rev}^{{commit}}");
    let id = repo.rev_parse_single(spec.as_str()).map_err(|e| {
        let msg = e.to_string();
        if msg.contains("not found") || msg.contains("could not find") || msg.contains("no such") || msg.contains("unknown") || e.to_string().contains("Not") {
            GitError::MissingRevision(format!("`{rev}` does not resolve to a local commit in `{}` ({msg}); pass --base with an existing commit", workdir.display()))
        } else {
            GitError::MissingRevision(format!("`{rev}` does not resolve to a local commit in `{}` ({msg})", workdir.display()))
        }
    })?;
    let commit = repo
        .find_commit(id)
        .map_err(|e| GitError::NotACommit(format!("`{rev}` is not a commit object ({e})")))?;
    let commit_id = commit.id().to_string();
    let tree = commit
        .tree()
        .map_err(|e| GitError::Read(format!("tree of `{rev}` could not be read ({e})")))?;
    let entries = tree
        .traverse()
        .breadthfirst
        .files()
        .map_err(|e| GitError::Read(format!("tree of `{rev}` could not be traversed ({e})")))?;
    let mut files = Vec::new();
    let mut oversized = Vec::new();
    let mut skipped = 0u32;
    for rec in entries {
        if crate::cancel::requested() {
            break;
        }
        let mode = rec.mode;
        let full = rec.filepath.to_string();
        let full = full.replace('\\', "/");
        // Restrict to the scan directory.
        let rel = if scan_rel.is_empty() {
            full.clone()
        } else if let Some(rest) = full.strip_prefix(&format!("{scan_rel}/")) {
            rest.to_string()
        } else {
            continue;
        };
        if mode.is_tree() {
            continue;
        }
        if mode.is_commit() || mode.is_link() {
            skipped += 1;
            continue;
        }
        if !mode.is_blob() {
            continue;
        }
        // Read only the object header first so huge base blobs are never
        // materialized in memory just to be rejected later.
        let blob = load_base_blob(&repo, rec.oid, &full, rev, max_file_bytes)?;
        if let Some(size) = blob.oversized {
            oversized.push((rel, size));
            continue;
        }
        files.push(BaseFile {
            path: rel,
            bytes: blob.data,
        });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    oversized.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(BaseSnapshot {
        worktree_root: workdir,
        commit_id,
        files,
        oversized,
        skipped,
    })
}

/// Open the repository at `scan_root` and return its worktree root and
/// relative scan directory when `scan_root` is inside one.
pub fn worktree_info(scan_root: &Path) -> Result<(PathBuf, String), GitError> {
    let repo = gix::discover(scan_root).map_err(|e| {
        GitError::NotARepository(format!(
            "`{}` is not inside a Git worktree ({e})",
            scan_root.display()
        ))
    })?;
    let workdir = repo.workdir().map(|p| p.to_path_buf()).ok_or_else(|| {
        GitError::NotARepository(format!(
            "`{}` is a bare repository; a worktree is required",
            scan_root.display()
        ))
    })?;
    let rel = rel_scan_dir(&workdir, scan_root)?;
    Ok((workdir, rel))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_git_directory_is_reported() {
        let tmp = tempfile::tempdir().unwrap();
        let err = read_base_snapshot(tmp.path(), "HEAD", 2 * 1024 * 1024).unwrap_err();
        assert!(matches!(err, GitError::NotARepository(_)), "{err}");
    }
}
