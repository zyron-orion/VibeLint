//! Deterministic SARIF 2.1.0 output for code reports and release readiness.
//!
//! Results carry relative artifact URIs, stable partial fingerprints and no
//! code snippets or evidence payloads. Readiness output never includes the
//! matched credential value.

use crate::model::{Finding, Level, Mode, Report, RULE_DOCS};
use crate::readiness::{ReadinessFinding, ReadinessReport};
use crate::text::is_bidi_control;
use serde_json::{json, Value};

const SARIF_SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";
const TOOL_URI: &str = "https://github.com/zyron-orion/VibeLint";
const RULES_URI: &str = "https://github.com/zyron-orion/VibeLint/blob/main/docs/rules-coverage.md";

fn clean_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = false;
    for c in s.chars() {
        let c = if c.is_control() || is_bidi_control(c) {
            ' '
        } else {
            c
        };
        if c == ' ' {
            if !last_space {
                out.push(c);
            }
            last_space = true;
        } else {
            out.push(c);
            last_space = false;
        }
    }
    out.trim().to_string()
}

/// Encode a root-relative path as a SARIF artifact URI. Absolute prefixes and
/// backslashes are normalized away so reports never expose machine paths.
pub fn artifact_uri(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let trimmed = normalized.trim_start_matches("./").trim_start_matches('/');
    let mut out = String::with_capacity(trimmed.len());
    for &b in trimmed.as_bytes() {
        let keep = b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'-' | b'.'
                    | b'_'
                    | b'~'
                    | b'/'
                    | b'!'
                    | b'$'
                    | b'&'
                    | b'\''
                    | b'('
                    | b')'
                    | b'*'
                    | b'+'
                    | b','
                    | b';'
                    | b'='
                    | b':'
                    | b'@'
            );
        if keep {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn level_for(level: Level) -> &'static str {
    match level {
        Level::High => "error",
        Level::Medium => "warning",
        Level::Low => "note",
    }
}

fn severity_level(severity: &str) -> &'static str {
    match severity.to_ascii_lowercase().as_str() {
        "high" | "error" => "error",
        "medium" | "warning" => "warning",
        _ => "note",
    }
}

fn physical_location(path: &str, line: Option<u32>, column: Option<u32>) -> Value {
    let mut physical = serde_json::Map::new();
    physical.insert(
        "artifactLocation".into(),
        json!({ "uri": artifact_uri(path) }),
    );
    if let Some(line) = line.filter(|l| *l > 0) {
        let mut region = serde_json::Map::new();
        region.insert("startLine".into(), json!(line));
        if let Some(column) = column.filter(|c| *c > 0) {
            region.insert("startColumn".into(), json!(column));
        }
        physical.insert("region".into(), Value::Object(region));
    }
    json!({ "physicalLocation": Value::Object(physical) })
}

fn location_for(f: &Finding) -> Value {
    physical_location(
        &f.location.path,
        Some(f.location.line),
        Some(f.location.column),
    )
}

/// Stable across runs, thread counts, line movement and diff status changes.
pub fn finding_fingerprint(f: &Finding) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"vibelint-sarif-finding-v1\0");
    h.update(f.rule_id.as_bytes());
    h.update(b"\0");
    h.update(f.location.path.replace('\\', "/").as_bytes());
    h.update(b"\0");
    h.update(f.message.as_bytes());
    for r in &f.related_locations {
        h.update(b"\0");
        h.update(r.path.replace('\\', "/").as_bytes());
    }
    let hex = h.finalize().to_hex();
    hex.as_str()[..32].to_string()
}

fn baseline_state(status: &str) -> Option<&'static str> {
    match status {
        "introduced" => Some("new"),
        "existing" => Some("unchanged"),
        "resolved" => Some("absent"),
        _ => None,
    }
}

fn code_rules() -> Vec<Value> {
    RULE_DOCS
        .iter()
        .map(|d| {
            let level = match d.severity {
                "high" => "error",
                "medium" => "warning",
                _ => "note",
            };
            json!({
                "id": d.id,
                "name": d.title,
                "shortDescription": { "text": d.title },
                "fullDescription": { "text": d.purpose },
                "helpUri": RULES_URI,
                "defaultConfiguration": { "level": level },
                "properties": {
                    "category": d.category,
                    "languages": d.languages,
                    "tags": ["static-analysis", d.category]
                }
            })
        })
        .collect()
}

fn code_result(f: &Finding) -> Value {
    let rule_index = RULE_DOCS.iter().position(|d| d.id == f.rule_id);
    let mut result = serde_json::Map::new();
    result.insert("ruleId".into(), json!(f.rule_id));
    if let Some(index) = rule_index {
        result.insert("ruleIndex".into(), json!(index));
    }
    result.insert("kind".into(), json!("fail"));
    result.insert("level".into(), json!(level_for(f.severity)));
    result.insert("message".into(), json!({ "text": clean_text(&f.message) }));
    result.insert("locations".into(), json!([location_for(f)]));
    if !f.related_locations.is_empty() {
        let related: Vec<Value> = f
            .related_locations
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let mut loc = physical_location(&r.path, Some(r.line), Some(r.column));
                if let Some(obj) = loc.as_object_mut() {
                    obj.insert("id".into(), json!(i + 1));
                }
                loc
            })
            .collect();
        result.insert("relatedLocations".into(), Value::Array(related));
    }
    if let Some(state) = baseline_state(f.status.as_str()) {
        result.insert("baselineState".into(), json!(state));
    }
    result.insert(
        "partialFingerprints".into(),
        json!({ "vibelint/v1": finding_fingerprint(f) }),
    );
    result.insert(
        "properties".into(),
        json!({
            "findingId": f.id,
            "status": f.status.as_str(),
            "severity": f.severity.as_str(),
            "confidence": f.confidence.as_str(),
            "category": f.category.as_str()
        }),
    );
    Value::Object(result)
}

/// Render a scan, diff or compare report as deterministic SARIF 2.1.0.
pub fn render(report: &Report) -> String {
    let mode_token = match report.mode {
        Mode::Scan => "scan",
        Mode::Diff => "diff",
        Mode::Compare => "compare",
    };
    let results: Vec<Value> = report.findings.iter().map(code_result).collect();
    let mut run = serde_json::Map::new();
    run.insert(
        "tool".into(),
        json!({
            "driver": {
                "name": "VibeLint",
                "version": report.tool_version,
                "semanticVersion": report.tool_version,
                "informationUri": TOOL_URI,
                "rules": code_rules()
            }
        }),
    );
    run.insert(
        "automationDetails".into(),
        json!({ "id": format!("vibelint/{mode_token}") }),
    );
    if report.mode != Mode::Scan {
        if let Some(base) = &report.base_revision {
            run.insert(
                "versionControlProvenance".into(),
                json!([{ "repositoryUri": ".", "revisionId": base }]),
            );
        }
    }
    run.insert("results".into(), Value::Array(results));
    let doc = json!({
        "$schema": SARIF_SCHEMA,
        "version": "2.1.0",
        "runs": [Value::Object(run)]
    });
    serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".into()) + "\n"
}

fn readiness_rule(f: &ReadinessFinding) -> (&'static str, &'static str) {
    match f.kind.as_str() {
        "secret" => ("VLB-SECRET", "Credential-like token in source"),
        "env" => ("VLB-ENV", "Environment file present in project"),
        "artifact" => (
            "VLB-ARTIFACT",
            "Release artifact or private key file present",
        ),
        "vulnerability" => ("VLB-VULN", "Pinned dependency matches a local advisory"),
        _ => ("VLB-OTHER", "Release readiness finding"),
    }
}

fn readiness_rules() -> Vec<Value> {
    [
        ("VLB-SECRET", "Credential-like token in source", "error"),
        ("VLB-ENV", "Environment file present in project", "warning"),
        (
            "VLB-ARTIFACT",
            "Release artifact or private key file present",
            "warning",
        ),
        (
            "VLB-VULN",
            "Pinned dependency matches a local advisory",
            "error",
        ),
        ("VLB-OTHER", "Release readiness finding", "warning"),
    ]
    .iter()
    .map(|(id, title, level)| {
        json!({
            "id": id,
            "name": title,
            "shortDescription": { "text": title },
            "defaultConfiguration": { "level": level },
            "properties": { "tags": ["release-readiness"] }
        })
    })
    .collect()
}

fn readiness_result(f: &ReadinessFinding) -> Value {
    let (rule_id, _) = readiness_rule(f);
    let mut result = serde_json::Map::new();
    result.insert("ruleId".into(), json!(rule_id));
    result.insert("kind".into(), json!("fail"));
    result.insert("level".into(), json!(severity_level(&f.severity)));
    result.insert("message".into(), json!({ "text": clean_text(&f.message) }));
    result.insert(
        "locations".into(),
        json!([physical_location(&f.path, f.line, None)]),
    );
    if f.status == "waived" {
        if let Some(e) = &f.exception {
            result.insert(
                "suppressions".into(),
                json!([{
                    "kind": "external",
                    "status": "accepted",
                    "justification": clean_text(&e.reason)
                }]),
            );
        }
    }
    result.insert(
        "partialFingerprints".into(),
        json!({ "vibelint-readiness/v1": f.fingerprint }),
    );
    result.insert(
        "properties".into(),
        json!({
            "kind": f.kind,
            "severity": f.severity,
            "status": f.status,
            "fingerprint": f.fingerprint,
            "expires": f.exception.as_ref().map(|e| e.expires.clone()),
            "exceptionExpired": f.exception.as_ref().map(|e| e.expired)
        }),
    );
    Value::Object(result)
}

/// Render a release readiness report as deterministic SARIF 2.1.0. Messages
/// contain only pattern names and paths, never matched secret values.
pub fn render_readiness(report: &ReadinessReport) -> String {
    let results: Vec<Value> = report.findings.iter().map(readiness_result).collect();
    let mut run = serde_json::Map::new();
    run.insert(
        "tool".into(),
        json!({
            "driver": {
                "name": "VibeLint",
                "version": report.tool_version,
                "semanticVersion": report.tool_version,
                "informationUri": TOOL_URI,
                "rules": readiness_rules()
            }
        }),
    );
    run.insert(
        "automationDetails".into(),
        json!({ "id": "vibelint/readiness" }),
    );
    run.insert("results".into(), Value::Array(results));
    let mut properties = serde_json::Map::new();
    properties.insert("score".into(), json!(report.score));
    properties.insert("status".into(), json!(report.status));
    if let Some(e) = &report.exceptions {
        properties.insert("exceptions".into(), json!(e));
    }
    run.insert("properties".into(), Value::Object(properties));
    let doc = json!({
        "$schema": SARIF_SCHEMA,
        "version": "2.1.0",
        "runs": [Value::Object(run)]
    });
    serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".into()) + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artifact_uris_are_relative_and_encoded() {
        assert_eq!(artifact_uri("src/my file.ts"), "src/my%20file.ts");
        assert_eq!(artifact_uri("./src\\a.rs"), "src/a.rs");
        assert_eq!(artifact_uri("/tmp/abs.rs"), "tmp/abs.rs");
        assert_eq!(artifact_uri("src/\u{fc}.ts"), "src/%C3%BC.ts");
    }
}
