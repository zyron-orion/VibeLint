//! File discovery, reading and safety checks.

use crate::config::Settings;
use crate::model::{Coverage, CoverageReason, Diagnostic};
use ignore::WalkBuilder;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Directory names that are always skipped (dependencies, build output, VCS).
pub const DEFAULT_SKIP_DIRS: &[&str] = &[
    "node_modules",
    "target",
    "vendor",
    "dist",
    "build",
    "coverage",
    "__pycache__",
    ".venv",
    "venv",
    ".tox",
    ".mypy_cache",
    ".pytest_cache",
    ".ruff_cache",
    ".gradle",
    ".git",
];
/// Additional tooling/cache directories skipped by default.
pub const EXTRA_SKIP_DIR_NAMES: &[&str] = &[
    "node_modules",
    "target",
    "coverage",
    "__pycache__",
    ".next",
    ".nuxt",
    ".turbo",
    ".cache",
    ".venv",
    "venv",
    ".tox",
    ".mypy_cache",
    ".pytest_cache",
    ".ruff_cache",
    ".gradle",
    ".git",
];
/// Directory names that are skipped as generated output.
pub const GENERATED_DIR_NAMES: &[&str] = &["dist", "build", "vendor"];

/// A file that was discovered and accepted for analysis.
#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// Result of discovery.
#[derive(Debug, Default)]
pub struct Discovered {
    /// Candidate source/manifest files with their bytes.
    pub files: Vec<SourceFile>,
    pub coverage: Coverage,
    pub diagnostics: Vec<Diagnostic>,
    /// Paths or directories (relative, with a trailing `/` for trees) that
    /// were skipped for policy reasons.
    pub excluded_paths: BTreeSet<String>,
}

/// True when a directory name is never descended into.
pub fn is_skipped_dir(name: &str) -> bool {
    EXTRA_SKIP_DIR_NAMES
        .iter()
        .any(|dir| dir.eq_ignore_ascii_case(name))
        || GENERATED_DIR_NAMES
            .iter()
            .any(|dir| dir.eq_ignore_ascii_case(name))
        || name.eq_ignore_ascii_case(".git")
}

/// Minified or generated file detection by name.
pub fn is_generated_file_name(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".min.js")
        || lower.ends_with(".min.mjs")
        || lower.ends_with(".min.cjs")
        || lower.ends_with(".min.css")
        || lower.ends_with(".bundle.js")
    {
        return Some("minified file");
    }
    // Generated Python/Python-stub and Java build output are covered by the
    // directory policy above (`__pycache__`, `build`, ...).
    if lower.ends_with("_pb2.py") || lower.ends_with("_pb2_grpc.py") {
        return Some("generated protobuf module");
    }
    if matches!(
        lower.as_str(),
        "package-lock.json" | "yarn.lock" | "pnpm-lock.yaml" | "npm-shrinkwrap.json"
    ) {
        return Some("generated lockfile");
    }
    None
}

fn rel_from(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let mut parts = Vec::new();
    for c in rel.components() {
        match c {
            std::path::Component::Normal(s) => parts.push(s.to_string_lossy().into_owned()),
            _ => return None,
        }
    }
    Some(parts.join("/"))
}

fn is_within(root: &Path, path: &Path) -> bool {
    path.starts_with(root)
}

/// File kinds we read: source files, manifests and a few config files.
pub fn is_relevant_file(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    let lower = name.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "go.mod"
            | "go.sum"
            | "pyproject.toml"
            | "setup.py"
            | "setup.cfg"
            | "pom.xml"
            | "build.gradle"
            | "build.gradle.kts"
            | "settings.gradle"
            | "settings.gradle.kts"
            | "cargo.toml"
            | "package.json"
            | "tsconfig.json"
            | "tsconfig.base.json"
            | "next.config.js"
            | "next.config.mjs"
            | "next.config.ts"
            | "next.config.cjs"
            | "vite.config.ts"
            | "vite.config.js"
            | "vite.config.mjs"
            | "vitest.config.ts"
            | "jest.config.js"
            | "jest.config.ts"
            | "jest.config.cjs"
            | "jest.config.mjs"
            | "babel.config.js"
            | "babel.config.json"
            | ".babelrc"
            | "webpack.config.js"
            | "webpack.config.ts"
            | "rollup.config.js"
            | "esbuild.config.js"
            | "postcss.config.js"
            | "postcss.config.cjs"
            | "tailwind.config.js"
            | "tailwind.config.ts"
            | "metro.config.js"
            | "angular.json"
    ) {
        return true;
    }
    let ext = lower.rsplit('.').next().unwrap_or("");
    matches!(
        ext,
        "rs" | "js"
            | "jsx"
            | "mjs"
            | "cjs"
            | "ts"
            | "tsx"
            | "mts"
            | "cts"
            | "py"
            | "pyi"
            | "go"
            | "java"
    )
}

/// Discover files under `root` honoring ignore files, default exclusions and
/// `settings.exclude`. `git_repo` is the worktree root in diff mode so that
/// `.gitignore` files between it and `root` apply.
pub fn discover(root: &Path, settings: &Settings, git_repo: Option<&Path>) -> Discovered {
    let mut out = Discovered::default();
    let mut candidates = walk_candidates(root, git_repo, &mut out);
    record_skips(root, &mut out);
    candidates.sort_by(|a, b| a.0.cmp(&b.0));
    candidates.dedup_by(|a, b| a.0 == b.0);
    for (rel, path) in candidates {
        if crate::cancel::requested() {
            break;
        }
        read_candidate(rel, path, settings, &mut out);
    }
    out.coverage.unsupported.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

fn walk_candidates(
    root: &Path,
    git_repo: Option<&Path>,
    out: &mut Discovered,
) -> Vec<(String, PathBuf)> {
    let root_canon = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let mut builder = WalkBuilder::new(root);
    builder
        .hidden(false)
        .parents(true)
        .follow_links(false)
        .git_ignore(true)
        .git_exclude(true)
        .git_global(false)
        .ignore(true)
        .require_git(false)
        .same_file_system(false);
    if git_repo.is_some() {
        // In diff mode also honor the worktree's `.ignore` files everywhere.
        builder.add_custom_ignore_filename(".ignore");
    }
    builder.filter_entry(|entry| {
        let name = entry.file_name().to_string_lossy();
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) && is_skipped_dir(&name) {
            return false;
        }
        !name.eq_ignore_ascii_case(".git")
    });

    let mut candidates: Vec<(String, PathBuf)> = Vec::new();
    {
        let mut walker = builder.build();
        for result in walker.by_ref() {
            if crate::cancel::requested() {
                break;
            }
            let entry = match result {
                Ok(e) => e,
                Err(err) => {
                    if let Some(rel) = ignore_error_path(&err).and_then(|p| rel_from(root, &p)) {
                        if let Some(io) = err.io_error() {
                            out.coverage.failed += 1;
                            out.diagnostics.push(
                                Diagnostic::error("io", format!("path could not be read: {io}"))
                                    .with_path(rel),
                            );
                        } else {
                            out.excluded_paths.insert(rel);
                        }
                    }
                    continue;
                }
            };
            if entry.depth() > 0 {
                collect_candidate(entry.path(), root, &root_canon, &mut candidates, out);
            }
        }
    }
    candidates
}

fn collect_candidate(
    path: &Path,
    root: &Path,
    root_canon: &Path,
    candidates: &mut Vec<(String, PathBuf)>,
    out: &mut Discovered,
) {
    let Some(rel) = rel_from(root, path) else {
        return;
    };
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return;
    };
    if meta.file_type().is_symlink() {
        out.excluded_paths.insert(rel);
        return;
    }
    if !meta.is_file() {
        return;
    }
    match std::fs::canonicalize(path) {
        Ok(canon) if is_within(root_canon, &canon) => candidates.push((rel, path.to_path_buf())),
        Ok(_) => {
            out.excluded_paths.insert(rel);
        }
        Err(e) => {
            out.coverage.failed += 1;
            out.coverage.unsupported.push(CoverageReason {
                path: rel.clone(),
                reason: format!("could not resolve path: {e}"),
            });
            out.diagnostics.push(
                Diagnostic::error("unreadable", format!("file could not be resolved: {e}"))
                    .with_path(rel),
            );
        }
    }
}

/// Default-skipped directories under `root` (top-level and one level down),
pub fn skipped_dirs_under(root: &Path) -> Vec<(String, PathBuf)> {
    let mut skip_dirs: Vec<(String, PathBuf)> = DEFAULT_SKIP_DIRS
        .iter()
        .map(|d| (d.to_string(), root.join(d)))
        .filter(|(_, p)| {
            std::fs::symlink_metadata(p)
                .map(|m| m.is_dir() && !m.file_type().is_symlink())
                .unwrap_or(false)
        })
        .collect();
    if let Ok(rd) = std::fs::read_dir(root) {
        for ent in rd.flatten() {
            if crate::cancel::requested() {
                break;
            }
            let name = ent.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if ent.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                for d in DEFAULT_SKIP_DIRS {
                    let p = ent.path().join(d);
                    if std::fs::symlink_metadata(&p)
                        .map(|m| m.is_dir() && !m.file_type().is_symlink())
                        .unwrap_or(false)
                    {
                        skip_dirs.push((format!("{name}/{d}"), p));
                    }
                }
            }
        }
    }
    skip_dirs
}

fn record_skips(root: &Path, out: &mut Discovered) {
    // Default-skipped directories are not visited by the walker: count their
    // files (top-level and one level down, e.g. a workspace member's target/).
    let skip_dirs = skipped_dirs_under(root);
    for (label, p) in &skip_dirs {
        let n = count_files_limited(p, 50_000);
        out.coverage.excluded += n;
        out.excluded_paths.insert(format!("{label}/"));
        if n > 0 || DEFAULT_SKIP_DIRS.contains(&label.as_str()) {
            out.diagnostics.push(
                Diagnostic::warning(
                    "default-skip",
                    format!("directory `{label}/` is excluded by default ({n} file(s) skipped)"),
                )
                .with_path(format!("{label}/")),
            );
        }
    }
}
fn read_candidate(rel: String, path: PathBuf, settings: &Settings, out: &mut Discovered) {
    if settings.is_excluded(&rel) {
        out.coverage.excluded += 1;
        out.excluded_paths.insert(rel);
        return;
    }
    if let Some(reason) = skipped_by_default_policy(&rel) {
        out.coverage.excluded += 1;
        out.excluded_paths.insert(rel.clone());
        out.coverage.unsupported.push(CoverageReason {
            path: rel.clone(),
            reason: reason.to_string(),
        });
        out.diagnostics.push(Diagnostic::warning("default-skip", format!("file excluded by default policy: {reason}; rename it or adjust the configuration if it must be analyzed")).with_path(rel.clone()));
        return;
    }
    if !is_relevant_file(&rel) {
        out.coverage.unsupported.push(CoverageReason {
            path: rel,
            reason: "not a supported source or manifest file".to_string(),
        });
        return;
    }
    read_source(rel, path, settings, out);
}
fn read_source(rel: String, path: PathBuf, settings: &Settings, out: &mut Discovered) {
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(m) => m,
        Err(e) => {
            out.coverage.failed += 1;
            out.coverage.unsupported.push(CoverageReason {
                path: rel.clone(),
                reason: format!("could not be read: {e}"),
            });
            out.diagnostics.push(
                Diagnostic::error("unreadable", format!("file could not be read: {e}"))
                    .with_path(rel),
            );
            return;
        }
    };
    if meta.file_type().is_symlink() || !meta.is_file() {
        return;
    }
    if meta.len() > settings.max_file_bytes {
        out.coverage.failed += 1;
        out.excluded_paths.insert(rel.clone());
        out.coverage.unsupported.push(CoverageReason {
            path: rel.clone(),
            reason: format!(
                "file is {} bytes, above max_file_bytes ({}): in-scope file could not be analyzed",
                meta.len(),
                settings.max_file_bytes
            ),
        });
        out.diagnostics.push(Diagnostic::error("oversized", format!("in-scope source file is {} bytes, above max_file_bytes ({}); it was not analyzed", meta.len(), settings.max_file_bytes)).with_path(rel));
        return;
    }
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => {
            out.coverage.failed += 1;
            out.coverage.unsupported.push(CoverageReason {
                path: rel.clone(),
                reason: format!("could not be read: {e}"),
            });
            out.diagnostics.push(
                Diagnostic::error("unreadable", format!("file could not be read: {e}"))
                    .with_path(rel),
            );
            return;
        }
    };
    if bytes.len() as u64 > settings.max_file_bytes {
        out.coverage.failed += 1;
        out.excluded_paths.insert(rel.clone());
        out.coverage.unsupported.push(CoverageReason {
            path: rel.clone(),
            reason: format!(
                "file grew above max_file_bytes ({} bytes): in-scope file could not be analyzed",
                bytes.len()
            ),
        });
        out.diagnostics.push(
            Diagnostic::error(
                "oversized",
                "in-scope source file grew above max_file_bytes while reading; it was not analyzed",
            )
            .with_path(rel),
        );
        return;
    }
    if is_binary(&bytes) {
        out.coverage.failed += 1;
        out.coverage.unsupported.push(CoverageReason {
            path: rel.clone(),
            reason: "binary data in a source file".to_string(),
        });
        out.diagnostics.push(
            Diagnostic::error("binary", "file contains binary data and was not analyzed")
                .with_path(rel),
        );
        return;
    }
    out.files.push(SourceFile { path: rel, bytes });
}
fn ignore_error_path(err: &ignore::Error) -> Option<PathBuf> {
    match err {
        ignore::Error::WithPath { path, .. } => Some(path.clone()),
        ignore::Error::WithDepth { err, .. } | ignore::Error::WithLineNumber { err, .. } => {
            ignore_error_path(err)
        }
        _ => None,
    }
}

/// Policy exclusions applied by default (generated output, minified files).
pub fn skipped_by_default_policy(rel: &str) -> Option<&'static str> {
    let parts: Vec<&str> = rel.split('/').collect();
    let name = *parts.last().unwrap_or(&rel);
    for p in parts.iter().take(parts.len().saturating_sub(1)) {
        if EXTRA_SKIP_DIR_NAMES
            .iter()
            .any(|dir| dir.eq_ignore_ascii_case(p))
        {
            return Some("default exclusion: dependency or tooling directory");
        }
        if GENERATED_DIR_NAMES
            .iter()
            .any(|dir| dir.eq_ignore_ascii_case(p))
        {
            return Some("default exclusion: generated output directory (dist/build/vendor)");
        }
    }
    if let Some(reason) = is_generated_file_name(name) {
        return Some(reason);
    }
    None
}

fn count_files_limited(dir: &Path, limit: u32) -> u32 {
    let mut n = 0u32;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        if n >= limit {
            break;
        }
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            if crate::cancel::requested() {
                break;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push(e.path());
            } else if ft.is_file() {
                n += 1;
                if n >= limit {
                    break;
                }
            }
        }
    }
    n
}

/// Binary sniff: NUL byte in the first 8 KiB.
pub fn is_binary(bytes: &[u8]) -> bool {
    let probe = &bytes[..bytes.len().min(8192)];
    probe.contains(&0)
}

/// Build a language-count map for coverage.
pub fn language_counts(files: &[(String, crate::model::Language)]) -> BTreeMap<String, u32> {
    let mut map = BTreeMap::new();
    for (_, lang) in files {
        *map.entry(lang.as_str().to_string()).or_insert(0) += 1;
    }
    map
}
