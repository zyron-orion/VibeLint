//! Offline release-readiness checks: documentation, license, ignore hygiene,
//! dependency configuration, secrets, release artifacts, tests and optional
//! local advisory matching. Nothing is uploaded and no network is used.

use crate::config::Settings;
use crate::model::{Category, Report};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use std::io::{BufRead, BufReader, Cursor, Read};
const MAX_FILE_BYTES: u64 = 1024 * 1024;
const MAX_LISTED: usize = 50;
const BINARY_PROBE_BYTES: usize = 8192;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadinessCheck {
    pub id: String,
    pub label: String,
    /// pass | warn | fail | not_checked
    pub status: String,
    pub weight: u32,
    pub earned: u32,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<String>,
}

fn default_finding_status() -> String {
    "active".to_string()
}

fn is_default_finding_status(s: &str) -> bool {
    s == "active"
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReadinessExceptionRef {
    pub reason: String,
    pub expires: String,
    #[serde(default)]
    pub expired: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadinessFinding {
    /// secret | env | artifact | vulnerability
    pub kind: String,
    /// high | medium | low
    pub severity: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    pub message: String,
    /// Deterministic fingerprint (RF- followed by 16 hex characters).
    #[serde(default)]
    pub fingerprint: String,
    /// active | waived | expired. Expired findings count toward the score again.
    #[serde(
        default = "default_finding_status",
        skip_serializing_if = "is_default_finding_status"
    )]
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exception: Option<ReadinessExceptionRef>,
}

impl ReadinessFinding {
    /// Active and expired findings affect checks; waived findings do not.
    pub fn counts_toward_score(&self) -> bool {
        self.status != "waived"
    }

    fn new(kind: &str, severity: &str, path: &str, line: Option<u32>, message: String) -> Self {
        let mut f = ReadinessFinding {
            kind: kind.to_string(),
            severity: severity.to_string(),
            path: path.to_string(),
            line,
            message,
            fingerprint: String::new(),
            status: "active".to_string(),
            exception: None,
        };
        f.fingerprint = readiness_fingerprint(&f);
        f
    }
}

/// Stable over repeated runs and formatting-only changes. The message never
/// contains the matched credential value.
pub fn readiness_fingerprint(f: &ReadinessFinding) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"vibelint-readiness-finding-v1\0");
    h.update(f.kind.as_bytes());
    h.update(b"\0");
    h.update(f.severity.as_bytes());
    h.update(b"\0");
    h.update(f.path.as_bytes());
    h.update(b"\0");
    h.update(f.line.unwrap_or(0).to_le_bytes().as_slice());
    h.update(b"\0");
    h.update(f.message.as_bytes());
    let hex = h.finalize().to_hex();
    format!("RF-{}", &hex.as_str()[..16])
}

/// One explicit, time-boxed readiness exception.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReadinessException {
    pub fingerprint: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub path: String,
    pub reason: String,
    /// Inclusive UTC calendar date in YYYY-MM-DD form.
    pub expires: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadinessExceptionFile {
    pub schema_version: String,
    pub exceptions: Vec<ReadinessException>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReadinessExceptionSummary {
    pub evaluated_on: String,
    pub total: usize,
    pub valid: usize,
    pub expired: usize,
    pub waived: usize,
    pub reactivated: usize,
    pub unmatched: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadinessReport {
    pub schema_version: String,
    pub tool_version: String,
    pub target: String,
    pub score: u32,
    /// ready | needs_attention | blocked
    pub status: String,
    pub checks: Vec<ReadinessCheck>,
    pub findings: Vec<ReadinessFinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_score: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advisory_database: Option<String>,
    /// Coverage gaps encountered during the credential scan.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub coverage_gaps: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exceptions: Option<ReadinessExceptionSummary>,
}

struct ScannedFile {
    path: std::path::PathBuf,
    rel: String,
    text: Option<String>,
    size: u64,
}

fn skip_dir(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        ".git"
            | ".hg"
            | ".svn"
            | "node_modules"
            | "target"
            | "dist"
            | "build"
            | "vendor"
            | ".next"
            | ".nuxt"
            | ".venv"
            | "venv"
            | "__pycache__"
            | "coverage"
            | ".cache"
            | ".idea"
            | ".vscode"
    )
}

fn collect_files(root: &Path) -> (Vec<ScannedFile>, usize) {
    let mut skipped = 0;
    let mut remaining = 64 * 1024 * 1024u64;
    let mut stack = vec![root.to_path_buf()];
    let mut out = Vec::new();
    while let Some(dir) = stack.pop() {
        if crate::cancel::requested() {
            skipped += 1;
            break;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else {
            skipped += 1;
            continue;
        };
        for entry in rd {
            let Ok(ent) = entry else {
                skipped += 1;
                continue;
            };
            if crate::cancel::requested() {
                skipped += 1;
                break;
            }
            let p = ent.path();
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                skipped += 1;
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            let name = ent.file_name().to_string_lossy().to_string();
            if meta.is_dir() {
                if !skip_dir(&name) {
                    stack.push(p);
                }
                continue;
            }
            if !meta.is_file() {
                continue;
            }
            let Ok(rel) = p.strip_prefix(root) else {
                continue;
            };
            let rel = rel.to_string_lossy().replace('\\', "/");
            let lower = name.to_ascii_lowercase();
            let needed = lower.starts_with("readme")
                || lower.starts_with("license")
                || lower == ".gitignore"
                || lower.ends_with(".lock")
                || lower.ends_with("-lock.json");
            let text = if needed && meta.len() <= MAX_FILE_BYTES && meta.len() <= remaining {
                remaining -= meta.len();
                std::fs::read_to_string(&p).ok()
            } else {
                None
            };
            out.push(ScannedFile {
                path: p,
                rel,
                text,
                size: meta.len(),
            });
        }
    }
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    (out, skipped)
}

fn is_binary_name(lower: &str) -> bool {
    const EXTS: &[&str] = &[
        "png", "jpg", "jpeg", "gif", "webp", "ico", "bmp", "pdf", "zip", "7z", "gz", "tgz", "xz",
        "bz2", "zst", "tar", "exe", "dll", "so", "dylib", "a", "lib", "pdb", "woff", "woff2",
        "ttf", "otf", "eot", "mp3", "mp4", "mov", "avi", "wasm", "rlib", "rmeta", "o", "obj",
    ];
    lower
        .rsplit_once('.')
        .map(|(_, e)| EXTS.contains(&e))
        .unwrap_or(false)
}

/// Deterministic content stamp over the same tree that readiness inspects.
/// Used by the MCP server to invalidate cached readiness reports.
pub fn content_stamp(root: &Path) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"vibelint-readiness-tree-v1\0");
    let mut queue = std::collections::VecDeque::new();
    queue.push_back((root.to_path_buf(), String::new()));
    while let Some((dir, prefix)) = queue.pop_front() {
        let mut entries: Vec<(String, std::path::PathBuf, bool)> = Vec::new();
        let Ok(rd) = std::fs::read_dir(&dir) else {
            h.update(b"UNREADABLE\0");
            h.update(prefix.as_bytes());
            h.update(b"\0");
            continue;
        };
        for ent in rd.flatten() {
            let name = ent.file_name().to_string_lossy().into_owned();
            let Ok(meta) = std::fs::symlink_metadata(ent.path()) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            entries.push((name, ent.path(), meta.is_dir()));
        }
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, path, is_dir) in entries {
            let rel = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            if is_dir {
                if !skip_dir(&name) {
                    queue.push_back((path, rel));
                }
                continue;
            }
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            h.update(b"FILE\0");
            h.update(rel.as_bytes());
            h.update(b"\0");
            h.update(&meta.len().to_le_bytes());
            match std::fs::File::open(&path) {
                Ok(mut f) => {
                    let mut buf = [0u8; 64 * 1024];
                    loop {
                        match f.read(&mut buf) {
                            Ok(0) => break,
                            Ok(n) => {
                                h.update(&buf[..n]);
                            }
                            Err(_) => {
                                h.update(b"<read-error>");
                                break;
                            }
                        }
                    }
                }
                Err(_) => {
                    h.update(b"<open-error>");
                }
            }
            h.update(b"\0");
        }
    }
    h.finalize().to_hex().to_string()
}

fn base(rel: &str) -> &str {
    rel.rsplit('/').next().unwrap_or(rel)
}

fn lower_base(rel: &str) -> String {
    base(rel).to_ascii_lowercase()
}

fn root_base_ci(files: &[ScannedFile], names: &[&str]) -> Option<String> {
    files
        .iter()
        .find(|f| {
            !f.rel.contains('/') && names.iter().any(|n| base(&f.rel).eq_ignore_ascii_case(n))
        })
        .map(|f| f.rel.clone())
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

fn check(
    id: &str,
    label: &str,
    status: &str,
    weight: u32,
    detail: impl Into<String>,
    evidence: Vec<String>,
) -> ReadinessCheck {
    let earned = match status {
        "pass" => weight,
        "warn" => weight / 2,
        _ => 0,
    };
    ReadinessCheck {
        id: id.to_string(),
        label: label.to_string(),
        status: status.to_string(),
        weight,
        earned,
        detail: detail.into(),
        evidence,
    }
}

struct SecretRule {
    name: &'static str,
    severity: &'static str,
    regex: Regex,
}

fn secret_rules() -> Vec<SecretRule> {
    let defs: &[(&str, &str, &str)] = &[
        ("AWS access key", "high", r"AKIA[0-9A-Z]{16}"),
        ("GitHub token", "high", r"\bgh[pousr]_[A-Za-z0-9]{20,}\b"),
        (
            "GitHub fine-grained token",
            "high",
            r"\bgithub_pat_[A-Za-z0-9_]{20,}\b",
        ),
        (
            "OpenAI/Anthropic style key",
            "high",
            r"\bsk-(?:ant-)?[A-Za-z0-9_-]{24,}\b",
        ),
        ("Slack token", "high", r"\bxox[baprs]-[A-Za-z0-9-]{16,}\b"),
        (
            "Private key block",
            "high",
            r"-----BEGIN (?:RSA |EC |OPENSSH |DSA |PGP )?PRIVATE KEY-----",
        ),
        ("Stripe live key", "high", r"\bsk_live_[A-Za-z0-9]{16,}\b"),
        ("Google API key", "high", r"\bAIza[0-9A-Za-z_-]{30,}\b"),
        (
            "Generic credential assignment",
            "medium",
            r#"(?i)\b(?:api[_-]?key|secret[_-]?key|access[_-]?token|auth[_-]?token|client[_-]?secret|password|passwd)\b\s*[:=]\s*["'][^"'\s]{12,}["']"#,
        ),
    ];
    defs.iter()
        .filter_map(|(name, sev, pat)| {
            Regex::new(pat).ok().map(|regex| SecretRule {
                name,
                severity: sev,
                regex,
            })
        })
        .collect()
}

fn looks_like_placeholder(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    [
        "example",
        "changeme",
        "change_me",
        "placeholder",
        "redacted",
        "dummy",
        "fake",
        "test",
        "your_",
        "your-",
        "sample",
        "xxxx",
        "****",
        "${",
        "{{",
    ]
    .iter()
    .any(|p| lower.contains(p))
}

/// Content-based binary sniffing catches opaque formats that do not use a
/// known binary extension.
fn looks_binary(probe: &[u8]) -> bool {
    if probe.is_empty() {
        return false;
    }
    const MAGIC: &[&[u8]] = &[
        b"\x89PNG\r\n\x1a\n",
        b"\xff\xd8\xff",
        b"GIF87a",
        b"GIF89a",
        b"%PDF-",
        b"PK\x03\x04",
        b"PK\x05\x06",
        b"PK\x07\x08",
        b"\x1f\x8b",
        b"7z\xbc\xaf\x27\x1c",
        b"\x7fELF",
        b"\0asm",
        b"BZh",
        b"\xfd7zXZ\0",
        b"\x28\xb5\x2f\xfd",
    ];
    if MAGIC.iter().any(|sig| probe.starts_with(sig)) {
        return true;
    }
    if probe.contains(&0) {
        return true;
    }
    let controls = probe
        .iter()
        .filter(|&&b| b < 0x09 || (b > 0x0d && b < 0x20) || b == 0x7f)
        .count();
    controls * 10 > probe.len()
}

fn probe_file(file: &mut std::fs::File) -> std::io::Result<Vec<u8>> {
    let mut probe = vec![0u8; BINARY_PROBE_BYTES];
    let mut filled = 0usize;
    while filled < probe.len() {
        match file.read(&mut probe[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    probe.truncate(filled);
    Ok(probe)
}

fn first_match_after<'a>(
    regex: &'a Regex,
    line: &'a str,
    mut from: usize,
    scan_from: usize,
) -> Option<regex::Match<'a>> {
    loop {
        let m = regex.find_at(line, from)?;
        if m.end() > scan_from {
            return Some(m);
        }
        if m.end() <= from {
            return None;
        }
        from = m.end();
    }
}

fn scan_secrets(
    files: &[ScannedFile],
    rules: &[SecretRule],
    skipped: &mut usize,
) -> Vec<ReadinessFinding> {
    let mut out = Vec::new();
    for f in files {
        if is_binary_name(&lower_base(&f.rel)) {
            continue;
        }
        if f.rel.ends_with(".lock") || f.rel.ends_with("-lock.json") || f.rel.ends_with("lock.yaml")
        {
            continue;
        }
        let file_base = base(&f.rel).to_ascii_lowercase();
        if file_base == ".env" || file_base.starts_with(".env.") {
            // Environment files are handled by Release Hygiene (presence and
            // ignore coverage), not by generic source secret patterns.
            continue;
        }
        // Stream text independently of the metadata budget. Keep a bounded
        // overlap on exceptionally long lines, and disclose partial coverage.
        let Ok(mut file) = std::fs::File::open(&f.path) else {
            *skipped += 1;
            continue;
        };
        let probe = match probe_file(&mut file) {
            Ok(p) => p,
            Err(_) => {
                *skipped += 1;
                continue;
            }
        };
        if looks_binary(&probe) {
            continue;
        }
        let mut reader = BufReader::new(Cursor::new(probe).chain(file));
        let mut bytes = Vec::new();
        let mut i = 0usize;
        let mut partial = false;
        let mut overlap_len = 0usize;
        let mut matched_rules: Vec<bool> = vec![false; rules.len()];
        loop {
            if crate::cancel::requested() {
                *skipped += 1;
                return out;
            }
            let mut part = reader.by_ref().take(MAX_FILE_BYTES);
            match part.read_until(b'\n', &mut bytes) {
                Ok(0) => break,
                Err(_) => {
                    partial = true;
                    break;
                }
                _ => {}
            }
            let complete = bytes.ends_with(b"\n") || part.limit() != 0;
            let line = String::from_utf8_lossy(&bytes);
            if matches!(line, std::borrow::Cow::Owned(_)) {
                partial = true;
            }
            // Convert the byte overlap into a character boundary in the lossy
            // string so only newly scanned text can produce a new match.
            let scan_from = String::from_utf8_lossy(&bytes[..overlap_len.min(bytes.len())]).len();
            let line = line.trim_end_matches(['\n', '\r']);
            for (ri, rule) in rules.iter().enumerate() {
                if matched_rules[ri] {
                    continue;
                }
                let mut from = 0usize;
                while let Some(m) = first_match_after(&rule.regex, line, from, scan_from) {
                    let abs_start = m.start();
                    let abs_end = m.end();
                    let raw = &line[abs_start..abs_end];
                    if rule.severity == "medium" {
                        let quoted = raw.rsplit('"').next().unwrap_or("");
                        if looks_like_placeholder(raw)
                            || looks_like_placeholder(quoted)
                            || line.contains("[REDACTED")
                        {
                            from = abs_end;
                            if from >= line.len() {
                                break;
                            }
                            continue;
                        }
                    }
                    if out.len() >= MAX_LISTED {
                        *skipped += 1;
                        return out;
                    }
                    out.push(ReadinessFinding::new(
                        "secret",
                        rule.severity,
                        &f.rel,
                        Some(i as u32 + 1),
                        format!(
                            "possible {} detected by pattern; remove it from source and rotate the credential if it was real",
                            rule.name
                        ),
                    ));
                    matched_rules[ri] = true;
                    break;
                }
            }
            if complete {
                i += 1;
                bytes.clear();
                overlap_len = 0;
                matched_rules.fill(false);
            } else {
                partial = true;
                let n = bytes.len().saturating_sub(4096);
                bytes.drain(..n);
                overlap_len = bytes.len();
            }
        }
        if partial {
            *skipped += 1;
        }
    }
    out
}

fn gitignore_covers_env(files: &[ScannedFile]) -> (bool, bool) {
    let Some(gi) = files.iter().find(|f| f.rel == ".gitignore") else {
        return (false, false);
    };
    let text = gi.text.as_deref().unwrap_or("");
    let covers_env = text.lines().any(|l| {
        let t = l.trim();
        t == ".env" || t == ".env*" || t == "*.env" || t == ".env.*" && !t.starts_with('!')
    });
    (true, covers_env)
}

fn dependency_config(files: &[ScannedFile]) -> (String, String, Vec<String>) {
    let mut evidence = Vec::new();
    let mut manifests = 0;
    let mut locked = 0;
    let ecosystems: &[(&[&str], &[&str])] = &[
        (&["Cargo.toml"], &["Cargo.lock"]),
        (
            &["package.json"],
            &[
                "package-lock.json",
                "pnpm-lock.yaml",
                "yarn.lock",
                "bun.lockb",
                "bun.lock",
            ],
        ),
        (
            &["pyproject.toml", "requirements.txt", "setup.py", "Pipfile"],
            &[
                "poetry.lock",
                "uv.lock",
                "Pipfile.lock",
                "requirements.lock",
            ],
        ),
        (&["go.mod"], &["go.sum"]),
        (&["pom.xml"], &[]),
        (&["Gemfile"], &["Gemfile.lock"]),
        (&["composer.json"], &["composer.lock"]),
        (&["pubspec.yaml"], &["pubspec.lock"]),
        (&["Package.swift"], &["Package.resolved"]),
    ];
    for (mans, locks) in ecosystems {
        let found_m = files.iter().any(|f| {
            let b = lower_base(&f.rel);
            mans.iter().any(|m| b == m.to_ascii_lowercase())
        });
        if !found_m {
            continue;
        }
        manifests += 1;
        let found_l = files.iter().any(|f| {
            let b = lower_base(&f.rel);
            locks.iter().any(|m| b == m.to_ascii_lowercase())
        });
        if found_l {
            locked += 1;
        }
        evidence.push(format!(
            "{} manifest found{}",
            mans[0],
            if found_l {
                " with lockfile"
            } else {
                " without lockfile"
            }
        ));
    }
    if manifests == 0 {
        return (
            "warn".into(),
            "No recognized dependency manifest was found; dependency checks are limited.".into(),
            evidence,
        );
    }
    if locked == 0 {
        return (
            "warn".into(),
            format!("{manifests} manifest(s) found but no lockfile pins dependency versions; builds may not be reproducible."),
            evidence,
        );
    }
    (
        "pass".into(),
        format!(
            "{manifests} dependency manifest(s) found and {locked} ecosystem(s) have a lockfile."
        ),
        evidence,
    )
}

fn advisory_database(path: &Path) -> Result<serde_json::Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| format!("{}: invalid JSON: {e}", path.display()))?;
    if !value.is_object() {
        return Err("advisory database must be a JSON object".into());
    }
    Ok(value)
}

fn installed_cargo_packages(files: &[ScannedFile]) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for f in files.iter().filter(|f| base(&f.rel) == "Cargo.lock") {
        let Some(text) = &f.text else { continue };
        let mut name: Option<String> = None;
        let mut version: Option<String> = None;
        for line in text.lines().map(str::trim) {
            if line == "[[package]]" {
                if let (Some(n), Some(v)) = (name.take(), version.take()) {
                    out.insert((n, v));
                }
                continue;
            }
            if let Some(v) = line.strip_prefix("name = ") {
                name = Some(v.trim_matches('"').to_string());
            } else if let Some(v) = line.strip_prefix("version = ") {
                version = Some(v.trim_matches('"').to_string());
            }
        }
        if let (Some(n), Some(v)) = (name, version) {
            out.insert((n, v));
        }
    }
    out
}

fn check_advisories(db: &serde_json::Value, files: &[ScannedFile]) -> Vec<ReadinessFinding> {
    let mut out = Vec::new();
    let cargo = installed_cargo_packages(files);
    let Some(list) = db.get("advisories").and_then(|v| v.as_array()) else {
        return out;
    };
    for adv in list {
        let Some(pkg) = adv.get("package").and_then(|v| v.as_str()) else {
            continue;
        };
        let ecosystem = adv
            .get("ecosystem")
            .and_then(|v| v.as_str())
            .unwrap_or("cargo")
            .to_ascii_lowercase();
        let id = adv.get("id").and_then(|v| v.as_str()).unwrap_or("ADVISORY");
        let summary = adv
            .get("summary")
            .and_then(|v| v.as_str())
            .unwrap_or("known vulnerability in a pinned dependency");
        let vulnerable = adv
            .get("versions")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str())
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if vulnerable.is_empty() {
            continue;
        }
        if ecosystem == "cargo" {
            for (name, version) in &cargo {
                if name == pkg && vulnerable.iter().any(|v| v == version || v == "*") {
                    out.push(ReadinessFinding::new(
                        "vulnerability",
                        "high",
                        "Cargo.lock",
                        None,
                        format!("{id}: {pkg} {version} matches an entry in the local advisory database ({summary})"),
                    ));
                }
            }
        } else {
            // JSON lockfiles are checked with a conservative name/version scan.
            for f in files.iter().filter(|f| {
                let b = lower_base(&f.rel);
                b.ends_with("-lock.json") || b == "package-lock.json" || b == "composer.lock"
            }) {
                let Some(text) = &f.text else { continue };
                for ver in &vulnerable {
                    let exact = format!("\"{pkg}\"");
                    let ver_token = format!("\"version\": \"{ver}\"");
                    if text.contains(&exact) && (ver == "*" || text.contains(&ver_token)) {
                        out.push(ReadinessFinding::new(
                            "vulnerability",
                            "high",
                            &f.rel,
                            None,
                            format!("{id}: {pkg} {ver} matches an entry in the local advisory database ({summary})"),
                        ));
                        break;
                    }
                }
            }
        }
    }
    out
}

fn scan_code_health(root: &Path, settings: Settings, memory_bytes: usize) -> Option<(u32, Report)> {
    let plan = crate::api::plan_scan_stream(root, &settings);
    if plan.file_count() == 0 {
        return None;
    }
    let report = crate::api::finish_scan_stream(plan, settings, None, None, memory_bytes);
    let score = report.health.as_ref().and_then(|h| h.score)?;
    Some((score, report))
}

/// Inspect a directory or an already-extracted archive root and build the
/// release-readiness report. `advisory_path` points to an optional local JSON
/// advisory database in `{ "advisories": [...] }` format.
pub fn inspect(
    root: &Path,
    target_label: &str,
    config: Option<&Path>,
    memory_bytes: usize,
    advisory_path: Option<&Path>,
) -> Result<ReadinessReport, String> {
    let (files, skipped) = collect_files(root);
    let mut findings: Vec<ReadinessFinding> = Vec::new();
    let mut checks: Vec<ReadinessCheck> = Vec::new();

    check_documentation(&files, &mut checks);
    check_license(&files, &mut checks);
    let env_ignored = check_ignore(&files, &mut checks);
    // Dependency configuration
    let (dep_status, dep_detail, dep_evidence) = dependency_config(&files);
    checks.push(check(
        "dependencies",
        "Dependency Configuration",
        &dep_status,
        15,
        dep_detail,
        dep_evidence,
    ));

    let coverage_gaps = check_secrets(&files, &mut checks, &mut findings, skipped);
    check_artifacts(&files, &mut checks, &mut findings, env_ignored);
    // Local advisory database (optional, offline)
    let mut advisory_label = None;
    match advisory_path {
        Some(path) => {
            let db = advisory_database(path)?;
            let adv_findings = check_advisories(&db, &files);
            let status = if adv_findings.is_empty() {
                "pass"
            } else {
                "fail"
            };
            let detail = if adv_findings.is_empty() {
                "No pinned dependency matched the supplied local advisory database.".to_string()
            } else {
                format!(
                    "{} pinned dependency match(es) against the supplied local advisory database.",
                    adv_findings.len()
                )
            };
            findings.extend(adv_findings.iter().cloned());
            checks.push(check(
                "vulnerabilities",
                "Dependency Vulnerabilities",
                status,
                10,
                detail,
                adv_findings
                    .iter()
                    .take(20)
                    .map(|f| format!("{} - {}", f.path, f.message))
                    .collect(),
            ));
            advisory_label = Some(path.display().to_string());
        }
        None => {
            checks.push(check(
                "vulnerabilities",
                "Dependency Vulnerabilities",
                "not_checked",
                10,
                "No local advisory database was supplied (--advisory-db); known-vulnerability matching was not performed.",
                vec![],
            ));
        }
    }

    check_tests(&files, &mut checks);
    // Code health (runs the offline analyzer in smart scope)
    let mut health_score = None;
    let settings = Settings::load(root, config).unwrap_or_default();
    let mut smart = settings.clone();
    smart.scan_mode = crate::config::ScanMode::Smart;
    if smart.generated_mode != crate::config::GeneratedMode::Include {
        smart.generated_mode = crate::config::GeneratedMode::Include;
    }
    match scan_code_health(root, smart, memory_bytes) {
        Some((score, report)) => {
            health_score = Some(score);
            let status = report
                .health
                .as_ref()
                .map(|h| format!("{:?}", h.status).to_lowercase())
                .unwrap_or_default();
            let cplx = report
                .findings
                .iter()
                .filter(|f| f.category == Category::Complexity)
                .count();
            let check_status = if status != "scored" {
                "warn"
            } else if score >= 85 {
                "pass"
            } else if score >= 70 {
                "warn"
            } else {
                "fail"
            };
            checks.push(check(
                "code_health",
                "Code Complexity",
                check_status,
                10,
                format!("VibeLint health score {score}/100 ({status}); {cplx} complexity finding(s) in smart scope."),
                vec![format!("findings: {}", report.findings.len())],
            ));
        }
        None => checks.push(check(
            "code_health",
            "Code Complexity",
            "not_checked",
            10,
            "No analyzable source files were found for a code health score.",
            vec![],
        )),
    }

    let mut report = ReadinessReport {
        schema_version: crate::pipeline::SCHEMA_VERSION.to_string(),
        tool_version: env!("CARGO_PKG_VERSION").to_string(),
        target: target_label.to_string(),
        score: 0,
        status: String::new(),
        checks,
        findings,
        health_score,
        advisory_database: advisory_label,
        coverage_gaps,
        exceptions: None,
    };
    recompute_totals(&mut report);
    Ok(report)
}

fn recompute_totals(report: &mut ReadinessReport) {
    for c in &mut report.checks {
        c.earned = match c.status.as_str() {
            "pass" => c.weight,
            "warn" => c.weight / 2,
            _ => 0,
        };
    }
    let total_weight: u32 = report.checks.iter().map(|c| c.weight).sum();
    let earned: u32 = report.checks.iter().map(|c| c.earned).sum();
    report.score = if total_weight > 0 {
        ((earned as f64 / total_weight as f64) * 100.0).round() as u32
    } else {
        0
    };
    let failed = report.checks.iter().any(|c| c.status == "fail");
    let warned = report
        .checks
        .iter()
        .any(|c| c.status == "warn" || c.status == "not_checked");
    report.status = if failed {
        "blocked".to_string()
    } else if warned {
        "needs_attention".to_string()
    } else {
        "ready".to_string()
    };
}

/// Current UTC calendar date in YYYY-MM-DD form.
pub fn today_utc() -> String {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86_400) as i64)
        .unwrap_or(0);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!("{y:04}-{m:02}-{d:02}")
}

/// Strict YYYY-MM-DD calendar date validation.
pub fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let digits = |range: std::ops::Range<usize>| -> Option<u32> {
        let part = &s[range];
        if !part.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        part.parse().ok()
    };
    let (Some(y), Some(m), Some(d)) = (digits(0..4), digits(5..7), digits(8..10)) else {
        return false;
    };
    if y == 0 || !(1..=12).contains(&m) {
        return false;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let max = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=max).contains(&d)
}

fn validate_exception(e: &ReadinessException) -> Result<(), String> {
    let fp = e.fingerprint.as_str();
    if fp.len() != 19
        || !fp.starts_with("RF-")
        || !fp[3..]
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err(format!(
            "exception fingerprint `{}` must look like RF- followed by 16 lowercase hex characters",
            e.fingerprint
        ));
    }
    if e.reason.trim().is_empty() {
        return Err(format!("exception `{fp}` needs a non-empty reason"));
    }
    if !valid_date(&e.expires) {
        return Err(format!(
            "exception `{fp}` has invalid expiry `{}`; use YYYY-MM-DD",
            e.expires
        ));
    }
    Ok(())
}

/// Load and validate an exception file. Duplicate fingerprints are rejected so
/// a waiver cannot be silently overridden by a second entry.
pub fn load_exceptions(path: &Path) -> Result<Vec<ReadinessException>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let file: ReadinessExceptionFile = serde_json::from_str(&text)
        .map_err(|e| format!("{}: invalid exception file: {e}", path.display()))?;
    if file.schema_version != "1.0" {
        return Err(format!(
            "{}: unsupported exception schema_version `{}` (expected 1.0)",
            path.display(),
            file.schema_version
        ));
    }
    let mut seen = BTreeSet::new();
    for e in &file.exceptions {
        validate_exception(e).map_err(|m| format!("{}: {m}", path.display()))?;
        if !seen.insert(e.fingerprint.as_str()) {
            return Err(format!(
                "{}: duplicate exception fingerprint `{}`",
                path.display(),
                e.fingerprint
            ));
        }
    }
    Ok(file.exceptions)
}

/// Build a time-boxed exception baseline. High-confidence secrets are never
/// included, even if they match the filter.
pub fn build_baseline(
    report: &ReadinessReport,
    expires: &str,
    reason: &str,
) -> Result<(ReadinessExceptionFile, usize), String> {
    if reason.trim().is_empty() {
        return Err("--reason must not be empty when writing a baseline".into());
    }
    if !valid_date(expires) {
        return Err(format!("invalid --expires `{expires}`; use YYYY-MM-DD"));
    }
    if expires <= today_utc().as_str() {
        return Err(format!(
            "--expires {expires} must be after today ({} UTC); baselines are time-boxed",
            today_utc()
        ));
    }
    let mut entries = BTreeMap::new();
    let mut skipped_high_secrets = 0usize;
    for f in &report.findings {
        if !f.counts_toward_score() {
            continue;
        }
        if f.kind == "secret" && f.severity == "high" {
            skipped_high_secrets += 1;
            continue;
        }
        let fp = if f.fingerprint.is_empty() {
            readiness_fingerprint(f)
        } else {
            f.fingerprint.clone()
        };
        entries.entry(fp.clone()).or_insert(ReadinessException {
            fingerprint: fp,
            kind: f.kind.clone(),
            path: f.path.clone(),
            reason: reason.trim().to_string(),
            expires: expires.to_string(),
        });
    }
    Ok((
        ReadinessExceptionFile {
            schema_version: "1.0".to_string(),
            exceptions: entries.into_values().collect(),
        },
        skipped_high_secrets,
    ))
}

pub fn render_exception_file(file: &ReadinessExceptionFile) -> String {
    serde_json::to_string_pretty(file).unwrap_or_else(|_| "{}".into()) + "\n"
}

/// Apply exceptions to a raw readiness report, marking waived findings and
/// reactivating expired ones. Checks, score and status are recomputed.
pub fn apply_exceptions(
    report: &mut ReadinessReport,
    exceptions: &[ReadinessException],
    today: &str,
) -> Result<(), String> {
    if !valid_date(today) {
        return Err(format!("invalid evaluation date `{today}`; use YYYY-MM-DD"));
    }
    let mut by_fp: BTreeMap<&str, &ReadinessException> = BTreeMap::new();
    for e in exceptions {
        validate_exception(e)?;
        if by_fp.insert(e.fingerprint.as_str(), e).is_some() {
            return Err(format!(
                "duplicate exception fingerprint `{}`",
                e.fingerprint
            ));
        }
    }
    for f in &mut report.findings {
        f.status = "active".to_string();
        f.exception = None;
    }
    let mut valid = 0usize;
    let mut expired = 0usize;
    let mut waived = 0usize;
    let mut reactivated = 0usize;
    for e in by_fp.values() {
        if today <= e.expires.as_str() {
            valid += 1;
        } else {
            expired += 1;
        }
    }
    let mut matched_valid: BTreeSet<&str> = BTreeSet::new();
    for f in &mut report.findings {
        let Some(e) = by_fp.get(f.fingerprint.as_str()) else {
            continue;
        };
        let is_expired = today > e.expires.as_str();
        if is_expired {
            f.status = "expired".to_string();
            reactivated += 1;
        } else {
            f.status = "waived".to_string();
            waived += 1;
            matched_valid.insert(f.fingerprint.as_str());
        }
        f.exception = Some(ReadinessExceptionRef {
            reason: e.reason.clone(),
            expires: e.expires.clone(),
            expired: is_expired,
        });
    }
    report.exceptions = Some(ReadinessExceptionSummary {
        evaluated_on: today.to_string(),
        total: by_fp.len(),
        valid,
        expired,
        waived,
        reactivated,
        unmatched: valid.saturating_sub(matched_valid.len()),
    });
    recompute_checks(report);
    Ok(())
}

fn set_check(
    report: &mut ReadinessReport,
    id: &str,
    status: &str,
    detail: String,
    evidence: Vec<String>,
) {
    if let Some(c) = report.checks.iter_mut().find(|c| c.id == id) {
        c.status = status.to_string();
        c.detail = detail;
        c.evidence = evidence;
    }
}

fn recompute_checks(report: &mut ReadinessReport) {
    let active: Vec<ReadinessFinding> = report
        .findings
        .iter()
        .filter(|f| f.counts_toward_score())
        .cloned()
        .collect();
    let secrets: Vec<&ReadinessFinding> = active.iter().filter(|f| f.kind == "secret").collect();
    let high = secrets.iter().filter(|f| f.severity == "high").count();
    let medium = secrets.iter().filter(|f| f.severity == "medium").count();
    let secret_status = if high > 0 {
        "fail"
    } else if medium > 0 || report.coverage_gaps > 0 {
        "warn"
    } else {
        "pass"
    };
    let secret_detail = if secrets.is_empty() && report.coverage_gaps == 0 {
        "No credential-like tokens were detected by the built-in patterns (pattern-based, not proof of absence).".to_string()
    } else if report.coverage_gaps > 0 {
        format!(
            "Partial credential scan ({} coverage gaps, including read errors, oversized lines or result limits). {high} high and {medium} medium matches. Review manually.",
            report.coverage_gaps
        )
    } else {
        format!("{high} high-confidence and {medium} lower-confidence credential-like match(es) found in scanned files.")
    };
    let secret_evidence: Vec<String> = secrets
        .iter()
        .take(20)
        .map(|f| format!("{}:{} - {}", f.path, f.line.unwrap_or(0), f.message))
        .collect();
    set_check(
        report,
        "secrets",
        secret_status,
        secret_detail,
        secret_evidence,
    );

    let artifacts: Vec<&ReadinessFinding> = active
        .iter()
        .filter(|f| f.kind == "artifact" || f.kind == "env")
        .collect();
    let artifacts_status = if artifacts.is_empty() {
        "pass"
    } else if artifacts.iter().any(|f| {
        f.severity == "high"
            || f.kind == "env" && f.message.contains("not covered by .gitignore")
            || [".pem", ".key", ".p12", ".pfx"]
                .iter()
                .any(|suffix| f.path.to_ascii_lowercase().ends_with(suffix))
    }) {
        "fail"
    } else {
        "warn"
    };
    let artifacts_detail = if artifacts.is_empty() {
        "No .env, private key, generated report or archive artifact was found in the scanned tree."
            .to_string()
    } else {
        format!(
            "{} file(s) should not ship in a public source archive (see findings).",
            artifacts.len()
        )
    };
    let artifacts_evidence: Vec<String> =
        artifacts.iter().take(20).map(|f| f.path.clone()).collect();
    set_check(
        report,
        "release_files",
        artifacts_status,
        artifacts_detail,
        artifacts_evidence,
    );

    let vuln_checked = report
        .checks
        .iter()
        .find(|c| c.id == "vulnerabilities")
        .map(|c| c.status != "not_checked")
        .unwrap_or(false);
    if vuln_checked {
        let vulns: Vec<&ReadinessFinding> = active
            .iter()
            .filter(|f| f.kind == "vulnerability")
            .collect();
        let status = if vulns.is_empty() { "pass" } else { "fail" };
        let detail = if vulns.is_empty() {
            "No pinned dependency matched the supplied local advisory database.".to_string()
        } else {
            format!(
                "{} pinned dependency match(es) against the supplied local advisory database.",
                vulns.len()
            )
        };
        let evidence: Vec<String> = vulns
            .iter()
            .take(20)
            .map(|f| format!("{} - {}", f.path, f.message))
            .collect();
        set_check(report, "vulnerabilities", status, detail, evidence);
    }
    recompute_totals(report);
}
fn check_documentation(files: &[ScannedFile], checks: &mut Vec<ReadinessCheck>) {
    // Documentation
    let docs: Vec<String> = [
        "README.md",
        "README",
        "README.rst",
        "README.txt",
        "README.fa.md",
    ]
    .iter()
    .filter_map(|name| root_base_ci(files, &[name]))
    .collect();
    let readme_ok = files.iter().any(|f| {
        lower_base(&f.rel).starts_with("readme")
            && f.text
                .as_ref()
                .map(|t| t.trim().len() >= 80)
                .unwrap_or(false)
    });
    checks.push(check(
        "documentation",
        "Documentation",
        if readme_ok {
            "pass"
        } else if !docs.is_empty() {
            "warn"
        } else {
            "fail"
        },
        15,
        if readme_ok {
            "README is present with meaningful content."
        } else if !docs.is_empty() {
            "A README exists but is very short; add setup, usage and support details."
        } else {
            "No README was found at the project root."
        },
        docs,
    ));
}
fn check_license(files: &[ScannedFile], checks: &mut Vec<ReadinessCheck>) {
    // License
    let licenses: Vec<String> = files
        .iter()
        .filter(|f| !f.rel.contains('/') && lower_base(&f.rel).starts_with("license"))
        .map(|f| f.rel.clone())
        .collect();
    let license_ok = files.iter().any(|f| {
        lower_base(&f.rel).starts_with("license")
            && f.text.as_ref().map(|t| t.len() >= 60).unwrap_or(false)
    });
    checks.push(check(
        "license",
        "License",
        if license_ok {
            "pass"
        } else if !licenses.is_empty() {
            "warn"
        } else {
            "fail"
        },
        10,
        if license_ok {
            "A license file with license text is present."
        } else {
            "No recognizable license file was found at the project root."
        },
        licenses,
    ));
}
fn check_ignore(files: &[ScannedFile], checks: &mut Vec<ReadinessCheck>) -> bool {
    // Git configuration / ignore hygiene
    let (has_gi, env_ignored) = gitignore_covers_env(files);
    if has_gi && env_ignored {
        checks.push(check(
            "git_config",
            "Git Configuration",
            "pass",
            15,
            ".gitignore exists and covers .env files.",
            vec![".gitignore".into()],
        ));
    } else if has_gi {
        checks.push(check(
            "git_config",
            "Git Configuration",
            "warn",
            15,
            ".gitignore exists but does not explicitly cover .env files.",
            vec![".gitignore".into()],
        ));
    } else {
        checks.push(check(
            "git_config",
            "Git Configuration",
            "warn",
            15,
            "No .gitignore was found; build outputs, .env files and caches may be committed.",
            vec![],
        ));
    }

    env_ignored
}
fn check_secrets(
    files: &[ScannedFile],
    checks: &mut Vec<ReadinessCheck>,
    findings: &mut Vec<ReadinessFinding>,
    mut skipped: usize,
) -> usize {
    // Secret detection
    let rules = secret_rules();
    let secrets = scan_secrets(files, &rules, &mut skipped);
    let high = secrets.iter().filter(|f| f.severity == "high").count();
    let medium = secrets.iter().filter(|f| f.severity == "medium").count();
    let secret_status = if high > 0 {
        "fail"
    } else if medium > 0 || skipped > 0 {
        "warn"
    } else {
        "pass"
    };
    let secret_detail = if skipped > 0 {
        format!("Partial credential scan ({skipped} coverage gaps, including read errors, oversized lines or result limits). {high} high and {medium} medium matches. Review manually.")
    } else if secrets.is_empty() {
        "No credential-like tokens were detected by the built-in patterns (pattern-based, not proof of absence).".to_string()
    } else {
        format!("{high} high-confidence and {medium} lower-confidence credential-like match(es) found in scanned files.")
    };
    let secret_evidence: Vec<String> = secrets
        .iter()
        .take(20)
        .map(|f| format!("{}:{} - {}", f.path, f.line.unwrap_or(0), f.message))
        .collect();
    checks.push(check(
        "secrets",
        "Secret Detection",
        secret_status,
        20,
        secret_detail,
        secret_evidence.clone(),
    ));
    findings.extend(secrets);
    skipped
}
fn is_release_artifact(f: &ScannedFile) -> bool {
    let lower = f.rel.to_ascii_lowercase();
    let b = lower_base(&f.rel);
    [".pem", ".key", ".p12", ".pfx", ".zip", ".7z", ".tar.gz"]
        .iter()
        .any(|suffix| lower.ends_with(suffix))
        || lower.starts_with("id_rsa")
        || matches!(b.as_str(), "latest.html" | "report.html")
        || f.size > 5 * 1024 * 1024 && is_binary_name(&b)
}
fn check_artifacts(
    files: &[ScannedFile],
    checks: &mut Vec<ReadinessCheck>,
    findings: &mut Vec<ReadinessFinding>,
    env_ignored: bool,
) {
    // .env files and release artifacts
    let env_files: Vec<String> = files
        .iter()
        .filter(|f| {
            let b = lower_base(&f.rel);
            b == ".env"
                || (b.starts_with(".env.")
                    && !b.ends_with(".example")
                    && !b.ends_with(".sample")
                    && !b.ends_with(".template"))
        })
        .map(|f| f.rel.clone())
        .collect();
    let mut bad_artifacts: Vec<String> = Vec::new();
    for f in files {
        let is_env = env_files.contains(&f.rel);
        let artifact = is_env || is_release_artifact(f);
        if artifact {
            bad_artifacts.push(f.rel.clone());
            findings.push(ReadinessFinding::new(
                if is_env { "env" } else { "artifact" },
                if is_env && !env_ignored { "high" } else { "medium" },
                &f.rel,
                None,
                if is_env {
                    if env_ignored {
                        ".env file present; it is listed in .gitignore but still contains local secrets and is not release material".into()
                    } else {
                        "environment file present and not covered by .gitignore; remove it or ignore it before publishing".into()
                    }
                } else {
                    "file type is usually not intended for source release".into()
                },
            ));
        }
    }
    let artifacts_status = if bad_artifacts.is_empty() {
        "pass"
    } else if (!env_files.is_empty() && !env_ignored)
        || bad_artifacts.iter().any(|path| {
            let l = path.to_ascii_lowercase();
            l.ends_with(".pem") || l.ends_with(".key") || l.ends_with(".p12") || l.ends_with(".pfx")
        })
    {
        "fail"
    } else {
        "warn"
    };
    checks.push(check(
        "release_files",
        "Release Hygiene",
        artifacts_status,
        10,
        if bad_artifacts.is_empty() {
            "No .env, private key, generated report or archive artifact was found in the scanned tree.".to_string()
        } else {
            format!("{} file(s) should not ship in a public source archive (see findings).", bad_artifacts.len())
        },
        bad_artifacts.iter().take(20).cloned().collect(),
    ));
}
fn check_tests(files: &[ScannedFile], checks: &mut Vec<ReadinessCheck>) {
    // Test evidence
    let tests: Vec<String> = files
        .iter()
        .filter(|f| {
            let lower = f.rel.to_ascii_lowercase();
            lower.starts_with("tests/")
                || lower.contains("/tests/")
                || lower.contains("/__tests__/")
                || lower.starts_with("test/")
                || lower.ends_with("_test.go")
                || lower.ends_with("_test.py")
                || lower.ends_with("_test.rs")
                || lower.contains(".test.")
                || lower.contains(".spec.")
                || lower.contains(".github/workflows/")
        })
        .map(|f| f.rel.clone())
        .take(20)
        .collect();
    let tests_ok = !tests.is_empty();
    checks.push(check(
        "tests",
        "Test Evidence",
        if tests_ok { "pass" } else { "warn" },
        10,
        if tests_ok {
            format!(
                "Test or CI evidence files were found ({} sample path(s) listed).",
                tests.len()
            )
        } else {
            "No test files or CI workflow files were found.".to_string()
        },
        tests,
    ));
}

fn escape_html(s: &str) -> String {
    crate::html::escape_html(s)
}

fn finding_state_suffix(f: &ReadinessFinding) -> String {
    match (f.status.as_str(), f.exception.as_ref()) {
        ("waived", Some(e)) => format!(" [waived until {}; reason: {}]", e.expires, e.reason),
        ("expired", Some(e)) => format!(
            " [expired exception from {}; reactivated; reason: {}]",
            e.expires, e.reason
        ),
        _ => String::new(),
    }
}

fn exception_summary_line(e: &ReadinessExceptionSummary, markdown: bool) -> String {
    if markdown {
        format!(
            "\nExceptions evaluated on {}: {} waived, {} reactivated after expiry, {} expired entries, {} unmatched valid entries ({} total loaded).\n",
            e.evaluated_on, e.waived, e.reactivated, e.expired, e.unmatched, e.total
        )
    } else {
        format!(
            "Exceptions ({}): {} waived, {} reactivated after expiry, {} expired, {} unmatched valid, {} total\n",
            e.evaluated_on, e.waived, e.reactivated, e.expired, e.unmatched, e.total
        )
    }
}

/// Render release-readiness in text, JSON, Markdown, HTML or SARIF.
pub fn render(report: &ReadinessReport, format: &str) -> String {
    match format {
        "json" => serde_json::to_string_pretty(report).unwrap_or_else(|_| "{}".into()) + "\n",
        "sarif" => crate::sarif::render_readiness(report),
        "markdown" => {
            let mut out = String::new();
            out.push_str(&format!(
                "# Release Readiness: {}/100 ({})\n\n",
                report.score,
                report.status.replace('_', " ")
            ));
            out.push_str(&format!("Target: `{}`\n\n", report.target));
            for c in &report.checks {
                out.push_str(&format!(
                    "- **{}**: {} ({}/{}), {}\n",
                    c.label,
                    c.status.replace('_', " "),
                    c.earned,
                    c.weight,
                    c.detail
                ));
            }
            if let Some(e) = &report.exceptions {
                out.push_str(&exception_summary_line(e, true));
            }
            if !report.findings.is_empty() {
                out.push_str("\n## Findings\n\n");
                for f in &report.findings {
                    let state = if f.status == "active" {
                        String::new()
                    } else {
                        format!(", {}", f.status)
                    };
                    out.push_str(&format!(
                        "- [{}] `{}`{} (fingerprint `{}`{}): {}{}\n",
                        f.severity,
                        f.path,
                        f.line.map(|l| format!(":{l}")).unwrap_or_default(),
                        f.fingerprint,
                        state,
                        f.message,
                        finding_state_suffix(f)
                    ));
                }
            }
            out
        }
        "html" => {
            let rows: String = report
                .checks
                .iter()
                .map(|c| {
                    let cls = match c.status.as_str() {
                        "pass" => "pass",
                        "warn" => "warn",
                        "fail" => "fail",
                        _ => "skip",
                    };
                    let mark = match c.status.as_str() {
                        "pass" => "PASS",
                        "warn" => "WARN",
                        "fail" => "FAIL",
                        _ => "NOT CHECKED",
                    };
                    format!(
                        "<tr><td><span class=\"badge {cls}\">{mark}</span></td><td>{}</td><td>{}/{}</td><td>{}</td></tr>",
                        escape_html(&c.label),
                        c.earned,
                        c.weight,
                        escape_html(&c.detail)
                    )
                })
                .collect();
            let findings: String = report
                .findings
                .iter()
                .map(|f| {
                    let state = if f.status == "active" {
                        String::new()
                    } else {
                        format!(
                            " <span class=\"badge skip\">{}</span>",
                            escape_html(&f.status)
                        )
                    };
                    format!(
                        "<li><strong>{}</strong> <code>{}</code>{} <code>{}</code>{}: {}{}</li>",
                        escape_html(&f.severity),
                        escape_html(&f.path),
                        f.line.map(|l| format!(":{l}")).unwrap_or_default(),
                        escape_html(&f.fingerprint),
                        state,
                        escape_html(&f.message),
                        escape_html(&finding_state_suffix(f))
                    )
                })
                .collect();
            let exceptions_html = report
                .exceptions
                .as_ref()
                .map(|e| {
                    format!(
                        "<p class=\"exceptions\">Exceptions evaluated on {}: {} waived, {} reactivated after expiry, {} expired, {} unmatched valid, {} total.</p>",
                        escape_html(&e.evaluated_on),
                        e.waived,
                        e.reactivated,
                        e.expired,
                        e.unmatched,
                        e.total
                    )
                })
                .unwrap_or_default();
            format!(
                "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Release Readiness - VibeLint</title><style>body{{font-family:system-ui,sans-serif;background:#fffbf4;color:#30251e;margin:0;padding:32px;line-height:1.5}}main{{max-width:900px;margin:auto}}h1{{margin:0 0 4px}}.score{{font-size:42px;font-weight:700;color:#c55313}}.badge{{display:inline-block;padding:2px 8px;border-radius:6px;font-size:12px;font-weight:700}}.pass{{background:#e5f4e8;color:#195c2c}}.warn{{background:#fff1d6;color:#7a4500}}.fail{{background:#fde7e2;color:#8f2515}}.skip{{background:#eee6da;color:#54443a}}table{{width:100%;border-collapse:collapse;background:#fffefa;border:1px solid #ecd8c0}}td,th{{padding:10px 12px;border-bottom:1px solid #f0e2d1;text-align:left;vertical-align:top}}code{{background:#f5eadc;padding:1px 5px;border-radius:4px}}.exceptions{{background:#fff1d6;border:1px solid #ecd8c0;padding:10px 12px;border-radius:6px}}@media print{{body{{background:#fff;padding:0}}}}</style></head><body><main><h1>Release Readiness</h1><p class=\"score\">{}/{}</p><p>Status: {}</p>{}<table><thead><tr><th>Status</th><th>Check</th><th>Score</th><th>Detail</th></tr></thead><tbody>{}</tbody></table><h2>Findings</h2><ul>{}</ul></main></body></html>",
                report.score,
                100,
                escape_html(&report.status.replace('_', " ")),
                exceptions_html,
                rows,
                findings
            )
        }
        _ => {
            let mut out = String::new();
            out.push_str(&format!("Release Readiness       {}/100\n\n", report.score));
            for c in &report.checks {
                let mark = match c.status.as_str() {
                    "pass" => "[PASS]",
                    "warn" => "[WARN]",
                    "fail" => "[FAIL]",
                    _ => "[SKIP]",
                };
                out.push_str(&format!("{} {}\n", mark, c.label));
            }
            out.push_str(&format!("\nStatus: {}\n", report.status.replace('_', " ")));
            if let Some(e) = &report.exceptions {
                out.push_str(&exception_summary_line(e, false));
            }
            if !report.findings.is_empty() {
                out.push_str("\nFindings:\n");
                for f in &report.findings {
                    out.push_str(&format!(
                        "  [{}] {} {}{} ({}, {}){}\n    {}\n",
                        f.severity,
                        f.kind,
                        f.path,
                        f.line.map(|l| format!(":{l}")).unwrap_or_default(),
                        f.fingerprint,
                        f.status,
                        finding_state_suffix(f),
                        f.message
                    ));
                }
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_repository_is_ready_except_missing_advisory_db() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("README.md"), "# Demo\n\nThis is a small demo project with enough documentation text to pass the README length check.\n").unwrap();
        std::fs::write(dir.path().join("LICENSE"), "MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files.\n").unwrap();
        std::fs::write(dir.path().join(".gitignore"), "target/\n.env\n").unwrap();
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[package]\nname=\"demo\"\nversion=\"0.1.0\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("Cargo.lock"),
            "[[package]]\nname = \"demo\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/lib.rs"), "pub fn ok() -> u32 { 1 }\n").unwrap();
        std::fs::create_dir_all(dir.path().join("tests")).unwrap();
        std::fs::write(dir.path().join("tests/it.rs"), "#[test] fn t() {}\n").unwrap();
        let report = inspect(dir.path(), "demo", None, 64 * 1024 * 1024, None).unwrap();
        assert_eq!(
            report
                .checks
                .iter()
                .find(|c| c.id == "secrets")
                .unwrap()
                .status,
            "pass"
        );
        assert_eq!(
            report
                .checks
                .iter()
                .find(|c| c.id == "vulnerabilities")
                .unwrap()
                .status,
            "not_checked"
        );
        assert_eq!(report.status, "needs_attention");
        assert!(report.score >= 80);
    }

    #[test]
    fn detects_high_confidence_secret_and_advisory_match() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("README.md"), "# Demo\n\nA sufficiently long README description for the release readiness check to accept.\n").unwrap();
        std::fs::write(dir.path().join(".gitignore"), ".env\ntarget/\n").unwrap();
        std::fs::write(dir.path().join(".env"), "API_KEY=abcdefghijklmnop123456\n").unwrap();
        std::fs::write(
            dir.path().join("Cargo.lock"),
            "[[package]]\nname = \"badcrate\"\nversion = \"1.2.3\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("src.rs"),
            "const TOKEN: &str = \"ghp_\x31234567890abcdefghijklmnopqrstuvwxyz\";\n",
        )
        .unwrap();
        let db = dir.path().join("advisories.json");
        std::fs::write(&db, r#"{"advisories":[{"id":"ADV-1","ecosystem":"cargo","package":"badcrate","versions":["1.2.3"],"summary":"test advisory"}]}"#).unwrap();
        let r = inspect(dir.path(), "demo", None, 64 * 1024 * 1024, Some(&db)).unwrap();
        assert!(r
            .findings
            .iter()
            .any(|f| f.kind == "secret" && f.severity == "high"));
        assert!(r.findings.iter().any(|f| f.kind == "vulnerability"));
        assert_eq!(
            r.checks.iter().find(|c| c.id == "secrets").unwrap().status,
            "fail"
        );
        assert_eq!(
            r.checks
                .iter()
                .find(|c| c.id == "vulnerabilities")
                .unwrap()
                .status,
            "fail"
        );
        assert_eq!(r.status, "blocked");
    }
}

#[cfg(test)]
mod streaming_test {
    use super::*;
    #[test]
    fn checks_after_one_mib_and_reports_incomplete_scans() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("large.txt");
        let mut data = "normal text\n".repeat(90000);
        data.push_str(&format!("ghp_{}\n", "A".repeat(32)));
        std::fs::write(&path, data).unwrap();
        let (files, mut skipped) = collect_files(dir.path());
        let hits = scan_secrets(&files, &secret_rules(), &mut skipped);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].line, Some(90001));
        assert_eq!(skipped, 0);
        std::fs::write(path, "x".repeat(1100000)).unwrap();
        scan_secrets(&files, &secret_rules(), &mut skipped);
        assert!(skipped > 0);
    }

    #[test]
    fn long_single_line_does_not_duplicate_a_secret_across_overlap() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("huge.txt");
        let mut data = "x".repeat(1_100_000);
        data.push_str(" AKIAIOSFODNN7EXAMPLE ");
        data.push_str(&"y".repeat(200_000));
        data.push('\n');
        std::fs::write(&path, data).unwrap();
        let (files, mut skipped) = collect_files(dir.path());
        let hits = scan_secrets(&files, &secret_rules(), &mut skipped);
        assert_eq!(
            hits.iter()
                .filter(|h| h.message.contains("AWS access key"))
                .count(),
            1,
            "one credential on a long line must be reported once: {hits:?}"
        );
        assert!(hits.iter().all(|h| h.line == Some(1)));
        assert!(
            skipped > 0,
            "continued long line is disclosed as partial coverage"
        );
    }

    #[test]
    fn binary_content_with_text_extension_is_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(&[0u8; 32]);
        png.extend_from_slice(b"AKIAIOSFODNN7EXAMPLE");
        std::fs::write(dir.path().join("renamed.txt"), png).unwrap();
        std::fs::write(
            dir.path().join("nul.dat"),
            b"header\0binary AKIAIOSFODNN7EXAMPLE",
        )
        .unwrap();
        std::fs::write(dir.path().join("plain.txt"), "value AKIAIOSFODNN7EXAMPLE\n").unwrap();
        let (files, mut skipped) = collect_files(dir.path());
        let hits = scan_secrets(&files, &secret_rules(), &mut skipped);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].path, "plain.txt");
    }

    #[test]
    fn content_stamp_is_stable_and_changes_with_content() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "one").unwrap();
        std::fs::create_dir_all(dir.path().join("target")).unwrap();
        std::fs::write(dir.path().join("target").join("ignored.bin"), "x").unwrap();
        let first = content_stamp(dir.path());
        assert_eq!(first, content_stamp(dir.path()));
        std::fs::write(dir.path().join("target").join("ignored.bin"), "changed").unwrap();
        assert_eq!(first, content_stamp(dir.path()));
        std::fs::write(dir.path().join("a.txt"), "two").unwrap();
        assert_ne!(first, content_stamp(dir.path()));
    }
}

#[cfg(test)]
mod exceptions_test {
    use super::*;

    fn sample_finding(kind: &str, severity: &str, path: &str, message: &str) -> ReadinessFinding {
        ReadinessFinding::new(kind, severity, path, None, message.to_string())
    }

    fn report_with(findings: Vec<ReadinessFinding>) -> ReadinessReport {
        let checks = vec![
            check("secrets", "Secret Detection", "fail", 20, "", vec![]),
            check("release_files", "Release Hygiene", "warn", 10, "", vec![]),
            check(
                "vulnerabilities",
                "Dependency Vulnerabilities",
                "not_checked",
                10,
                "",
                vec![],
            ),
        ];
        let mut report = ReadinessReport {
            schema_version: "1.0".into(),
            tool_version: "test".into(),
            target: "demo".into(),
            score: 0,
            status: String::new(),
            checks,
            findings,
            health_score: None,
            advisory_database: None,
            coverage_gaps: 0,
            exceptions: None,
        };
        recompute_checks(&mut report);
        report
    }

    #[test]
    fn exception_waives_until_expiry_then_reactivates() {
        let finding = sample_finding(
            "secret",
            "medium",
            "src/a.ts",
            "possible Generic secret detected by pattern",
        );
        let fp = finding.fingerprint.clone();
        assert_eq!(fp, readiness_fingerprint(&finding));
        let mut report = report_with(vec![finding]);
        let before = report.score;
        let ex = ReadinessException {
            fingerprint: fp.clone(),
            kind: "secret".into(),
            path: "src/a.ts".into(),
            reason: "test fixture".into(),
            expires: "2030-01-10".into(),
        };
        apply_exceptions(&mut report, std::slice::from_ref(&ex), "2030-01-10").unwrap();
        assert_eq!(report.findings[0].status, "waived");
        assert!(!report.findings[0].exception.as_ref().unwrap().expired);
        let summary = report.exceptions.as_ref().unwrap();
        assert_eq!((summary.valid, summary.expired, summary.waived), (1, 0, 1));
        assert_eq!(
            report
                .checks
                .iter()
                .find(|c| c.id == "secrets")
                .unwrap()
                .status,
            "pass"
        );
        assert!(report.score > before);

        apply_exceptions(&mut report, &[ex], "2030-01-11").unwrap();
        assert_eq!(report.findings[0].status, "expired");
        assert!(report.findings[0].exception.as_ref().unwrap().expired);
        let summary = report.exceptions.as_ref().unwrap();
        assert_eq!(
            (summary.valid, summary.expired, summary.reactivated),
            (0, 1, 1)
        );
        assert_eq!(
            report
                .checks
                .iter()
                .find(|c| c.id == "secrets")
                .unwrap()
                .status,
            "warn"
        );
        assert_eq!(report.score, before);
    }

    #[test]
    fn baseline_never_includes_high_confidence_secrets_and_validates_dates() {
        let findings = vec![
            sample_finding("secret", "high", "src/a.ts", "possible AWS access key"),
            sample_finding("secret", "medium", "src/b.ts", "possible Generic secret"),
            sample_finding("artifact", "medium", "bundle.zip", "artifact"),
        ];
        let report = report_with(findings);
        let (file, skipped) = build_baseline(&report, "2099-12-31", "migration").unwrap();
        assert_eq!(skipped, 1);
        assert_eq!(file.schema_version, "1.0");
        assert_eq!(file.exceptions.len(), 2);
        assert!(file.exceptions.iter().all(|e| e.reason == "migration"));
        assert!(file.exceptions.iter().all(|e| e.expires == "2099-12-31"));
        assert!(build_baseline(&report, "2000-01-01", "past").is_err());
        assert!(build_baseline(&report, "2099-12-31", "  ").is_err());
        assert!(valid_date("2024-02-29"));
        assert!(!valid_date("2025-02-29"));
        assert!(!valid_date("2025-13-01"));
    }

    #[test]
    fn exception_file_rejects_duplicates_unknown_fields_and_bad_fingerprints() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("exceptions.json");
        let good = r#"{"schema_version":"1.0","exceptions":[{"fingerprint":"RF-0123456789abcdef","reason":"known","expires":"2099-01-01"}]}"#;
        std::fs::write(&path, good).unwrap();
        assert_eq!(load_exceptions(&path).unwrap().len(), 1);
        let duplicate = r#"{"schema_version":"1.0","exceptions":[{"fingerprint":"RF-0123456789abcdef","reason":"a","expires":"2099-01-01"},{"fingerprint":"RF-0123456789abcdef","reason":"b","expires":"2099-01-02"}]}"#;
        std::fs::write(&path, duplicate).unwrap();
        assert!(load_exceptions(&path).unwrap_err().contains("duplicate"));
        let unknown = r#"{"schema_version":"1.0","exceptions":[{"fingerprint":"RF-0123456789abcdef","reason":"a","expires":"2099-01-01","extra":1}]}"#;
        std::fs::write(&path, unknown).unwrap();
        assert!(load_exceptions(&path).is_err());
        let bad = r#"{"schema_version":"1.0","exceptions":[{"fingerprint":"bad","reason":"a","expires":"2099-01-01"}]}"#;
        std::fs::write(&path, bad).unwrap();
        assert!(load_exceptions(&path).is_err());
    }
}
