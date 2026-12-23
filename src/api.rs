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
    pub scope: crate::scope::ScopeSummary,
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

/// Additive archive metadata used by both eager plans and streaming plans.
fn archive_metadata_parts(
    info: &crate::archive::ArchiveInfo,
    skipped: &[crate::archive::ArchiveSkip],
) -> (u64, Vec<CoverageReason>, Vec<Diagnostic>) {
    let mut unsupported = Vec::with_capacity(skipped.len());
    for entry in skipped {
        unsupported.push(CoverageReason {
            path: entry.path.clone(),
            reason: format!("archive: {}", entry.reason),
        });
    }
    let mut diagnostics = Vec::new();
    let warning_count = info.warnings.len();
    diagnostics.push(Diagnostic::warning(
        "archive",
        format!(
            "archive `{}` ({}) extracted safely: {} file(s), {} directorie(s), {} skipped entrie(s); metadata was verified while streaming",
            info.archive_name,
            info.format,
            info.files,
            info.directories,
            skipped.len()
        ),
    ));
    for warning in info.warnings.iter().take(50) {
        diagnostics.push(Diagnostic::warning("archive-entry", warning.clone()));
    }
    if warning_count > 50 {
        diagnostics.push(Diagnostic::warning(
            "archive-entry",
            format!(
                "{} additional archive warnings were omitted from diagnostics; see archive coverage entries",
                warning_count - 50
            ),
        ));
    }
    (skipped.len() as u64, unsupported, diagnostics)
}

/// Add archive-level skipped entries and summary diagnostics to a scan plan.
/// Archive metadata paths are original archive-relative paths; temporary
/// extraction paths are never included.
pub fn apply_archive_metadata(
    plan: &mut ScanPlan,
    info: &crate::archive::ArchiveInfo,
    skipped: &[crate::archive::ArchiveSkip],
) {
    let (excluded, unsupported, diagnostics) = archive_metadata_parts(info, skipped);
    plan.coverage.excluded += excluded as u32;
    plan.coverage.unsupported.extend(unsupported);
    plan.diagnostics.extend(diagnostics);
}

/// Metadata-only streaming scan plan. Candidates are read and parsed in
/// bounded batches after output-path checks and cache lookup.
pub struct StreamScanPlan {
    pub syntax_policy: Option<crate::cache::CachePolicy>,
    pub candidates: Vec<(String, PathBuf, u64)>,
    pub excluded: BTreeSet<String>,
    pub coverage: Coverage,
    pub diagnostics: Vec<Diagnostic>,
    pub root_name: String,
    pub scope: crate::scope::ScopeSummary,
    pub root_path: Option<PathBuf>,
}

impl StreamScanPlan {
    pub fn inputs(&self) -> BTreeSet<String> {
        self.candidates.iter().map(|c| c.0.clone()).collect()
    }
    pub fn file_count(&self) -> usize {
        self.candidates.len()
    }
    pub fn apply_archive_metadata(
        &mut self,
        info: &crate::archive::ArchiveInfo,
        skipped: &[crate::archive::ArchiveSkip],
    ) {
        let (excluded, unsupported, diagnostics) = archive_metadata_parts(info, skipped);
        self.coverage.excluded += excluded as u32;
        self.coverage.unsupported.extend(unsupported);
        self.diagnostics.extend(diagnostics);
    }
}

/// Discover candidates for the streaming scan path (metadata only; no file
/// contents are read yet).
pub fn plan_scan_stream(root: &Path, settings: &Settings) -> StreamScanPlan {
    crate::progress::emit_message("discovering", "walking the project tree");
    let found = discover::discover_candidates(root, settings, None);
    let count = found.candidates.len() as u64;
    let scope = found.scope.clone();
    let (candidates, excluded, coverage, diagnostics) = crate::pipeline::stream_candidates(found);
    crate::progress::emit("indexing", count, Some(count), None);
    let root_name = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "project".to_string());
    StreamScanPlan {
        syntax_policy: None,
        candidates,
        excluded,
        coverage,
        diagnostics,
        root_name,
        scope,
        root_path: Some(root.to_path_buf()),
    }
}

/// Default memory budget for streaming batches (64 MiB unless overridden).
pub fn memory_budget_bytes(cli_mb: Option<u64>) -> usize {
    if let Some(mb) = cli_mb {
        return (mb.clamp(8, 4096) * 1024 * 1024) as usize;
    }
    if let Ok(v) = std::env::var("VIBELINT_MEMORY_MB") {
        if let Ok(mb) = v.trim().parse::<u64>() {
            return (mb.clamp(8, 4096) * 1024 * 1024) as usize;
        }
    }
    64 * 1024 * 1024
}

fn only_key(only: Option<&[Category]>) -> String {
    match only {
        None => "*".to_string(),
        Some(list) => {
            let mut names: Vec<&str> = list.iter().map(|c| c.as_str()).collect();
            names.sort_unstable();
            names.join(",")
        }
    }
}

/// Content-addressed key for a whole-report cache entry. Includes tool and
/// schema versions, settings, category filter, discovery metadata and a
/// parallel streaming hash of candidate contents.
pub fn stream_cache_key(
    plan: &StreamScanPlan,
    settings: &Settings,
    only: Option<&[Category]>,
    threads: Option<usize>,
    memory_budget_bytes: usize,
) -> String {
    let workers = threads.unwrap_or_else(|| {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .min(8)
    });
    let content = crate::cache::hash_candidates(&plan.candidates, settings.max_file_bytes, workers);
    let mut h = blake3::Hasher::new();
    h.update(b"vibelint-scan-cache-v3\0");
    h.update(env!("CARGO_PKG_VERSION").as_bytes());
    h.update(b"\0");
    h.update(crate::pipeline::SCHEMA_VERSION.as_bytes());
    h.update(b"\0");
    h.update(crate::cache::settings_fingerprint(settings).as_bytes());
    h.update(b"\0only:");
    h.update(only_key(only).as_bytes());
    h.update(b"\0budget:");
    h.update(&(memory_budget_bytes as u64).to_le_bytes());
    h.update(b"\0root:");
    h.update(plan.root_name.as_bytes());
    h.update(b"\0content:");
    h.update(content.as_bytes());
    h.update(b"\0meta:");
    h.update(
        &serde_json::to_vec(&(
            &plan.coverage,
            &plan.diagnostics,
            &plan.excluded,
            &plan.scope,
        ))
        .unwrap_or_default(),
    );
    h.finalize().to_hex().as_str()[..40].to_string()
}

/// Summarize generated/minified/bundled/third-party source classes.
pub fn generated_summary_for(
    side: &crate::pipeline::SideAnalysis,
    tagged_findings: u32,
) -> GeneratedSummary {
    let mut s = GeneratedSummary {
        mode: side.settings.generated_mode.as_str().to_string(),
        separate_findings_tagged: tagged_findings,
        ..Default::default()
    };
    for (path, class) in &side.source_classes {
        let lines = side.logical_lines_by_file.get(path).copied().unwrap_or(0);
        match class {
            discover::SourceClass::Authored => {
                s.authored += 1;
                s.authored_lines += lines;
            }
            discover::SourceClass::Generated => {
                s.generated += 1;
                s.generated_lines += lines;
            }
            discover::SourceClass::Minified => {
                s.minified += 1;
                s.minified_lines += lines;
            }
            discover::SourceClass::Bundled => {
                s.bundled += 1;
                s.bundled_lines += lines;
            }
            discover::SourceClass::ThirdParty => {
                s.third_party += 1;
                s.third_party_lines += lines;
            }
        }
    }
    s
}

/// Resolve the report from the streaming plan. Returns `(report, stats)`.
pub fn finish_scan_stream(
    plan: StreamScanPlan,
    settings: Settings,
    only: Option<&[Category]>,
    threads: Option<usize>,
    memory_bytes: usize,
) -> Report {
    crate::progress::emit_message("reading", "reading and parsing files in bounded batches");
    let root_name = plan.root_name.clone();
    let scope = plan.scope.clone();
    let root_path = plan.root_path.clone();
    let input = crate::pipeline::StreamScanInput {
        syntax_policy: plan.syntax_policy,
        candidates: plan.candidates,
        excluded_paths: plan.excluded,
        coverage: plan.coverage,
        diagnostics: plan.diagnostics,
    };
    let (side, stats) = crate::pipeline::analyze_streaming(input, settings, threads, memory_bytes);
    let mut report = finish_side(side, only, Some(&stats), Some(&root_name), Some(scope));
    if let Some(root) = root_path.as_deref() {
        attach_snippets(&mut report, root);
    }
    report
}

/// Read at most 12 lines around each finding location for local display and
/// for explicitly selected AI context. Bounded to 120 findings and 160 KB.
fn attach_snippets(report: &mut Report, root: &Path) {
    use std::io::{Read, Seek, SeekFrom};
    let canonical_root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let mut budget: usize = 160 * 1024;
    let mut attached = 0usize;
    for f in &report.findings {
        if attached >= 120 || budget == 0 {
            break;
        }
        let rel = &f.location.path;
        if rel.contains("..") || rel.starts_with('/') || crate::paths::has_drive_prefix(rel) {
            continue;
        }
        let path = root.join(rel.replace('\\', "/"));
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.file_type().is_file()
            || meta.file_type().is_symlink()
            || meta.len() > 2 * 1024 * 1024
        {
            continue;
        }
        let Ok(canon) = std::fs::canonicalize(&path) else {
            continue;
        };
        if !canon.starts_with(&canonical_root) {
            continue;
        }
        let Ok(mut file) = std::fs::File::open(&canon) else {
            continue;
        };
        let start = f.location.line.saturating_sub(5).max(1);
        let mut offset = 0u64;
        if start > 1 {
            // Locate the byte offset of the start line without loading a
            // multi-megabyte file in one allocation.
            let mut buf = [0u8; 16 * 1024];
            let mut line = 1u32;
            'seek: loop {
                let n = match file.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(_) => break,
                };
                for (i, b) in buf[..n].iter().enumerate() {
                    if *b == b'\n' {
                        line += 1;
                        if line == start {
                            offset += i as u64 + 1;
                            break 'seek;
                        }
                    }
                }
                offset += n as u64;
            }
        }
        if file.seek(SeekFrom::Start(offset)).is_err() {
            continue;
        }
        let mut raw = Vec::new();
        if file.take(4096).read_to_end(&mut raw).is_err() {
            continue;
        }
        let text = String::from_utf8_lossy(&raw);
        let mut lines: Vec<String> = text
            .lines()
            .take(12)
            .map(|l| {
                let mut s: String = l.chars().take(240).collect();
                if l.chars().count() > 240 {
                    s.push('…');
                }
                s
            })
            .collect();
        let truncated = text.lines().count() > 12 || text.len() >= 4096;
        if lines.is_empty() {
            continue;
        }
        let size: usize = lines.iter().map(|l| l.len() + 1).sum();
        if size > budget {
            break;
        }
        budget -= size;
        lines.shrink_to_fit();
        report.snippets.insert(
            f.id.clone(),
            CodeSnippet {
                path: rel.clone(),
                language: crate::discover::detect_language_name(rel).to_string(),
                start_line: start,
                lines,
                truncated,
            },
        );
        attached += 1;
    }
}

/// Build the typed scan report from an analyzed side (shared by eager and
/// streaming scans).
fn finish_side(
    side: crate::pipeline::SideAnalysis,
    only: Option<&[Category]>,
    stats: Option<&crate::pipeline::StreamStats>,
    root_name: Option<&str>,
    scope: Option<crate::scope::ScopeSummary>,
) -> Report {
    crate::progress::emit_message(
        "analyzing",
        "running duplicate, dead-code, complexity and dependency rules",
    );
    let settings = side.settings.clone();
    let mut findings = run_rules(&side, only);
    let ignored = filter_ignored(&mut findings.findings, &settings.ignore);
    let tagged = tag_generated_findings(&mut findings.findings, &side, &settings);
    let mut diagnostics = side.diagnostics.clone();
    diagnostics.extend(findings.diagnostics.iter().cloned());
    if ignored > 0 {
        diagnostics.push(Diagnostic::warning(
            "ignored-findings",
            format!(
                "{ignored} finding(s) suppressed by ignore selectors: {}",
                settings.ignore.join(", ")
            ),
        ));
    }
    if tagged > 0 {
        diagnostics.push(Diagnostic::warning(
            "generated-separate",
            format!(
                "{tagged} finding(s) are in generated/minified/third-party files; they are tagged with source-class evidence and excluded from the authored-project health score"
            ),
        ));
    }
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
    let health_findings: Vec<Finding> = findings
        .findings
        .iter()
        .filter(|f| !f.evidence.iter().any(|e| e.kind == "source-class"))
        .cloned()
        .collect();
    let mut health = crate::health::score_health(
        &side.health_metrics,
        &side.coverage,
        &health_findings,
        only,
        0,
    );
    if tagged > 0 {
        health.notes.push(format!(
            "{tagged} generated/minified/third-party finding(s) are excluded from the authored-project health score."
        ));
    }
    let projects = crate::projects::build_projects(&side, &findings.findings, only, root_name);
    let generated_summary = Some(generated_summary_for(&side, tagged));
    let cov = &side.coverage;
    let analyzed = cov.analyzed as f64;
    let failed = cov.failed as f64;
    let excluded = cov.excluded as f64;
    let discovered = analyzed + failed + excluded;
    let in_scope = analyzed + failed;
    let scan_stats = stats.map(|st| ScanStats {
        candidate_files: st.candidate_files as u64,
        analyzed_files: cov.analyzed as u64,
        excluded_files: cov.excluded as u64,
        failed_files: cov.failed as u64,
        source_bytes_loaded: st.bytes_loaded,
        batches: st.batches,
        memory_budget_bytes: st.memory_budget_bytes,
        max_batch_bytes: st.max_batch_bytes,
        analysis_coverage_ratio: if discovered > 0.0 {
            (analyzed / discovered * 1000.0).round() / 1000.0
        } else {
            0.0
        },
        failed_ratio: if in_scope > 0.0 {
            (failed / in_scope * 1000.0).round() / 1000.0
        } else {
            0.0
        },
        elapsed_ms: st.elapsed_ms,
        files_per_second: if st.elapsed_ms > 0 {
            ((st.candidate_files as f64 / (st.elapsed_ms as f64 / 1000.0)) * 10.0).round() / 10.0
        } else {
            0.0
        },
    });
    let mut report = report::build_scan_report_extended(
        findings.findings,
        only,
        side.coverage.clone(),
        diagnostics,
        Some(health),
        projects,
        generated_summary,
        scan_stats,
    );
    report.scope = scope;
    report
}

/// Drop findings matched by rule ID (`CPLX001`), finding ID (`VL-...`) or a
/// `<RULE>:<path-prefix>` selector. Returns the number removed.
pub fn filter_ignored(findings: &mut Vec<Finding>, ignore: &[String]) -> usize {
    if ignore.is_empty() {
        return 0;
    }
    let before = findings.len();
    findings.retain(|f| {
        !ignore.iter().any(|raw| {
            let sel = raw.trim();
            if sel.is_empty() {
                return false;
            }
            if sel == f.rule_id || sel == f.id || sel == f.compute_id() {
                return true;
            }
            let mut probe = f.clone();
            crate::report::annotate_for_matching(&mut probe);
            if sel == probe.compute_id() {
                return true;
            }
            match sel.split_once(':') {
                Some((rule, prefix)) if rule == f.rule_id => {
                    f.location.path.starts_with(prefix.trim_start_matches('/'))
                }
                _ => false,
            }
        })
    });
    before - findings.len()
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
        scope: disc.scope,
    }
}

fn tag_generated_findings(
    findings: &mut [Finding],
    side: &crate::pipeline::SideAnalysis,
    settings: &Settings,
) -> u32 {
    if settings.generated_mode != crate::config::GeneratedMode::Separate {
        return 0;
    }
    let mut tagged = 0u32;
    for f in findings.iter_mut() {
        let class = side
            .source_classes
            .get(&f.location.path)
            .copied()
            .unwrap_or(crate::discover::SourceClass::Authored);
        if !class.is_generated() {
            continue;
        }
        let reason = side
            .source_class_reasons
            .get(&f.location.path)
            .map(String::as_str)
            .unwrap_or("generated source");
        f.evidence.push(EvidenceItem::new(
            "source-class",
            format!("{}: {reason}", class.as_str()),
        ));
        tagged += 1;
    }
    tagged
}

/// Parse, run rules and build the typed scan report from a plan.
pub fn finish_scan(
    plan: ScanPlan,
    settings: Settings,
    only: Option<&[Category]>,
    threads: Option<usize>,
) -> Report {
    let scope = plan.scope;
    let side = analyze_sources(
        plan.files,
        plan.excluded,
        plan.coverage,
        plan.diagnostics,
        settings,
        threads,
    );
    finish_side(side, only, None, None, Some(scope))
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
    pub scope: crate::scope::ScopeSummary,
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
        scope: disc.scope,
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
    let scope = plan.scope.clone();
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
        settings.clone(),
        threads,
    );
    let base_rules = run_rules(&base_side, only);
    let cur_rules = run_rules(&cur_side, only);
    let mut base_findings = base_rules.findings;
    let mut cur_findings = cur_rules.findings;
    let ignored = filter_ignored(&mut base_findings, &settings.ignore)
        + filter_ignored(&mut cur_findings, &settings.ignore);
    let tagged_base = tag_generated_findings(&mut base_findings, &base_side, &settings);
    let tagged_cur = tag_generated_findings(&mut cur_findings, &cur_side, &settings);
    let mut base_diags = base_side.diagnostics.clone();
    base_diags.extend(base_rules.diagnostics.iter().cloned());
    let mut cur_diags = cur_side.diagnostics.clone();
    cur_diags.extend(cur_rules.diagnostics.iter().cloned());
    if ignored > 0 {
        cur_diags.push(Diagnostic::warning(
            "ignored-findings",
            format!(
                "{ignored} finding(s) suppressed by ignore selectors: {}",
                settings.ignore.join(", ")
            ),
        ));
    }
    if tagged_base + tagged_cur > 0 {
        cur_diags.push(Diagnostic::warning(
            "generated-separate",
            format!(
                "{} generated/minified/third-party finding(s) are tagged with source-class evidence and excluded from the authored-project health score",
                tagged_base + tagged_cur
            ),
        ));
    }
    let mut report = report::build_diff_report(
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
    )
    .0;
    report.scope = Some(scope);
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
        || discover::skipped_by_policy(path, settings.generated_mode).is_some()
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
        let classification = discover::classify_source(&f.path, &f.bytes);
        if settings.generated_mode == crate::config::GeneratedMode::Exclude
            && classification.class.is_generated()
        {
            skipped.insert(f.path.clone());
            coverage.unsupported.push(CoverageReason {
                path: f.path.clone(),
                reason: format!(
                    "generated source excluded ({}: {})",
                    classification.class.as_str(),
                    classification.reason
                ),
            });
            diagnostics.push(
                Diagnostic::warning(
                    "generated-skip",
                    format!(
                        "base generated source excluded ({}: {})",
                        classification.class.as_str(),
                        classification.reason
                    ),
                )
                .with_path(f.path.clone()),
            );
            continue;
        }
        files.push(SourceFile {
            path: f.path.clone(),
            bytes: f.bytes.clone(),
            class: classification.class,
            class_reason: classification.reason,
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
