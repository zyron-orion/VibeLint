//! Shared analysis entry points used by both the CLI (`scan`/`diff`) and the
//! local MCP server.
//!
//! Each operation is split into a *plan* phase (discovery, settings-dependent
//! listing, Git base snapshot — cheap, no parsing) and a *finish* phase
//! (parsing, rules, report assembly). The CLI checks its output path between
//! the two phases; the MCP server uses the same functions so CLI JSON and MCP
//! results are produced by exactly the same pipeline.

use crate::config::Settings;
use crate::discover::{self, Discovered, SourceFile};
use crate::git;
use crate::model::*;
use crate::pipeline::{analyze_sources, run_rules};
use crate::report;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Scan
// ---------------------------------------------------------------------------

/// Result of the discovery phase of a scan.
pub struct ScanPlan {
    pub files: Vec<SourceFile>,
    pub excluded: BTreeSet<String>,
    pub coverage: Coverage,
    pub diagnostics: Vec<Diagnostic>,
}

impl ScanPlan {
    /// Root-relative paths of the discovered input files (for output-path
    /// protection).
    pub fn inputs(&self) -> BTreeSet<String> {
        self.files.iter().map(|f| f.path.clone()).collect()
    }
    pub fn file_count(&self) -> usize {
        self.files.len()
    }
}

/// Discover the working tree under `root` (ignore rules, exclusions, default
/// skip policy, generated/minified checks).
pub fn plan_scan(root: &Path, settings: &Settings) -> ScanPlan {
    let disc = discover::discover(root, settings, None);
    ScanPlan {
        files: disc.files,
        excluded: disc.excluded_paths,
        coverage: disc.coverage,
        diagnostics: disc.diagnostics,
    }
}

/// Parse, run rules and build the typed scan report from a plan.
pub fn finish_scan(
    plan: ScanPlan,
    settings: Settings,
    only: Option<&[Category]>,
    threads: Option<usize>,
) -> Report {
    let side = analyze_sources(
        plan.files,
        plan.excluded,
        plan.coverage,
        plan.diagnostics,
        settings,
        threads,
    );
    let findings = run_rules(&side, only);
    let mut diagnostics = side.diagnostics.clone();
    diagnostics.extend(findings.diagnostics.iter().cloned());
    diagnostics.sort_by(|a, b| {
        (
            a.level == SeverityKind::Error,
            &a.code,
            a.path.as_deref().unwrap_or(""),
            &a.message,
        )
            .cmp(&(
                b.level == SeverityKind::Error,
                &b.code,
                b.path.as_deref().unwrap_or(""),
                &b.message,
            ))
    });
    diagnostics.dedup_by(|a, b| a.code == b.code && a.message == b.message && a.path == b.path);
    let health = crate::health::score_health(
        &side.health_metrics,
        &side.coverage,
        &findings.findings,
        only,
        0,
    );
    report::build_scan_report(
        findings.findings,
        only,
        side.coverage.clone(),
        diagnostics,
        Some(health),
    )
}

// ---------------------------------------------------------------------------
// Diff
// ---------------------------------------------------------------------------

/// Why a diff could not be planned.
#[derive(Debug, Clone)]
pub enum DiffError {
    /// The directory is not inside a Git worktree.
    NotGit(String),
    /// The base revision does not resolve to a local commit.
    MissingRevision(String),
    /// The base revision resolves, but not to a commit.
    NotACommit(String),
    /// The repository could not be read.
    Read(String),
}

impl DiffError {
    pub fn message(&self) -> String {
        match self {
            DiffError::NotGit(m) => format!("diff requires a local Git worktree: {m}"),
            DiffError::MissingRevision(m) => m.clone(),
            DiffError::NotACommit(m) => m.clone(),
            DiffError::Read(m) => format!("Git object could not be read: {m}"),
        }
    }
    pub fn hint(&self) -> &'static str {
        match self {
            DiffError::NotGit(_) => {
                "run `vibelint scan .` for a plain scan, or run diff inside a Git worktree"
            }
            DiffError::MissingRevision(_) => {
                "pass --base with an existing local commit (for example HEAD or a branch name); nothing was scanned"
            }
            DiffError::NotACommit(_) => "pass --base with a commit revision",
            DiffError::Read(_) => "check that the repository is readable",
        }
    }
    pub fn from_git(e: git::GitError) -> Self {
        match e {
            git::GitError::NotARepository(m) => DiffError::NotGit(m),
            git::GitError::MissingRevision(m) => DiffError::MissingRevision(m),
            git::GitError::NotACommit(m) => DiffError::NotACommit(m),
            git::GitError::Read(m) => DiffError::Read(m),
        }
    }
}

/// Result of the planning phase of a diff: the local base snapshot has been
/// read (never fetched or checked out) and both sides are ready to analyze.
pub struct DiffPlan {
    pub worktree_root: PathBuf,
    pub scan_rel: String,
    /// Full commit id of the resolved base revision.
    pub base_commit: String,
    pub base_files: Vec<SourceFile>,
    pub base_excluded: BTreeSet<String>,
    pub base_coverage: Coverage,
    pub base_diagnostics: Vec<Diagnostic>,
    pub with_base: CurrentSide,
}

/// Current-side discovery results.
pub struct CurrentSide {
    pub files: Vec<SourceFile>,
    pub excluded: BTreeSet<String>,
    pub coverage: Coverage,
    pub diagnostics: Vec<Diagnostic>,
}

impl DiffPlan {
    pub fn current_file_count(&self) -> usize {
        self.with_base.files.len()
    }
    pub fn base_file_count(&self) -> usize {
        self.base_files.len()
    }
    /// Root-relative paths of all discovered input files (for output-path
    /// protection).
    pub fn inputs(&self) -> BTreeSet<String> {
        self.with_base
            .files
            .iter()
            .map(|f| f.path.clone())
            .collect()
    }
}

/// Validate the Git worktree and base revision and collect both sides'
/// file lists. No revision is fetched or checked out.
pub fn plan_diff(root: &Path, base: &str, settings: &Settings) -> Result<DiffPlan, DiffError> {
    let (worktree_root, scan_rel) = git::worktree_info(root).map_err(DiffError::from_git)?;
    let base_snap = git::read_base_snapshot(root, base, settings.max_file_bytes)
        .map_err(DiffError::from_git)?;
    let disc: Discovered = discover::discover(root, settings, Some(&worktree_root));
    let protected: BTreeSet<String> = disc.files.iter().map(|f| f.path.clone()).collect();
    let (base_files, base_excluded, base_cov, base_diags) = filter_base(
        root,
        &worktree_root,
        &scan_rel,
        settings,
        &base_snap,
        &protected,
    );
    Ok(DiffPlan {
        worktree_root,
        scan_rel,
        base_commit: base_snap.commit_id.clone(),
        base_files,
        base_excluded,
        base_coverage: base_cov,
        base_diagnostics: base_diags,
        with_base: CurrentSide {
            files: disc.files,
            excluded: disc.excluded_paths,
            coverage: disc.coverage,
            diagnostics: disc.diagnostics,
        },
    })
}

/// Parse both sides, run rules and build the typed diff report.
pub fn finish_diff(
    plan: DiffPlan,
    base_label: &str,
    settings: Settings,
    only: Option<&[Category]>,
    threads: Option<usize>,
) -> Report {
    let cur_disc = plan.with_base;
    let base_side = analyze_sources(
        plan.base_files,
        plan.base_excluded,
        plan.base_coverage.clone(),
        plan.base_diagnostics,
        settings.clone(),
        threads,
    );
    let cur_side = analyze_sources(
        cur_disc.files,
        cur_disc.excluded,
        cur_disc.coverage,
        cur_disc.diagnostics,
        settings,
        threads,
    );
    let base_rules = run_rules(&base_side, only);
    let cur_rules = run_rules(&cur_side, only);
    let base_findings = base_rules.findings;
    let cur_findings = cur_rules.findings;
    let mut base_diags = base_side.diagnostics.clone();
    base_diags.extend(base_rules.diagnostics.iter().cloned());
    let mut cur_diags = cur_side.diagnostics.clone();
    cur_diags.extend(cur_rules.diagnostics.iter().cloned());
    let (report, _unknown) = report::build_diff_report(
        &base_side,
        &cur_side,
        base_label,
        base_findings,
        cur_findings,
        only,
        &base_side.coverage,
        &cur_side.coverage,
        base_diags,
        cur_diags,
    );
    report
}

fn ignored_files_under(worktree_root: &Path, scan_root: &Path, scan_rel: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut dir = scan_root.to_path_buf();
    loop {
        for name in [".gitignore", ".ignore"] {
            let p = dir.join(name);
            let regular = std::fs::symlink_metadata(&p)
                .map(|m| m.file_type().is_file())
                .unwrap_or(false);
            if regular {
                out.push(p);
            }
        }
        if dir == worktree_root {
            break;
        }
        match dir.parent() {
            Some(p) if p.starts_with(worktree_root) => dir = p.to_path_buf(),
            _ => break,
        }
    }
    collect_nested_ignores(scan_root, &mut out);
    let _ = scan_rel;
    out.sort();
    out
}

fn collect_nested_ignores(scan_root: &Path, out: &mut Vec<PathBuf>) {
    let mut stack = vec![scan_root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            if ft.is_dir() {
                if discover::is_skipped_dir(&name) {
                    continue;
                }
                stack.push(e.path());
            } else if name == ".gitignore" || name == ".ignore" {
                let p = e.path();
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
    }
}

fn base_path_skipped(
    ignores: &ignore::gitignore::Gitignore,
    relative_root: &Path,
    tracked: &BTreeSet<String>,
    settings: &Settings,
    path: &str,
) -> bool {
    let ignored = ignores
        .matched_path_or_any_parents(relative_root.join(path), false)
        .is_ignore();
    (ignored && !tracked.contains(path))
        || settings.is_excluded(path)
        || discover::skipped_by_default_policy(path).is_some()
}

fn base_unrelated(coverage: &mut Coverage, path: &str) -> bool {
    if discover::is_relevant_file(path) {
        return false;
    }
    coverage.unsupported.push(CoverageReason {
        path: path.to_string(),
        reason: "not a supported source or manifest file".to_string(),
    });
    true
}

fn record_base_oversized(
    coverage: &mut Coverage,
    diagnostics: &mut Vec<Diagnostic>,
    path: &str,
    size: u64,
    max: u64,
) {
    coverage.failed += 1;
    coverage.unsupported.push(CoverageReason {
        path: path.to_string(),
        reason: format!(
            "file is {size} bytes, above max_file_bytes ({max}): in-scope file could not be analyzed"
        ),
    });
    diagnostics.push(
        Diagnostic::error(
            "oversized",
            format!(
                "in-scope source file is {size} bytes, above max_file_bytes ({max}); it was not analyzed"
            ),
        )
        .with_path(path.to_string()),
    );
}

fn record_base_binary(coverage: &mut Coverage, diagnostics: &mut Vec<Diagnostic>, path: &str) {
    coverage.failed += 1;
    coverage.unsupported.push(CoverageReason {
        path: path.to_string(),
        reason: "binary data in a source file".to_string(),
    });
    diagnostics.push(
        Diagnostic::error("binary", "file contains binary data and was not analyzed")
            .with_path(path.to_string()),
    );
}

fn filter_base(
    root: &Path,
    worktree_root: &Path,
    scan_rel: &str,
    settings: &Settings,
    snapshot: &git::BaseSnapshot,
    tracked: &BTreeSet<String>,
) -> (Vec<SourceFile>, BTreeSet<String>, Coverage, Vec<Diagnostic>) {
    let mut builder = ignore::gitignore::GitignoreBuilder::new(".");
    for path in ignored_files_under(worktree_root, root, scan_rel) {
        builder.add(path);
    }
    let ignores = builder
        .build()
        .unwrap_or_else(|_| ignore::gitignore::Gitignore::empty());
    let mut files = Vec::new();
    let mut skipped = BTreeSet::new();
    let mut coverage = Coverage {
        excluded: snapshot.skipped,
        ..Default::default()
    };
    let mut diagnostics = Vec::new();
    // Match the current-side discovery policy so non-source blobs in the base
    // commit (images, docs, generated outputs) are never decoded or parsed.
    let relative_root = Path::new(scan_rel);
    for f in &snapshot.files {
        if base_path_skipped(&ignores, relative_root, tracked, settings, &f.path) {
            skipped.insert(f.path.clone());
            continue;
        }
        if base_unrelated(&mut coverage, &f.path) {
            continue;
        }
        if f.bytes.len() as u64 > settings.max_file_bytes {
            record_base_oversized(
                &mut coverage,
                &mut diagnostics,
                &f.path,
                f.bytes.len() as u64,
                settings.max_file_bytes,
            );
            continue;
        }
        if discover::is_binary(&f.bytes) {
            record_base_binary(&mut coverage, &mut diagnostics, &f.path);
            continue;
        }
        files.push(SourceFile {
            path: f.path.clone(),
            bytes: f.bytes.clone(),
        });
    }
    for (path, size) in &snapshot.oversized {
        if base_path_skipped(&ignores, relative_root, tracked, settings, path) {
            skipped.insert(path.clone());
            continue;
        }
        if base_unrelated(&mut coverage, path) {
            continue;
        }
        record_base_oversized(
            &mut coverage,
            &mut diagnostics,
            path,
            *size,
            settings.max_file_bytes,
        );
    }
    coverage.excluded += skipped.len() as u32;
    (files, skipped, coverage, diagnostics)
}
