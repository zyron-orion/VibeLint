//! Optional online AI review. The wire types cannot carry arbitrary repository text.
use crate::config::resolve_inside;
use crate::model::{Finding, Mode, Report, Status};
use std::io::{IsTerminal, Read, Write};
use std::path::{Component, Path};
use std::process::{Command, Stdio};

pub const URL: &str = "https://vibelint.zyrondev.ir/v1/review";
pub(crate) const RULES: [&str; 6] = [
    "DEAD001", "DEAD002", "DUP001", "CPLX001", "DEP001", "DEP002",
];
const MAX_FINDINGS: usize = 15;
const MAX_EVIDENCE: usize = 3;
const MAX_EVIDENCE_CHARS: usize = 200;
const MAX_SNIPPET_LINES: usize = 25;
const MAX_SNIPPET_CHARS: usize = 4000;
const MAX_SOURCE_BYTES: u64 = 1_048_576;
const MAX_REQUEST_BYTES: usize = 30_000;
const SAFE_EVIDENCE: [&str; 16] = [
    "complexity",
    "counting",
    "language",
    "language-family",
    "visibility",
    "references",
    "reachable-path",
    "structural match",
    "tokens",
    "excluded-evidence",
    "coverage",
    "imports",
    "excluded",
    "self-reference",
    "uncertain",
    "caveat",
];
const SENSITIVE_WORDS: [&str; 16] = [
    "password",
    "passwd",
    "pwd",
    "secret",
    "secrets",
    "token",
    "apikey",
    "api_key",
    "access_key",
    "private_key",
    "client_secret",
    "authorization",
    "bearer",
    "credential",
    "credentials",
    "cookie",
];
const SENSITIVE_SUFFIXES: [&str; 10] = [
    "token",
    "secret",
    "password",
    "passwd",
    "credential",
    "credentials",
    "apikey",
    "accesskey",
    "privatekey",
    "cookie",
];
const SENSITIVE_CONTAINS: [&str; 9] = [
    "apikey",
    "accesskey",
    "privatekey",
    "clientsecret",
    "secretkey",
    "signingkey",
    "encryptionkey",
    "masterkey",
    "authorization",
];
const PATH_EXTENSIONS: [&str; 12] = [
    ".rs", ".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".py", ".go", ".java", ".toml", ".json",
];
const SECRET_PREFIXES: [(&str, usize); 14] = [
    ("cfut_", 6),
    ("sk-", 6),
    ("sk_", 6),
    ("ghp_", 6),
    ("gho_", 6),
    ("ghs_", 6),
    ("ghu_", 6),
    ("ghr_", 6),
    ("github_pat_", 6),
    ("xoxb-", 6),
    ("xoxp-", 6),
    ("xoxa-", 6),
    ("xoxr-", 6),
    ("xoxs-", 6),
];
const LANGUAGE_SUFFIXES: &[(&str, &str)] = &[
    (".rs", "rust"),
    (".tsx", "tsx"),
    (".jsx", "jsx"),
    (".ts", "typescript"),
    (".mts", "typescript"),
    (".cts", "typescript"),
    (".js", "javascript"),
    (".mjs", "javascript"),
    (".cjs", "javascript"),
    (".py", "python"),
    (".pyi", "python"),
    (".go", "go"),
    (".java", "java"),
    (".vue", "vue"),
    (".svelte", "svelte"),
    (".html", "html"),
    (".htm", "html"),
    (".css", "css"),
    (".scss", "css"),
    (".sql", "sql"),
    (".json", "json"),
    (".yaml", "yaml"),
    (".yml", "yaml"),
    (".toml", "toml"),
    (".xml", "xml"),
    (".md", "markdown"),
    (".c", "c"),
    (".h", "c"),
    (".cpp", "cpp"),
    (".cc", "cpp"),
    (".hpp", "cpp"),
    (".cxx", "cpp"),
    (".hh", "cpp"),
    (".hxx", "cpp"),
    (".phtml", "php"),
    (".gemspec", "ruby"),
    (".cs", "csharp"),
    (".php", "php"),
    (".kt", "kotlin"),
    (".swift", "swift"),
    (".rb", "ruby"),
    (".sh", "shell"),
    (".ps1", "powershell"),
];
const BLOCKED_PREFIXES: [&str; 3] = [".env", "id_rsa", "id_ed25519"];
const BLOCKED_EXACT: [&str; 3] = [".npmrc", ".netrc", ".git-credentials"];
const BLOCKED_SUFFIXES: [&str; 4] = [".pem", ".key", ".p12", ".pfx"];
const BLOCKED_PARTS: [&str; 2] = ["credential", "secret"];
const BLOCKED_DIRS: [&str; 6] = [".git", ".ssh", ".aws", ".gnupg", ".kube", ".docker"];

/// Local-only review scope. It never adds paths or identifiers to the wire
/// payload; it selects which findings are eligible before redaction and
/// summary counts are computed.
#[derive(Debug, Clone, Default)]
pub(crate) struct ReviewScope {
    pub module: Option<String>,
    pub language: Option<String>,
    pub project: Option<String>,
}

impl ReviewScope {
    pub fn is_empty(&self) -> bool {
        self.module.is_none() && self.language.is_none() && self.project.is_none()
    }

    fn path_in_module(path: &str, prefix: &str) -> bool {
        prefix.is_empty() || path == prefix || path.starts_with(&format!("{prefix}/"))
    }

    fn project_root<'a>(
        report: &'a Report,
        selector: &str,
    ) -> Option<&'a crate::projects::ProjectReport> {
        report
            .projects
            .iter()
            .find(|p| p.root == selector || p.id == selector || p.name == selector)
    }

    fn path_belongs_to_project(report: &Report, path: &str, target_root: &str) -> bool {
        // Longest-root assignment mirrors SideAnalysis::project_for.
        let mut best: Option<&str> = None;
        for p in &report.projects {
            let r = p.root.as_str();
            let inside = r.is_empty()
                || path == r
                || path
                    .strip_prefix(r)
                    .is_some_and(|rest| rest.starts_with('/'));
            if inside && best.map(|b| r.len() > b.len()).unwrap_or(true) {
                best = Some(r);
            }
        }
        best.unwrap_or("") == target_root
    }

    fn matches(&self, report: &Report, f: &Finding) -> bool {
        let path = &f.location.path;
        if let Some(prefix) = &self.module {
            if !Self::path_in_module(path, prefix) {
                return false;
            }
        }
        if let Some(lang) = &self.language {
            if language_for_path(path) != lang {
                return false;
            }
        }
        if let Some(project) = &self.project {
            let Some(found) = Self::project_root(report, project) else {
                return false;
            };
            if !Self::path_belongs_to_project(report, path, &found.root) {
                return false;
            }
        }
        true
    }

    fn filter(&self, report: &Report) -> Vec<Finding> {
        if self.is_empty() {
            return report.findings.clone();
        }
        report
            .findings
            .iter()
            .filter(|f| self.matches(report, f))
            .cloned()
            .collect()
    }

    pub fn describe(&self) -> Option<String> {
        if self.is_empty() {
            return None;
        }
        let mut parts = Vec::new();
        if let Some(p) = &self.module {
            parts.push(format!("module={p}"));
        }
        if let Some(l) = &self.language {
            parts.push(format!("language={l}"));
        }
        if let Some(p) = &self.project {
            parts.push(format!("project={p}"));
        }
        Some(parts.join(", "))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ReviewMode {
    Summary,
    Findings,
    Context,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ReviewGoal {
    Explain,
    Fix,
    Prompt,
}

impl ReviewGoal {
    fn as_str(self) -> &'static str {
        match self {
            ReviewGoal::Explain => "explain",
            ReviewGoal::Fix => "fix",
            ReviewGoal::Prompt => "prompt",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Ok(String),
    Incomplete,
    TooLarge,
    Limited,
    Unavailable,
}

fn mode_str(mode: Mode) -> &'static str {
    match mode {
        Mode::Diff => "diff",
        Mode::Scan => "scan",
        Mode::Compare => "diff",
    }
}

fn lang_code(fa: bool) -> &'static str {
    if fa {
        "fa"
    } else {
        "en"
    }
}

fn count_metrics(findings: &[Finding]) -> [[usize; 2]; 6] {
    let mut counts = [[0usize; 2]; 6];
    for f in findings {
        if matches!(f.status, Status::Resolved | Status::Unknown) {
            continue;
        }
        if let Some(i) = RULES.iter().position(|r| *r == f.rule_id) {
            counts[i][0] += 1;
            counts[i][1] += usize::from(f.status == Status::Introduced);
        }
    }
    counts
}

fn active_findings(findings: &[Finding]) -> Vec<&Finding> {
    let mut active: Vec<&Finding> = findings
        .iter()
        .filter(|f| !matches!(f.status, Status::Resolved | Status::Unknown))
        .collect();
    active.sort_by(|a, b| {
        let a_intro = a.status == Status::Introduced;
        let b_intro = b.status == Status::Introduced;
        b_intro
            .cmp(&a_intro)
            .then_with(|| b.severity.rank().cmp(&a.severity.rank()))
            .then_with(|| b.confidence.rank().cmp(&a.confidence.rank()))
            .then_with(|| {
                let rank = |rule: &str| RULES.iter().position(|r| *r == rule).unwrap_or(6);
                rank(&a.rule_id).cmp(&rank(&b.rule_id))
            })
            .then_with(|| a.id.cmp(&b.id))
    });
    active
}

fn summary_body(mode: Mode, fa: bool, findings: &[Finding]) -> Option<String> {
    let counts = count_metrics(findings);
    if counts == [[0; 2]; 6] {
        return None;
    }
    Some(
        serde_json::json!({
            "mode": mode_str(mode),
            "lang": lang_code(fa),
            "counts": counts,
        })
        .to_string(),
    )
}

fn status_for_ai(status: Status) -> &'static str {
    match status {
        Status::Introduced => "introduced",
        Status::Existing => "existing",
        Status::Current => "current",
        Status::Resolved | Status::Unknown => "current",
    }
}

fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

fn truncate_utf16(s: &str, max_units: usize) -> String {
    if utf16_len(s) <= max_units {
        return s.to_string();
    }
    let budget = max_units.saturating_sub(1);
    let mut out = String::new();
    let mut used = 0usize;
    for ch in s.chars() {
        let units = ch.len_utf16();
        if used + units > budget {
            break;
        }
        out.push(ch);
        used += units;
    }
    out.push('…');
    out
}

fn number_after(text: &str, marker: &str) -> Option<u64> {
    let start = text.find(marker)? + marker.len();
    let digits: String = text[start..]
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let value = digits.parse::<u64>().ok()?;
    (1..=1_000_000).contains(&value).then_some(value)
}

fn measurements(finding: &Finding) -> Option<serde_json::Value> {
    let mut map = serde_json::Map::new();
    for item in &finding.evidence {
        if item.kind != "complexity" {
            continue;
        }
        if let Some(value) = number_after(&item.detail, "cyclomatic score ") {
            map.insert("cyclomatic".into(), value.into());
        }
        if let Some(value) = number_after(&item.detail, "strictly above ") {
            map.insert("threshold".into(), value.into());
        }
    }
    if finding.rule_id == "DUP001" && !finding.related_locations.is_empty() {
        let copies = (finding.related_locations.len() + 1).min(1_000_000);
        map.insert("copies".into(), copies.into());
    }
    if map.is_empty() {
        None
    } else {
        Some(serde_json::Value::Object(map))
    }
}

fn strip_location_suffix(token: &str) -> &str {
    let mut candidate = token;
    for _ in 0..2 {
        let Some(pos) = candidate.rfind(':') else {
            break;
        };
        let suffix = &candidate[pos + 1..];
        if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
            break;
        }
        candidate = &candidate[..pos];
    }
    candidate
}

fn looks_like_path(token: &str) -> bool {
    if token.contains('/') || token.contains('\\') {
        return true;
    }
    let lower = strip_location_suffix(token).to_ascii_lowercase();
    PATH_EXTENSIONS.iter().any(|ext| lower.ends_with(ext))
}

fn strip_paths(text: &str) -> String {
    text.split_whitespace()
        .map(|token| {
            let core = token.trim_matches(|c: char| {
                matches!(
                    c,
                    '`' | '"' | '\'' | '(' | ')' | ',' | ';' | ':' | '[' | ']' | '{' | '}'
                )
            });
            if looks_like_path(core) {
                "[path]".to_string()
            } else {
                token.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_sensitive_identifier(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    if SENSITIVE_WORDS.contains(&lower.as_str()) {
        return true;
    }
    let suffixes = [
        "_key",
        "-key",
        "_token",
        "-token",
        "_secret",
        "-secret",
        "_password",
        "-password",
    ];
    if suffixes.iter().any(|suffix| lower.ends_with(suffix)) {
        return true;
    }
    let normalized: String = lower.chars().filter(|c| !matches!(*c, '_' | '-')).collect();
    if SENSITIVE_SUFFIXES
        .iter()
        .any(|suffix| normalized.ends_with(suffix))
    {
        return true;
    }
    SENSITIVE_CONTAINS
        .iter()
        .any(|needle| normalized.contains(needle))
}

fn redact_tokens(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let prev_boundary =
            i == 0 || !(chars[i - 1].is_ascii_alphanumeric() || chars[i - 1] == '_');
        if prev_boundary {
            if let Some(len) = secret_token_len(&chars[i..]) {
                out.push_str("[REDACTED]");
                i += len;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn token_chars_len(chars: &[char]) -> usize {
    chars
        .iter()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        .count()
}

fn bearer_chars_len(chars: &[char]) -> usize {
    chars
        .iter()
        .take_while(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '~' | '+' | '/' | '=')
        })
        .count()
}

fn bearer_len(chars: &[char], lower: &str) -> Option<usize> {
    if !lower.starts_with("bearer") {
        return None;
    }
    let mut start = 6;
    while start < chars.len() && chars[start].is_ascii_whitespace() {
        start += 1;
    }
    if start == 6 {
        return None;
    }
    let len = bearer_chars_len(&chars[start..]);
    (len >= 8).then_some(start + len)
}

fn jwt_len(chars: &[char], lower: &str, len: usize) -> Option<usize> {
    if !lower.starts_with("eyj") {
        return None;
    }
    let dots = chars.iter().take(len).filter(|c| **c == '.').count();
    (len >= 20 && dots >= 2).then_some(len)
}

fn aws_len(chars: &[char], len: usize) -> Option<usize> {
    let upper: String = chars.iter().take(4).collect();
    (upper == "AKIA" && len >= 20).then_some(len)
}

fn prefixed_len(lower: &str, len: usize) -> Option<usize> {
    SECRET_PREFIXES.iter().find_map(|(prefix, min_after)| {
        (lower.starts_with(prefix) && len >= prefix.len() + min_after).then_some(len)
    })
}

fn secret_token_len(chars: &[char]) -> Option<usize> {
    let len = token_chars_len(chars);
    let lower: String = chars
        .iter()
        .take(20)
        .collect::<String>()
        .to_ascii_lowercase();
    bearer_len(chars, &lower)
        .or_else(|| jwt_len(chars, &lower, len))
        .or_else(|| aws_len(chars, len))
        .or_else(|| prefixed_len(&lower, len))
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-')
}

fn identifier_end(chars: &[char], start: usize) -> usize {
    let mut end = start;
    while end < chars.len() && is_ident_char(chars[end]) {
        end += 1;
    }
    end
}

fn separator_index(chars: &[char], start: usize) -> Option<usize> {
    let limit = (start + 8).min(chars.len());
    for (index, ch) in chars.iter().enumerate().take(limit).skip(start) {
        if matches!(*ch, '=' | ':') {
            return Some(index);
        }
    }
    None
}

fn redact_assignments(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if !is_ident_start(chars[i]) {
            i += 1;
            continue;
        }
        let end = identifier_end(&chars, i);
        let token: String = chars[i..end].iter().collect();
        if is_sensitive_identifier(&token) {
            if let Some(sep) = separator_index(&chars, end) {
                let mut out: String = chars[..=sep].iter().collect();
                out.push_str(" [REDACTED]");
                return out;
            }
        }
        i = end;
    }
    line.to_string()
}

fn url_authority_end(tail: &str) -> usize {
    tail.find(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '/' | '?' | '#' | '"' | '\'' | '`' | '(' | ')' | ',' | ';' | '<' | '>'
            )
    })
    .unwrap_or(tail.len())
}

fn redact_url_userinfo(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(pos) = rest.find("://") {
        let after = pos + 3;
        out.push_str(&rest[..after]);
        let tail = &rest[after..];
        let end = url_authority_end(tail);
        let authority = &tail[..end];
        if let Some(at) = authority.rfind('@') {
            out.push_str("[REDACTED]");
            out.push_str(&authority[at..]);
        } else {
            out.push_str(authority);
        }
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

fn private_key_begin(line: &str) -> Option<usize> {
    let index = line.find("-----BEGIN")?;
    line[index..].contains("PRIVATE KEY").then_some(index)
}

pub fn redact(text: &str) -> String {
    let mut out = String::new();
    let mut in_pem = false;
    for (index, raw_line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if in_pem {
            out.push_str("[REDACTED PRIVATE KEY]");
            if line.contains("-----END") {
                in_pem = false;
            }
            continue;
        }
        if let Some(begin) = private_key_begin(line) {
            out.push_str("[REDACTED PRIVATE KEY]");
            if !line[begin..].contains("-----END") {
                in_pem = true;
            }
            continue;
        }
        let tokens = redact_tokens(line);
        out.push_str(&redact_assignments(&redact_url_userinfo(&tokens)));
    }
    out
}

fn finding_body(finding: &Finding) -> serde_json::Value {
    let mut evidence = Vec::new();
    for item in &finding.evidence {
        if !SAFE_EVIDENCE.contains(&item.kind.as_str()) {
            continue;
        }
        let line = format!("{}: {}", item.kind, item.detail);
        let clean = truncate_utf16(
            &strip_paths(&strip_controls(&redact(&line))),
            MAX_EVIDENCE_CHARS,
        );
        if !clean.trim().is_empty() {
            evidence.push(clean);
        }
        if evidence.len() == MAX_EVIDENCE {
            break;
        }
    }
    let mut obj = serde_json::json!({
        "rule": finding.rule_id,
        "severity": finding.severity.as_str(),
        "confidence": finding.confidence.as_str(),
        "category": finding.category.as_str(),
        "status": status_for_ai(finding.status),
        "evidence": evidence,
    });
    if let Some(value) = measurements(finding) {
        if let Some(map) = obj.as_object_mut() {
            map.insert("measurements".into(), value);
        }
    }
    obj
}

fn findings_body_for(mode: Mode, fa: bool, findings: &[Finding]) -> Option<(String, usize)> {
    let active = active_findings(findings);
    let counts = count_metrics(findings);
    if active.is_empty() || counts == [[0; 2]; 6] {
        return None;
    }
    let total = active.len();
    // Aggregate DUP001 findings that reduce to an identical sanitized payload:
    // large reports often contain many structurally identical duplicate groups.
    // Other rules keep every prioritized finding (up to MAX_FINDINGS).
    let mut selected: Vec<serde_json::Value> = Vec::new();
    let mut dup_representatives: std::collections::BTreeMap<String, (usize, usize)> =
        std::collections::BTreeMap::new();
    for f in active.iter().take(MAX_FINDINGS * 4) {
        let body = finding_body(f);
        if f.rule_id == "DUP001" {
            let key = body.to_string();
            if let Some((slot, count)) = dup_representatives.get_mut(&key) {
                *count += 1;
                let _ = slot;
                continue;
            }
            let slot = selected.len();
            selected.push(body);
            dup_representatives.insert(key, (slot, 1usize));
        } else {
            selected.push(body);
        }
        if selected.len() >= MAX_FINDINGS {
            break;
        }
    }
    for (slot, count) in dup_representatives.values() {
        if *count > 1 {
            if let Some(obj) = selected.get_mut(*slot) {
                if let Some(evidence) = obj.get_mut("evidence").and_then(|e| e.as_array_mut()) {
                    if let Some(first) = evidence.first_mut() {
                        if let Some(text) = first.as_str().map(str::to_string) {
                            let suffix =
                                format!(" [aggregated: {count} identical duplicate findings]");
                            let base = truncate_utf16(
                                &text,
                                MAX_EVIDENCE_CHARS.saturating_sub(utf16_len(&suffix)),
                            );
                            *first = serde_json::Value::String(format!("{base}{suffix}"));
                        }
                    }
                }
            }
        }
    }
    let body = serde_json::json!({
        "level": "findings",
        "lang": lang_code(fa),
        "mode": mode_str(mode),
        "counts": counts,
        "findings": selected,
    })
    .to_string();
    Some((body, total))
}

#[derive(Debug)]
enum ContextError {
    FindingNotFound,
    CredentialPath,
    Unreadable,
    LineOutOfRange,
    EmptySnippet,
}

fn language_for_path(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    if name == "dockerfile" || name.starts_with("dockerfile.") {
        return "dockerfile";
    }
    if matches!(name, "makefile" | "gnumakefile" | "cmakelists.txt") {
        return "build";
    }
    LANGUAGE_SUFFIXES
        .iter()
        .find_map(|(suffix, language)| lower.ends_with(suffix).then_some(*language))
        .unwrap_or("text")
}

/// Languages accepted by `--ai-language` (must also be accepted by the gateway).
pub fn is_known_language(lang: &str) -> bool {
    matches!(
        lang,
        "rust"
            | "javascript"
            | "typescript"
            | "jsx"
            | "tsx"
            | "python"
            | "go"
            | "java"
            | "vue"
            | "svelte"
            | "html"
            | "css"
            | "sql"
            | "json"
            | "yaml"
            | "toml"
            | "xml"
            | "markdown"
            | "dockerfile"
            | "c"
            | "cpp"
            | "csharp"
            | "php"
            | "kotlin"
            | "swift"
            | "ruby"
            | "dart"
            | "lua"
            | "scala"
            | "shell"
            | "powershell"
            | "build"
            | "other"
            | "text"
    )
}

fn blocked_tail(name: &str) -> bool {
    BLOCKED_SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
        || BLOCKED_PARTS.iter().any(|part| name.contains(part))
}

fn blocked_component(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    BLOCKED_PREFIXES
        .iter()
        .any(|prefix| lower.starts_with(prefix))
        || BLOCKED_EXACT.contains(&lower.as_str())
        || BLOCKED_DIRS.contains(&lower.as_str())
        || blocked_tail(&lower)
}

fn blocked_path(path: &str) -> bool {
    path.split(['/', '\\']).any(blocked_component)
}

fn blocked_canonical(root: &Path, canonical: &Path) -> bool {
    let Ok(rel) = canonical.strip_prefix(root) else {
        return true;
    };
    rel.components().any(|component| match component {
        Component::Normal(name) => blocked_component(&name.to_string_lossy()),
        _ => true,
    })
}

fn read_context_source(root: &Path, path: &str) -> Result<String, ContextError> {
    if blocked_path(path) {
        return Err(ContextError::CredentialPath);
    }
    let root_canon = std::fs::canonicalize(root).map_err(|_| ContextError::Unreadable)?;
    let resolved = resolve_inside(&root_canon, path).map_err(|_| ContextError::Unreadable)?;
    let canonical = std::fs::canonicalize(&resolved).map_err(|_| ContextError::Unreadable)?;
    if !canonical.starts_with(&root_canon) {
        return Err(ContextError::Unreadable);
    }
    if blocked_canonical(&root_canon, &canonical) {
        return Err(ContextError::CredentialPath);
    }
    let meta = std::fs::metadata(&canonical).map_err(|_| ContextError::Unreadable)?;
    if !meta.is_file() || meta.len() > MAX_SOURCE_BYTES {
        return Err(ContextError::Unreadable);
    }
    std::fs::read_to_string(&canonical).map_err(|_| ContextError::Unreadable)
}

fn is_display_control(c: char) -> bool {
    c.is_control() || crate::text::is_bidi_control(c)
}

fn strip_controls(text: &str) -> String {
    text.chars().filter(|c| !is_display_control(*c)).collect()
}

fn strip_snippet_controls(text: &str) -> String {
    text.chars()
        .filter(|c| {
            !matches!(
                *c,
                '\u{0000}'..='\u{0008}'
                    | '\u{000b}'..='\u{000f}'
                    | '\u{0010}'..='\u{001f}'
                    | '\u{007f}'..='\u{009f}'
                    | '\u{061c}'
                    | '\u{200e}'
                    | '\u{200f}'
                    | '\u{202a}'..='\u{202e}'
                    | '\u{2066}'..='\u{2069}'
            )
        })
        .collect()
}

fn bounded_snippet(lines: &[&str], line: usize) -> Result<(usize, String), ContextError> {
    if line == 0 || line > lines.len() {
        return Err(ContextError::LineOutOfRange);
    }
    let radius = MAX_SNIPPET_LINES / 2;
    let start = line.saturating_sub(radius).max(1);
    let end = (line + radius).min(lines.len());
    let mut code = String::new();
    let mut used_units = 0usize;
    for raw in &lines[start - 1..end] {
        let cleaned = strip_snippet_controls(raw);
        let sep_units = usize::from(!code.is_empty());
        let remaining = MAX_SNIPPET_CHARS.saturating_sub(used_units + sep_units);
        if remaining < 16 {
            break;
        }
        let piece = truncate_utf16(&cleaned, remaining);
        let units = utf16_len(&piece);
        if !code.is_empty() {
            code.push('\n');
            used_units += 1;
        }
        code.push_str(&piece);
        used_units += units;
    }
    if code.trim().is_empty() {
        return Err(ContextError::EmptySnippet);
    }
    Ok((start, code))
}

fn context_snippet(root: &Path, finding: &Finding) -> Result<serde_json::Value, ContextError> {
    let path = &finding.location.path;
    let content = read_context_source(root, path)?;
    let redacted = redact(&content);
    let lines: Vec<&str> = redacted.lines().collect();
    let (start, code) = bounded_snippet(&lines, finding.location.line as usize)?;
    Ok(serde_json::json!({
        "language": language_for_path(path),
        "start_line": start,
        "code": code,
    }))
}

fn context_body_for(
    mode: Mode,
    fa: bool,
    root: &Path,
    findings: &[Finding],
    id: &str,
    goal: ReviewGoal,
) -> Result<String, ContextError> {
    let finding = active_findings(findings)
        .into_iter()
        .find(|f| f.id == id)
        .ok_or(ContextError::FindingNotFound)?;
    let snippet = context_snippet(root, finding)?;
    Ok(serde_json::json!({
        "level": "context",
        "lang": lang_code(fa),
        "mode": mode_str(mode),
        "goal": goal.as_str(),
        "finding": finding_body(finding),
        "snippet": snippet,
    })
    .to_string())
}

fn parse_curl_output(out: &[u8]) -> Outcome {
    let Some(pos) = out.iter().rposition(|&b| b == b'\n') else {
        return Outcome::Unavailable;
    };
    let (body, status_part) = (&out[..pos], &out[pos + 1..]);
    let Some(code) = std::str::from_utf8(status_part)
        .ok()
        .and_then(|value| value.trim().parse::<u16>().ok())
    else {
        return Outcome::Unavailable;
    };
    if code == 502 {
        return Outcome::Incomplete;
    }
    if code == 429 {
        return Outcome::Limited;
    }
    if !(200..300).contains(&code) {
        return Outcome::Unavailable;
    }
    let Ok(data) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Outcome::Unavailable;
    };
    let Some(text) = data.get("text").and_then(|value| value.as_str()) else {
        return Outcome::Unavailable;
    };
    if text.trim().is_empty() {
        return Outcome::Unavailable;
    }
    let cleaned: String = text
        .chars()
        .filter(|c| *c == '\n' || !is_display_control(*c))
        .collect();
    if cleaned.trim().is_empty() {
        return Outcome::Unavailable;
    }
    Outcome::Ok(cleaned)
}

fn request(body: &str) -> Outcome {
    // Use the system client, ignore curlrc, force HTTPS and fail closed on redirects.
    let client = if cfg!(windows) {
        r"C:\Windows\System32\curl.exe"
    } else {
        "/usr/bin/curl"
    };
    let mut child = match Command::new(client)
        .args([
            "-q",
            "--silent",
            "--proto",
            "=https",
            "--connect-timeout",
            "5",
            "-H",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
            "--write-out",
            "\n%{http_code}",
            URL,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return Outcome::Unavailable,
    };
    let Some(mut stdin) = child.stdin.take() else {
        return Outcome::Unavailable;
    };
    let sent = stdin.write_all(body.as_bytes());
    drop(stdin);
    let stdout = match child.stdout.take() {
        Some(stdout) => stdout,
        None => return Outcome::Unavailable,
    };
    const MAX_RESPONSE_BYTES: u64 = 1024 * 1024;
    let mut body_bytes = Vec::new();
    let read_ok = stdout
        .take(MAX_RESPONSE_BYTES + 1)
        .read_to_end(&mut body_bytes)
        .is_ok();
    if body_bytes.len() as u64 > MAX_RESPONSE_BYTES {
        let _ = child.kill();
        let _ = child.wait();
        return Outcome::TooLarge;
    }
    let status = match child.wait() {
        Ok(status) => status,
        Err(_) => return Outcome::Unavailable,
    };
    if sent.is_err() || !read_ok || !status.success() {
        return Outcome::Unavailable;
    }
    parse_curl_output(&body_bytes)
}

fn preview_description(mode: ReviewMode, active_total: usize, fa: bool) -> String {
    match mode {
        ReviewMode::Summary => {
            if fa {
                "سطح ۱ خلاصه: فقط تعداد موارد فعال و جدید، از طریق کلادفلر و یک سرویس هوش مصنوعی خارجی (با امکان سرویس پشتیبان). بدون کد، مسیر یا نام.".to_string()
            } else {
                "Level 1 summary: active and new counts only, via Cloudflare and an external AI provider (possible fallback). No code, paths or names.".to_string()
            }
        }
        ReviewMode::Findings => {
            let shown = active_total.min(MAX_FINDINGS);
            if fa {
                format!(
                    "سطح ۲ یافته‌ها: {shown} خلاصهٔ پاک‌سازی‌شده از {active_total} یافتهٔ فعال و شمارش‌ها. مسیر فایل و کد سورس ارسال نمی‌شود؛ شواهد پاک‌سازی و کوتاه شده‌اند."
                )
            } else {
                format!(
                    "Level 2 findings: {shown} sanitized finding summaries of {active_total} active findings and aggregate counts. No file paths or source code; evidence is redacted and truncated."
                )
            }
        }
        ReviewMode::Context => {
            if fa {
                "سطح ۳ زمینه: یک یافتهٔ پاک‌سازی‌شده و یک قطعهٔ کوتاه از کد سورس، از طریق کلادفلر و یک سرویس هوش مصنوعی خارجی (با امکان سرویس پشتیبان). مقادیر حساس در پیش‌نمایش پاک‌سازی شده‌اند؛ پیش از ارسال، بدنهٔ دقیق زیر را بررسی کنید.".to_string()
            } else {
                "Level 3 context: one sanitized finding and a minimal source snippet, via Cloudflare and an external AI provider (possible fallback). Secret-like values were redacted; review the exact payload below before sending.".to_string()
            }
        }
    }
}

fn context_error_message(error: &ContextError, fa: bool) -> String {
    let (en, per) = match error {
        ContextError::FindingNotFound => (
            "Finding ID not found among active findings. Nothing sent.",
            "شناسهٔ یافته در میان یافته‌های فعال پیدا نشد. چیزی ارسال نشد.",
        ),
        ContextError::CredentialPath => (
            "Refusing to read a credential-like file for context. Nothing sent.",
            "خواندن فایل شبیه فایل اعتبارنامه برای زمینه مجاز نیست. چیزی ارسال نشد.",
        ),
        ContextError::Unreadable => (
            "Source file is unavailable or too large for context review. Nothing sent.",
            "فایل سورس برای بررسی زمینه در دسترس نیست یا بیش از حد بزرگ است. چیزی ارسال نشد.",
        ),
        ContextError::LineOutOfRange => (
            "The finding line is outside the current source file. Nothing sent.",
            "شمارهٔ خط یافته خارج از فایل سورس فعلی است. چیزی ارسال نشد.",
        ),
        ContextError::EmptySnippet => (
            "The extracted source snippet is empty after redaction. Nothing sent.",
            "قطعهٔ کد استخراج‌شده پس از پاک‌سازی خالی است. چیزی ارسال نشد.",
        ),
    };
    if fa {
        per.to_string()
    } else {
        en.to_string()
    }
}

fn pick<'a>(fa: bool, en: &'a str, per: &'a str) -> &'a str {
    if fa {
        per
    } else {
        en
    }
}

fn no_active_notice(fa: bool) {
    eprintln!(
        "{}",
        pick(
            fa,
            "No active findings. Nothing sent.",
            "یافتهٔ فعالی وجود ندارد. چیزی ارسال نشد."
        )
    );
}

fn prepare_summary(report: &Report, fa: bool, scoped: &[Finding]) -> Option<(String, usize)> {
    let body = summary_body(report.mode, fa, scoped);
    if body.is_none() {
        no_active_notice(fa);
    }
    body.map(|value| (value, 0))
}

fn prepare_findings(report: &Report, fa: bool, scoped: &[Finding]) -> Option<(String, usize)> {
    let prepared = findings_body_for(report.mode, fa, scoped);
    if prepared.is_none() {
        no_active_notice(fa);
    }
    prepared
}

fn prepare_context(
    report: &Report,
    root: &Path,
    goal: ReviewGoal,
    finding_id: Option<&str>,
    fa: bool,
    scoped: &[Finding],
) -> Option<(String, usize)> {
    let id = finding_id.unwrap_or("");
    match context_body_for(report.mode, fa, root, scoped, id, goal) {
        Ok(body) => Some((body, 1)),
        Err(error) => {
            eprintln!("{}", context_error_message(&error, fa));
            None
        }
    }
}

fn prepare_review(
    report: &Report,
    root: &Path,
    mode: ReviewMode,
    goal: ReviewGoal,
    finding_id: Option<&str>,
    fa: bool,
    scope: &ReviewScope,
) -> Option<(String, usize)> {
    let scoped = scope.filter(report);
    match mode {
        ReviewMode::Summary => prepare_summary(report, fa, &scoped),
        ReviewMode::Findings => prepare_findings(report, fa, &scoped),
        ReviewMode::Context => prepare_context(report, root, goal, finding_id, fa, &scoped),
    }
}

fn confirm_review(fa: bool, yes: bool) -> bool {
    if yes {
        return true;
    }
    if !std::io::stdin().is_terminal() {
        eprintln!(
            "{}",
            pick(
                fa,
                "No data sent. Use --ai-confirm for noninteractive consent.",
                "چیزی ارسال نشد. برای تأیید غیرتعاملی از --ai-confirm استفاده کنید."
            )
        );
        return false;
    }
    eprint!(
        "{}",
        pick(
            fa,
            "Send this payload? [y/N] ",
            "این داده ارسال شود؟ [y/N] "
        )
    );
    let mut input = String::new();
    if std::io::stdin().read_line(&mut input).is_err() {
        return false;
    }
    matches!(input.trim(), "y" | "Y" | "yes" | "بله")
}

fn finish_review(body: &str, fa: bool) -> Option<String> {
    match request(body) {
        Outcome::Ok(text) => Some(text),
        Outcome::Incomplete => {
            eprintln!("{}", pick(fa,"The AI response was incomplete. Try a smaller request. Your offline report is unchanged.","پاسخ هوش مصنوعی ناقص بود. درخواست کوتاه‌تری بفرستید. گزارش محلی تغییری نکرد."));
            None
        }
        Outcome::TooLarge => {
            eprintln!(
                "{}",
                pick(
                    fa,
                    "AI reply exceeds the CLI transport limit of 1 MiB. Request a shorter reply.",
                    "حجم پاسخ از سقف یک مگابایتی خط فرمان بیشتر است. پاسخ کوتاه‌تری درخواست کنید."
                )
            );
            None
        }
        Outcome::Limited => {
            eprintln!(
                "{}",
                pick(
                    fa,
                    "AI request limit reached. Try again later. Keeping the offline report.",
                    "سهمیه یا محدودیت درخواست هوش مصنوعی پر شده است. بعداً دوباره امتحان کنید. گزارش محلی حفظ شد."
                )
            );
            None
        }
        Outcome::Unavailable => {
            eprintln!(
                "{}",
                pick(
                    fa,
                    "AI service is unavailable. Keeping the offline report. Check the system curl installation.",
                    "سرویس هوش مصنوعی در دسترس نیست. گزارش محلی حفظ شد. نصب curl سیستم را بررسی کنید."
                )
            );
            None
        }
    }
}

fn print_preview(body: &str, mode: ReviewMode, active_total: usize, fa: bool, scope: &ReviewScope) {
    let description = preview_description(mode, active_total, fa);
    let scope_line = match scope.describe() {
        Some(s) => format!("\nScope (local filter only): {s}"),
        None => String::new(),
    };
    eprintln!(
        "VibeLint AI - {URL}\n{description}{scope_line}\n{}\n{body}",
        RULES.join(", ")
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn review(
    report: &Report,
    root: &Path,
    mode: ReviewMode,
    goal: ReviewGoal,
    finding_id: Option<&str>,
    fa: bool,
    yes: bool,
    scope: &ReviewScope,
) -> Option<String> {
    let (body, active_total) = prepare_review(report, root, mode, goal, finding_id, fa, scope)?;
    if body.len() > MAX_REQUEST_BYTES {
        eprintln!(
            "{}",
            pick(
                fa,
                "Prepared request exceeds the size limit. Nothing sent.",
                "??? ??????? ????????? ?? ?? ???? ????? ???. ???? ????? ???."
            )
        );
        return None;
    }
    print_preview(&body, mode, active_total, fa, scope);
    if !confirm_review(fa, yes) {
        return None;
    }
    finish_review(&body, fa)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EvidenceItem, Level, Location, Side};

    fn sample_finding(rule: &str, status: Status, severity: Level) -> Finding {
        Finding {
            id: format!("id-{rule}-{status:?}"),
            rule_id: rule.to_string(),
            category: crate::model::rule_category(rule),
            severity,
            confidence: Level::Medium,
            status,
            message: "function `secret_fn` has cyclomatic complexity 15 (limit 10)".to_string(),
            location: Location {
                path: "src/private_module/app.ts".to_string(),
                side: Side::Current,
                line: 4,
                column: 1,
            },
            related_locations: vec![Location::file("src/other/dup.ts", Side::Current)],
            evidence: vec![
                EvidenceItem::new(
                    "complexity",
                    "cyclomatic score 15 (threshold: strictly above 10 is reported)",
                ),
                EvidenceItem::new("counting", "1 + if + loops"),
                EvidenceItem::new("symbol", "secret_fn@src/private.rs"),
                EvidenceItem::new("members", "src/private/one.ts:1, src/private/two.ts:2"),
            ],
            suggestion: "split it".to_string(),
        }
    }

    #[test]
    fn summary_payload_keeps_legacy_shape_and_hides_identifiers() {
        let findings = vec![
            sample_finding("CPLX001", Status::Introduced, Level::High),
            sample_finding("DEAD002", Status::Existing, Level::Low),
            sample_finding("DUP001", Status::Resolved, Level::Medium),
            sample_finding("DEP001", Status::Unknown, Level::Medium),
        ];
        let body = summary_body(Mode::Diff, false, &findings).unwrap();
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        let keys: Vec<&str> = json
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(keys, ["counts", "lang", "mode"]);
        assert_eq!(json["mode"], "diff");
        assert_eq!(json["lang"], "en");
        assert_eq!(json["counts"][0], serde_json::json!([0, 0]));
        assert_eq!(json["counts"][1], serde_json::json!([1, 0]));
        assert_eq!(json["counts"][2], serde_json::json!([0, 0]));
        assert_eq!(json["counts"][3], serde_json::json!([1, 1]));
        assert!(!body.contains("src/"));
        assert!(!body.contains("secret_fn"));
        assert!(summary_body(
            Mode::Scan,
            true,
            &[sample_finding("DUP001", Status::Resolved, Level::Low)]
        )
        .is_none());
    }

    #[test]
    fn findings_payload_sanitizes_evidence_caps_items_and_prioritizes() {
        let mut findings: Vec<Finding> = (0..20)
            .map(|i| {
                let mut f = sample_finding("CPLX001", Status::Existing, Level::Medium);
                f.id = format!("{i:02}");
                f
            })
            .collect();
        findings[19] = sample_finding("CPLX001", Status::Introduced, Level::High);
        findings[19].id = "99".to_string();
        findings[18] = sample_finding("CPLX001", Status::Existing, Level::High);
        findings[18].id = "98".to_string();
        let (body, total) = findings_body_for(Mode::Diff, true, &findings).unwrap();
        assert_eq!(total, 20);
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(json["level"], "findings");
        assert_eq!(json["lang"], "fa");
        assert_eq!(json["mode"], "diff");
        let list = json["findings"].as_array().unwrap();
        assert_eq!(list.len(), 15);
        assert_eq!(list[0]["status"], "introduced");
        assert_eq!(list[0]["severity"], "high");
        assert_eq!(list[1]["severity"], "high");
        assert_eq!(list[2]["severity"], "medium");
        let first = &list[0];
        assert_eq!(first["rule"], "CPLX001");
        assert_eq!(first["measurements"]["cyclomatic"], 15);
        assert_eq!(first["measurements"]["threshold"], 10);
        assert!(first["measurements"].get("copies").is_none());
        let evidence = first["evidence"].as_array().unwrap();
        assert_eq!(evidence.len(), 2);
        assert!(evidence[0].as_str().unwrap().starts_with("complexity: "));
        assert!(!body.contains("src/"));
        assert!(!body.contains("private_module"));
        assert!(!body.contains("secret_fn"));
        assert!(!body.contains("id-CPLX001"));
        assert!(!body.contains("\"id\""));
        let dup = findings_body_for(
            Mode::Diff,
            false,
            &[sample_finding("DUP001", Status::Existing, Level::Medium)],
        )
        .unwrap()
        .0;
        let dup_json: serde_json::Value = serde_json::from_str(&dup).unwrap();
        assert_eq!(dup_json["findings"][0]["measurements"]["copies"], 2);
    }

    #[test]
    fn context_payload_redacts_snippet_and_rejects_unsafe_or_missing_inputs() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        let lines: Vec<String> = (1..=40)
            .map(|n| {
                if n == 4 {
                    "    const apiKey = \"sk-abcdefghijklmnop\";".to_string()
                } else if n == 5 {
                    "    // password: hunter2".to_string()
                } else {
                    format!("// line {n} normal code")
                }
            })
            .collect();
        std::fs::write(src.join("app.ts"), lines.join("\n")).unwrap();
        let mut finding = sample_finding("CPLX001", Status::Current, Level::Medium);
        finding.id = "finding-1".to_string();
        finding.location.path = "src/app.ts".to_string();
        finding.location.line = 4;
        let body = context_body_for(
            Mode::Scan,
            false,
            dir.path(),
            &[finding.clone()],
            "finding-1",
            ReviewGoal::Fix,
        )
        .unwrap();
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(json["level"], "context");
        assert_eq!(json["goal"], "fix");
        assert_eq!(json["snippet"]["language"], "typescript");
        assert_eq!(json["snippet"]["start_line"], 1);
        let code = json["snippet"]["code"].as_str().unwrap();
        assert!(code.contains("[REDACTED]"));
        assert!(!code.contains("sk-abcdefghijklmnop"));
        assert!(!code.contains("hunter2"));
        assert!(!body.contains("src/app.ts"));
        assert_eq!(json["finding"]["rule"], "CPLX001");
        assert_eq!(json["finding"]["status"], "current");

        std::fs::write(src.join(".env"), "API_KEY=value").unwrap();
        let mut env_finding = finding.clone();
        env_finding.location.path = "src/.env".to_string();
        assert!(matches!(
            context_body_for(
                Mode::Scan,
                false,
                dir.path(),
                &[env_finding],
                "finding-1",
                ReviewGoal::Explain
            ),
            Err(ContextError::CredentialPath)
        ));
        std::fs::create_dir_all(dir.path().join("secrets")).unwrap();
        std::fs::write(dir.path().join("secrets/app.ts"), "const x = 1;").unwrap();
        let mut dir_finding = finding.clone();
        dir_finding.location.path = "secrets/app.ts".to_string();
        assert!(matches!(
            context_body_for(
                Mode::Scan,
                false,
                dir.path(),
                &[dir_finding],
                "finding-1",
                ReviewGoal::Explain
            ),
            Err(ContextError::CredentialPath)
        ));
        assert!(matches!(
            context_body_for(
                Mode::Scan,
                false,
                dir.path(),
                &[finding.clone()],
                "missing",
                ReviewGoal::Explain
            ),
            Err(ContextError::FindingNotFound)
        ));
        let mut far = finding.clone();
        far.location.line = 500;
        assert!(matches!(
            context_body_for(
                Mode::Scan,
                false,
                dir.path(),
                &[far],
                "finding-1",
                ReviewGoal::Explain
            ),
            Err(ContextError::LineOutOfRange)
        ));
    }

    #[test]
    fn context_limits_snippet_lines_and_code_size() {
        let dir = tempfile::tempdir().unwrap();
        let lines: Vec<String> = (1..=100)
            .map(|n| format!("line {n} {}", "x".repeat(120)))
            .collect();
        std::fs::write(dir.path().join("big.rs"), lines.join("\n")).unwrap();
        let mut finding = sample_finding("CPLX001", Status::Current, Level::Medium);
        finding.id = "f".to_string();
        finding.location.path = "big.rs".to_string();
        finding.location.line = 50;
        let body = context_body_for(
            Mode::Scan,
            false,
            dir.path(),
            &[finding],
            "f",
            ReviewGoal::Explain,
        )
        .unwrap();
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(json["snippet"]["language"], "rust");
        assert_eq!(json["snippet"]["start_line"], 38);
        let code = json["snippet"]["code"].as_str().unwrap();
        assert!(utf16_len(code) <= MAX_SNIPPET_CHARS);
        assert!(code.lines().count() <= MAX_SNIPPET_LINES);
    }

    #[test]
    fn context_strips_disallowed_control_characters() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("ctrl.ts"),
            "const a = 1;\u{000c}\u{202e}\u{061c}\nconst b = \u{0002}2;\n",
        )
        .unwrap();
        let mut finding = sample_finding("CPLX001", Status::Current, Level::Medium);
        finding.id = "ctrl".to_string();
        finding.location.path = "ctrl.ts".to_string();
        finding.location.line = 2;
        let body = context_body_for(
            Mode::Scan,
            false,
            dir.path(),
            &[finding],
            "ctrl",
            ReviewGoal::Explain,
        )
        .unwrap();
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        let code = json["snippet"]["code"].as_str().unwrap();
        assert!(!code.contains('\u{000c}'));
        assert!(!code.contains('\u{202e}'));
        assert!(!code.contains('\u{061c}'));
        assert!(!code.contains('\u{0002}'));
        assert!(code.contains("const a = 1;"));
        assert!(code.contains("const b = 2;"));
    }

    #[test]
    fn long_tokens_and_keys_crossing_snippet_boundaries() {
        let long = format!("cfut_{}TAIL", "a".repeat(155));
        assert_eq!(redact(&long), "[REDACTED]");
        assert!(!redact(&format!("Bearer {long}")).contains("TAIL"));
        let mut lines = vec!["key = -----BEGIN P\x52IVATE KEY-----"];
        lines.extend(["private material"; 30]);
        lines.extend(["-----END PRIVATE KEY-----", "public line"]);
        let redacted = redact(&lines.join("\n"));
        let lines: Vec<_> = redacted.lines().collect();
        let (_, excerpt) = bounded_snippet(&lines, 29).unwrap();
        assert!(!excerpt.contains("private material"));
        assert!(excerpt.contains("public line"));
    }

    #[test]
    fn redaction_handles_common_secret_shapes_and_keeps_normal_text() {
        let secret_keys =
            "-----BEGIN P\x52IVATE KEY-----\nMIIBVgIBADANBgkq\n-----END PRIVATE KEY-----";
        let input = format!(
            "{secret_keys}\nconst apiKey = \"sk-abcdefghijklmnop\";\nlet token = 'ghp_abcdefghijklmnop';\nAuthorization: Bearer abcdefghijkl\nOPENAI_API_KEY=sk-proj-123456789\npassword: hunter2\nnormal line with complexity score 15\nJWT eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.signaturevalue"
        );
        let out = redact(&input);
        assert_eq!(out.lines().count(), input.lines().count());
        for secret in [
            "MIIBVgIBADANBgkq",
            "sk-abcdefghijklmnop",
            "ghp_abcdefghijklmnop",
            "Bearer abcdefghijkl",
            "sk-proj-123456789",
            "hunter2",
            "eyJhbGciOiJIUzI1NiJ9",
        ] {
            assert!(!out.contains(secret), "leaked {secret}: {out}");
        }
        let bearer = redact("header: Bearer   abcdefgh+ijklmnop/qrstuv==");
        assert!(
            !bearer.contains("abcdefgh+ijklmnop"),
            "leaked base64 bearer: {bearer}"
        );
        assert!(!bearer.contains("qrstuv"), "leaked base64 suffix: {bearer}");
        assert!(bearer.contains("[REDACTED]"), "{bearer}");
        assert!(out.contains("normal line with complexity score 15"));
        assert!(out.contains("[REDACTED PRIVATE KEY]"));
        assert_eq!(
            redact("complexity: cyclomatic score 15"),
            "complexity: cyclomatic score 15"
        );
        assert_eq!(truncate_utf16("abcdef", 4), "abc…");
        assert_eq!(truncate_utf16("سلام", 3), "سل…");
    }

    #[test]
    fn strip_paths_removes_file_like_tokens() {
        let cleaned =
            strip_paths("references: 0 resolved in `src/app.ts` and `main.rs` but not monkey");
        assert!(!cleaned.contains("src/"));
        assert!(!cleaned.contains("main.rs"));
        assert!(cleaned.contains("monkey"));
        assert!(cleaned.contains("[path]"));
        assert_eq!(language_for_path("src/a.TSX"), "tsx");
        assert_eq!(language_for_path("a.go"), "go");
        assert_eq!(language_for_path("README"), "text");
        assert!(blocked_path("src/.env"));
        assert!(blocked_path("config/server.pem"));
        assert!(blocked_path("id_rsa"));
        assert!(blocked_path("deploy/credentials.json"));
        assert!(blocked_path("secrets/app.ts"));
        assert!(blocked_path(".git/config"));
        assert!(!blocked_path("src/app.ts"));
        let cleaned_paths = strip_paths("see `app.ts:42:7` and main.rs:12 and package.json:3");
        assert!(!cleaned_paths.contains("app.ts"));
        assert!(!cleaned_paths.contains("main.rs"));
        assert!(!cleaned_paths.contains("package.json"));
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert!(blocked_canonical(root, &root.join(".git").join("config")));
        assert!(blocked_canonical(
            root,
            &root.join("secrets").join("app.ts")
        ));
        assert!(!blocked_canonical(root, &root.join("src").join("app.ts")));
    }

    #[test]
    fn context_redacts_multiline_pem_blocks_and_keeps_surrounding_code() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("key.ts"),
            "const before = 1;\n-----BEGIN P\x52IVATE KEY-----\nMIIBVgIBADANBgkq\n-----END PRIVATE KEY-----\nfunction keep() { return 2; }\n",
        )
        .unwrap();
        let mut finding = sample_finding("CPLX001", Status::Current, Level::Medium);
        finding.id = "pem".to_string();
        finding.location.path = "key.ts".to_string();
        finding.location.line = 1;
        let body = context_body_for(
            Mode::Scan,
            false,
            dir.path(),
            &[finding],
            "pem",
            ReviewGoal::Explain,
        )
        .unwrap();
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        let code = json["snippet"]["code"].as_str().unwrap();
        assert!(!code.contains("MIIBVgIBADANBgkq"), "{code}");
        assert_eq!(code.matches("[REDACTED PRIVATE KEY]").count(), 3, "{code}");
        assert!(code.contains("const before = 1;"), "{code}");
        assert!(code.contains("function keep() { return 2; }"), "{code}");
        assert_eq!(code.lines().count(), 5, "{code}");
    }

    #[test]
    fn redaction_covers_long_tokens_camel_case_headers_pem_and_urls() {
        let long_jwt = format!(
            "eyJhbGciOiJIUzI1NiJ9.{}.{}",
            "A".repeat(120),
            "B".repeat(80)
        );
        let long_bearer = format!("bearer\t{}", "C".repeat(140));
        let long_pat = format!("github_pat_{}", "D".repeat(130));
        let long_aws = format!("AKIA{}", "E".repeat(100));
        let text = format!(
            "jwt={long_jwt}\nAuthorization: {long_bearer}\npat {long_pat}\naws {long_aws}\nconst clientSecret = \"top-secret-value\";\nlet accessKey = \"AKIA1234567890\";\nlet authToken = getToken();\nlet dbPassword = \"hunter2\";\nconst sessionCookie = \"abc\";\nCookie: session=secret-cookie\nconst db = \"postgres://admin:supersecret@db.internal/app\";\nlet monkey = 1;"
        );
        let out = redact(&text);
        for secret in [
            &long_jwt,
            &"C".repeat(140),
            &long_pat,
            &long_aws,
            "top-secret-value",
            "AKIA1234567890",
            "hunter2",
            "secret-cookie",
            "supersecret",
        ] {
            assert!(!out.contains(secret), "leaked {secret}: {out}");
        }
        assert!(out.contains("[REDACTED]@db.internal/app"), "{out}");
        assert!(out.contains("let monkey = 1;"), "ordinary code kept: {out}");

        let inline_pem = "const key = \"-----BEGIN P\x52IVATE KEY-----\";";
        assert_eq!(redact(inline_pem), "[REDACTED PRIVATE KEY]");
        let pgp = "prefix -----BEGIN PGP PRIVATE KEY BLOCK-----\nsecretbase64line\n-----END PGP PRIVATE KEY BLOCK----- suffix";
        let pgp_out = redact(pgp);
        assert!(!pgp_out.contains("secretbase64line"), "{pgp_out}");
        assert_eq!(pgp_out.lines().count(), pgp.lines().count());
    }

    #[test]
    fn curl_output_parsing_maps_status_and_sanitizes_answer() {
        assert_eq!(
            parse_curl_output(b"{\"text\":\"hello\"}\n200"),
            Outcome::Ok("hello".to_string())
        );
        assert_eq!(
            parse_curl_output(b"{\"text\":\"x\"}\n429"),
            Outcome::Limited
        );
        assert_eq!(
            parse_curl_output(b"{\"text\":\"x\"}\n503"),
            Outcome::Unavailable
        );
        assert_eq!(parse_curl_output(b"{}\n502"), Outcome::Incomplete);
        assert_eq!(parse_curl_output(b"not json\n200"), Outcome::Unavailable);
        assert_eq!(
            parse_curl_output(b"{\"text\":\"\"}\n200"),
            Outcome::Unavailable
        );
        assert_eq!(
            parse_curl_output(b"{\"text\":\"   \"}\n200"),
            Outcome::Unavailable
        );
        assert_eq!(parse_curl_output(b"no status line"), Outcome::Unavailable);
        assert_eq!(
            parse_curl_output(
                "{\"text\":\"a\\u202eb\\u0001\\nc\\u061c\\u200e\\u200f\"}\n200".as_bytes()
            ),
            Outcome::Ok("ab\nc".to_string())
        );
        let answer = "پاسخ ".repeat(40000);
        let long = format!("{}\n200", serde_json::json!({"text": answer}));
        assert_eq!(parse_curl_output(long.as_bytes()), Outcome::Ok(answer));
    }

    #[test]
    fn review_scope_filters_locally_and_aggregates_duplicate_findings() {
        let mut ts = sample_finding("DEAD001", Status::Current, Level::Medium);
        ts.id = "ts".into();
        ts.location.path = "packages/web/src/orphan.ts".into();
        let mut rust = sample_finding("DEAD002", Status::Current, Level::Low);
        rust.id = "rs".into();
        rust.location.path = "crates/core/src/lib.rs".into();
        let mut dup1 = sample_finding("DUP001", Status::Current, Level::Medium);
        dup1.id = "d1".into();
        dup1.location.path = "packages/web/src/a.ts".into();
        let mut dup2 = dup1.clone();
        dup2.id = "d2".into();
        dup2.location.path = "packages/web/src/b.ts".into();
        let report = Report {
            schema_version: crate::pipeline::SCHEMA_VERSION.to_string(),
            tool_version: env!("CARGO_PKG_VERSION").to_string(),
            mode: Mode::Scan,
            base_revision: None,
            coverage: crate::model::Coverage::default(),
            summary: crate::model::Summary::default(),
            findings: vec![ts, rust, dup1, dup2],
            diagnostics: vec![],
            health: None,
            roast: None,
            projects: vec![
                crate::projects::ProjectReport {
                    id: "packages/web".into(),
                    name: "@acme/web".into(),
                    root: "packages/web".into(),
                    ecosystems: vec!["node".into()],
                    manifests: vec!["packages/web/package.json".into()],
                    files: 4,
                    logical_lines: 40,
                    languages: Default::default(),
                    findings: 4,
                    findings_by_rule: Default::default(),
                    generated_files: 0,
                    frameworks: vec![],
                    health: None,
                },
                crate::projects::ProjectReport {
                    id: "crates/core".into(),
                    name: "core".into(),
                    root: "crates/core".into(),
                    ecosystems: vec!["rust".into()],
                    manifests: vec!["crates/core/Cargo.toml".into()],
                    files: 1,
                    logical_lines: 10,
                    languages: Default::default(),
                    findings: 1,
                    findings_by_rule: Default::default(),
                    generated_files: 0,
                    frameworks: vec![],
                    health: None,
                },
            ],
            generated_summary: None,
            scan_stats: None,
            scope: None,
            comparison: None,
            snippets: Default::default(),
        };
        let rust_only = ReviewScope {
            module: None,
            language: Some("rust".into()),
            project: None,
        };
        let filtered = rust_only.filter(&report);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].location.path, "crates/core/src/lib.rs");
        let web_only = ReviewScope {
            module: None,
            language: None,
            project: Some("@acme/web".into()),
        };
        let web = web_only.filter(&report);
        assert_eq!(web.len(), 3);
        assert!(web
            .iter()
            .all(|f| f.location.path.starts_with("packages/web/")));
        let module = ReviewScope {
            module: Some("crates/core".into()),
            language: None,
            project: None,
        };
        assert_eq!(module.filter(&report).len(), 1);
        let missing = ReviewScope {
            module: Some("does/not/exist".into()),
            language: None,
            project: None,
        };
        assert!(missing.filter(&report).is_empty());
        // Duplicate aggregation: identical DUP001 payloads collapse into one
        // representative with an explicit count, while totals remain 2.
        let non_dup: Vec<Finding> = report
            .findings
            .iter()
            .filter(|f| f.rule_id != "DUP001")
            .cloned()
            .collect();
        let (body, total) = findings_body_for(Mode::Scan, false, &non_dup).unwrap();
        assert_eq!(total, 2);
        let one_dup = vec![report.findings[2].clone()];
        let (single, _) = findings_body_for(Mode::Scan, false, &one_dup).unwrap();
        assert!(!single.contains("aggregated"));
        let _ = body;
        let dup = vec![report.findings[2].clone(), report.findings[3].clone()];
        let (aggregated, total) = findings_body_for(Mode::Scan, false, &dup).unwrap();
        assert_eq!(total, 2);
        let parsed: serde_json::Value = serde_json::from_str(&aggregated).unwrap();
        assert_eq!(parsed["findings"].as_array().unwrap().len(), 1);
        assert!(parsed["findings"][0]["evidence"][0]
            .as_str()
            .unwrap()
            .contains("aggregated: 2"));
        // Scope describe is local preview metadata only, never part of payload.
        assert_eq!(rust_only.describe().as_deref(), Some("language=rust"));
        assert!(ReviewScope::default().is_empty());
    }
}
