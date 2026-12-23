//! Smart scan scope: separates authored product code from tests, fixtures,
//! benchmarks, samples, third-party trees and generated HTML reports.
//!
//! Scope exclusions are policy, not analysis failures: they do not lower the
//! coverage ratio or turn a score partial. Every skipped path and group stays
//! visible in `report.scope` so users can switch to `full` or `custom` mode.

use crate::config::{ScanMode, Settings};
use crate::model::CoverageReason;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SCOPE_EXCLUDED_SERIALIZED_LIMIT: usize = 2000;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScopeSummary {
    pub mode: String,
    pub active: bool,
    /// Files selected for analysis after scope filtering.
    pub included_files: u32,
    /// Files skipped by scope policy (not counted as analysis failures).
    pub excluded_files: u32,
    pub groups: Vec<ScopeGroup>,
    pub excluded: Vec<CoverageReason>,
    pub excluded_truncated: bool,
    pub include_patterns: Vec<String>,
    pub languages: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScopeGroup {
    /// Stable class key: tests, fixtures, benchmarks, samples, third_party,
    /// generated_report, custom_filter, language_filter.
    pub class: String,
    pub label: String,
    pub files: u32,
    pub reason: String,
}

impl ScopeSummary {
    pub fn new(mode: ScanMode, include: &[String], languages: &[String]) -> Self {
        ScopeSummary {
            mode: mode.as_str().to_string(),
            active: mode != ScanMode::Full,
            included_files: 0,
            excluded_files: 0,
            groups: Vec::new(),
            excluded: Vec::new(),
            excluded_truncated: false,
            include_patterns: include.to_vec(),
            languages: languages.to_vec(),
        }
    }

    pub fn add_excluded(&mut self, path: &str, class: &str, reason: &str) {
        self.excluded_files += 1;
        let _ = self.group_index(class, reason);
        if self.excluded.len() < SCOPE_EXCLUDED_SERIALIZED_LIMIT {
            self.excluded.push(CoverageReason {
                path: path.to_string(),
                reason: reason.to_string(),
            });
        } else {
            self.excluded_truncated = true;
        }
    }

    fn group_index(&mut self, class: &str, reason: &str) -> usize {
        let idx = self.groups.iter().position(|g| g.class == class);
        match idx {
            Some(i) => {
                self.groups[i].files += 1;
                i
            }
            None => {
                self.groups.push(ScopeGroup {
                    class: class.to_string(),
                    label: group_label(class).to_string(),
                    files: 1,
                    reason: reason.to_string(),
                });
                self.groups.len() - 1
            }
        }
    }

    pub fn rebuild_groups(&mut self) {
        let mut by_class: BTreeMap<String, (u32, String)> = BTreeMap::new();
        for e in &self.excluded {
            let (class, _) = split_reason(&e.reason);
            let entry = by_class
                .entry(class.to_string())
                .or_insert_with(|| (0, split_reason(&e.reason).1.to_string()));
            entry.0 += 1;
        }
        let mut groups: Vec<ScopeGroup> = by_class
            .into_iter()
            .map(|(class, (files, reason))| ScopeGroup {
                label: group_label(&class).to_string(),
                class,
                files,
                reason,
            })
            .collect();
        groups.sort_by(|a, b| b.files.cmp(&a.files).then_with(|| a.class.cmp(&b.class)));
        self.groups = groups;
    }

    pub fn sort_excluded(&mut self) {
        self.excluded.sort_by(|a, b| a.path.cmp(&b.path));
        self.excluded.dedup_by(|a, b| a.path == b.path);
        self.excluded_files = self.excluded_files.max(self.excluded.len() as u32);
    }
}

/// A classified path. `reason` starts with the class key so the summary can be
/// rebuilt from the bounded path list alone.
pub struct ScopeHit {
    pub class: &'static str,
    pub reason: String,
}

pub fn group_label(class: &str) -> &'static str {
    match class {
        "tests" => "Tests",
        "fixtures" => "Fixtures and test data",
        "benchmarks" => "Benchmarks",
        "samples" => "Samples, demos and examples",
        "third_party" => "Third-party code",
        "generated_report" => "Generated HTML reports",
        "custom_filter" => "Outside custom include patterns",
        "language_filter" => "Excluded by language filter",
        _ => "Other scope exclusions",
    }
}

fn split_reason(reason: &str) -> (&str, &str) {
    match reason.split_once(':') {
        Some((class, rest)) => (class, rest.trim()),
        None => ("other", reason),
    }
}

fn make(class: &'static str, detail: impl AsRef<str>) -> ScopeHit {
    ScopeHit {
        class,
        reason: format!("{class}: {}", detail.as_ref()),
    }
}

fn segments(rel: &str) -> Vec<String> {
    rel.split('/')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase())
        .collect()
}

fn has_dir(parts: &[String], names: &[&str]) -> bool {
    parts[..parts.len().saturating_sub(1)]
        .iter()
        .any(|p| names.iter().any(|n| p == n))
}

fn is_test_filename(name: &str) -> bool {
    const SUFFIXES: &[&str] = &[
        "_test.go",
        "_test.py",
        "_test.rb",
        "_spec.rb",
        "_test.rs",
        "_spec.ts",
        "_spec.tsx",
        "_test.ts",
        "_test.tsx",
        "test.java",
        "tests.java",
        "test.cs",
        "tests.cs",
        "test.kt",
        "tests.kt",
        "test.swift",
        "tests.swift",
        "test.php",
        "test.dart",
        "_test.dart",
        "test.lua",
        "_spec.lua",
        "test.scala",
        "spec.scala",
        ".bats",
        ".tests.ps1",
    ];
    SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
        || name.contains(".test.")
        || name.contains(".spec.")
        || (name.starts_with("test_") && name.ends_with(".py"))
}

fn is_generated_report_name(name: &str) -> bool {
    name.ends_with(".html")
        && (name == "report.html"
            || name == "latest.html"
            || name.starts_with("vibelint-report")
            || name.starts_with("report-")
            || name.starts_with("report_"))
}

fn is_manifest_evidence(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel).to_ascii_lowercase();
    matches!(
        name.as_str(),
        "package.json"
            | "tsconfig.json"
            | "jsconfig.json"
            | "cargo.toml"
            | "go.mod"
            | "go.sum"
            | "go.work"
            | "pyproject.toml"
            | "setup.py"
            | "setup.cfg"
            | "requirements.txt"
            | "pom.xml"
            | "build.gradle"
            | "build.gradle.kts"
            | "composer.json"
            | "gemfile"
            | "pubspec.yaml"
            | "package.swift"
            | "next.config.js"
            | "next.config.mjs"
            | "next.config.ts"
            | "pnpm-workspace.yaml"
            | "turbo.json"
            | "nx.json"
            | "vibelint.toml"
            | "tsconfig.base.json"
            | "babel.config.js"
            | "vite.config.ts"
            | "vite.config.js"
            | "svelte.config.js"
            | "nuxt.config.ts"
            | "angular.json"
            | "global.json"
            | "directory.build.props"
            | "cmakelists.txt"
            | "makefile"
            | "dockerfile"
    )
}

/// Classify one candidate path for the active scan mode. Returns `None` when
/// the path stays in scope. Explicit `include` globs let smart mode add files
/// back; custom mode treats `include` as an allowlist.
pub fn classify(rel: &str, settings: &Settings) -> Option<ScopeHit> {
    let mode = settings.scan_mode;
    if mode == ScanMode::Full {
        return None;
    }
    let explicitly_included = settings.is_scope_included(rel);
    if mode == ScanMode::Custom {
        if !settings.include.is_empty() && !explicitly_included {
            return Some(make(
                "custom_filter",
                "add a matching `include` pattern or use --scan-mode full",
            ));
        }
    } else if !explicitly_included {
        let parts = segments(rel);
        if parts.is_empty() {
            return None;
        }
        let name = parts.last().cloned().unwrap_or_default();
        if is_generated_report_name(&name)
            || has_dir(&parts, &["reports", "report-output"]) && name.ends_with(".html")
        {
            return Some(make(
                "generated_report",
                "generated HTML report; not authored source",
            ));
        }
        if has_dir(
            &parts,
            &[
                "vendor",
                "vendors",
                "third_party",
                "third-party",
                "external",
                "bower_components",
                "jspm_packages",
                "pods",
                "carthage",
            ],
        ) {
            return Some(make(
                "third_party",
                "third-party or vendored dependency tree",
            ));
        }
        if has_dir(
            &parts,
            &["bench", "benchmark", "benchmarks", "perf", "microbench"],
        ) {
            return Some(make(
                "benchmarks",
                "benchmark code is kept out of the product health score",
            ));
        }
        if has_dir(
            &parts,
            &[
                "fixtures",
                "fixture",
                "__fixtures__",
                "testdata",
                "test-data",
                "test_data",
                "__mocks__",
            ],
        ) {
            return Some(make(
                "fixtures",
                "test fixture or recorded data, not product source",
            ));
        }
        if has_dir(
            &parts,
            &[
                "sample",
                "samples",
                "demo",
                "demos",
                "example",
                "examples",
                "tutorial",
                "tutorials",
                "playground",
            ],
        ) {
            return Some(make(
                "samples",
                "sample, demo or example code is reported separately",
            ));
        }
        if has_dir(
            &parts,
            &[
                "test",
                "tests",
                "__tests__",
                "spec",
                "specs",
                "e2e",
                "integration_tests",
                "unit_tests",
            ],
        ) || is_test_filename(&name)
        {
            return Some(make(
                "tests",
                "test code is separated from the main product health score; use --scan-mode full or an include pattern to analyze it",
            ));
        }
    }
    if !settings.languages.is_empty() && !is_manifest_evidence(rel) {
        let lang = crate::discover::detect_language_name(rel);
        let source = !matches!(
            lang,
            "other" | "data" | "build" | "json" | "yaml" | "toml" | "xml" | "markdown" | "text"
        );
        if source && !settings.language_allowed(lang) {
            return Some(make(
                "language_filter",
                format!("language `{lang}` is outside the configured languages list"),
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolation_fixtures_are_reported_as_tests_without_being_hidden() {
        let mut s = Settings::default();
        s.scan_mode = ScanMode::Smart;
        assert!(classify("tests/foo.test.ts", &s).is_some());
        assert!(classify("src/app.ts", &s).is_none());
        assert!(classify("bench/run.py", &s).is_some());
        assert!(classify("report.html", &s).is_some());
        assert!(classify("vendor/lib/api.ts", &s).is_some());
    }

    #[test]
    fn smart_scope_keeps_explicit_include_overrides() {
        let mut s = Settings::default();
        s.scan_mode = ScanMode::Smart;
        s.set_include_patterns(vec!["tests/**".to_string()])
            .unwrap();
        assert!(classify("tests/foo.rs", &s).is_none());
        assert!(classify("bench/run.py", &s).is_some());
    }
}
