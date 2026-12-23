//! Offline release-readiness checks: documentation, license, ignore hygiene,
//! dependency configuration, secrets, release artifacts, tests and optional
//! local advisory matching. Nothing is uploaded and no network is used.

use crate::config::Settings;
use crate::model::{Category, Report};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;

use std::io::{BufRead, BufReader, Read};
const MAX_FILE_BYTES: u64 = 1024 * 1024;
const MAX_LISTED: usize = 50;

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
        .rsplit('.')
        .next()
        .map(|e| EXTS.contains(&e))
        .unwrap_or(false)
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
        let Ok(file) = std::fs::File::open(&f.path) else {
            *skipped += 1;
            continue;
        };
        let mut reader = BufReader::new(file);
        let mut bytes = Vec::new();
        let mut i = 0usize;
        let mut partial = false;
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
            let line = line.trim_end_matches(['\n', '\r']);
            for rule in rules {
                if let Some(m) = rule.regex.find(line) {
                    if rule.severity == "medium" {
                        let quoted = m.as_str().rsplit('"').next().unwrap_or("");
                        if looks_like_placeholder(m.as_str())
                            || looks_like_placeholder(quoted)
                            || line.contains("[REDACTED")
                        {
                            continue;
                        }
                    }
                    if out.len() >= MAX_LISTED {
                        *skipped += 1;
                        return out;
                    }
                    out.push(ReadinessFinding {
                        kind: "secret".into(),
                        severity: rule.severity.into(),
                        path: f.rel.clone(),
                        line: Some(i as u32 + 1),
                        message: format!(
                            "possible {} detected by pattern; remove it from source and rotate the credential if it was real",
                            rule.name
                        ),
                    });
                    break;
                }
            }
            if complete {
                i += 1;
                bytes.clear();
            } else {
                partial = true;
                let n = bytes.len().saturating_sub(4096);
                bytes.drain(..n);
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
                    out.push(ReadinessFinding {
                        kind: "vulnerability".into(),
                        severity: "high".into(),
                        path: "Cargo.lock".into(),
                        line: None,
                        message: format!("{id}: {pkg} {version} matches an entry in the local advisory database ({summary})"),
                    });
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
                        out.push(ReadinessFinding {
                            kind: "vulnerability".into(),
                            severity: "high".into(),
                            path: f.rel.clone(),
                            line: None,
                            message: format!("{id}: {pkg} {ver} matches an entry in the local advisory database ({summary})"),
                        });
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

    check_secrets(&files, &mut checks, &mut findings, skipped);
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

    let total_weight: u32 = checks.iter().map(|c| c.weight).sum();
    let earned: u32 = checks.iter().map(|c| c.earned).sum();
    let score = if total_weight > 0 {
        ((earned as f64 / total_weight as f64) * 100.0).round() as u32
    } else {
        0
    };
    let failed = checks.iter().any(|c| c.status == "fail");
    let warned = checks
        .iter()
        .any(|c| c.status == "warn" || c.status == "not_checked");
    let status = if failed {
        "blocked"
    } else if warned {
        "needs_attention"
    } else {
        "ready"
    };
    Ok(ReadinessReport {
        schema_version: crate::pipeline::SCHEMA_VERSION.to_string(),
        tool_version: env!("CARGO_PKG_VERSION").to_string(),
        target: target_label.to_string(),
        score,
        status: status.to_string(),
        checks,
        findings,
        health_score,
        advisory_database: advisory_label,
    })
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
) {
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
            findings.push(ReadinessFinding {
                kind: if is_env { "env".into() } else { "artifact".into() },
                severity: if is_env && !env_ignored { "high".into() } else { "medium".into() },
                path: f.rel.clone(),
                line: None,
                message: if is_env {
                    if env_ignored {
                        ".env file present; it is listed in .gitignore but still contains local secrets and is not release material".into()
                    } else {
                        "environment file present and not covered by .gitignore; remove it or ignore it before publishing".into()
                    }
                } else {
                    "file type is usually not intended for source release".into()
                },
            });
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

/// Render release-readiness in text, JSON, Markdown or HTML.
pub fn render(report: &ReadinessReport, format: &str) -> String {
    match format {
        "json" => serde_json::to_string_pretty(report).unwrap_or_else(|_| "{}".into()) + "\n",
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
            if !report.findings.is_empty() {
                out.push_str("\n## Findings\n\n");
                for f in &report.findings {
                    out.push_str(&format!(
                        "- [{}] `{}`{}: {}\n",
                        f.severity,
                        f.path,
                        f.line.map(|l| format!(":{l}")).unwrap_or_default(),
                        f.message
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
                    format!(
                        "<li><strong>{}</strong> <code>{}</code>{}: {}</li>",
                        escape_html(&f.severity),
                        escape_html(&f.path),
                        f.line.map(|l| format!(":{l}")).unwrap_or_default(),
                        escape_html(&f.message)
                    )
                })
                .collect();
            format!(
                "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Release Readiness - VibeLint</title><style>body{{font-family:system-ui,sans-serif;background:#fffbf4;color:#30251e;margin:0;padding:32px;line-height:1.5}}main{{max-width:900px;margin:auto}}h1{{margin:0 0 4px}}.score{{font-size:42px;font-weight:700;color:#c55313}}.badge{{display:inline-block;padding:2px 8px;border-radius:6px;font-size:12px;font-weight:700}}.pass{{background:#e5f4e8;color:#195c2c}}.warn{{background:#fff1d6;color:#7a4500}}.fail{{background:#fde7e2;color:#8f2515}}.skip{{background:#eee6da;color:#54443a}}table{{width:100%;border-collapse:collapse;background:#fffefa;border:1px solid #ecd8c0}}td,th{{padding:10px 12px;border-bottom:1px solid #f0e2d1;text-align:left;vertical-align:top}}code{{background:#f5eadc;padding:1px 5px;border-radius:4px}}@media print{{body{{background:#fff;padding:0}}}}</style></head><body><main><h1>Release Readiness</h1><p class=\"score\">{}/{}</p><p>Status: {}</p><table><thead><tr><th>Status</th><th>Check</th><th>Score</th><th>Detail</th></tr></thead><tbody>{}</tbody></table><h2>Findings</h2><ul>{}</ul></main></body></html>",
                report.score,
                100,
                escape_html(&report.status.replace('_', " ")),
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
            if !report.findings.is_empty() {
                out.push_str("\nFindings:\n");
                for f in &report.findings {
                    out.push_str(&format!(
                        "  [{}] {} {}{}: {}\n",
                        f.severity,
                        f.kind,
                        f.path,
                        f.line.map(|l| format!(":{l}")).unwrap_or_default(),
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
}
