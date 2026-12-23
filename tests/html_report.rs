//! HTML report tests: structure, safety against hostile text, CSP, totals
//! consistency and CLI output path protections.

mod common;

use common::*;
use vibelint::html;
use vibelint::model::{
    Coverage, Diagnostic, Finding, Level, Location, Mode, Report, Side, Status, Summary,
};

fn sample_diff_report() -> Report {
    let mut f1 = Finding {
        id: String::new(),
        rule_id: "DEAD002".into(),
        category: vibelint::model::Category::Dead,
        severity: Level::Low,
        confidence: Level::High,
        status: Status::Introduced,
        message: "private function `spare` has no references".into(),
        location: Location {
            path: "src/app.js".into(),
            side: Side::Current,
            line: 12,
            column: 3,
        },
        related_locations: vec![Location {
            path: "src/app.js".into(),
            side: Side::Current,
            line: 4,
            column: 1,
        }],
        evidence: vec![vibelint::model::EvidenceItem::new("visibility", "private")],
        suggestion: "Remove it or call it.".into(),
    };
    f1.id = f1.compute_id();
    let mut f2 = Finding {
        id: String::new(),
        rule_id: "DEP001".into(),
        category: vibelint::model::Category::Deps,
        severity: Level::Medium,
        confidence: Level::High,
        status: Status::Resolved,
        message: "cycle a -> b -> a".into(),
        location: Location {
            path: "src/a.js".into(),
            side: Side::Base,
            line: 1,
            column: 1,
        },
        related_locations: vec![],
        evidence: vec![],
        suggestion: "Break the cycle.".into(),
    };
    f2.id = f2.compute_id();
    let mut by_sev = std::collections::BTreeMap::new();
    by_sev.insert("low".to_string(), 1);
    by_sev.insert("medium".to_string(), 1);
    Report {
        schema_version: "1.0".into(),
        tool_version: "0.2.0".into(),
        mode: Mode::Diff,
        base_revision: Some("abc123def456".into()),
        coverage: Coverage {
            analyzed: 5,
            excluded: 2,
            failed: 1,
            languages: std::collections::BTreeMap::new(),
            unsupported: vec![],
        },
        summary: Summary {
            total: 2,
            visible: 2,
            introduced: 1,
            existing: 0,
            resolved: 1,
            unknown: 0,
            by_rule: Default::default(),
            by_severity: by_sev,
        },
        findings: vec![f1, f2],
        diagnostics: vec![Diagnostic::error(
            "parse-failed",
            "src/app.js could not be parsed",
        )],
        health: None,
        roast: None,
        projects: Vec::new(),
        generated_summary: None,
        scan_stats: None,
        scope: None,
        comparison: None,
        snippets: Default::default(),
    }
}

#[test]
fn html_document_is_self_contained_with_csp_and_static_fallback() {
    let html = html::render_html(&sample_diff_report());
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("<html lang=\"en\">"));
    assert!(html.contains("http-equiv=\"Content-Security-Policy\""));
    assert!(html.contains("default-src &#39;none&#39;"));
    assert!(html.contains("script-src &#39;unsafe-inline&#39;"));
    assert!(html::CSP.contains("default-src 'none'"));
    assert!(html::CSP.contains("script-src 'unsafe-inline'"));
    assert!(html.contains("<noscript>"));
    assert!(html.contains("Dead002") || html.contains("DEAD002"));
    assert!(html.contains("src/app.js:12:3"));
    // no remote resources
    for bad in [
        "href=\"http",
        "href=\"//",
        "<link",
        "<img",
        "src=\"http",
        "src=\"//",
        "@import",
    ] {
        assert!(!html.contains(bad), "unexpected external reference `{bad}`");
    }
    // Fonts are bundled. Allow only bundled WOFF2 fonts and local SVG fragments.
    assert!(html.contains("font-src data:"));
    for resource in html.split("url(").skip(1) {
        assert!(resource.starts_with("data:font/woff2;base64,") || resource.starts_with('#'));
    }
    // no quality score
    assert!(!html.to_lowercase().contains("quality score:"));
    // base revision truncated in the header chip, full in the payload
    assert!(html.contains("base_revision"));
    assert!(html.contains("abc123def456"));
    // diff mode summary cards
    assert!(html.contains("Introduced"));
    assert!(html.contains("Resolved"));
    // diagnostics surfaced
    assert!(html.contains("Diagnostics"));
}

#[test]
fn html_escapes_hostile_text_and_never_emits_raw_script_close() {
    let mut r = sample_diff_report();
    let hostile = "</script><script>alert(1)</script><!-- <img src=x onerror=alert(1)> & \"quotes\" 'single' \u{0001}\u{0007} \u{2028}\u{2029}";
    r.findings[0].message = hostile.to_string();
    r.findings[0].location.path = "src/<script>alert(2)</script>.js".to_string();
    r.findings[0]
        .evidence
        .push(vibelint::model::EvidenceItem::new(
            "detail",
            "<svg/onload=alert(3)>",
        ));
    r.diagnostics.push(Diagnostic::warning(
        "hostile",
        "close </script> and <b>bold</b> & more",
    ));
    r.base_revision = Some("base\"><script>alert(4)</script>".to_string());
    let html = html::render_html(&r);
    // The embedded JSON block must not contain a literal closing-script sequence
    // from data: the only `</script>` occurrences are the real script closers.
    let (payload, rest) = split_payload(&html);
    assert!(!payload.to_ascii_lowercase().contains("</script"));
    assert!(!payload.contains('<'));
    assert!(!payload.contains('>'));
    assert!(!payload.contains('&'));
    // The static fallback is HTML-escaped. (The first script after the
    // payload is the application script; the fallback `<noscript>` lives
    // before the payload.)
    let (before, _) = html.split_at(html.find("<script id=\"report-data\"").unwrap());
    assert!(!before.contains("<script>alert(1)</script>"));
    assert!(before.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(before.contains("src/&lt;script&gt;alert(2)&lt;/script&gt;.js"));
    let _ = rest;
    assert!(!html.contains("<script>alert(4)</script>"));
    // Payload still parses back to the original hostile strings exactly.
    let parsed: serde_json::Value = serde_json::from_str(&html::script_json(&r).unwrap()).unwrap();
    assert_eq!(parsed["findings"][0]["message"].as_str().unwrap(), hostile);
    assert_eq!(
        parsed["base_revision"].as_str().unwrap(),
        "base\"><script>alert(4)</script>"
    );
    // Only two real script elements are opened and closed.
    assert_eq!(html.matches("<script").count(), 2);
    assert_eq!(html.matches("</script>").count(), 2);
}

fn split_payload(html: &str) -> (&str, &str) {
    let start_tag = "<script id=\"report-data\" type=\"application/json\">";
    let s = html.find(start_tag).expect("payload start") + start_tag.len();
    let e = html[s..].find("</script>").expect("payload end") + s;
    (&html[s..e], &html[e..])
}

#[test]
fn html_payload_matches_cli_json_semantics() {
    // Scan the polyglot fixture through the CLI and through the library model:
    // the embedded JSON findings must carry the same ids/rules/locations.
    let poly = fixtures().join("polyglot");
    let out_json = run(&["scan", poly.to_str().unwrap(), "--format", "json"]);
    assert_ne!(code(&out_json), 2, "{}", stderr(&out_json));
    let r = json(&out_json);
    // Build the report again via the public HTML renderer by running HTML to stdout.
    let out_html = run(&["scan", poly.to_str().unwrap(), "--format", "html"]);
    let html_out = stdout(&out_html);
    assert!(html_out.starts_with("<!DOCTYPE html>"));
    let (payload, _) = split_payload(&html_out);
    let embedded: serde_json::Value = serde_json::from_str(payload).unwrap();
    let j_findings = r["findings"].as_array().unwrap();
    let e_findings = embedded["findings"].as_array().unwrap();
    assert_eq!(j_findings.len(), e_findings.len());
    assert!(j_findings.len() >= 11);
    for (a, b) in j_findings.iter().zip(e_findings.iter()) {
        assert_eq!(a["id"], b["id"]);
        assert_eq!(a["rule_id"], b["rule_id"]);
        assert_eq!(a["status"], b["status"]);
        assert_eq!(a["location"]["path"], b["location"]["path"]);
        assert!(b["language"].is_string());
    }
    assert_eq!(r["summary"], embedded["summary"]);
    assert_eq!(r["coverage"]["analyzed"], embedded["coverage"]["analyzed"]);
    // stdout stays clean: no progress lines mixed into the document
    assert!(!html_out.contains("vibelint: analyzing"));
}

#[test]
fn html_output_path_rules_apply() {
    let d = TempDir::new("html-out");
    d.write("src/app.js", "export function run() { return 1; }\n");
    let existing = d.path.join("existing.html");
    std::fs::write(&existing, "keep").unwrap();
    let o = run(&[
        "scan",
        d.path.to_str().unwrap(),
        "--format",
        "html",
        "-o",
        "existing.html",
    ]);
    assert_eq!(code(&o), 2, "must refuse to overwrite");
    assert_eq!(std::fs::read_to_string(&existing).unwrap(), "keep");
    // Outside the root
    let outside =
        std::env::temp_dir().join(format!("vibelint-outside-{}.html", std::process::id()));
    let _ = std::fs::remove_file(&outside);
    let o = run(&[
        "scan",
        d.path.to_str().unwrap(),
        "--format",
        "html",
        "-o",
        outside.to_str().unwrap(),
    ]);
    assert_eq!(code(&o), 2);
    assert!(!outside.exists());
    // OK case + no auto-open, file contains report
    let o = run_in(
        &d.path,
        &["scan", ".", "--format", "html", "-o", "report.html"],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let body = std::fs::read_to_string(d.path.join("report.html")).unwrap();
    assert!(body.contains("<title>VibeLint — Scan report</title>"));
}

#[test]
fn html_empty_report_is_a_genuine_empty_state() {
    let r = Report {
        schema_version: "1.0".into(),
        tool_version: "0.2.0".into(),
        mode: Mode::Scan,
        base_revision: None,
        coverage: Coverage {
            analyzed: 3,
            ..Default::default()
        },
        summary: Summary::default(),
        findings: vec![],
        diagnostics: vec![],
        health: None,
        roast: None,
        projects: Vec::new(),
        generated_summary: None,
        scan_stats: None,
        scope: None,
        comparison: None,
        snippets: Default::default(),
    };
    let html = html::render_html(&r);
    let (payload, _) = split_payload(&html);
    let embedded: serde_json::Value = serde_json::from_str(payload).unwrap();
    assert_eq!(embedded["findings"].as_array().unwrap().len(), 0);
    assert!(html.contains("No findings to display"));
    assert!(html.contains("Static summary"));
    for bad in ["href=\"http", "<link", "<img", "src=\"http", "url(http"] {
        assert!(!html.contains(bad));
    }
}
