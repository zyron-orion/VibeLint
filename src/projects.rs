//! Project/workspace boundaries, per-project health and report summaries.
//!
//! Roots are derived from manifests and workspace files across Rust (Cargo),
//! Node (package.json, pnpm/turbo/nx workspaces), Go, Python, Java/Kotlin
//! (Maven/Gradle), PHP (Composer), .NET projects/solutions, CMake, Dart and
//! Ruby/Swift manifests. Files are assigned to the nearest enclosing project
//! root. Cross-project duplicate groups are prevented by scoping DUP001 with
//! [`crate::pipeline::SideAnalysis::project_for`].

use crate::health::{score_health, HealthMetrics, HealthReport};
use crate::model::*;
use crate::pipeline::{FileFacts, SideAnalysis};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectReport {
    /// Stable project id: manifest-root relative path, or "." for the root project.
    pub id: String,
    pub name: String,
    /// Root-relative directory ("" for the scanned root).
    pub root: String,
    pub ecosystems: Vec<String>,
    pub manifests: Vec<String>,
    pub files: u64,
    pub logical_lines: u64,
    pub languages: BTreeMap<String, u32>,
    pub findings: u32,
    pub findings_by_rule: BTreeMap<String, u32>,
    pub generated_files: u32,
    /// Framework names detected from project layout conventions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frameworks: Vec<String>,
    /// Independent health score for this project's files and findings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health: Option<HealthReport>,
}

#[derive(Debug, Clone, Default)]
struct Spec {
    ecosystems: BTreeSet<String>,
    manifests: BTreeSet<String>,
    explicit_name: Option<String>,
}

fn parent_dir(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some((d, _)) => d,
        None => "",
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Ecosystem label and whether this manifest marks a project root.
fn manifest_ecosystem(name: &str) -> Option<(&'static str, bool)> {
    let lower = name.to_ascii_lowercase();
    const ROOTS: &[(&str, &str)] = &[
        ("cargo.toml", "rust"),
        ("package.json", "node"),
        ("pnpm-workspace.yaml", "node-workspace"),
        ("turbo.json", "node-workspace"),
        ("nx.json", "node-workspace"),
        ("go.mod", "go"),
        ("go.work", "go-workspace"),
        ("pyproject.toml", "python"),
        ("setup.py", "python"),
        ("setup.cfg", "python"),
        ("pom.xml", "java"),
        ("build.gradle", "java"),
        ("build.gradle.kts", "java"),
        ("composer.json", "php"),
        ("cmakelists.txt", "cmake"),
        ("pubspec.yaml", "dart"),
        ("gemfile", "ruby"),
        ("package.swift", "swift"),
    ];
    if let Some(&(_, ecosystem)) = ROOTS.iter().find(|(file, _)| lower == *file) {
        return Some((ecosystem, true));
    }
    if [".csproj", ".fsproj", ".vbproj", ".sln"]
        .iter()
        .any(|suffix| lower.ends_with(suffix))
    {
        return Some(("dotnet", true));
    }
    if lower.ends_with(".gemspec") {
        return Some(("ruby", true));
    }
    // Workspace member declarations and settings files do not create an extra
    // project on their own; they attach to the directory's project.
    if matches!(
        lower.as_str(),
        "settings.gradle" | "settings.gradle.kts" | "requirements.txt" | "tsconfig.json"
    ) {
        return Some(("workspace-config", false));
    }
    None
}

/// True when a file name is a recognized project/workspace manifest.
pub fn is_project_manifest_name(name: &str) -> bool {
    manifest_ecosystem(name).is_some()
}

/// Extract a display name from manifest text when the ecosystem has a simple
/// name field (package.json, composer.json, Cargo.toml, pyproject.toml, pubspec).
pub fn manifest_name_from_text(name: &str, text: &str) -> Option<String> {
    let (eco, creates_root) = manifest_ecosystem(name)?;
    if !creates_root {
        return None;
    }
    parse_manifest_name(eco, text)
}

fn parse_manifest_name(ecosystem: &str, text: &str) -> Option<String> {
    match ecosystem {
        "node" | "php" => {
            let v: serde_json::Value = serde_json::from_str(text).ok()?;
            v.get("name").and_then(|n| n.as_str()).map(str::to_string)
        }
        "rust" => {
            let mut in_package = false;
            for line in text.lines() {
                let t = line.trim();
                if t.starts_with('[') {
                    in_package = t == "[package]";
                    continue;
                }
                if in_package {
                    if let Some(rest) = t.strip_prefix("name") {
                        let rest = rest.trim_start().strip_prefix('=')?.trim();
                        let name = rest.trim_matches('"').trim_matches('\'');
                        if !name.is_empty() {
                            return Some(name.to_string());
                        }
                    }
                }
            }
            None
        }
        "python" => {
            for line in text.lines() {
                let t = line.trim();
                if let Some(rest) = t.strip_prefix("name") {
                    let rest = rest.trim_start();
                    if let Some(rest) = rest.strip_prefix('=') {
                        let name = rest.trim().trim_matches('"').trim_matches('\'').trim();
                        if !name.is_empty() && !name.contains(' ') {
                            return Some(name.to_string());
                        }
                    }
                }
            }
            None
        }
        "dart" => {
            for line in text.lines() {
                if let Some(rest) = line.trim().strip_prefix("name:") {
                    let name = rest.trim();
                    if !name.is_empty() {
                        return Some(name.to_string());
                    }
                }
            }
            None
        }
        _ => None,
    }
}

/// Every accepted file path known to the side (parsed, manifest, evidence or failed).
fn known_paths(side: &SideAnalysis) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    out.extend(side.content_ids.keys().cloned());
    out.extend(side.files.keys().cloned());
    out.extend(side.manifest_texts.keys().cloned());
    out.extend(side.unsupported_analyzed.iter().cloned());
    out.extend(side.failed.keys().cloned());
    out.extend(side.project_manifests.keys().cloned());
    out.extend(side.coverage.unsupported.iter().map(|u| u.path.clone()));
    out
}

/// Detect project roots and descriptive metadata without requiring project_roots
/// to be populated yet.
fn detect_specs(side: &SideAnalysis) -> BTreeMap<String, Spec> {
    let mut specs: BTreeMap<String, Spec> = BTreeMap::new();
    for path in known_paths(side) {
        let name = file_name(&path);
        let Some((eco, creates_root)) = manifest_ecosystem(name) else {
            continue;
        };
        let root = parent_dir(&path).to_string();
        let entry = specs.entry(root.clone()).or_default();
        if creates_root {
            entry.ecosystems.insert(eco.to_string());
        } else {
            entry.ecosystems.insert("workspace-config".to_string());
        }
        entry.manifests.insert(path.clone());
        if creates_root {
            if let Some(text) = side
                .project_manifests
                .get(&path)
                .or_else(|| side.manifest_texts.get(&path))
            {
                if let Some(n) = parse_manifest_name(eco, text) {
                    entry.explicit_name.get_or_insert(n);
                }
            }
            if eco == "node" {
                if let Some(pkg) = side.js_packages.iter().find(|p| p.dir == root) {
                    if let Some(n) = &pkg.name {
                        entry.explicit_name = Some(n.clone());
                    }
                }
            }
        }
    }
    // Drop entries that only hold workspace-config files and have no explicit
    // root marker anywhere under them.
    specs.retain(|_, s| s.ecosystems.iter().any(|e| e != "workspace-config"));
    specs
}

fn root_for_path(path: &str, roots: &[String]) -> String {
    let mut best: Option<&str> = None;
    for r in roots {
        let matches = r.is_empty()
            || path == r.as_str()
            || path
                .strip_prefix(r.as_str())
                .is_some_and(|rest| rest.starts_with('/'));
        if matches && best.map(|b| r.len() > b.len()).unwrap_or(true) {
            best = Some(r.as_str());
        }
    }
    best.unwrap_or("").to_string()
}

/// Compute the sorted project-root list for a side and record `""` when files
/// exist outside every manifest directory.
pub fn compute_project_roots(side: &SideAnalysis) -> Vec<String> {
    let specs = detect_specs(side);
    let mut roots: Vec<String> = specs.keys().cloned().collect();
    roots.sort();
    let needs_root = side
        .files
        .keys()
        .chain(side.unsupported_analyzed.iter())
        .chain(side.failed.keys())
        .any(|p| root_for_path(p, &roots).is_empty() && !roots.iter().any(|r| r.is_empty()));
    if needs_root && !roots.iter().any(|r| r.is_empty()) {
        roots.push(String::new());
        roots.sort();
    }
    if roots.is_empty() {
        roots.push(String::new());
    }
    roots
}

fn display_name(root: &str, spec: Option<&Spec>, hint: Option<&str>) -> String {
    if let Some(name) = spec.and_then(|s| s.explicit_name.clone()) {
        if !name.trim().is_empty() {
            return name;
        }
    }
    if root.is_empty() {
        return hint
            .filter(|h| !h.trim().is_empty())
            .unwrap_or("repository")
            .to_string();
    }
    root.rsplit('/').next().unwrap_or(root).to_string()
}

fn manifest_paths_for_root(side: &SideAnalysis, root: &str) -> Vec<String> {
    let mut out: Vec<String> = known_paths(side)
        .into_iter()
        .filter(|p| manifest_ecosystem(file_name(p)).is_some() && parent_dir(p) == root)
        .collect();
    out.sort();
    out
}

fn assign_count(paths: impl Iterator<Item = String>, roots: &[String], target: &str) -> u64 {
    paths.filter(|p| root_for_path(p, roots) == target).count() as u64
}

fn language_of_path(path: &str) -> String {
    let lower = path.to_ascii_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    match ext {
        "rs" => "rust",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "tsx",
        "jsx" => "jsx",
        "js" | "mjs" | "cjs" => "javascript",
        "py" | "pyi" => "python",
        "go" => "go",
        "java" => "java",
        _ => "other",
    }
    .to_string()
}

/// Build per-project entries with independent health scores. Findings are
/// attributed by their primary location; generated-tagged findings are excluded
/// from health just like the aggregate score.
pub fn build_projects(
    side: &SideAnalysis,
    findings: &[Finding],
    only: Option<&[Category]>,
    root_name_hint: Option<&str>,
) -> Vec<ProjectReport> {
    let specs = detect_specs(side);
    let mut roots = side.project_roots.clone();
    for r in specs.keys() {
        if !roots.contains(r) {
            roots.push(r.clone());
        }
    }
    let has_unassigned = side
        .files
        .keys()
        .chain(side.unsupported_analyzed.iter())
        .any(|p| root_for_path(p, &roots).is_empty());
    if has_unassigned && !roots.iter().any(|r| r.is_empty()) {
        roots.push(String::new());
    }
    if !roots.iter().any(|r| r.is_empty()) {
        roots.push(String::new());
    }
    roots.sort();
    roots.dedup();

    let separate = side.settings.generated_mode == crate::config::GeneratedMode::Separate;
    let min_tokens = side.settings.min_clone_tokens;
    let mut out = Vec::new();
    for root in &roots {
        let mut file_paths: Vec<String> = side
            .files
            .keys()
            .filter(|p| side.project_for(p) == *root)
            .cloned()
            .collect();
        let evidence_paths: Vec<String> = side
            .unsupported_analyzed
            .iter()
            .filter(|p| side.project_for(p) == *root)
            .cloned()
            .collect();
        let failed_paths: Vec<String> = side
            .failed
            .keys()
            .filter(|p| side.project_for(p) == *root)
            .cloned()
            .collect();
        let has_any_content =
            !file_paths.is_empty() || !evidence_paths.is_empty() || !failed_paths.is_empty();
        let manifests = manifest_paths_for_root(side, root);
        if !has_any_content && manifests.is_empty() {
            continue;
        }
        // Do not report an empty synthetic catch-all project when other
        // projects have content and no files live at the repository root.
        if root.is_empty()
            && !has_any_content
            && roots.iter().any(|r| !r.is_empty())
            && !specs.contains_key(root)
        {
            continue;
        }
        if !has_any_content && manifests.is_empty() {
            continue;
        }
        file_paths.sort();
        let counted = |path: &str| {
            !separate
                || side
                    .source_classes
                    .get(path)
                    .is_none_or(|c| !c.is_generated())
        };
        let mut languages: BTreeMap<String, u32> = BTreeMap::new();
        let mut m = HealthMetrics::default();
        let mut generated_files = 0u32;
        for path in &file_paths {
            let Some(facts) = side.files.get(path) else {
                continue;
            };
            if side
                .source_classes
                .get(path)
                .is_some_and(|c| c.is_generated())
            {
                generated_files += 1;
            }
            if !counted(path) {
                continue;
            }
            if let Some(lang) = facts.language() {
                *languages.entry(lang.as_str().to_string()).or_insert(0) += 1;
            }
            m.source_files += 1;
            m.logical_lines += side.logical_lines_by_file.get(path).copied().unwrap_or(0);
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
        // Language counts for generated files when running separate mode still
        // describe files on disk; use all parsed facts for the inventory.
        let mut all_languages: BTreeMap<String, u32> = BTreeMap::new();
        for path in &file_paths {
            if let Some(lang) = side.files.get(path).and_then(|f| f.language()) {
                *all_languages.entry(lang.as_str().to_string()).or_insert(0) += 1;
            }
        }
        if !separate {
            languages = all_languages.clone();
        }
        m.cycle_capable_modules += side
            .py_graph
            .files
            .iter()
            .filter(|f| side.project_for(f) == *root && counted(f))
            .count() as u64;
        let mut go_packages = 0u64;
        for files in side.go_graph.packages.values() {
            if let Some(first) = files.iter().next() {
                if side.project_for(first) == *root {
                    go_packages += 1;
                }
            }
        }
        let mut java_packages = 0u64;
        for files in side.java_graph.packages.values() {
            if let Some(first) = files.iter().next() {
                if side.project_for(first) == *root {
                    java_packages += 1;
                }
            }
        }
        m.cycle_capable_modules += go_packages + java_packages;
        let (measured, unmeasurable) = crate::rules::deps::dep002_coverage_for(side, root);
        m.measurable_dependencies = measured;
        m.unmeasurable_dep_packages = unmeasurable;

        let project_findings: Vec<Finding> = findings
            .iter()
            .filter(|f| side.project_for(&f.location.path) == *root)
            .cloned()
            .collect();
        let mut active_by_rule: BTreeMap<String, u32> = BTreeMap::new();
        for f in &project_findings {
            if !matches!(f.status, Status::Resolved | Status::Unknown) {
                *active_by_rule.entry(f.rule_id.clone()).or_insert(0) += 1;
            }
        }
        let scored: Vec<Finding> = project_findings
            .iter()
            .filter(|f| {
                !matches!(f.status, Status::Resolved | Status::Unknown)
                    && !f.evidence.iter().any(|e| e.kind == "source-class")
            })
            .cloned()
            .collect();
        let inventory = evidence_paths
            .iter()
            .filter(|path| {
                side.structural
                    .get(*path)
                    .is_some_and(|f| f.family == "inventory-only")
            })
            .count();
        let analyzed = (file_paths.len() + evidence_paths.len() - inventory) as u32;
        let mut unsupported: Vec<CoverageReason> = side
            .coverage
            .unsupported
            .iter()
            .filter(|u| side.project_for(&u.path) == *root)
            .cloned()
            .collect();
        unsupported.sort_by(|a, b| a.path.cmp(&b.path));
        let excluded = inventory as u32
            + assign_count(
                side.excluded_paths
                    .iter()
                    .map(|p| p.trim_end_matches('/').to_string()),
                &roots,
                root,
            ) as u32;
        let coverage = Coverage {
            analyzed,
            excluded,
            failed: failed_paths.len() as u32,
            languages,
            unsupported,
        };
        // The overall per-project health uses the project coverage, but the
        // health input's `excluded_files` carries the project's excluded count.
        let health = Some(score_health(&m, &coverage, &scored, only, 0));
        let spec = specs.get(root);
        let ecosystems: Vec<String> = spec
            .map(|s| s.ecosystems.iter().cloned().collect())
            .unwrap_or_default();
        let fw_paths: Vec<String> = file_paths
            .iter()
            .cloned()
            .chain(manifests.iter().cloned())
            .collect();
        let frameworks = crate::framework::detect(fw_paths).frameworks;
        out.push(ProjectReport {
            id: if root.is_empty() {
                ".".to_string()
            } else {
                root.clone()
            },
            name: display_name(root, spec, root_name_hint),
            root: root.clone(),
            ecosystems,
            manifests,
            files: file_paths.len() as u64,
            logical_lines: m.logical_lines,
            languages: all_languages,
            findings: active_by_rule.values().sum(),
            findings_by_rule: active_by_rule,
            generated_files,
            frameworks,
            health,
        });
    }
    // Ensure deterministic order with root catch-all first.
    out.sort_by(|a, b| a.root.cmp(&b.root));
    let _ = language_of_path;
    out
}
