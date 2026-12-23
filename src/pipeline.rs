//! Analysis pipeline: discover, parse in parallel with a bounded pool, resolve
//! edges, apply rules and build one report. The same pipeline runs for the
//! current working tree (`scan`) and for both sides of a comparison (`diff`).

use crate::config::Settings;
use crate::discover::{self, SourceFile};
use crate::js::adapter::{parse_js, JsExtras, ParsedJs};
use crate::js::package::{glob_like_match, not_provable_unused, EntrySpec, JsPackage};
use crate::js::resolve::{
    apply_resolution, build_paths_config, compute_entries, resolve_file, FileIndex, JsResolver,
    PathsConfig,
};
use crate::model::*;
use crate::rules;
use crate::rust::adapter::{parse_rust, ParsedRust};
use crate::rust::cargo::{discover_manifests, CargoWorkspace};
use crate::rust::resolve::{build_rust_graph, RustGraph};
use crate::rust::visitor::{collect as collect_lex, plain_uses, LexRef};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const SCHEMA_VERSION: &str = "1.0";

/// Facts kept for one analyzed file.
pub enum FileFacts {
    Rust(Box<ParsedRust>),
    Js(Box<ParsedJs>),
    /// Python, Go or Java facts from the v0.2 tree-sitter adapters.
    Lang(Box<crate::langs::ParsedTs>),
}

impl FileFacts {
    pub fn language(&self) -> Option<Language> {
        match self {
            FileFacts::Rust(_) => Some(Language::Rust),
            FileFacts::Js(p) => p.facts.language,
            FileFacts::Lang(p) => Some(p.language),
        }
    }
    pub fn functions(&self) -> &[FunctionFact] {
        match self {
            FileFacts::Rust(p) => &p.facts.functions,
            FileFacts::Js(p) => &p.facts.functions,
            FileFacts::Lang(p) => &p.facts.functions,
        }
    }
    pub fn lang(&self) -> Option<&crate::langs::ParsedTs> {
        match self {
            FileFacts::Lang(p) => Some(p),
            _ => None,
        }
    }
}

/// All resolved state for one side of an analysis.
pub struct SideAnalysis {
    syntax_cache: Option<crate::cache::SyntaxCache>,
    pub coverage: Coverage,
    pub diagnostics: Vec<Diagnostic>,
    /// Paths (relative) that were excluded by policy or ignore rules.
    pub excluded_paths: BTreeSet<String>,
    pub files: BTreeMap<String, FileFacts>,
    /// Effective source-text hashes are not needed; text kept for Rust lexical scans.
    pub rust_src: BTreeMap<String, String>,
    /// Source classification (authored/generated/minified/bundled/third-party).
    pub source_classes: BTreeMap<String, crate::discover::SourceClass>,
    pub source_class_reasons: BTreeMap<String, String>,
    /// Project roots detected from manifests/workspaces (nearest root wins).
    pub project_roots: Vec<String>,
    /// Logical lines per analyzed source file (for per-scope health scoring).
    pub logical_lines_by_file: BTreeMap<String, u64>,
    /// Structural/inventory-only formats and languages (no six-rule claims).
    pub structural: BTreeMap<String, crate::structural::StructuralFact>,
    pub cargo: CargoWorkspace,
    pub rust_graph: RustGraph,
    pub js_resolver_index: FileIndex,
    pub js_packages: Vec<JsPackage>,
    pub js_paths: PathsConfig,
    pub js_entries: BTreeSet<String>,
    /// Config entries that resolved to analyzed files.
    pub config_entries: BTreeSet<String>,
    /// Paths of files that failed to parse, with reason.
    pub failed: BTreeMap<String, String>,
    pub settings: Settings,
    /// Directories that contain a manifest (package.json or Cargo.toml),
    /// including manifests that failed to parse. Used to group files for
    /// partial-analysis comparisons.
    pub hint_dirs: BTreeSet<String>,
    /// Content hashes for every file of this side (rename detection).
    pub content_ids: BTreeMap<String, [u8; 20]>,
    /// Manifest / framework-config files that are read for evidence but do
    /// not receive source rules; they count as analyzed coverage but are
    /// listed in `coverage.unsupported`.
    pub unsupported_analyzed: Vec<String>,
    /// Cargo.toml / package.json / go.mod etc. text kept for evidence.
    pub manifest_texts: BTreeMap<String, String>,
    /// Text of all recognized project/workspace manifests (including pyproject,
    /// composer, pubspec, Gradle and .NET) used for project names and boundaries.
    pub project_manifests: BTreeMap<String, String>,
    /// v0.2 language graphs (built once per side from parsed facts).
    pub py_graph: crate::langs::resolve::PyGraph,
    pub go_graph: crate::langs::resolve::GoGraph,
    pub java_graph: crate::langs::resolve::JavaGraph,
    /// Parse failures of the v0.2 languages (file → reason).
    pub lang_failed: BTreeMap<String, String>,
    /// Measured inputs for the health score (lines, functions, units).
    pub health_metrics: crate::health::HealthMetrics,
    /// Framework names detected from layout/config conventions.
    pub frameworks: Vec<String>,
}

impl SideAnalysis {
    /// Project root that owns `path` (longest matching manifest/workspace root).
    pub fn project_for(&self, path: &str) -> String {
        let mut best: Option<&str> = None;
        for r in &self.project_roots {
            let inside = r.is_empty()
                || path == r.as_str()
                || path
                    .strip_prefix(r.as_str())
                    .is_some_and(|rest| rest.starts_with('/'));
            if inside && best.map(|b| r.len() > b.len()).unwrap_or(true) {
                best = Some(r.as_str());
            }
        }
        best.unwrap_or("").to_string()
    }

    /// Index of the package (nearest directory prefix) that owns `path`.
    pub fn js_package_for(&self, path: &str) -> Option<usize> {
        let mut best: Option<(usize, usize)> = None;
        for (i, pkg) in self.js_packages.iter().enumerate() {
            let inside = pkg.dir.is_empty() || path.starts_with(&format!("{}/", pkg.dir));
            if inside && best.map(|(_, d)| pkg.dir.len() > d).unwrap_or(true) {
                best = Some((i, pkg.dir.len()));
            }
        }
        best.map(|(i, _)| i)
    }

    pub fn empty(settings: Settings) -> Self {
        SideAnalysis {
            syntax_cache: None,
            coverage: Coverage::default(),
            diagnostics: Vec::new(),
            excluded_paths: BTreeSet::new(),
            files: BTreeMap::new(),
            rust_src: BTreeMap::new(),
            source_classes: BTreeMap::new(),
            source_class_reasons: BTreeMap::new(),
            project_roots: Vec::new(),
            logical_lines_by_file: BTreeMap::new(),
            structural: BTreeMap::new(),
            cargo: CargoWorkspace::default(),
            rust_graph: RustGraph::default(),
            js_resolver_index: FileIndex::default(),
            js_packages: Vec::new(),
            js_paths: PathsConfig::default(),
            js_entries: BTreeSet::new(),
            config_entries: BTreeSet::new(),
            failed: BTreeMap::new(),
            settings,
            hint_dirs: BTreeSet::new(),
            content_ids: BTreeMap::new(),
            unsupported_analyzed: Vec::new(),
            manifest_texts: BTreeMap::new(),
            project_manifests: BTreeMap::new(),
            py_graph: crate::langs::resolve::PyGraph::empty(),
            go_graph: crate::langs::resolve::GoGraph::empty(),
            java_graph: crate::langs::resolve::JavaGraph::empty(),
            lang_failed: BTreeMap::new(),
            health_metrics: crate::health::HealthMetrics::default(),
            frameworks: Vec::new(),
        }
    }

    /// Nearest manifest directory for a path (for grouping files).
    /// Language family of a path for partial-analysis grouping and taint scopes.
    pub fn family_of(&self, path: &str) -> &'static str {
        let lower = path.to_ascii_lowercase();
        if let Some(lang) = crate::langs::language_for_extra_path(path) {
            return lang.family();
        }
        let families: &[(&str, &[&str])] = &[
            ("rust", &[".rs", "cargo.toml"]),
            ("python", &[".py", ".pyi", "pyproject.toml", "setup.cfg"]),
            ("go", &[".go", "go.mod"]),
            (
                "java",
                &[".java", "pom.xml", "build.gradle", "build.gradle.kts"],
            ),
        ];
        families
            .iter()
            .find(|(_, suffixes)| suffixes.iter().any(|suffix| lower.ends_with(suffix)))
            .map_or("js", |(family, _)| *family)
    }

    /// Manifest directory prefix that groups `path` for partial-analysis
    /// comparisons (nearest enclosing manifest/package root of the same family).
    pub fn manifest_dir_of(&self, path: &str) -> String {
        let fam = self.family_of(path);
        let candidates: BTreeSet<String> = match fam {
            "python" => self.py_graph.source_roots.iter().cloned().collect(),
            "go" => self
                .go_graph
                .modules
                .iter()
                .map(|(d, _)| d.clone())
                .collect(),
            "java" => self.java_graph.source_roots.iter().cloned().collect(),
            _ => self.hint_dirs.iter().cloned().collect(),
        };
        let mut best: Option<String> = None;
        for d in candidates {
            let inside = d.is_empty() || path == d.as_str() || path.starts_with(&format!("{d}/"));
            if inside && best.as_ref().map(|b| d.len() > b.len()).unwrap_or(true) {
                best = Some(d);
            }
        }
        best.unwrap_or_default()
    }

    /// Group key for partial-analysis comparisons: language family + manifest dir.
    pub fn group_key(&self, path: &str) -> String {
        format!("{}:{}", self.family_of(path), self.manifest_dir_of(path))
    }

    /// Group keys that contain at least one failed file.
    pub fn failed_group_keys(&self) -> BTreeSet<String> {
        self.failed.keys().map(|p| self.group_key(p)).collect()
    }

    pub fn has_failed_in_group(&self, path: &str) -> bool {
        let key = self.group_key(path);
        self.failed.keys().any(|p| self.group_key(p) == key)
    }
}

#[derive(Default)]
struct Inputs {
    rust_files: Vec<(String, String)>,
    js_files: Vec<(String, String)>,
    manifest_texts: BTreeMap<String, String>,
    tsconfig_texts: BTreeMap<String, String>,
    package_texts: BTreeMap<String, String>,
    next_configs: Vec<String>,
    lang_files: BTreeMap<Language, Vec<(String, String)>>,
    go_mods: BTreeMap<String, String>,
    python_markers: Vec<String>,
}

impl Inputs {
    fn merge(&mut self, other: Inputs) {
        self.manifest_texts.extend(other.manifest_texts);
        self.tsconfig_texts.extend(other.tsconfig_texts);
        self.package_texts.extend(other.package_texts);
        self.next_configs.extend(other.next_configs);
        self.go_mods.extend(other.go_mods);
        self.python_markers.extend(other.python_markers);
        for (lang, mut files) in other.lang_files {
            self.lang_files.entry(lang).or_default().append(&mut files);
        }
    }

    fn sort_deterministic(&mut self) {
        self.next_configs.sort();
        self.python_markers.sort();
        self.python_markers.dedup();
        for files in self.lang_files.values_mut() {
            files.sort_by(|a, b| a.0.cmp(&b.0));
        }
    }
}
fn encoding_failure(
    path: &str,
    coverage: &mut Coverage,
    out: &mut SideAnalysis,
    detail: &str,
) -> Option<String> {
    coverage.failed += 1;
    coverage.unsupported.push(CoverageReason {
        path: path.to_string(),
        reason: detail.to_string(),
    });
    out.failed.insert(path.to_string(), detail.to_string());
    out.diagnostics.push(
        Diagnostic::error(
            "invalid-encoding",
            format!("file is not valid UTF-8/UTF-16 and was not analyzed: {detail}"),
        )
        .with_path(path.to_string()),
    );
    None
}

fn decode(
    bytes: Vec<u8>,
    path: &str,
    coverage: &mut Coverage,
    out: &mut SideAnalysis,
) -> Option<String> {
    if bytes.starts_with(&[0xef, 0xbb, 0xbf]) {
        return match String::from_utf8(bytes[3..].to_vec()) {
            Ok(text) => Some(text),
            Err(_) => encoding_failure(path, coverage, out, "invalid UTF-8 after BOM"),
        };
    }
    let utf16_bom = if bytes.starts_with(&[0xff, 0xfe]) {
        Some((encoding_rs::UTF_16LE, 2usize, "UTF-16LE"))
    } else if bytes.starts_with(&[0xfe, 0xff]) {
        Some((encoding_rs::UTF_16BE, 2usize, "UTF-16BE"))
    } else {
        None
    };
    if let Some((encoding, bom, label)) = utf16_bom {
        let (text, had_errors) = encoding.decode_without_bom_handling(&bytes[bom..]);
        if had_errors {
            return encoding_failure(path, coverage, out, "invalid UTF-16 sequence");
        }
        out.diagnostics.push(
            Diagnostic::warning("encoding", format!("decoded source as {label}"))
                .with_path(path.to_string()),
        );
        return Some(text.into_owned());
    }
    match String::from_utf8(bytes) {
        Ok(text) => Some(text),
        Err(err) => {
            let bytes = err.into_bytes();
            if crate::discover::looks_like_utf16(&bytes) {
                let even_nuls = bytes.iter().step_by(2).filter(|&&b| b == 0).count();
                let odd_nuls = bytes.iter().skip(1).step_by(2).filter(|&&b| b == 0).count();
                let (encoding, label) = if odd_nuls >= even_nuls {
                    (encoding_rs::UTF_16LE, "UTF-16LE")
                } else {
                    (encoding_rs::UTF_16BE, "UTF-16BE")
                };
                let (text, had_errors) = encoding.decode_without_bom_handling(&bytes);
                if !had_errors {
                    out.diagnostics.push(
                        Diagnostic::warning(
                            "encoding",
                            format!("decoded source as {label} without BOM"),
                        )
                        .with_path(path.to_string()),
                    );
                    return Some(text.into_owned());
                }
            }
            encoding_failure(path, coverage, out, "unsupported or invalid text encoding")
        }
    }
}
type ManifestMap = BTreeMap<String, String>;
fn manifest_bucket<'a>(
    name: &str,
    cargo: &'a mut ManifestMap,
    js: &'a mut ManifestMap,
    ts: &'a mut ManifestMap,
    other: &'a mut ManifestMap,
) -> Option<&'a mut ManifestMap> {
    match name {
        "cargo.toml" => Some(cargo),
        "package.json" => Some(js),
        "go.mod" => Some(other),
        file if file.starts_with("tsconfig") && file.ends_with(".json") => Some(ts),
        _ => None,
    }
}

fn parse_lang_files(
    lang_files: BTreeMap<Language, Vec<(String, String)>>,
    out: &mut SideAnalysis,
    coverage: &mut Coverage,
    pool_threads: usize,
) -> BTreeMap<String, crate::langs::ParsedTs> {
    let mut all: Vec<(Language, String, String)> = Vec::new();
    for (lang, files) in lang_files {
        for (path, text) in files {
            all.push((lang, path, text));
        }
    }
    let parsed: Vec<Result<crate::langs::ParsedTs, (String, String)>> = run_pool(
        &all,
        pool_threads,
        |(lang, path, text)| match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::cache::parsed(out.syntax_cache.as_ref(), path, text, || {
                crate::langs::parse_file(path, text, *lang)
            })
        })) {
            Ok(r) => r.map_err(|e| (path.clone(), e)),
            Err(_) => Err((path.clone(), "parser panicked on this input".to_string())),
        },
    );
    let mut map: BTreeMap<String, crate::langs::ParsedTs> = BTreeMap::new();
    for item in parsed {
        match item {
            Ok(p) => {
                map.insert(p.facts.path.clone(), p);
            }
            Err((path, msg)) => {
                coverage.failed += 1;
                coverage.unsupported.push(CoverageReason {
                    path: path.clone(),
                    reason: msg.clone(),
                });
                out.failed.insert(path.clone(), msg.clone());
                out.lang_failed.insert(path.clone(), msg.clone());
                out.diagnostics.push(
                    Diagnostic::error(
                        "parse-error",
                        format!("file could not be fully parsed: {msg}"),
                    )
                    .with_path(path),
                );
            }
        }
    }
    map
}
fn classify(files: Vec<SourceFile>, out: &mut SideAnalysis, coverage: &mut Coverage) -> Inputs {
    // Classify files.
    let mut rust_files: Vec<(String, String)> = Vec::new();
    let mut js_files: Vec<(String, String)> = Vec::new();
    let mut manifest_texts: BTreeMap<String, String> = BTreeMap::new();
    let mut tsconfig_texts: BTreeMap<String, String> = BTreeMap::new();
    let mut package_texts: BTreeMap<String, String> = BTreeMap::new();
    let mut next_configs: Vec<String> = Vec::new();
    let mut lang_files: BTreeMap<Language, Vec<(String, String)>> = BTreeMap::new();
    let mut go_mods: BTreeMap<String, String> = BTreeMap::new();
    let mut python_markers: Vec<String> = Vec::new();
    for f in files {
        out.content_ids
            .insert(f.path.clone(), crate::report::content_id(&f.bytes));
        let name = f
            .path
            .rsplit('/')
            .next()
            .unwrap_or(&f.path)
            .to_ascii_lowercase();
        if matches!(
            name.as_str(),
            "package.json"
                | "cargo.toml"
                | "pyproject.toml"
                | "setup.py"
                | "setup.cfg"
                | "pom.xml"
                | "build.gradle"
                | "build.gradle.kts"
                | "go.mod"
        ) {
            out.hint_dirs
                .insert(crate::js::resolve::parent_dir(&f.path));
        }
        out.source_classes.insert(f.path.clone(), f.class);
        if !f.class_reason.is_empty() {
            out.source_class_reasons
                .insert(f.path.clone(), f.class_reason.clone());
        }
        let Some(text) = decode(f.bytes, &f.path, coverage, out) else {
            continue;
        };
        if crate::projects::is_project_manifest_name(&name) {
            out.project_manifests.insert(f.path.clone(), text.clone());
        }
        if let Some(map) = manifest_bucket(
            &name,
            &mut manifest_texts,
            &mut package_texts,
            &mut tsconfig_texts,
            &mut go_mods,
        ) {
            // go.mod is evidence for Go package edges, not a rule input; it is
            // reported as analyzed-for-evidence below so it does not count as a
            // silently ignored file.
            if name == "go.mod" {
                out.unsupported_analyzed.push(f.path.clone());
            }
            map.insert(f.path, text);
            continue;
        }
        if name.starts_with("next.config.") {
            next_configs.push(f.path.clone());
        }
        if matches!(name.as_str(), "pyproject.toml" | "setup.py" | "setup.cfg") {
            python_markers.push(f.path.clone());
        }
        let item = (f.path, text);
        if item.0.to_ascii_lowercase().ends_with(".rs") {
            let n = crate::health::count_logical_lines(&item.0, &item.1);
            out.health_metrics.logical_lines += n;
            out.logical_lines_by_file.insert(item.0.clone(), n);
            rust_files.push(item);
        } else if crate::js::language_for_path(&item.0).is_some() {
            let n = crate::health::count_logical_lines(&item.0, &item.1);
            out.health_metrics.logical_lines += n;
            out.logical_lines_by_file.insert(item.0.clone(), n);
            js_files.push(item);
        } else if let Some(lang) = crate::langs::language_for_extra_path(&item.0) {
            let n = crate::health::count_logical_lines(&item.0, &item.1);
            out.health_metrics.logical_lines += n;
            out.logical_lines_by_file.insert(item.0.clone(), n);
            lang_files.entry(lang).or_default().push(item);
        } else if crate::embedded::is_embedded_path(&item.0)
            && crate::embedded::extract_scripts(&item.0, &item.1).is_some()
        {
            // Vue/Svelte/HTML inline script blocks use the full JS/TS adapter
            // on masked text so line and column numbers stay original.
            let n = crate::health::count_logical_lines(&item.0, &item.1);
            out.health_metrics.logical_lines += n;
            out.logical_lines_by_file.insert(item.0.clone(), n);
            js_files.push(item);
        } else if let Some(fact) = crate::structural::analyze(&item.0, &item.1) {
            out.diagnostics.extend(fact.diagnostics.clone());
            out.unsupported_analyzed.push(item.0.clone());
            out.structural.insert(item.0, fact);
        } else {
            out.unsupported_analyzed.push(item.0);
        }
    }
    rust_files.sort_by(|a, b| a.0.cmp(&b.0));
    js_files.sort_by(|a, b| a.0.cmp(&b.0));
    for v in lang_files.values_mut() {
        v.sort_by(|a, b| a.0.cmp(&b.0));
    }
    python_markers.sort();

    Inputs {
        rust_files,
        js_files,
        lang_files,
        go_mods,
        python_markers,
        manifest_texts,
        tsconfig_texts,
        package_texts,
        next_configs,
    }
}
fn parse_rust_files(
    rust_files: Vec<(String, String)>,
    out: &mut SideAnalysis,
    coverage: &mut Coverage,
    pool_threads: usize,
) -> BTreeMap<String, ParsedRust> {
    // Parse Rust files with a bounded scope pool (syn parse + visitor).
    let rust_parsed: Vec<Result<ParsedRust, (String, String)>> = run_pool(
        &rust_files,
        pool_threads,
        |(path, text)| match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::cache::parsed(out.syntax_cache.as_ref(), path, text, || {
                parse_rust(path, text)
            })
        })) {
            Ok(r) => r.map_err(|e| (path.clone(), e)),
            Err(_) => Err((path.clone(), "parser panicked on this input".to_string())),
        },
    );
    let mut rust_map: BTreeMap<String, ParsedRust> = BTreeMap::new();
    // Keep the source text of every Rust file that parsed: DEAD002 needs a
    // lexical scan for macro and attribute references, including files that
    // failed to parse (a reference inside broken code still counts).
    for (path, text) in rust_files {
        out.rust_src.insert(path, text);
    }
    for item in rust_parsed {
        match item {
            Ok(p) => {
                let path = p.facts.path.clone();
                rust_map.insert(path, p);
            }
            Err((path, msg)) => {
                coverage.failed += 1;
                coverage.unsupported.push(CoverageReason {
                    path: path.clone(),
                    reason: msg.clone(),
                });
                out.failed.insert(path.clone(), msg.clone());
                out.diagnostics.push(
                    Diagnostic::error("parse-error", format!("file could not be parsed: {msg}"))
                        .with_path(path),
                );
            }
        }
    }

    rust_map
}
fn parse_js_files(
    js_files: Vec<(String, String)>,
    out: &mut SideAnalysis,
    coverage: &mut Coverage,
    pool_threads: usize,
) -> BTreeMap<String, ParsedJs> {
    // Parse JS/TS files with a bounded scope pool (each Oxc arena is local to one task).
    let parsed_js: Vec<Result<ParsedJs, (String, String)>> = run_pool(
        &js_files,
        pool_threads,
        |(path, text)| match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::cache::parsed(out.syntax_cache.as_ref(), path, text, || {
                parse_js(path, text)
            })
        })) {
            Ok(r) => r.map_err(|e| (path.clone(), e)),
            Err(_) => Err((path.clone(), "parser panicked on this input".to_string())),
        },
    );
    let mut js_map: BTreeMap<String, ParsedJs> = BTreeMap::new();
    for item in parsed_js {
        match item {
            Ok(p) => {
                let path = p.facts.path.clone();
                js_map.insert(path, p);
            }
            Err((path, msg)) => {
                coverage.failed += 1;
                coverage.unsupported.push(CoverageReason {
                    path: path.clone(),
                    reason: msg.clone(),
                });
                out.failed.insert(path.clone(), msg.clone());
                out.diagnostics.push(
                    Diagnostic::error("parse-error", format!("file could not be parsed: {msg}"))
                        .with_path(path),
                );
            }
        }
    }

    js_map
}
fn record_coverage(
    out: &mut SideAnalysis,
    mut coverage: Coverage,
    rust_map: &BTreeMap<String, ParsedRust>,
    js_map: &BTreeMap<String, ParsedJs>,
    lang_map: &BTreeMap<String, crate::langs::ParsedTs>,
    manifest_texts: &BTreeMap<String, String>,
) {
    // Language counts.
    let mut lang_counts: BTreeMap<String, u32> = BTreeMap::new();
    for p in rust_map.values() {
        *lang_counts
            .entry(Language::Rust.as_str().to_string())
            .or_insert(0) += 1;
        let _ = p;
    }
    for p in js_map.values() {
        if let Some(l) = p.facts.language {
            *lang_counts.entry(l.as_str().to_string()).or_insert(0) += 1;
        }
    }
    for p in lang_map.values() {
        *lang_counts
            .entry(p.language.as_str().to_string())
            .or_insert(0) += 1;
    }
    for (path, fact) in &out.structural {
        if fact.family == "inventory-only" {
            coverage.excluded += 1;
        } else {
            *lang_counts.entry(fact.language.clone()).or_insert(0) += 1;
        }
        coverage.unsupported.push(CoverageReason {
            path: path.clone(),
            reason: fact.coverage_reason(),
        });
    }
    for p in js_map.values() {
        if matches!(
            p.facts.language,
            Some(Language::Vue | Language::Svelte | Language::Html)
        ) {
            coverage.unsupported.push(CoverageReason {
                path: p.facts.path.clone(),
                reason: "embedded inline script analyzed with JavaScript/TypeScript rules; templates and styles are not analyzed".to_string(),
            });
        }
    }
    coverage.analyzed = rust_map.len() as u32
        + js_map.len() as u32
        + lang_map.len() as u32
        + out
            .unsupported_analyzed
            .iter()
            .filter(|p| {
                !out.structural
                    .get(*p)
                    .is_some_and(|s| s.family == "inventory-only")
            })
            .count() as u32;
    for p in &out.unsupported_analyzed {
        if out.structural.contains_key(p) {
            continue;
        }
        coverage.unsupported.push(CoverageReason {
            path: p.clone(),
            reason:
                "supported-for-evidence file (manifest or framework config); no source rules apply"
                    .to_string(),
        });
    }
    coverage.languages = lang_counts;
    coverage
        .unsupported
        .sort_by(|a, b| a.path.cmp(&b.path).then(a.reason.cmp(&b.reason)));
    coverage.unsupported.dedup();
    out.coverage = coverage;

    // ---- Cargo ----
    let all_known: Vec<String> = manifest_texts
        .keys()
        .chain(rust_map.keys())
        .chain(js_map.keys())
        .cloned()
        .collect();
    let mut sorted_known = all_known.clone();
    sorted_known.sort();
    out.cargo = discover_manifests(&sorted_known, manifest_texts);
    let cargo_failures: Vec<(String, String)> = out.cargo.diagnostics.clone();
    for (path, msg) in cargo_failures {
        out.coverage.failed += 1;
        out.failed.insert(path.clone(), msg.clone());
        out.coverage.unsupported.push(CoverageReason {
            path: path.clone(),
            reason: format!("Cargo manifest could not be parsed: {msg}"),
        });
        out.diagnostics.push(
            Diagnostic::error(
                "cargo-manifest",
                format!(
                    "Cargo manifest could not be parsed ({msg}); Cargo targets from it are unknown"
                ),
            )
            .with_path(path),
        );
    }
}
fn packages(
    out: &mut SideAnalysis,
    package_texts: BTreeMap<String, String>,
    next_configs: Vec<String>,
    js_map: &BTreeMap<String, ParsedJs>,
) -> Vec<JsPackage> {
    // ---- JS packages, tsconfig paths, entries ----
    let mut js_packages: Vec<JsPackage> = Vec::new();
    for (path, text) in &package_texts {
        let dir = match path.rsplit_once('/') {
            Some((d, _)) => d.to_string(),
            None => String::new(),
        };
        match crate::js::package::parse_package_json(&dir, text) {
            Ok((pkg, _)) => js_packages.push(pkg),
            Err(e) => {
                out.diagnostics.push(Diagnostic::error("package-json", format!("package.json could not be parsed ({e}); dependency and entry checks are skipped for this package")).with_path(path.clone()));
                out.coverage.failed += 1;
                out.failed.insert(
                    path.clone(),
                    format!("package.json could not be parsed: {e}"),
                );
                out.coverage.unsupported.push(CoverageReason {
                    path: path.clone(),
                    reason: format!("package.json could not be parsed: {e}"),
                });
            }
        }
    }
    for nconf in &next_configs {
        let dir = match nconf.rsplit_once('/') {
            Some((d, _)) => d.to_string(),
            None => String::new(),
        };
        if !js_packages.iter().any(|p| p.dir == dir) {
            js_packages.push(JsPackage {
                dir,
                name: None,
                dependencies: BTreeMap::new(),
                peer_dependencies: BTreeMap::new(),
                optional_dependencies: BTreeMap::new(),
                dev_dependencies: BTreeMap::new(),
                entries: Vec::new(),
                script_text: String::new(),
                next: true,
                files: Vec::new(),
            });
        } else if let Some(p) = js_packages.iter_mut().find(|p| p.dir == dir) {
            p.next = true;
        }
    }
    if js_packages.is_empty() && !js_map.is_empty() {
        js_packages.push(JsPackage {
            dir: String::new(),
            name: None,
            dependencies: BTreeMap::new(),
            peer_dependencies: BTreeMap::new(),
            optional_dependencies: BTreeMap::new(),
            dev_dependencies: BTreeMap::new(),
            entries: Vec::new(),
            script_text: String::new(),
            next: false,
            files: Vec::new(),
        });
    }
    // Longest dir first for ownership lookups; compute_entries iterates all.
    js_packages.sort_by(|a, b| a.dir.cmp(&b.dir));
    for p in &mut js_packages {
        p.files = js_map
            .keys()
            .filter(|f| p.dir.is_empty() || f.starts_with(&format!("{}/", p.dir)))
            .cloned()
            .collect();
    }
    js_packages
}

// Discovery-level failures (unreadable, binary, oversized) must taint their
// comparison group just like parse failures do in diff mode.
fn record_discovery_failures(side: &mut SideAnalysis) {
    let failures: Vec<(String, String)> = side
        .diagnostics
        .iter()
        .filter(|d| d.level == SeverityKind::Error)
        .filter_map(|d| {
            d.path
                .as_ref()
                .map(|path| (path.clone(), d.message.clone()))
        })
        .collect();
    for (path, message) in failures {
        side.failed.entry(path).or_insert(message);
    }
}

/// Parse a set of discovered source files in parallel and return the analysis.
/// `files` are source/manifest files from discovery (owned bytes).
pub fn analyze_sources(
    files: Vec<SourceFile>,
    excluded_paths: BTreeSet<String>,
    mut coverage: Coverage,
    diagnostics: Vec<Diagnostic>,
    settings: Settings,
    threads: Option<usize>,
) -> SideAnalysis {
    let mut out = SideAnalysis::empty(settings.clone());
    let files: Vec<SourceFile> = files
        .into_iter()
        .filter(|f| !excluded_paths.contains(&f.path))
        .collect();
    out.excluded_paths = excluded_paths;
    out.diagnostics = diagnostics;
    record_discovery_failures(&mut out);

    let mut inputs = classify(files, &mut out, &mut coverage);
    let pool_threads = effective_threads(threads);
    let rust_map = parse_rust_files(inputs.rust_files, &mut out, &mut coverage, pool_threads);
    inputs.rust_files = Vec::new();
    let js_map = parse_js_files(inputs.js_files, &mut out, &mut coverage, pool_threads);
    inputs.js_files = Vec::new();
    let lang_map = parse_lang_files(
        std::mem::take(&mut inputs.lang_files),
        &mut out,
        &mut coverage,
        pool_threads,
    );
    finalize_sources(out, coverage, rust_map, js_map, lang_map, inputs)
}

fn effective_threads(threads: Option<usize>) -> usize {
    threads
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
                .min(8)
        })
        .clamp(1, 256)
}

/// Finish cross-file resolution, graph construction, fact storage and health
/// metrics after every file has been parsed. Shared by eager and streaming
/// analysis so both paths produce identical reports.
fn finalize_sources(
    mut out: SideAnalysis,
    coverage: Coverage,
    rust_map: BTreeMap<String, ParsedRust>,
    mut js_map: BTreeMap<String, ParsedJs>,
    lang_map: BTreeMap<String, crate::langs::ParsedTs>,
    inputs: Inputs,
) -> SideAnalysis {
    let Inputs {
        manifest_texts,
        tsconfig_texts,
        package_texts,
        next_configs,
        go_mods,
        python_markers,
        ..
    } = inputs;
    let settings = out.settings.clone();
    out.manifest_texts = manifest_texts.clone();
    // A batch split can leave parses in insertion order; cross-file outputs
    // are BTreeMaps, but sort diagnostics added before finalization.
    record_coverage(
        &mut out,
        coverage,
        &rust_map,
        &js_map,
        &lang_map,
        &manifest_texts,
    );
    let js_packages = packages(&mut out, package_texts, next_configs, &js_map);
    let index = FileIndex {
        files: js_map.keys().cloned().collect(),
    };
    let (paths_cfg, path_diags) = build_paths_config(&tsconfig_texts);
    out.diagnostics.extend(path_diags);
    let mut config_entries: Vec<String> = Vec::new();
    for e in &settings.entries {
        let norm = e.trim_start_matches("./").replace('\\', "/");
        if let Some(res) = resolve_file(&index, &norm, true) {
            out.config_entries.insert(res.clone());
            config_entries.push(res);
        } else if rust_map.contains_key(&norm)
            || lang_map.contains_key(&norm)
            || out.failed.contains_key(&norm)
        {
            // The file exists and is handled by the Rust adapter (or failed to
            // analyze, which already produces a coverage diagnostic): a
            // configured entry is not a JS/TS module, and that is not a
            // limitation of the JS reachability analysis.
        } else if !norm.is_empty() {
            out.diagnostics.push(
                Diagnostic::warning(
                    "entry-not-found",
                    format!("configured entry `{e}` does not resolve to an analyzed JS/TS file"),
                )
                .with_path(norm),
            );
        }
    }
    let framework_paths: Vec<String> = js_map
        .keys()
        .cloned()
        .chain(manifest_texts.keys().cloned())
        .chain(rust_map.keys().cloned())
        .chain(lang_map.keys().cloned())
        .chain(out.structural.keys().cloned())
        .collect();
    let framework_detection = crate::framework::detect(framework_paths);
    out.frameworks = framework_detection.frameworks;
    for entry in framework_detection.js_entries {
        if let Some(res) = resolve_file(&index, &entry, true) {
            if !config_entries.contains(&res) {
                config_entries.push(res);
            }
        }
    }
    let (entries_info, entry_diags) =
        compute_entries(&js_packages, &index, &config_entries, &js_map);
    out.diagnostics.extend(entry_diags);
    out.js_entries = entries_info.entries.clone();
    out.js_resolver_index = index.clone();
    out.js_paths = paths_cfg.clone();
    out.js_packages = js_packages.clone();

    // ---- JS resolution ----
    let resolver = JsResolver {
        index: index.clone(),
        packages: js_packages.clone(),
        paths: paths_cfg.clone(),
        entries: entries_info,
        config_entries: config_entries.clone(),
    };
    for p in js_map.values_mut() {
        apply_resolution(p, &resolver, &mut out.diagnostics);
    }

    // ---- Rust resolution ----
    let rust_entries: Vec<_> = settings
        .entries
        .iter()
        .map(|e| e.replace('\\', "/"))
        .collect();
    out.rust_graph = build_rust_graph(&rust_map, &out.cargo, &rust_entries);
    out.diagnostics.extend(out.rust_graph.diagnostics.clone());

    // ---- v0.2 language graphs ----
    out.py_graph = crate::langs::resolve::build_py_graph(&lang_map, &rust_entries, &python_markers);
    out.go_graph = crate::langs::resolve::build_go_graph(&lang_map, &go_mods);
    out.java_graph = crate::langs::resolve::build_java_graph(&lang_map);
    out.diagnostics.extend(out.go_graph.diagnostics.clone());
    out.diagnostics.extend(out.java_graph.diagnostics.clone());

    // ---- Store facts ----
    for (path, p) in rust_map {
        out.files.insert(path, FileFacts::Rust(Box::new(p)));
    }
    for (path, p) in js_map {
        out.files.insert(path, FileFacts::Js(Box::new(p)));
    }
    for (path, p) in lang_map {
        out.files.insert(path, FileFacts::Lang(Box::new(p)));
    }
    out.project_roots = crate::projects::compute_project_roots(&out);
    compute_health_metrics(&mut out);
    out
}

/// Outcome of one streaming batch. Raw bytes and decoded source text are
/// dropped before the next batch; only compact parsed facts survive.
struct BatchAccumulator {
    rust_map: BTreeMap<String, ParsedRust>,
    js_map: BTreeMap<String, ParsedJs>,
    lang_map: BTreeMap<String, crate::langs::ParsedTs>,
    inputs: Inputs,
}

impl BatchAccumulator {
    fn new() -> Self {
        BatchAccumulator {
            rust_map: BTreeMap::new(),
            js_map: BTreeMap::new(),
            lang_map: BTreeMap::new(),
            inputs: Inputs::default(),
        }
    }

    fn process_batch(
        &mut self,
        files: Vec<SourceFile>,
        out: &mut SideAnalysis,
        coverage: &mut Coverage,
        pool_threads: usize,
    ) {
        let mut batch_inputs = classify(files, out, coverage);
        self.inputs.merge(Inputs {
            manifest_texts: std::mem::take(&mut batch_inputs.manifest_texts),
            tsconfig_texts: std::mem::take(&mut batch_inputs.tsconfig_texts),
            package_texts: std::mem::take(&mut batch_inputs.package_texts),
            next_configs: std::mem::take(&mut batch_inputs.next_configs),
            go_mods: std::mem::take(&mut batch_inputs.go_mods),
            python_markers: std::mem::take(&mut batch_inputs.python_markers),
            ..Default::default()
        });
        if !batch_inputs.rust_files.is_empty() {
            let rust_map = parse_rust_files(
                std::mem::take(&mut batch_inputs.rust_files),
                out,
                coverage,
                pool_threads,
            );
            self.rust_map.extend(rust_map);
        }
        if !batch_inputs.js_files.is_empty() {
            let js_map = parse_js_files(
                std::mem::take(&mut batch_inputs.js_files),
                out,
                coverage,
                pool_threads,
            );
            self.js_map.extend(js_map);
        }
        if !batch_inputs.lang_files.is_empty() {
            let lang_map = parse_lang_files(
                std::mem::take(&mut batch_inputs.lang_files),
                out,
                coverage,
                pool_threads,
            );
            self.lang_map.extend(lang_map);
        }
    }

    fn finish(self, out: SideAnalysis, coverage: Coverage) -> SideAnalysis {
        let BatchAccumulator {
            rust_map,
            js_map,
            lang_map,
            mut inputs,
        } = self;
        inputs.sort_deterministic();
        finalize_sources(out, coverage, rust_map, js_map, lang_map, inputs)
    }
}

/// Deterministic counters from a streaming analysis, surfaced as `scan_stats`.
#[derive(Debug, Clone, Default)]
pub struct StreamStats {
    pub candidate_files: usize,
    pub batches: u64,
    pub bytes_loaded: u64,
    pub workers: u64,
    pub memory_budget_bytes: u64,
    pub max_batch_bytes: u64,
    pub elapsed_ms: u64,
}

/// Input to the memory-budgeted streaming scan.
pub struct StreamScanInput {
    pub syntax_policy: Option<crate::cache::CachePolicy>,
    pub candidates: Vec<(String, PathBuf, u64)>,
    pub excluded_paths: BTreeSet<String>,
    pub coverage: Coverage,
    pub diagnostics: Vec<Diagnostic>,
}

/// Discovered file with its on-disk path and predicted size.
pub type StreamCandidateParts = (
    Vec<(String, PathBuf, u64)>,
    BTreeSet<String>,
    Coverage,
    Vec<Diagnostic>,
);

/// Split discovery output into candidates, excluded paths, coverage and diagnostics.
pub fn stream_candidates(found: discover::CandidateDiscovery) -> StreamCandidateParts {
    let candidates = found
        .candidates
        .into_iter()
        .map(|c| (c.rel, c.path, c.size))
        .collect();
    (
        candidates,
        found.excluded_paths,
        found.coverage,
        found.diagnostics,
    )
}

/// Analyze candidate files in memory-budgeted batches. Each batch is read and
/// classified in parallel, then parsed with the bounded parser pool; raw bytes
/// and decoded source text are dropped before the next batch. The batch
/// boundary depends only on file sizes and the budget, never on thread
/// scheduling, so reports remain deterministic for any thread count.
pub fn analyze_streaming(
    input: StreamScanInput,
    settings: Settings,
    threads: Option<usize>,
    memory_budget_bytes: usize,
) -> (SideAnalysis, StreamStats) {
    let mut out = SideAnalysis::empty(settings.clone());
    out.syntax_cache = input
        .syntax_policy
        .as_ref()
        .and_then(crate::cache::SyntaxCache::open);
    out.excluded_paths = input.excluded_paths;
    out.diagnostics = input.diagnostics;
    record_discovery_failures(&mut out);
    let mut coverage = input.coverage;
    let pool_threads = effective_threads(threads);
    let budget = memory_budget_bytes.max(1024 * 1024);
    let candidates = input.candidates;
    let total = candidates.len();
    let mut stats = StreamStats {
        candidate_files: total,
        workers: pool_threads as u64,
        memory_budget_bytes: budget as u64,
        ..Default::default()
    };
    let mut acc = BatchAccumulator::new();
    let started = std::time::Instant::now();
    // Fixed cap independent of worker count keeps batches and reports deterministic.
    let max_files_per_batch = 256usize;
    let mut index = 0usize;
    let mut processed = 0usize;
    while index < candidates.len() {
        if crate::cancel::requested() {
            break;
        }
        let start = index;
        let mut bytes = 0u64;
        while index < candidates.len() {
            let next = candidates[index].2;
            let count = index - start;
            if count > 0
                && (bytes.saturating_add(next) > budget as u64 || count >= max_files_per_batch)
            {
                break;
            }
            bytes = bytes.saturating_add(next);
            index += 1;
        }
        let batch = &candidates[start..index];
        let loaded = run_pool(batch, pool_threads, |(rel, path, _)| {
            discover::load_candidate(rel, path, &settings)
        });
        let mut files = Vec::new();
        let mut batch_bytes = 0u64;
        for item in loaded {
            processed += 1;
            match item {
                discover::LoadedFile::Accepted { file, diagnostics } => {
                    batch_bytes = batch_bytes.saturating_add(file.bytes.len() as u64);
                    out.diagnostics.extend(diagnostics);
                    let rel = file.path.clone();
                    files.push(file);
                    let elapsed = started.elapsed();
                    let secs = elapsed.as_secs_f64().max(0.001);
                    let rate = processed as f64 / secs;
                    crate::progress::emit_measured(
                        "analyzing",
                        processed as u64,
                        Some(total as u64),
                        Some(&rel),
                        elapsed.as_millis() as u64,
                        Some(rate),
                    );
                }
                discover::LoadedFile::Excluded {
                    path,
                    reason,
                    diagnostic,
                } => {
                    coverage.excluded += 1;
                    out.excluded_paths.insert(path.clone());
                    coverage.unsupported.push(CoverageReason {
                        path: path.clone(),
                        reason,
                    });
                    if let Some(d) = diagnostic {
                        out.diagnostics.push(d);
                    }
                    let elapsed = started.elapsed();
                    let secs = elapsed.as_secs_f64().max(0.001);
                    let rate = processed as f64 / secs;
                    crate::progress::emit_measured(
                        "analyzing",
                        processed as u64,
                        Some(total as u64),
                        Some(&path),
                        elapsed.as_millis() as u64,
                        Some(rate),
                    );
                }
                discover::LoadedFile::Failed {
                    path,
                    reason,
                    diagnostic,
                    exclude_path,
                } => {
                    coverage.failed += 1;
                    if exclude_path {
                        out.excluded_paths.insert(path.clone());
                    }
                    coverage.unsupported.push(CoverageReason { path, reason });
                    out.diagnostics.push(diagnostic);
                }
                discover::LoadedFile::Skipped => {}
            }
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        stats.batches += 1;
        stats.bytes_loaded = stats.bytes_loaded.saturating_add(batch_bytes);
        stats.max_batch_bytes = stats.max_batch_bytes.max(batch_bytes);
        crate::progress::emit("reading", index as u64, Some(total as u64), None);
        crate::progress::emit_message(
            "analyzing",
            &format!(
                "batch {}: parsing {} file(s), budget {} MiB",
                stats.batches,
                files.len(),
                (budget / (1024 * 1024)).max(1)
            ),
        );
        acc.process_batch(files, &mut out, &mut coverage, pool_threads);
    }
    stats.elapsed_ms = started.elapsed().as_millis() as u64;
    let analysis = acc.finish(out, coverage);
    (analysis, stats)
}

/// Derive health-score denominators from the parsed facts and graphs.
fn compute_health_metrics(out: &mut SideAnalysis) {
    let min_tokens = out.settings.min_clone_tokens;
    let separate = out.settings.generated_mode == crate::config::GeneratedMode::Separate;
    let counted = |path: &str| {
        !separate
            || out
                .source_classes
                .get(path)
                .is_none_or(|c| !c.is_generated())
    };
    let logical_lines = if separate {
        out.logical_lines_by_file
            .iter()
            .filter(|(p, _)| counted(p))
            .map(|(_, n)| *n)
            .sum()
    } else {
        out.health_metrics.logical_lines
    };
    let source_files = out.files.keys().filter(|p| counted(p)).count() as u64;
    let mut m = crate::health::HealthMetrics {
        logical_lines,
        source_files,
        ..Default::default()
    };
    for (path, facts) in &out.files {
        if !counted(path) {
            continue;
        }
        let functions = facts.functions();
        m.functions += functions.len() as u64;
        m.clone_eligible_functions += functions
            .iter()
            .filter(|f| f.clone.as_ref().is_some_and(|c| c.eligible(min_tokens)))
            .count() as u64;
        if matches!(facts, FileFacts::Js(_)) {
            m.cycle_capable_modules += 1;
        }
    }
    m.cycle_capable_modules += out.py_graph.files.len() as u64
        + out.go_graph.packages.len() as u64
        + out.java_graph.packages.len() as u64;
    let (measured, unmeasurable) = crate::rules::deps::dep002_coverage(out);
    m.measurable_dependencies = measured;
    m.unmeasurable_dep_packages = unmeasurable;
    out.health_metrics = m;
}

/// Run `f` over `items` with at most `threads` workers; results keep input order.
fn run_pool<T: Sync, R: Send>(items: &[T], threads: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let token = crate::cancel::current();
    let process = |chunk: &[T]| {
        chunk
            .iter()
            .take_while(|_| !token.as_ref().is_some_and(|t| t.is_cancelled()))
            .map(&f)
            .collect::<Vec<_>>()
    };
    if threads <= 1 || items.len() <= 1 {
        return process(items);
    }
    let chunk_size = items.len().div_ceil(threads);
    // Joining in input order preserves determinism without a lock per file.
    std::thread::scope(|scope| {
        let workers: Vec<_> = items
            .chunks(chunk_size)
            .map(|chunk| {
                let process = &process;
                scope.spawn(move || process(chunk))
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|thread| thread.join().expect("parser worker failed"))
            .collect()
    })
}

/// Result of running every rule on one side.
pub struct SideFindings {
    pub findings: Vec<Finding>,
    /// Rule-level diagnostics (suppressed-claim explanations).
    pub diagnostics: Vec<Diagnostic>,
}

/// Run all six rules on an analyzed side. `only` filters output categories but
/// every rule runs because rules share evidence (for example the reachability
/// root set).
pub fn run_rules(side: &SideAnalysis, _only: Option<&[Category]>) -> SideFindings {
    let mut findings: Vec<Finding> = Vec::new();
    let mut dead001_diags = Vec::new();
    findings.extend(rules::unreachable_modules(side, &mut dead001_diags));
    findings.extend(rules::rule_dead002(side));
    findings.extend(rules::rule_dup001(side));
    findings.extend(rules::rule_cplx001(side));
    findings.extend(rules::rule_dep001(side));
    findings.extend(rules::rule_dep002(side));
    SideFindings {
        findings: Finding::finalize(findings),
        diagnostics: dead001_diags,
    }
}

// ---------------------------------------------------------------------------
// Report assembly helpers shared by scan and diff
// ---------------------------------------------------------------------------

pub fn summarize(report_findings: &[Finding], visible: &[Finding], unknown: u32) -> Summary {
    let mut s = Summary {
        total: report_findings.len() as u32,
        visible: visible.len() as u32,
        unknown,
        ..Default::default()
    };
    for f in report_findings {
        match f.status {
            Status::Introduced => s.introduced += 1,
            Status::Existing => s.existing += 1,
            Status::Resolved => s.resolved += 1,
            Status::Current | Status::Unknown => {}
        }
    }
    for f in report_findings {
        if f.status != Status::Resolved {
            *s.by_rule.entry(f.rule_id.clone()).or_insert(0) += 1;
            *s.by_severity
                .entry(f.severity.as_str().to_string())
                .or_insert(0) += 1;
        }
    }
    s
}

/// Filter findings by category while keeping summary total honest.
pub fn filter_by_category(findings: Vec<Finding>, only: Option<&[Category]>) -> Vec<Finding> {
    match only {
        None => findings,
        Some(cats) => findings
            .into_iter()
            .filter(|f| cats.contains(&f.category))
            .collect(),
    }
}

/// Whether a finding meets the fail-on threshold (severity >= threshold).
pub fn meets_threshold(severity: Level, threshold: Level) -> bool {
    severity.rank() >= threshold.rank()
}

/// Scan a directory (current working tree) end to end.
pub fn scan_directory(
    root: &std::path::Path,
    settings: Settings,
    threads: Option<usize>,
) -> SideAnalysis {
    let disc = discover::discover(root, &settings, None);
    let DiscoveredParts {
        files,
        coverage,
        diagnostics,
        excluded,
    } = DiscoveredParts::from(disc);
    analyze_sources(files, excluded, coverage, diagnostics, settings, threads)
}

pub struct DiscoveredParts {
    pub files: Vec<SourceFile>,
    pub coverage: Coverage,
    pub diagnostics: Vec<Diagnostic>,
    pub excluded: BTreeSet<String>,
}

impl DiscoveredParts {
    pub fn from(d: discover::Discovered) -> Self {
        DiscoveredParts {
            files: d.files,
            coverage: d.coverage,
            diagnostics: d.diagnostics,
            excluded: d.excluded_paths,
        }
    }
}

/// Build (introduced, existing, resolved, unknown) for scan mode: every
/// finding is `current`.
pub fn current_status(findings: Vec<Finding>) -> Vec<Finding> {
    findings
        .into_iter()
        .map(|mut f| {
            f.status = Status::Current;
            f
        })
        .collect::<Vec<_>>()
        .pipe(Finding::finalize)
}

trait Pipe: Sized {
    fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R {
        f(self)
    }
}
impl<T> Pipe for T {}

// ---------------------------------------------------------------------------
// Unused-function facts for JS/TS (export liveness across modules)
// ---------------------------------------------------------------------------

/// Verify a private JS function is truly unreferenced across the import graph.
pub fn js_function_is_exported(facts: &ParsedJs, name: &str) -> bool {
    facts.extras.exported_locals.iter().any(|n| n == name)
}

/// Names imported from a JS module by any other analyzed module (for the
/// "exported but never imported" nuance: exported symbols are still public API
/// so DEAD002 does not apply; this helper feeds evidence only).
pub fn js_reexport_sources(facts: &ParsedJs, target: &str) -> bool {
    facts
        .extras
        .specifiers
        .iter()
        .any(|s| s.is_reexport && s.specifier == target)
}

/// Lexical helpers re-exported for DEAD002.
pub fn lexical_scan(src: &str) -> Vec<LexRef> {
    collect_lex(src)
}

pub fn lexical_plain_uses(idents: &[LexRef], name: &str) -> u32 {
    plain_uses(idents, name)
}

pub fn js_extras(p: &ParsedJs) -> &JsExtras {
    &p.extras
}

pub fn package_status(pkg: &JsPackage, name: &str) -> Option<&'static str> {
    not_provable_unused(name, pkg)
}

pub fn js_entry_spec_match(spec: &EntrySpec, rel_to_pkg: &str) -> bool {
    match spec {
        EntrySpec::File(f) => f == rel_to_pkg,
        EntrySpec::Glob(g) => glob_like_match(g, rel_to_pkg),
    }
}
