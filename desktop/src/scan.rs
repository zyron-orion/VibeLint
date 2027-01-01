//! Desktop scanning worker: folder or archive targets, preview metadata,
//! progress/cancellation hooks and atomic HTML report output. This module has
//! no Tauri dependency so integration tests can exercise it directly.

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use vibelint::archive::{self, ArchiveError, ArchiveLimits, ArchiveWorkspace};
use vibelint::cache::{self, CachePolicy};
use vibelint::config::Settings;
use vibelint::progress::{self, Reporter};
use vibelint::{api, discover, html};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TargetPreview {
    /// "folder" or "archive".
    pub kind: String,
    pub name: String,
    /// User-selected source path. Never an extracted temporary path.
    pub path: String,
    pub format: String,
    pub compressed_size: Option<u64>,
    pub uncompressed_size: Option<u64>,
    pub uncompressed_is_estimate: bool,
    pub files: u64,
    pub directories: u64,
    pub languages: BTreeMap<String, u32>,
    pub project_roots: Vec<String>,
    pub skipped_entries: u64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Outcome {
    pub analyzed: u32,
    pub failed: u32,
    pub findings: usize,
    pub opened: bool,
    pub report: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health_score: Option<u32>,
}

/// Optional per-scan UI options. Empty values keep the existing defaults.
#[derive(Debug, Clone, Default)]
pub struct ScanOverrides {
    pub baseline: Option<PathBuf>,
    pub scan_mode: Option<String>,
    pub include: Vec<String>,
    pub languages: Vec<String>,
    pub ignore: Vec<String>,
    pub memory_mb: Option<u64>,
    pub threads: Option<u16>,
}

fn apply_overrides(settings: &mut Settings, o: &ScanOverrides) -> Result<(), &'static str> {
    if let Some(mode) = &o.scan_mode {
        let parsed = vibelint::config::ScanMode::parse(mode).ok_or("config")?;
        settings.scan_mode = parsed;
        if parsed == vibelint::config::ScanMode::Full
            && settings.generated_mode == vibelint::config::GeneratedMode::Exclude
        {
            settings.generated_mode = vibelint::config::GeneratedMode::Include;
        }
    }
    if !o.include.is_empty() {
        settings
            .set_include_patterns(o.include.clone())
            .map_err(|_| "config")?;
    }
    if !o.languages.is_empty() {
        settings
            .set_languages(o.languages.clone())
            .map_err(|_| "config")?;
    }
    if !o.ignore.is_empty() {
        settings
            .set_ignore(o.ignore.clone())
            .map_err(|_| "config")?;
    }
    Ok(())
}

fn archive_error_code(error: &ArchiveError) -> &'static str {
    match error {
        ArchiveError::Invalid(_) => "archive-invalid",
        ArchiveError::Corrupted(_) => "archive-corrupted",
        ArchiveError::Encrypted(_) => "archive-encrypted",
        ArchiveError::Unsupported(_) => "archive-unsupported",
        ArchiveError::Limit(_) => "archive-limit",
        ArchiveError::Unsafe(_) => "archive-unsafe",
        ArchiveError::Empty => "archive-empty",
        ArchiveError::Cancelled => "cancelled",
        ArchiveError::Io(_) => "archive-io",
    }
}

fn source_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "target".to_string())
}

fn display_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    #[cfg(windows)]
    {
        if let Some(rest) = raw.strip_prefix(r"\\?\") {
            return rest.to_string();
        }
    }
    raw.into_owned()
}

fn looks_archive_extension(path: &Path) -> bool {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    matches!(
        ext.as_str(),
        "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "zst" | "gzip"
    )
}

fn folder_preview(path: &Path, overrides: &ScanOverrides) -> Result<TargetPreview, &'static str> {
    let canonical = std::fs::canonicalize(path).map_err(|_| "folder")?;
    if !canonical.is_dir() || canonical.parent().is_none() {
        return Err("folder");
    }
    std::fs::read_dir(&canonical).map_err(|_| "folder")?;
    let mut settings = Settings::load(&canonical, None).map_err(|_| "config")?;
    apply_overrides(&mut settings, overrides)?;
    let plan = api::plan_scan_stream(&canonical, &settings);
    let mut languages: BTreeMap<String, u32> = BTreeMap::new();
    let mut roots: BTreeSet<String> = BTreeSet::new();
    for (rel, _, _) in &plan.candidates {
        let lang = discover::detect_language_name(rel);
        if !matches!(lang, "other" | "data" | "text") {
            *languages.entry(lang.to_string()).or_insert(0) += 1;
        }
        let name = rel.rsplit('/').next().unwrap_or(rel);
        if vibelint::projects::is_project_manifest_name(name) {
            let dir = rel.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
            roots.insert(if dir.is_empty() {
                ".".to_string()
            } else {
                dir.to_string()
            });
        }
    }
    Ok(TargetPreview {
        kind: "folder".to_string(),
        name: source_name(&canonical),
        path: display_path(&canonical),
        format: "folder".to_string(),
        compressed_size: None,
        uncompressed_size: None,
        uncompressed_is_estimate: false,
        files: plan.candidates.len() as u64,
        directories: 0,
        languages,
        project_roots: roots.into_iter().collect(),
        skipped_entries: plan.coverage.excluded as u64,
        warnings: Vec::new(),
    })
}

/// Inspect a folder or archive without extracting user-visible files. Archive
/// sizes are header estimates until the real extraction enforces budgets.
pub fn inspect(path: &Path, limits: &ArchiveLimits) -> Result<TargetPreview, &'static str> {
    inspect_with(path, limits, &ScanOverrides::default())
}

/// Inspect with optional desktop scan-scope overrides.
pub fn inspect_with(
    path: &Path,
    limits: &ArchiveLimits,
    overrides: &ScanOverrides,
) -> Result<TargetPreview, &'static str> {
    if !path.is_absolute() || path.parent().is_none() {
        return Err("path");
    }
    let meta = std::fs::symlink_metadata(path).map_err(|_| "path")?;
    if meta.is_dir() {
        return folder_preview(path, overrides);
    }
    if !meta.is_file() {
        return Err("path");
    }
    let canonical = std::fs::canonicalize(path).map_err(|_| "archive-io")?;
    let info = archive::inspect_archive(&canonical, limits).map_err(|e| archive_error_code(&e))?;
    let mut warnings = info.warnings.clone();
    warnings.truncate(8);
    Ok(TargetPreview {
        kind: "archive".to_string(),
        name: info.archive_name.clone(),
        path: display_path(&canonical),
        format: info.format.clone(),
        compressed_size: Some(info.compressed_size),
        uncompressed_size: info.uncompressed_size,
        uncompressed_is_estimate: info.uncompressed_is_estimate,
        files: info.files,
        directories: info.directories,
        languages: info.languages.clone(),
        project_roots: info.project_roots.clone(),
        skipped_entries: info.skipped_entries,
        warnings,
    })
}

#[allow(dead_code)]
pub fn inspect_default(path: &Path) -> Result<TargetPreview, &'static str> {
    inspect(path, &ArchiveLimits::from_env())
}

fn invalid_target() -> &'static str {
    "folder"
}

/// Analyze a folder or archive target with default limits and no progress or
/// cancellation hooks (library/test convenience).
#[allow(dead_code)]
pub fn analyze(target: &Path, dest: &Path, fa: bool) -> Result<Outcome, &'static str> {
    analyze_with(target, dest, fa, &ArchiveLimits::from_env(), None, None)
}

/// Backwards-compatible folder/archive entry point used by the original
/// desktop integration test and library callers.
#[allow(dead_code)]
pub fn generate(root: &Path, dest: &Path, fa: bool) -> Result<Outcome, &'static str> {
    analyze(root, dest, fa)
}

fn atomic_write(dest: &Path, content: &[u8]) -> Result<(), &'static str> {
    let dir = dest.parent().ok_or("save")?;
    std::fs::create_dir_all(dir).map_err(|_| "save")?;
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|_| "save")?;
    file.write_all(content).map_err(|_| "save")?;
    file.flush().map_err(|_| "save")?;
    file.persist(dest).map_err(|_| "save")?;
    Ok(())
}

/// Full desktop analysis. The temporary archive workspace is owned for the
/// entire analysis and explicitly cleaned before the report is written.
#[allow(clippy::too_many_arguments)]
pub fn analyze_with(
    target: &Path,
    dest: &Path,
    fa: bool,
    limits: &ArchiveLimits,
    reporter: Option<Reporter>,
    cancel: Option<tokio_util::sync::CancellationToken>,
) -> Result<Outcome, &'static str> {
    analyze_with_overrides(
        target,
        dest,
        fa,
        limits,
        reporter,
        cancel,
        &ScanOverrides::default(),
    )
}

fn open_input(
    canonical: &Path,
    limits: &ArchiveLimits,
) -> Result<(PathBuf, Option<ArchiveWorkspace>), &'static str> {
    let mut workspace: Option<ArchiveWorkspace> = None;
    let root: PathBuf = if canonical.is_dir() {
        std::fs::read_dir(canonical).map_err(|_| invalid_target())?;
        canonical.to_path_buf()
    } else {
        if !archive::is_archive_path(canonical) {
            // Preserve the original desktop behaviour for an arbitrary single
            // file argument; only archive-like extensions produce archive errors.
            return Err(if looks_archive_extension(canonical) {
                "archive-invalid"
            } else {
                "folder"
            });
        }
        let ws = archive::open_workspace(canonical, limits).map_err(|e| archive_error_code(&e))?;
        let extracted = ws.root().to_path_buf();
        workspace = Some(ws);
        extracted
    };
    Ok((root, workspace))
}
fn validated_input(path: &Path) -> Result<PathBuf, &'static str> {
    if !path.is_absolute() || path.parent().is_none() {
        return Err(invalid_target());
    }
    let meta = path.symlink_metadata().map_err(|_| invalid_target())?;
    if !meta.is_file() && !meta.is_dir() {
        return Err(invalid_target());
    }
    let canonical = path.canonicalize().map_err(|_| invalid_target())?;
    if canonical.parent().is_none() {
        return Err(invalid_target());
    }
    Ok(canonical)
}

#[derive(Debug, Serialize)]
pub struct ShareOutcome {
    pub report: vibelint::share::ShareReport,
    pub descriptions: BTreeMap<String, &'static str>,
}

/// No project config, scan filters, history or persistent report for this check.
pub fn check_share(
    target: &Path,
    limits: &ArchiveLimits,
    reporter: Option<Reporter>,
    cancel: tokio_util::sync::CancellationToken,
) -> Result<ShareOutcome, &'static str> {
    let _progress = reporter.map(progress::enter);
    let _scope = vibelint::cancel::enter(cancel.clone());
    if cancel.is_cancelled() {
        return Err("cancelled");
    }
    let canonical = validated_input(target)?;
    let (root, workspace) = open_input(&canonical, limits)?;
    let skipped = workspace.as_ref().map_or(&[][..], |w| w.skipped());
    progress::emit("share", 0, None, None);
    let report = vibelint::share::inspect(
        &root,
        &source_name(target),
        skipped,
        env!("CARGO_PKG_VERSION"),
    );
    if cancel.is_cancelled() {
        return Err("cancelled");
    }
    if let Some(ws) = workspace {
        ws.cleanup().map_err(|e| archive_error_code(&e))?;
    }
    let descriptions = report
        .findings
        .iter()
        .filter_map(|f| {
            vibelint::share::persian_description(&f.rule).map(|text| (f.rule.clone(), text))
        })
        .collect();
    Ok(ShareOutcome {
        report,
        descriptions,
    })
}

/// Full desktop analysis with scan-mode, language, memory and thread options.
#[allow(clippy::too_many_arguments)]
pub fn analyze_with_overrides(
    target: &Path,
    dest: &Path,
    fa: bool,
    limits: &ArchiveLimits,
    reporter: Option<Reporter>,
    cancel: Option<tokio_util::sync::CancellationToken>,
    overrides: &ScanOverrides,
) -> Result<Outcome, &'static str> {
    let canonical = validated_input(target)?;
    let _progress_scope = reporter.map(vibelint::progress::enter);
    let _cancel_scope = cancel.clone().map(vibelint::cancel::enter);
    let was_cancelled = || {
        cancel
            .as_ref()
            .is_some_and(tokio_util::sync::CancellationToken::is_cancelled)
            || vibelint::cancel::requested()
    };
    if was_cancelled() {
        return Err("cancelled");
    }
    progress::emit_message("validating", "validating target and configuration");

    let (root, mut workspace) = open_input(&canonical, limits)?;
    if was_cancelled() {
        return Err("cancelled");
    }
    let mut settings = Settings::load(&root, None).map_err(|_| "config")?;
    apply_overrides(&mut settings, overrides)?;
    progress::emit_message("preparing", "planning bounded streaming analysis");
    let memory = api::memory_budget_bytes(overrides.memory_mb);
    let threads = overrides.threads.map(usize::from);
    let report = if let Some(prev) = &overrides.baseline {
        let before = validated_input(prev)?;
        let (base, previous_workspace) = open_input(&before, limits)?;
        if was_cancelled() {
            return Err("cancelled");
        }
        let result = vibelint::compare::compare_paths(
            &base,
            &root,
            &source_name(&before),
            &source_name(&canonical),
            settings,
            vibelint::compare::CompareOptions {
                only: None,
                threads,
                memory_bytes: memory,
                suppress_snippets: false,
            },
        );
        if let Some(ws) = previous_workspace {
            ws.cleanup().map_err(|_| "cleanup")?;
        }
        result
    } else {
        let mut plan = api::plan_scan_stream(&root, &settings);
        if let Some(ws) = &workspace {
            plan.apply_archive_metadata(ws.info(), ws.skipped());
            plan.root_name = ws.info().archive_name.clone();
            if plan.file_count() == 0 {
                return Err("empty");
            }
        }
        if was_cancelled() {
            return Err("cancelled");
        }

        let cache_policy = CachePolicy::from_env();
        plan.syntax_policy = Some(cache_policy.clone());
        let cache_key = if cache_policy.enabled {
            Some(api::stream_cache_key(
                &plan, &settings, None, threads, memory,
            ))
        } else {
            None
        };
        if was_cancelled() {
            return Err("cancelled");
        }
        match cache_key
            .as_deref()
            .and_then(|key| cache::load(&cache_policy, key))
        {
            Some(cached) => cached,
            None => {
                let report = api::finish_scan_stream(plan, settings, None, threads, memory);
                if was_cancelled() {
                    return Err("cancelled");
                }
                if let Some(key) = cache_key.as_deref() {
                    let _ = cache::store(&cache_policy, key, &report);
                }
                report
            }
        }
    };
    if was_cancelled() {
        return Err("cancelled");
    }
    if report.coverage.analyzed == 0 && report.coverage.failed == 0 {
        return Err("empty");
    }
    progress::emit_message("generating", "rendering offline HTML dashboard");
    let content = html::render_localized(&report, Some(fa));
    if let Some(ws) = workspace.take() {
        progress::emit_message("cleaning", "removing temporary archive workspace");
        ws.cleanup().map_err(|_| "cleanup")?;
    }
    if was_cancelled() {
        return Err("cancelled");
    }
    atomic_write(dest, content.as_bytes())?;
    progress::emit("completed", 1, Some(1), None);
    Ok(Outcome {
        analyzed: report.coverage.analyzed,
        failed: report.coverage.failed,
        findings: report.findings.len(),
        opened: false,
        report: dest.display().to_string(),
        health_score: report.health.as_ref().and_then(|h| h.score),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_folder_metadata_does_not_read_or_modify_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(dir.path().join("package.json"), "{\"name\":\"demo\"}\n").unwrap();
        let before = std::fs::read_dir(dir.path()).unwrap().count();
        let p = inspect(dir.path(), &ArchiveLimits::default()).unwrap();
        assert_eq!(p.kind, "folder");
        assert_eq!(p.name, dir.path().file_name().unwrap().to_string_lossy());
        assert!(p.files >= 2);
        assert_eq!(p.languages.get("rust"), Some(&1));
        assert!(p.project_roots.iter().any(|r| r == "."));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), before);
    }
}
