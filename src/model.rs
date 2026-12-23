//! Shared data model: languages, facts emitted by language adapters, graph
//! edges, findings and the report contract.

use crate::text::Position;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Source languages analyzed by v0.2.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Rust,
    JavaScript,
    TypeScript,
    Jsx,
    Tsx,
    Python,
    Go,
    Java,
    C,
    Cpp,
    Csharp,
    Php,
    Ruby,
    Kotlin,
    Swift,
    Dart,
    Lua,
    Scala,
    Shell,
    PowerShell,

    /// Inline script extracted from a Vue single-file component.
    Vue,
    /// Inline script extracted from a Svelte component.
    Svelte,
    /// Inline script extracted from an HTML document.
    Html,
}

impl Language {
    pub fn as_str(self) -> &'static str {
        match self {
            Language::Rust => "rust",
            Language::JavaScript => "javascript",
            Language::TypeScript => "typescript",
            Language::Jsx => "jsx",
            Language::Tsx => "tsx",
            Language::Python => "python",
            Language::Go => "go",
            Language::Java => "java",
            Language::C => "c",
            Language::Cpp => "cpp",
            Language::Csharp => "csharp",
            Language::Php => "php",
            Language::Ruby => "ruby",
            Language::Kotlin => "kotlin",
            Language::Swift => "swift",
            Language::Dart => "dart",
            Language::Lua => "lua",
            Language::Scala => "scala",
            Language::Shell => "shell",
            Language::PowerShell => "powershell",

            Language::Vue => "vue",
            Language::Svelte => "svelte",
            Language::Html => "html",
        }
    }

    /// Language family used for duplicate comparison and cycle reporting.
    /// Each language is its own family: a Python clone never matches a Go one.
    pub fn family(self) -> &'static str {
        match self {
            Language::Rust => "rust",
            Language::Python => "python",
            Language::Go => "go",
            Language::Java => "java",
            _ if self.is_js_ts() => "js-ts",
            _ => self.as_str(),
        }
    }

    pub fn is_js_ts(self) -> bool {
        matches!(
            self,
            Language::JavaScript
                | Language::TypeScript
                | Language::Jsx
                | Language::Tsx
                | Language::Vue
                | Language::Svelte
                | Language::Html
        )
    }
}

/// Severity and confidence levels. They measure different things: severity is
/// how much the issue matters, confidence is how certain the evidence is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Low,
    Medium,
    High,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Low => "low",
            Level::Medium => "medium",
            Level::High => "high",
        }
    }
    pub fn rank(self) -> u8 {
        match self {
            Level::Low => 1,
            Level::Medium => 2,
            Level::High => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Dead,
    Duplicates,
    Complexity,
    Deps,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Dead => "dead",
            Category::Duplicates => "duplicates",
            Category::Complexity => "complexity",
            Category::Deps => "deps",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "dead" => Some(Category::Dead),
            "duplicates" => Some(Category::Duplicates),
            "complexity" => Some(Category::Complexity),
            "deps" => Some(Category::Deps),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Introduced,
    Existing,
    Resolved,
    Current,
    Unknown,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Introduced => "introduced",
            Status::Existing => "existing",
            Status::Resolved => "resolved",
            Status::Current => "current",
            Status::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Base,
    Current,
}

impl Side {
    pub fn as_str(self) -> &'static str {
        match self {
            Side::Base => "base",
            Side::Current => "current",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Scan,
    Diff,
    Compare,
}

/// Root-relative, slash-separated path with an explicit side.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Location {
    pub path: String,
    pub side: Side,
    pub line: u32,
    pub column: u32,
}

impl Location {
    pub fn file(path: &str, side: Side) -> Self {
        Location {
            path: path.to_string(),
            side,
            line: 1,
            column: 1,
        }
    }
    pub fn at(path: &str, side: Side, pos: Position) -> Self {
        Location {
            path: path.to_string(),
            side,
            line: pos.line,
            column: pos.column,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EvidenceItem {
    pub kind: String,
    pub detail: String,
}

impl EvidenceItem {
    pub fn new(kind: impl Into<String>, detail: impl Into<String>) -> Self {
        EvidenceItem {
            kind: kind.into(),
            detail: detail.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub rule_id: String,
    pub category: Category,
    pub severity: Level,
    pub confidence: Level,
    pub status: Status,
    pub message: String,
    pub location: Location,
    pub related_locations: Vec<Location>,
    pub evidence: Vec<EvidenceItem>,
    pub suggestion: String,
}

impl Finding {
    /// Canonical ordering: status, rule, path, position and ID.
    pub fn sort_key(&self) -> (u8, &str, &str, u32, u32, &str, &str) {
        (
            status_rank(self.status),
            self.rule_id.as_str(),
            self.location.path.as_str(),
            self.location.line,
            self.location.column,
            self.id.as_str(),
            self.location.side.as_str(),
        )
    }

    /// Sort and assign stable content-derived identifiers.
    pub fn finalize(mut findings: Vec<Finding>) -> Vec<Finding> {
        for f in &mut findings {
            f.id = f.compute_id();
        }
        findings.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        findings
    }

    pub fn compute_id(&self) -> String {
        let mut h = String::new();
        h.push_str(&self.rule_id);
        h.push('\u{1f}');
        h.push_str(self.status.as_str());
        h.push('\u{1f}');
        h.push_str(&self.location.path);
        h.push('\u{1f}');
        h.push_str(&self.location.line.to_string());
        h.push(',');
        h.push_str(&self.location.column.to_string());
        h.push('\u{1f}');
        h.push_str(&self.message);
        h.push('\u{1f}');
        for r in &self.related_locations {
            h.push_str(&r.path);
            h.push(':');
            h.push_str(&r.line.to_string());
            h.push(',');
        }
        h.push('\u{1f}');
        for e in &self.evidence {
            h.push_str(&e.kind);
            h.push('=');
            h.push_str(&e.detail);
            h.push(';');
        }
        let hash = blake3::hash(h.as_bytes()).to_hex();
        format!("VL-{}", &hash.as_str()[..12])
    }
}

pub fn status_rank(s: Status) -> u8 {
    match s {
        Status::Introduced => 0,
        Status::Existing => 1,
        Status::Current => 2,
        Status::Unknown => 3,
        Status::Resolved => 4,
    }
}

// ---------------------------------------------------------------------------
// Adapter facts
// ---------------------------------------------------------------------------

/// What a local import refers to.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum ImportTarget {
    /// A module file in the project (root-relative path; relative or alias-resolved).
    Local(String),
    /// An external package (`react`, `lodash/fp`, `@scope/pkg/sub`).
    Package(String),
    /// An unresolved or ambiguous import (unresolved tsconfig path, glob without
    /// a local match, out-of-scope file, ...). Recorded explicitly.
    Unknown(String),
}

/// A single import, re-export, dynamic import or require edge from a module.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ImportEdge {
    pub specifier: String,
    pub target: ImportTarget,
    /// True when only type information is imported.
    pub type_only: bool,
    /// True for `import "x"` (side-effect import).
    pub side_effect: bool,
    /// Line/column (1-based) of the specifier string.
    pub line: u32,
    pub column: u32,
}

/// How a module symbol is exported.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum ExportKind {
    Named,
    Default,
}

/// A symbol exported by a module.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ExportEntry {
    pub name: String,
    pub kind: ExportKind,
    pub type_only: bool,
}

/// A named binding imported from a module.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    /// Name in the exporting module (`default` for default imports).
    pub imported: String,
    /// Local name in the importing module.
    pub local: String,
    pub type_only: bool,
}

/// A function-like definition in a source file.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct FunctionFact {
    /// Function name (`<anonymous>` for unnamed function expressions).
    pub name: String,
    /// Containing scope path, e.g. `crate::widgets` or `src/widgets.tsx#Helper`.
    pub scope: String,
    pub line: u32,
    pub column: u32,
    pub cyclomatic: u32,
    /// Clone fingerprint, when the body is eligible for duplicate comparison.
    pub clone: Option<CloneEntry>,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct CloneEntry {
    /// Hash of the canonical token sequence (hex).
    pub hash: String,
    /// Number of significant tokens (excluding braces, comments and whitespace).
    pub tokens: u32,
    /// Canonical token sequence (hex) used to verify equality after hashing.
    pub canonical: String,
    /// Display name of the function.
    pub name: String,
    /// Containing scope path (same meaning as [`FunctionFact::scope`]).
    pub scope: String,
    /// Why the body was excluded from duplicate comparison, if it was.
    pub skip_reason: Option<String>,
}

impl CloneEntry {
    pub fn eligible(&self, min_tokens: u32) -> bool {
        self.skip_reason.is_none() && self.tokens >= min_tokens
    }
}

/// An unresolved reference inside a module that could not be resolved to a
/// local symbol (reported explicitly, never silently dropped).
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct UnknownRef {
    pub name: String,
    pub line: u32,
    pub column: u32,
    pub reason: String,
}

/// Facts emitted by a language adapter for one file. Everything here is owned.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Default)]
pub struct ModuleFacts {
    pub path: String,
    pub language: Option<Language>,
    pub module: String,
    pub functions: Vec<FunctionFact>,
    pub imports: Vec<ImportEdge>,
    pub exports: Vec<ExportEntry>,
    pub unknown_refs: Vec<UnknownRef>,
}

/// A module-level (or class/package-level) name that may be exported.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ExportFact {
    pub name: String,
    pub line: u32,
    pub column: u32,
}

/// A callable or method declared in a Python/Go/Java file, with the syntax
/// facts needed by the DEAD002, DEP001 and CPLX001 rules.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Default)]
pub struct CallableDef {
    /// Simple name (`foo`, `(T).method`, `Type.method`, or a constructor name).
    pub name: String,
    /// Qualified identity suffix: for Java `pkg.Class#method`; for Python
    /// `Module.Class.method`; for Go `pkg.Type.method`.
    pub qualified: String,
    /// Containing scope (class/record/enum/interface qualified name), if any.
    pub owner: Option<String>,
    /// True when the callable is externally visible (Python has leading `__`
    /// but not trailing `__`; Go exported; Java public/protected or interface
    /// member or receiver of public API).
    pub exported: bool,
    /// True when the callable is private to its owner/class (Java `private`,
    /// Python `__name`), so only in-class references count.
    pub private_owner_scoped: bool,
    /// Java static method or Go package-level function.
    pub is_static: bool,
    pub line: u32,
    pub column: u32,
    pub body_start_byte: usize,
    pub body_end_byte: usize,
    pub name_offset: usize,
    /// Identifier/named reference offsets outside the body (same file).
    pub refs_in_file: Vec<usize>,
    /// Qualified references elsewhere in the same file or project (for
    /// cross-file calls resolved by the adapter).
    pub qualified_refs: u32,
    /// True for functions that must never be reported as dead (entry points,
    /// overrides, annotation handlers, constructors, framework hooks, ...).
    pub protected: bool,
    /// Short reason for `protected` (evidence).
    pub protected_reason: Option<String>,
}

/// A candidate import edge for the Python/Go/Java liveness and cycle graph.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Default)]
pub struct ModuleEdge {
    /// Raw specifier: Python module name or relative prefix, Go import path,
    /// Java fully qualified name or package with `.*`.
    pub specifier: String,
    /// True when the edge loads code at runtime (not a type-only import).
    pub runtime: bool,
    /// True when the edge may reference any symbol of the target (wildcard,
    /// dot import / blank import, package wildcard).
    pub glob: bool,
    pub line: u32,
    pub column: u32,
    /// Names imported from the target (empty for glob).
    pub names: Vec<String>,
    /// True when the edge is a package-level import (Go) or directory import
    /// (Python `__init__`).
    pub is_package: bool,
    /// For Python: number of leading dots of a relative import (0 = absolute).
    pub relative_level: u32,
}

// ---------------------------------------------------------------------------
// Report contract
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Coverage {
    /// Files that were parsed and analyzed.
    pub analyzed: u32,
    /// Files skipped by policy (exclusions, ignore rules, syntactic predicates).
    pub excluded: u32,
    /// Files that were in scope but could not be analyzed.
    pub failed: u32,
    /// Analyzed files per language.
    pub languages: BTreeMap<String, u32>,
    /// In-scope files that are not a supported language, or were skipped for a reason.
    pub unsupported: Vec<CoverageReason>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverageReason {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Summary {
    /// Findings that were produced before category filtering.
    pub total: u32,
    pub visible: u32,
    pub introduced: u32,
    pub existing: u32,
    pub resolved: u32,
    pub unknown: u32,
    pub by_rule: BTreeMap<String, u32>,
    pub by_severity: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SeverityKind {
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// `warning` (normal) or `error` (fatal / partial-analysis reason).
    pub level: SeverityKind,
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl Diagnostic {
    pub fn warning(code: impl Into<String>, message: impl Into<String>) -> Self {
        Diagnostic {
            level: SeverityKind::Warning,
            code: code.into(),
            message: message.into(),
            path: None,
        }
    }
    pub fn error(code: impl Into<String>, message: impl Into<String>) -> Self {
        Diagnostic {
            level: SeverityKind::Error,
            code: code.into(),
            message: message.into(),
            path: None,
        }
    }
    pub fn with_path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }
}

/// Counts and logical lines by source class, plus generated-separate tagging.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GeneratedSummary {
    pub mode: String,
    pub authored: u32,
    pub generated: u32,
    pub minified: u32,
    pub bundled: u32,
    pub third_party: u32,
    pub authored_lines: u64,
    pub generated_lines: u64,
    pub minified_lines: u64,
    pub bundled_lines: u64,
    pub third_party_lines: u64,
    pub separate_findings_tagged: u32,
}

/// Deterministic performance and coverage counters for a streaming scan.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanStats {
    pub candidate_files: u64,
    pub analyzed_files: u64,
    pub excluded_files: u64,
    pub failed_files: u64,
    pub source_bytes_loaded: u64,
    pub batches: u64,
    pub memory_budget_bytes: u64,
    pub max_batch_bytes: u64,
    /// analyzed / (analyzed + failed + excluded), rounded to 3 decimals.
    pub analysis_coverage_ratio: f64,
    /// failed / (analyzed + failed), rounded to 3 decimals.
    pub failed_ratio: f64,
    /// Runtime-only measured wall-clock analysis time in milliseconds. Excluded
    /// from JSON so reports stay byte-identical across runs and thread counts.
    #[serde(skip)]
    pub elapsed_ms: u64,
    /// Runtime-only processing rate. Excluded from serialized reports for the
    /// same determinism reason; live progress events carry throughput and ETA.
    #[serde(skip)]
    pub files_per_second: f64,
}

/// Bounded source excerpt attached to a finding for dashboard display.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CodeSnippet {
    pub path: String,
    pub language: String,
    pub start_line: u32,
    pub lines: Vec<String>,
    pub truncated: bool,
}

/// The single typed report model rendered by every output format.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub schema_version: String,
    pub tool_version: String,
    pub mode: Mode,
    pub base_revision: Option<String>,
    pub coverage: Coverage,
    pub summary: Summary,
    pub findings: Vec<Finding>,
    pub diagnostics: Vec<Diagnostic>,
    /// Project health score (algorithm health-v1.0). Optional so reports built
    /// by older library callers remain valid; CLI and MCP reports always set it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health: Option<crate::health::HealthReport>,
    /// "Roast My Code" output; only present when roast mode was requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roast: Option<crate::roast::RoastReport>,
    /// Detected projects/workspace members with per-project health (v0.4.0).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<crate::projects::ProjectReport>,
    /// Generated/minified/bundled/third-party classification summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated_summary: Option<GeneratedSummary>,
    /// Streaming scan counters and actual coverage ratios.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scan_stats: Option<ScanStats>,
    /// Smart/custom scan scope: selected mode, groups and excluded paths.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<crate::scope::ScopeSummary>,
    /// Folder/archive comparison summary for `vibelint compare`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparison: Option<crate::compare::CompareSummary>,
    /// Bounded code excerpts keyed by finding id (local report data).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub snippets: BTreeMap<String, CodeSnippet>,
}

/// Stable rule identifiers for v0.3.0.
pub struct RuleIds;

impl RuleIds {
    pub const DEAD001: &'static str = "DEAD001";
    pub const DEAD002: &'static str = "DEAD002";
    pub const DUP001: &'static str = "DUP001";
    pub const CPLX001: &'static str = "CPLX001";
    pub const DEP001: &'static str = "DEP001";
    pub const DEP002: &'static str = "DEP002";
}

/// Category of each rule.
pub fn rule_category(rule: &str) -> Category {
    match rule {
        RuleIds::DEAD001 | RuleIds::DEAD002 => Category::Dead,
        RuleIds::DUP001 => Category::Duplicates,
        RuleIds::CPLX001 => Category::Complexity,
        RuleIds::DEP001 | RuleIds::DEP002 => Category::Deps,
        _ => Category::Dead,
    }
}

/// Static description of a rule, used by the MCP `vibelint_explain_rule` tool
/// and the HTML report. Kept in one place so CLI, HTML and MCP agree.
pub struct RuleDoc {
    pub id: &'static str,
    pub title: &'static str,
    pub purpose: &'static str,
    pub severity: &'static str,
    pub category: &'static str,
    pub languages: &'static [&'static str],
    pub evidence: &'static [&'static str],
    pub limitations: &'static [&'static str],
    pub remediation: &'static str,
}

/// All rules in display order.
pub const RULE_DOCS: &[RuleDoc] = &[
    RuleDoc {
        id: RuleIds::DEAD001,
        title: "Unreachable module",
        purpose: "A module that cannot be reached from any known entry point of its package or crate.",
        severity: "medium",
        category: "dead",
        languages: &["rust", "javascript", "typescript", "jsx", "tsx", "python", "go", "java"],
        evidence: &[
            "entry-roots: the root set reachability started from",
            "reachable-path: the frontier of modules reachable from the roots",
            "disconnected-chain: an unreachable parent module, reported as one unit",
        ],
        limitations: &[
            "Framework conventions beyond the documented ones are not guessed",
            "Computed dynamic imports and unresolved imports taint the whole package/crate and suppress claims with an unresolved-evidence diagnostic",
            "Go build constraints and missing modules are not evaluated; files excluded by build tags are not analyzed",
            "Java entry points are main methods, JUnit tests and configured entries; reflective frameworks are only known when annotated or overridden",
            "Python entry points are scripts, __main__, pytest tests, configured entries and package __init__/setup entry points",
        ],
        remediation: "Verify no external entry loads this module, then delete it or import it from a reachable module.",
    },
    RuleDoc {
        id: RuleIds::DEAD002,
        title: "Unreferenced private function",
        purpose: "A private or non-exported function/method with no resolved reference in its supported scope.",
        severity: "low",
        category: "dead",
        languages: &["rust", "javascript", "typescript", "jsx", "tsx", "python", "go", "java"],
        evidence: &[
            "visibility: why the symbol is eligible (private free function, non-exported, ...)",
            "references: resolved reference count in the supported scope",
            "scope: the crate/module/package/class that was searched",
            "symbol: stable symbol identity used for diff matching",
        ],
        limitations: &[
            "Rust DEAD002 covers private free functions only; impl/trait items, public items, tests, cfg-gated items and macro-referenced names are guarded or skipped",
            "Python candidates are module-level functions whose name starts with a single underscore (not dunder); references via getattr, strings and decorators are checked lexically inside the file/package",
            "Go candidates are unexported package-level functions and methods; interface satisfaction makes methods protected",
            "Java candidates are private methods; reflection, annotation processors and overriding make methods protected",
            "Self-recursion alone does not count as a use; functions in unreachable modules are not reported again",
        ],
        remediation: "Search the workspace for the symbol (including dynamic lookups), then remove it or add its real use.",
    },
    RuleDoc {
        id: RuleIds::DUP001,
        title: "Structural duplicate",
        purpose: "Nontrivial function bodies in the same language family with the same canonical token sequence.",
        severity: "medium",
        category: "duplicates",
        languages: &["rust", "javascript", "typescript", "jsx", "tsx", "python", "go", "java", "c", "cpp", "csharp", "php", "ruby"],
        evidence: &[
            "structural match: verification note stating that behavior may differ",
            "tokens: significant body token count and the configured minimum",
            "members: every verified member location",
            "symbol: stable group identity",
        ],
        limitations: &[
            "Structural match only: behavior may differ",
            "The C, C++, C#, PHP and Ruby adapters preserve identifiers. In the original adapters consistently bound parameter/local names, comments and formatting are normalized; operators, literals, free names, member names and call targets are preserved",
            "Shadowed bindings and bodies that cannot be normalized safely are excluded",
            "Each language family is compared separately",
        ],
        remediation: "Extract the shared body into one helper and call it from both places, or make the differences explicit.",
    },
    RuleDoc {
        id: RuleIds::CPLX001,
        title: "High cyclomatic complexity",
        purpose: "Approximate cyclomatic complexity per function, reported when strictly above max_complexity (default 10).",
        severity: "low",
        category: "complexity",
        languages: &["rust", "javascript", "typescript", "jsx", "tsx", "python", "go", "java", "c", "cpp", "csharp", "php", "ruby"],
        evidence: &[
            "complexity: raw score and the limit",
            "function: qualified function identity",
            "counted-branches: branch kinds counted for the language",
        ],
        limitations: &[
            "Approximation, not a compiler-grade CFG metric: see docs/rules-coverage.md for the per-language branch table",
            "Nested bodies are attributed to the inner function only; the outer function does not double-count them",
            "A function is reported only when the score is strictly above the limit",
        ],
        remediation: "Extract cohesive helpers or simplify branching so the function scores at or below the limit.",
    },
    RuleDoc {
        id: RuleIds::DEP001,
        title: "Runtime dependency cycle",
        purpose: "Local runtime import cycles (strongly connected components with at least two modules), one finding per component with a real closed edge path.",
        severity: "medium",
        category: "deps",
        languages: &["javascript", "typescript", "jsx", "tsx", "python", "go", "java"],
        evidence: &[
            "cycle-path: a closed edge path that exists in the import graph",
            "edges: each edge of the path with its location",
            "members: every module of the strongly connected component",
        ],
        limitations: &[
            "JS/TS: type-only imports are excluded; Rust mod containment is never a runtime cycle",
            "Python: top-level `import`/`from ... import` edges between analyzed modules; imports inside functions are lazy and excluded",
            "Go: import edges between analyzed packages whose go.mod module is inside the scan root; blank `_` imports are side-effect edges and counted",
            "Java: only runtime edges between packages with analyzed source roots inside the scan root; imports are type references, so a cycle requires a call/reference to the other package's type, not an import statement alone",
        ],
        remediation: "Break the cycle by moving shared values into a third module or inverting one dependency; then re-run to confirm the component is gone.",
    },
    RuleDoc {
        id: RuleIds::DEP002,
        title: "Potentially unused dependency",
        purpose: "Direct runtime dependencies in package.json never imported by analyzed files of the package, only when import evidence is complete.",
        severity: "low",
        category: "deps",
        languages: &["javascript", "typescript", "jsx", "tsx"],
        evidence: &[
            "dependency: the package.json entry",
            "imports: the searched files and what was looked for",
            "excluded: tooling, framework and script-launched packages that are never reported",
        ],
        limitations: &[
            "Scoped to package.json (npm ecosystem) only; Python/Go/Java dependency manifests are not evaluated",
            "Only reported when the whole package's import evidence is complete",
        ],
        remediation: "Search the repository for the package (including configs and scripts); if truly unused, remove it from dependencies and the lockfile.",
    },
];

/// Look up a rule description by id (case-insensitive).
pub fn rule_doc(rule_id: &str) -> Option<&'static RuleDoc> {
    let want = rule_id.trim().to_ascii_uppercase();
    RULE_DOCS.iter().find(|d| d.id.to_ascii_uppercase() == want)
}
