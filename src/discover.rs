//! File discovery, reading and safety checks.

use crate::config::{GeneratedMode, Settings};
use crate::model::{Coverage, CoverageReason, Diagnostic};
use ignore::WalkBuilder;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Directory names that are skipped regardless of generated-file mode.
pub const ALWAYS_SKIP_DIRS: &[&str] = &[
    "node_modules",
    "__pycache__",
    ".venv",
    "venv",
    ".tox",
    ".mypy_cache",
    ".pytest_cache",
    ".ruff_cache",
    ".gradle",
    ".git",
    ".hg",
    ".svn",
    ".next",
    ".nuxt",
    ".turbo",
    ".cache",
    ".parcel-cache",
];

/// Build-output/third-party directory names that are skipped by default
/// (`generated_mode = "exclude"`) and traversed in separate/include modes.
pub const GENERATED_SKIP_DIRS: &[&str] = &[
    "target",
    "vendor",
    "dist",
    "build",
    "coverage",
    "obj",
    "out",
    "__generated__",
];

/// Directory names skipped under the default policy (compatibility list).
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
/// Additional tooling/cache directories skipped in every mode.
pub const EXTRA_SKIP_DIR_NAMES: &[&str] = ALWAYS_SKIP_DIRS;
/// Directory names classified as generated output when traversed.
pub const GENERATED_DIR_NAMES: &[&str] = GENERATED_SKIP_DIRS;

/// Classification of a discovered source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceClass {
    Authored,
    Generated,
    Minified,
    Bundled,
    ThirdParty,
}

impl SourceClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            SourceClass::Authored => "authored",
            SourceClass::Generated => "generated",
            SourceClass::Minified => "minified",
            SourceClass::Bundled => "bundled",
            SourceClass::ThirdParty => "third-party",
        }
    }

    pub const fn is_generated(self) -> bool {
        !matches!(self, SourceClass::Authored)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileClassification {
    pub class: SourceClass,
    pub reason: String,
    pub source_map: Option<String>,
}

impl FileClassification {
    pub fn authored() -> Self {
        FileClassification {
            class: SourceClass::Authored,
            reason: String::new(),
            source_map: None,
        }
    }
}

/// A file that was discovered and accepted for analysis.
#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: String,
    pub bytes: Vec<u8>,
    pub class: SourceClass,
    pub class_reason: String,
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
    /// Smart/custom scope metadata and excluded paths.
    pub scope: crate::scope::ScopeSummary,
}

fn name_in(names: &[&str], name: &str) -> bool {
    names.iter().any(|dir| dir.eq_ignore_ascii_case(name))
}

/// True when a directory name is never descended into in any mode.
pub fn is_always_skipped_dir(name: &str) -> bool {
    name_in(ALWAYS_SKIP_DIRS, name) || name.eq_ignore_ascii_case(".git")
}

/// True when a directory is a generated/build-output or third-party tree.
pub fn is_generated_dir(name: &str) -> bool {
    name_in(GENERATED_SKIP_DIRS, name)
}

/// True when a directory name is never descended into under the default
/// (exclude) policy. Separate/include modes traverse generated directories.
pub fn is_skipped_dir(name: &str) -> bool {
    is_always_skipped_dir(name) || is_generated_dir(name)
}

pub fn is_skipped_dir_for_mode(name: &str, mode: GeneratedMode) -> bool {
    is_always_skipped_dir(name) || (mode == GeneratedMode::Exclude && is_generated_dir(name))
}

/// Minified or generated file detection by name (fast path before content).
pub fn is_generated_file_name(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    if [
        ".min.js",
        ".min.mjs",
        ".min.cjs",
        ".min.css",
        ".bundle.js",
        ".bundle.mjs",
        ".bundle.cjs",
        ".bundle.css",
        ".chunk.js",
    ]
    .iter()
    .any(|suffix| lower.ends_with(suffix))
    {
        return Some("minified or bundled file name");
    }
    if lower.ends_with("_pb2.py") || lower.ends_with("_pb2_grpc.py") {
        return Some("generated protobuf module");
    }
    if lower.ends_with(".g.dart")
        || lower.ends_with(".designer.cs")
        || lower.ends_with(".generated.ts")
    {
        return Some("generated source file name");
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
    if lower == "vibelint.toml" {
        return false;
    }
    if lower == "dockerfile"
        || lower.starts_with("dockerfile.")
        || matches!(
            lower.as_str(),
            "makefile" | "gnumakefile" | "cmakelists.txt"
        )
    {
        return true;
    }
    if matches!(
        lower.as_str(),
        "go.mod"
            | "go.sum"
            | "go.work"
            | "pnpm-workspace.yaml"
            | "turbo.json"
            | "nx.json"
            | "pyproject.toml"
            | "requirements.txt"
            | "setup.py"
            | "setup.cfg"
            | "pom.xml"
            | "build.gradle"
            | "build.gradle.kts"
            | "settings.gradle"
            | "settings.gradle.kts"
            | "cargo.toml"
            | "package.json"
            | "composer.json"
            | "pubspec.yaml"
            | "gemfile"
            | "package.swift"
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
            | "vue"
            | "svelte"
            | "html"
            | "htm"
            | "json"
            | "jsonc"
            | "yaml"
            | "yml"
            | "toml"
            | "xml"
            | "xsd"
            | "xsl"
            | "xslt"
            | "plist"
            | "md"
            | "markdown"
            | "css"
            | "scss"
            | "sass"
            | "less"
            | "sql"
            | "c"
            | "h"
            | "cc"
            | "cpp"
            | "cxx"
            | "hpp"
            | "hh"
            | "hxx"
            | "cs"
            | "php"
            | "phtml"
            | "kt"
            | "kts"
            | "swift"
            | "rb"
            | "gemspec"
            | "dart"
            | "lua"
            | "scala"
            | "sc"
            | "sh"
            | "bash"
            | "zsh"
            | "ksh"
            | "ps1"
            | "psm1"
            | "psd1"
            | "csproj"
            | "fsproj"
            | "vbproj"
            | "sln"
    )
}

/// A file candidate accepted by path-based discovery. No bytes have been read
/// yet; streaming callers use the predicted size to plan bounded batches.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub rel: String,
    pub path: PathBuf,
    pub size: u64,
}

/// Metadata-only discovery result (walker + path policy + default skips).
#[derive(Debug, Default)]
pub struct CandidateDiscovery {
    pub candidates: Vec<Candidate>,
    pub coverage: Coverage,
    pub diagnostics: Vec<Diagnostic>,
    pub excluded_paths: BTreeSet<String>,
    pub scope: crate::scope::ScopeSummary,
}

/// Result of reading and classifying one candidate file.
pub enum LoadedFile {
    Accepted {
        file: SourceFile,
        diagnostics: Vec<Diagnostic>,
    },
    Excluded {
        path: String,
        reason: String,
        diagnostic: Option<Diagnostic>,
    },
    Failed {
        path: String,
        reason: String,
        diagnostic: Diagnostic,
        exclude_path: bool,
    },
    Skipped,
}

/// Discover candidates under `root` without reading file contents.
pub fn discover_candidates(
    root: &Path,
    settings: &Settings,
    git_repo: Option<&Path>,
) -> CandidateDiscovery {
    let mut out = Discovered::default();
    let mut scope =
        crate::scope::ScopeSummary::new(settings.scan_mode, &settings.include, &settings.languages);
    let mut raw = walk_candidates(root, settings, git_repo, &mut out);
    record_skips(root, settings.generated_mode, &mut out);
    raw.sort_by(|a, b| a.0.cmp(&b.0));
    raw.dedup_by(|a, b| a.0 == b.0);
    let mut candidates = Vec::new();
    for (rel, path) in raw {
        if crate::cancel::requested() {
            break;
        }
        if settings.is_excluded(&rel) {
            out.coverage.excluded += 1;
            out.excluded_paths.insert(rel);
            continue;
        }
        if let Some(reason) = skipped_by_policy(&rel, settings.generated_mode) {
            out.coverage.excluded += 1;
            out.excluded_paths.insert(rel.clone());
            out.coverage.unsupported.push(CoverageReason {
                path: rel.clone(),
                reason: reason.to_string(),
            });
            out.diagnostics.push(
                Diagnostic::warning(
                    "default-skip",
                    format!(
                        "file excluded by default policy: {reason}; rename it or adjust the configuration if it must be analyzed"
                    ),
                )
                .with_path(rel),
            );
            continue;
        }
        if !is_relevant_file(&rel) {
            out.coverage.unsupported.push(CoverageReason {
                path: rel,
                reason: "not a supported source or manifest file".to_string(),
            });
            continue;
        }
        if let Some(hit) = crate::scope::classify(&rel, settings) {
            scope.add_excluded(&rel, hit.class, &hit.reason);
            continue;
        }
        let size = std::fs::symlink_metadata(&path)
            .map(|m| m.len())
            .unwrap_or(0);
        candidates.push(Candidate { rel, path, size });
    }
    scope.included_files = candidates.len() as u32;
    scope.sort_excluded();
    scope.rebuild_groups();
    CandidateDiscovery {
        candidates,
        coverage: out.coverage,
        diagnostics: out.diagnostics,
        excluded_paths: out.excluded_paths,
        scope,
    }
}

/// Discover files under `root` honoring ignore files, default exclusions and
/// `settings.exclude`. `git_repo` is the worktree root in diff mode so that
/// `.gitignore` files between it and `root` apply.
pub fn discover(root: &Path, settings: &Settings, git_repo: Option<&Path>) -> Discovered {
    let found = discover_candidates(root, settings, git_repo);
    let mut out = Discovered {
        files: Vec::new(),
        coverage: found.coverage,
        diagnostics: found.diagnostics,
        excluded_paths: found.excluded_paths,
        scope: found.scope,
    };
    for cand in found.candidates {
        if crate::cancel::requested() {
            break;
        }
        let loaded = load_candidate(&cand.rel, &cand.path, settings);
        merge_loaded(&mut out, loaded);
    }
    out.coverage.unsupported.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

fn merge_loaded(out: &mut Discovered, loaded: LoadedFile) {
    match loaded {
        LoadedFile::Accepted { file, diagnostics } => {
            out.diagnostics.extend(diagnostics);
            out.files.push(file);
        }
        LoadedFile::Excluded {
            path,
            reason,
            diagnostic,
        } => {
            out.coverage.excluded += 1;
            out.excluded_paths.insert(path.clone());
            out.coverage
                .unsupported
                .push(CoverageReason { path, reason });
            if let Some(d) = diagnostic {
                out.diagnostics.push(d);
            }
        }
        LoadedFile::Failed {
            path,
            reason,
            diagnostic,
            exclude_path,
        } => {
            out.coverage.failed += 1;
            if exclude_path {
                out.excluded_paths.insert(path.clone());
            }
            out.coverage
                .unsupported
                .push(CoverageReason { path, reason });
            out.diagnostics.push(diagnostic);
        }
        LoadedFile::Skipped => {}
    }
}

fn walk_candidates(
    root: &Path,
    settings: &Settings,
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
    let mode = settings.generated_mode;
    builder.filter_entry(move |entry| {
        let name = entry.file_name().to_string_lossy();
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false)
            && is_skipped_dir_for_mode(&name, mode)
        {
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

fn skipped_dirs_list(mode: GeneratedMode) -> Vec<&'static str> {
    let mut list: Vec<&'static str> = ALWAYS_SKIP_DIRS.to_vec();
    if mode == GeneratedMode::Exclude {
        list.extend_from_slice(GENERATED_SKIP_DIRS);
    }
    list.sort_unstable();
    list.dedup();
    list
}

/// Default-skipped directories under `root` (top-level and one level down)
/// for the default exclude policy.
pub fn skipped_dirs_under(root: &Path) -> Vec<(String, PathBuf)> {
    skipped_dirs_under_mode(root, GeneratedMode::Exclude)
}

fn skipped_dirs_under_mode(root: &Path, mode: GeneratedMode) -> Vec<(String, PathBuf)> {
    let skip_list = skipped_dirs_list(mode);
    let mut skip_dirs: Vec<(String, PathBuf)> = skip_list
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
                for d in &skip_list {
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

fn record_skips(root: &Path, mode: GeneratedMode, out: &mut Discovered) {
    // Default-skipped directories are not visited by the walker: count their
    // files (top-level and one level down, e.g. a workspace member's target/).
    let skip_list = skipped_dirs_list(mode);
    let skip_dirs = skipped_dirs_under_mode(root, mode);
    for (label, p) in &skip_dirs {
        let base = label.rsplit('/').next().unwrap_or(label);
        // VCS metadata (`.git`, `.hg`, `.svn`) is repository plumbing, not a
        // discovered project file. Counting its loose objects as "excluded
        // files" would distort analysis coverage ratios on every Git repo.
        if matches!(base, ".git" | ".hg" | ".svn") {
            continue;
        }
        let n = count_files_limited(p, 50_000);
        let generated = is_generated_dir(base);
        out.coverage.excluded += n;
        out.excluded_paths.insert(format!("{label}/"));
        if n > 0 || skip_list.contains(&base) {
            let reason = if generated {
                "generated output or third-party directory excluded by default (use --generated-mode separate|include to traverse)"
            } else {
                "dependency, cache or VCS directory excluded by default"
            };
            out.diagnostics.push(
                Diagnostic::warning(
                    "default-skip",
                    format!("directory `{label}/` is excluded by default ({n} file(s) skipped; {reason})"),
                )
                .with_path(format!("{label}/")),
            );
        }
    }
}
/// Read, decode-check and classify one candidate file. Pure with respect to
/// caller state: the eager and streaming paths merge these outcomes the same
/// way, so both produce identical coverage, diagnostics and source bytes.
pub fn load_candidate(rel: &str, path: &Path, settings: &Settings) -> LoadedFile {
    let rel = rel.to_string();
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) => {
            return LoadedFile::Failed {
                path: rel.clone(),
                reason: format!("could not be read: {e}"),
                diagnostic: Diagnostic::error("unreadable", format!("file could not be read: {e}"))
                    .with_path(rel),
                exclude_path: false,
            }
        }
    };
    if meta.file_type().is_symlink() || !meta.is_file() {
        return LoadedFile::Skipped;
    }
    if meta.len() > settings.max_file_bytes {
        return LoadedFile::Failed {
            path: rel.clone(),
            reason: format!(
                "file is {} bytes, above max_file_bytes ({}): in-scope file could not be analyzed",
                meta.len(),
                settings.max_file_bytes
            ),
            diagnostic: Diagnostic::error(
                "oversized",
                format!(
                    "in-scope source file is {} bytes, above max_file_bytes ({}); it was not analyzed",
                    meta.len(),
                    settings.max_file_bytes
                ),
            )
            .with_path(rel),
            exclude_path: true,
        };
    }
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            return LoadedFile::Failed {
                path: rel.clone(),
                reason: format!("could not be read: {e}"),
                diagnostic: Diagnostic::error("unreadable", format!("file could not be read: {e}"))
                    .with_path(rel),
                exclude_path: false,
            }
        }
    };
    if bytes.len() as u64 > settings.max_file_bytes {
        return LoadedFile::Failed {
            path: rel.clone(),
            reason: format!(
                "file grew above max_file_bytes ({} bytes): in-scope file could not be analyzed",
                bytes.len()
            ),
            diagnostic: Diagnostic::error(
                "oversized",
                "in-scope source file grew above max_file_bytes while reading; it was not analyzed",
            )
            .with_path(rel),
            exclude_path: true,
        };
    }
    if is_binary(&bytes) {
        return LoadedFile::Failed {
            path: rel.clone(),
            reason: "binary data in a source file".to_string(),
            diagnostic: Diagnostic::error(
                "binary",
                "file contains binary data and was not analyzed",
            )
            .with_path(rel),
            exclude_path: false,
        };
    }
    let classification = classify_source(&rel, &bytes);
    if settings.generated_mode == GeneratedMode::Exclude && classification.class.is_generated() {
        let reason = format!(
            "generated source excluded ({}: {}); use generated_mode = \"separate\" or \"include\" to analyze it",
            classification.class.as_str(),
            classification.reason
        );
        return LoadedFile::Excluded {
            path: rel.clone(),
            reason: reason.clone(),
            diagnostic: Some(Diagnostic::warning("generated-skip", reason).with_path(rel)),
        };
    }
    let mut diagnostics = Vec::new();
    if classification.source_map.is_some() {
        diagnostics.push(
            Diagnostic::warning(
                "source-map",
                "source map reference detected; remote maps are never fetched and local maps are not executed",
            )
            .with_path(rel.clone()),
        );
    }
    LoadedFile::Accepted {
        file: SourceFile {
            path: rel,
            bytes,
            class: classification.class,
            class_reason: classification.reason,
        },
        diagnostics,
    }
}

fn source_map_reference(text: &str) -> Option<String> {
    let index = text.find("sourceMappingURL=")?;
    let rest = &text[index + "sourceMappingURL=".len()..];
    let token = rest
        .split(|c: char| c.is_whitespace() || matches!(c, '*' | '/' | '"' | '\'' | '<' | '>'))
        .next()
        .unwrap_or("")
        .trim();
    if token.is_empty() {
        return None;
    }
    let lower = token.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("//") {
        Some("remote".to_string())
    } else if lower.starts_with("data:") {
        Some("inline".to_string())
    } else {
        Some(token.chars().take(160).collect())
    }
}

/// Classify authored, generated, minified, bundled and third-party source.
pub fn classify_source(rel: &str, bytes: &[u8]) -> FileClassification {
    if let Some(result) = classify_source_path(rel) {
        return result;
    }
    let name = rel.rsplit('/').next().unwrap_or(rel);
    let lower_name = name.to_ascii_lowercase();
    let ext = lower_name.rsplit('.').next().unwrap_or("");
    let code_like = matches!(
        ext,
        "js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx" | "cts" | "mts" | "css" | "scss"
    );
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    let tail_start = bytes.len().saturating_sub(4096);
    let tail = String::from_utf8_lossy(&bytes[tail_start..]);
    let lower_text = format!("{}\n{}", head, tail).to_ascii_lowercase();
    let source_map = source_map_reference(&tail);
    let generated_markers = [
        "@generated",
        "do not edit",
        "code generated",
        "automatically generated",
        "autogenerated",
        "auto-generated",
        "generated by ",
        "this file was generated",
    ];
    let bundled_markers = [
        "__webpack_require__",
        "webpackchunk",
        "webpackjsonp",
        "__webpack_modules__",
        "system.register(",
        "/*! for license information",
        "modulepreload",
        "rollup-plugin",
        "parcelrequire",
    ];
    let (lines, max_line, avg_line, ws_ratio) = line_profile(bytes);
    let bytes_len = bytes.len();
    let has_generated_marker = generated_markers.iter().any(|m| lower_text.contains(m));
    let has_bundled_marker = bundled_markers.iter().any(|m| lower_text.contains(m));
    if ext == "map" {
        return FileClassification {
            class: SourceClass::Generated,
            reason: "source map file".into(),
            source_map: None,
        };
    }
    if has_generated_marker && !has_bundled_marker {
        return FileClassification {
            class: SourceClass::Generated,
            reason: "generated-file marker in header".into(),
            source_map,
        };
    }
    if code_like
        && is_bundle(
            has_bundled_marker,
            source_map.is_some(),
            bytes_len,
            max_line,
            avg_line,
        )
    {
        return FileClassification {
            class: SourceClass::Bundled,
            reason: if has_bundled_marker {
                "bundle runtime markers and dense output"
            } else {
                "large source-mapped bundle/transpiled output"
            }
            .into(),
            source_map,
        };
    }
    if code_like && is_minified(lines, max_line, avg_line, ws_ratio, bytes_len) {
        return FileClassification {
            class: SourceClass::Minified,
            reason: format!(
                "line-length/whitespace profile (max line {max_line} bytes, {lines} line(s), whitespace {:.0}%)",
                ws_ratio * 100.0
            ),
            source_map,
        };
    }
    FileClassification {
        class: SourceClass::Authored,
        reason: String::new(),
        source_map,
    }
}

fn classify_source_path(rel: &str) -> Option<FileClassification> {
    let parts: Vec<&str> = rel.split('/').collect();
    let name = parts.last().copied().unwrap_or(rel);
    let lower_name = name.to_ascii_lowercase();
    for part in parts.iter().take(parts.len().saturating_sub(1)) {
        let lower = part.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "vendor" | "third_party" | "third-party" | "external" | "deps"
        ) {
            return Some(FileClassification {
                class: SourceClass::ThirdParty,
                reason: format!("third-party directory `{part}`"),
                source_map: None,
            });
        }
        if is_generated_dir(part)
            || matches!(lower.as_str(), "generated" | "gen" | "dist" | "build")
        {
            return Some(FileClassification {
                class: SourceClass::Generated,
                reason: format!("generated output directory `{part}`"),
                source_map: None,
            });
        }
    }
    if let Some(reason) = is_generated_file_name(name) {
        let class = generated_class(&lower_name);
        return Some(FileClassification {
            class,
            reason: format!("{reason} `{name}`"),
            source_map: None,
        });
    }

    None
}
fn line_profile(bytes: &[u8]) -> (usize, usize, f64, f64) {
    let mut lines = 0usize;
    let mut nonempty_lines = 0usize;
    let mut max_line = 0usize;
    let mut current = 0usize;
    let mut whitespace = 0usize;
    for &b in bytes {
        if b == b'\n' {
            lines += 1;
            if current > 0 {
                nonempty_lines += 1;
            }
            max_line = max_line.max(current);
            current = 0;
        } else {
            if matches!(b, b' ' | b'\t' | b'\r') {
                whitespace += 1;
            }
            current += 1;
        }
    }
    lines += 1;
    if current > 0 {
        nonempty_lines += 1;
    }
    max_line = max_line.max(current);
    let bytes_len = bytes.len();
    let ws_ratio = if bytes_len > 0 {
        whitespace as f64 / bytes_len as f64
    } else {
        0.0
    };
    let avg_line = if nonempty_lines > 0 {
        bytes_len as f64 / nonempty_lines as f64
    } else {
        0.0
    };
    (lines, max_line, avg_line, ws_ratio)
}
fn is_bundle(marker: bool, mapped: bool, len: usize, longest: usize, avg: f64) -> bool {
    marker && (len >= 20_000 || longest >= 500 || mapped)
        || mapped && (len >= 100_000 || longest >= 500 || avg >= 200.0)
}
fn is_minified(
    lines: usize,
    max_line: usize,
    avg_line: f64,
    ws_ratio: f64,
    bytes_len: usize,
) -> bool {
    let dense = ws_ratio < 0.15 && ((lines <= 3 && bytes_len >= 400) || max_line >= 2000);
    dense || is_compact_output(lines, max_line, avg_line, ws_ratio, bytes_len)
}
fn is_compact_output(
    lines: usize,
    max_line: usize,
    avg_line: f64,
    ws_ratio: f64,
    bytes_len: usize,
) -> bool {
    (max_line >= 1000 && ws_ratio < 0.08 && avg_line >= 200.0)
        || (avg_line >= 250.0 && ws_ratio < 0.10 && bytes_len >= 1000 && lines <= 200)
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

/// Policy exclusions for a path under a generated-code mode.
pub fn skipped_by_policy(rel: &str, mode: GeneratedMode) -> Option<&'static str> {
    let parts: Vec<&str> = rel.split('/').collect();
    let name = *parts.last().unwrap_or(&rel);
    for p in parts.iter().take(parts.len().saturating_sub(1)) {
        if is_always_skipped_dir(p) {
            return Some("default exclusion: dependency, cache or tooling directory");
        }
        if mode == GeneratedMode::Exclude && is_generated_dir(p) {
            return Some(
                "default exclusion: generated output directory (dist/build/vendor/target/coverage)",
            );
        }
    }
    if let Some(reason) = is_generated_file_name(name) {
        if reason == "generated lockfile" {
            return Some(reason);
        }
        if mode == GeneratedMode::Exclude {
            return Some(reason);
        }
    }
    None
}

/// Backwards-compatible default-policy check (exclude mode).
pub fn skipped_by_default_policy(rel: &str) -> Option<&'static str> {
    skipped_by_policy(rel, GeneratedMode::Exclude)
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

/// Binary sniff: NUL in the first 8 KiB, except for plausible UTF-16 source.
pub fn is_binary(bytes: &[u8]) -> bool {
    let probe = &bytes[..bytes.len().min(8192)];
    if !probe.contains(&0) {
        return false;
    }
    !looks_like_utf16(probe)
}

/// Heuristic for UTF-16 without BOM: NUL bytes concentrated in one byte lane.
pub fn looks_like_utf16(bytes: &[u8]) -> bool {
    if bytes.len() < 4 || !bytes.len().is_multiple_of(2) {
        return false;
    }
    if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
        return true;
    }
    let pairs = bytes.len() / 2;
    let even_nuls = bytes.iter().step_by(2).filter(|&&b| b == 0).count();
    let odd_nuls = bytes.iter().skip(1).step_by(2).filter(|&&b| b == 0).count();
    let threshold = (pairs / 4).max(1);
    (odd_nuls >= threshold && even_nuls * 4 <= odd_nuls)
        || (even_nuls >= threshold && odd_nuls * 4 <= even_nuls)
}

/// Language label used by coverage metadata, archive previews and the
/// capability matrix. Detection here is inventory-only and never implies rule
/// support; parsed languages are the ones with concrete analyzers.
pub fn detect_language_name(path: &str) -> &'static str {
    let name = path.rsplit('/').next().unwrap_or(path);
    let lower_name = name.to_ascii_lowercase();
    if lower_name == "dockerfile" || lower_name.starts_with("dockerfile.") {
        return "dockerfile";
    }
    if matches!(lower_name.as_str(), "makefile" | "gnumakefile") {
        return "makefile";
    }
    if lower_name == "cmakelists.txt" {
        return "cmake";
    }
    let ext = lower_name.rsplit('.').next().unwrap_or("");
    const EXTENSIONS: &[(&str, &str)] = &[
        ("bash", "shell"),
        ("c", "c"),
        ("cc", "cpp"),
        ("cjs", "javascript"),
        ("cpp", "cpp"),
        ("cs", "csharp"),
        ("css", "css"),
        ("cts", "typescript"),
        ("cxx", "cpp"),
        ("dart", "dart"),
        ("go", "go"),
        ("h", "c"),
        ("hh", "cpp"),
        ("hpp", "cpp"),
        ("htm", "html"),
        ("html", "html"),
        ("hxx", "cpp"),
        ("java", "java"),
        ("js", "javascript"),
        ("json", "json"),
        ("jsonc", "json"),
        ("jsx", "jsx"),
        ("ksh", "shell"),
        ("kt", "kotlin"),
        ("kts", "kotlin"),
        ("lock", "data"),
        ("lua", "lua"),
        ("markdown", "markdown"),
        ("md", "markdown"),
        ("mdx", "markdown"),
        ("mjs", "javascript"),
        ("mts", "typescript"),
        ("php", "php"),
        ("phtml", "php"),
        ("ps1", "powershell"),
        ("psd1", "powershell"),
        ("psm1", "powershell"),
        ("py", "python"),
        ("pyi", "python"),
        ("rb", "ruby"),
        ("rs", "rust"),
        ("rst", "text"),
        ("sc", "scala"),
        ("scala", "scala"),
        ("scss", "scss"),
        ("sh", "shell"),
        ("sql", "sql"),
        ("sum", "data"),
        ("svelte", "svelte"),
        ("svg", "xml"),
        ("swift", "swift"),
        ("toml", "toml"),
        ("ts", "typescript"),
        ("tsx", "tsx"),
        ("txt", "text"),
        ("vue", "vue"),
        ("xhtml", "xml"),
        ("xml", "xml"),
        ("yaml", "yaml"),
        ("yml", "yaml"),
        ("zsh", "shell"),
    ];
    EXTENSIONS
        .binary_search_by_key(&ext, |&(key, _)| key)
        .ok()
        .map(|i| EXTENSIONS[i].1)
        .unwrap_or("other")
}

/// Build a language-count map for coverage.
pub fn language_counts(files: &[(String, crate::model::Language)]) -> BTreeMap<String, u32> {
    let mut map = BTreeMap::new();
    for (_, lang) in files {
        *map.entry(lang.as_str().to_string()).or_insert(0) += 1;
    }
    map
}

fn generated_class(lower_name: &str) -> SourceClass {
    if lower_name.contains(".min.") || lower_name.ends_with("-min.js") {
        SourceClass::Minified
    } else if lower_name.contains(".bundle.") || lower_name.contains(".chunk.") {
        SourceClass::Bundled
    } else {
        SourceClass::Generated
    }
}
