//! Shared data model: languages, facts emitted by language adapters, graph
//! edges, findings and the report contract.

use crate::text::Position;
use serde::Serialize;
use std::collections::BTreeMap;

/// Source languages analyzed by v0.1.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Rust,
    JavaScript,
    TypeScript,
    Jsx,
    Tsx,
}

impl Language {
    pub fn as_str(self) -> &'static str {
        match self {
            Language::Rust => "rust",
            Language::JavaScript => "javascript",
            Language::TypeScript => "typescript",
            Language::Jsx => "jsx",
            Language::Tsx => "tsx",
        }
    }

    /// Language family used for duplicate comparison and cycle reporting.
    pub fn family(self) -> &'static str {
        match self {
            Language::Rust => "rust",
            _ => "js-ts",
        }
    }

    pub fn is_js_ts(self) -> bool {
        !matches!(self, Language::Rust)
    }
}

/// Severity and confidence levels. They measure different things: severity is
/// how much the issue matters, confidence is how certain the evidence is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Scan,
    Diff,
}

/// Root-relative, slash-separated path with an explicit side.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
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

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportKind {
    Named,
    Default,
}

/// A symbol exported by a module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportEntry {
    pub name: String,
    pub kind: ExportKind,
    pub type_only: bool,
}

/// A named binding imported from a module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    /// Name in the exporting module (`default` for default imports).
    pub imported: String,
    /// Local name in the importing module.
    pub local: String,
    pub type_only: bool,
}

/// A function-like definition in a source file.
#[derive(Debug, Clone)]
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

#[derive(Debug, Clone)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownRef {
    pub name: String,
    pub line: u32,
    pub column: u32,
    pub reason: String,
}

/// Facts emitted by a language adapter for one file. Everything here is owned.
#[derive(Debug, Clone, Default)]
pub struct ModuleFacts {
    pub path: String,
    pub language: Option<Language>,
    pub module: String,
    pub functions: Vec<FunctionFact>,
    pub imports: Vec<ImportEdge>,
    pub exports: Vec<ExportEntry>,
    pub unknown_refs: Vec<UnknownRef>,
}

// ---------------------------------------------------------------------------
// Report contract
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize)]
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CoverageReason {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SeverityKind {
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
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

/// The single typed report model rendered by every output format.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub schema_version: String,
    pub tool_version: String,
    pub mode: Mode,
    pub base_revision: Option<String>,
    pub coverage: Coverage,
    pub summary: Summary,
    pub findings: Vec<Finding>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Stable rule identifiers for v0.1.0.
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
