//! End-to-end tests for the v0.5.0 features: readiness scanner hardening,
//! time-boxed exceptions and baselines, deterministic SARIF output for code
//! and readiness reports, and the offline `vibelint init` initializer.

mod common;

use common::*;
use serde_json::Value;
use std::path::Path;

fn readiness(cwd: &Path, args: &[&str]) -> (i32, String, String) {
    let o = run_in(cwd, args, &[]);
    (code(&o), stdout(&o), stderr(&o))
}

fn write_clean_ts_project(dir: &Path) {
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("package.json"),
        "{\"name\":\"ready-demo\",\"main\":\"src/main.ts\"}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/main.ts"),
        "import { compute } from \"./compute\";\nconsole.log(compute(2, 3));\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/compute.ts"),
        "export function compute(a: number, b: number) {\n  const total = a * 3 + b;\n  return total > 10 ? total : total + 1;\n}\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(
        dir.join("tests/compute.test.ts"),
        "import { compute } from \"../src/compute\";\nconsole.log(compute(1, 2));\n",
    )
    .unwrap();
}

fn write_release_docs(dir: &Path) {
    std::fs::write(
        dir.join("README.md"),
        "# Demo\n\nA short project used by the release readiness exception fixture.\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("LICENSE"),
        "MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software.\n",
    )
    .unwrap();
}

fn write_exception_file(path: &Path, entries: &[(&str, &str, &str)]) {
    let items: Vec<String> = entries
        .iter()
        .map(|(fp, reason, expires)| {
            format!(
                "{{\"fingerprint\":\"{fp}\",\"reason\":\"{reason}\",\"expires\":\"{expires}\"}}"
            )
        })
        .collect();
    std::fs::write(
        path,
        format!(
            "{{\"schema_version\":\"1.0\",\"exceptions\":[{}]}}\n",
            items.join(",")
        ),
    )
    .unwrap();
}

fn high_token() -> String {
    "ghp_".to_string() + "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8"
}

#[test]
fn readiness_secret_scan_deduplicates_overlap_and_sniffs_binary_content() {
    let t = TempDir::new("readiness-overlap");
    let token = high_token();
    let chunk = 1024 * 1024usize;
    // Place the token inside the 4096-byte overlap retained between two
    // streaming chunks of one line longer than 1 MiB.
    let token_start = chunk - 61;
    let mut line = String::with_capacity(1_200_000);
    line.push_str(&"a".repeat(token_start));
    line.push(' ');
    line.push_str(&token);
    line.push(' ');
    line.push_str(&"a".repeat(1_200_000 - token_start - 1 - token.len() - 1));
    line.push('\n');
    t.write("notes.txt", &line);

    // Unknown extension, plain text: scanned.
    t.write("notes.dat", &format!("const note = \"{token}\";\n"));
    // Extensionless file whose name happens to equal a binary extension: scanned.
    t.write("png", &format!("const note = \"{token}\";\n"));
    // Known binary extension with plaintext content: skipped by name.
    t.write("picture.png", &format!("const note = \"{token}\";\n"));
    // Unknown extension with NUL bytes before the token: skipped by content.
    let mut opaque = vec![0u8, 1, 2, 3, b'\n'];
    opaque.extend_from_slice(format!("token = {token}\n").as_bytes());
    t.write_bytes("opaque.dat", &opaque);
    // Unknown extension with PNG magic bytes: skipped by content signature.
    let mut magic = b"\x89PNG\r\n\x1a\n".to_vec();
    magic.extend_from_slice(format!("token = {token}\n").as_bytes());
    t.write_bytes("magic.cfg", &magic);

    let (code, out, err) = readiness(&t.path, &["readiness", ".", "--format", "json"]);
    assert_eq!(code, 1, "stderr: {err}");
    let report: Value = serde_json::from_str(&out).expect("readiness json");
    let findings = report["findings"].as_array().unwrap();
    let secrets: Vec<&Value> = findings.iter().filter(|f| f["kind"] == "secret").collect();
    let mut paths: Vec<&str> = secrets
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        vec!["notes.dat", "notes.txt", "png"],
        "only text files with unknown or no extension should be scanned: {}",
        pretty(&report["findings"])
    );
    let long_line = secrets
        .iter()
        .find(|f| f["path"] == "notes.txt")
        .expect("long line finding");
    assert_eq!(long_line["line"], 1);
    assert_eq!(long_line["severity"], "high");
    let fp = long_line["fingerprint"].as_str().unwrap();
    assert!(fp.starts_with("RF-") && fp.len() == 19, "{fp}");
    assert!(
        !out.contains(&token),
        "raw token leaked into readiness JSON"
    );
    // The oversized line is reported honestly as a partial scan.
    assert!(
        report["coverage_gaps"].as_u64().unwrap() >= 1,
        "{}",
        pretty(&report["coverage_gaps"])
    );
}

#[test]
fn readiness_sarif_is_deterministic_relative_and_never_leaks_secrets() {
    let t = TempDir::new("readiness-sarif");
    write_release_docs(&t.path);
    t.write(".gitignore", ".env\ntarget/\n");
    t.write(
        "src/app.ts",
        &format!(
            "export const token = \"{}\";\nconst password = \"hunter2hunter2\";\nconsole.log(token, password);\n",
            high_token()
        ),
    );
    t.write(
        "deploy key.pem",
        "-----BEGIN PRIVATE KEY-----\nMIIB\n-----END PRIVATE KEY-----\n",
    );
    t.write(".env", "SERVICE_TOKEN=verySecretEnvValue123\n");

    let json_out = t.join("raw.json");
    let (c_json, _, e_json) = readiness(
        &t.path,
        &[
            "readiness",
            ".",
            "--format",
            "json",
            "-o",
            json_out.to_str().unwrap(),
        ],
    );
    assert_eq!(c_json, 1, "stderr: {e_json}");
    let json_text = std::fs::read_to_string(&json_out).unwrap();
    let report: Value = serde_json::from_str(&json_text).unwrap();
    let findings = report["findings"].as_array().unwrap();
    let kinds: Vec<&str> = findings
        .iter()
        .map(|f| f["kind"].as_str().unwrap())
        .collect();
    for kind in ["secret", "artifact", "env"] {
        assert!(kinds.contains(&kind), "missing {kind}: {}", pretty(&report));
    }
    assert!(findings.iter().any(|f| f["severity"] == "high"));
    assert!(findings.iter().any(|f| f["severity"] == "medium"));

    let s1 = t.join("one.sarif");
    let s2 = t.join("two.sarif");
    for out in [&s1, &s2] {
        let (c, _, e) = readiness(
            &t.path,
            &[
                "readiness",
                ".",
                "--format",
                "sarif",
                "-o",
                out.to_str().unwrap(),
            ],
        );
        assert_eq!(c, 1, "stderr: {e}");
    }
    let sarif_text = std::fs::read_to_string(&s1).unwrap();
    assert_eq!(
        sarif_text,
        std::fs::read_to_string(&s2).unwrap(),
        "SARIF output must be byte-identical across runs"
    );
    let sarif: Value = serde_json::from_str(&sarif_text).unwrap();
    assert_eq!(sarif["version"], "2.1.0");
    assert!(sarif["$schema"].as_str().unwrap().contains("sarif-2.1.0"));
    let run = &sarif["runs"][0];
    assert_eq!(run["tool"]["driver"]["name"], "VibeLint");
    assert_eq!(run["tool"]["driver"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(run["automationDetails"]["id"], "vibelint/readiness");
    let rule_ids: Vec<&str> = run["tool"]["driver"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    for id in ["VLB-SECRET", "VLB-ENV", "VLB-ARTIFACT", "VLB-VULN"] {
        assert!(rule_ids.contains(&id), "missing rule {id}: {rule_ids:?}");
    }
    let results = run["results"].as_array().unwrap();
    assert_eq!(results.len(), findings.len());
    for (i, res) in results.iter().enumerate() {
        let f = &findings[i];
        let expected_rule = match f["kind"].as_str().unwrap() {
            "secret" => "VLB-SECRET",
            "env" => "VLB-ENV",
            "artifact" => "VLB-ARTIFACT",
            "vulnerability" => "VLB-VULN",
            other => panic!("unexpected kind {other}"),
        };
        assert_eq!(res["ruleId"], expected_rule);
        let expected_level = if f["severity"] == "high" {
            "error"
        } else {
            "warning"
        };
        assert_eq!(res["level"], expected_level, "{}", pretty(res));
        assert_eq!(res["kind"], "fail");
        assert_eq!(res["message"]["text"], f["message"]);
        assert_eq!(res["properties"]["kind"], f["kind"]);
        assert_eq!(res["properties"]["status"], "active");
        let fp = f["fingerprint"].as_str().unwrap();
        assert!(
            fp.len() == 19
                && fp.starts_with("RF-")
                && fp[3..]
                    .chars()
                    .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
            "bad fingerprint {fp}"
        );
        assert_eq!(res["partialFingerprints"]["vibelint-readiness/v1"], fp);
        let uri = res["locations"][0]["physicalLocation"]["artifactLocation"]["uri"]
            .as_str()
            .unwrap();
        assert!(!uri.starts_with('/'), "absolute URI: {uri}");
        assert!(
            !uri.contains('\\') && !uri.contains(':'),
            "non-relative URI: {uri}"
        );
        assert!(!uri.contains(' '), "URI must be percent-encoded: {uri}");
        assert!(!uri.contains(".."), "URI must stay relative: {uri}");
        if let Some(line) = f["line"].as_u64() {
            assert_eq!(
                res["locations"][0]["physicalLocation"]["region"]["startLine"],
                line,
                "SARIF line must match the finding line: {}",
                pretty(res)
            );
        }
    }
    let mut secret_lines: Vec<u64> = results
        .iter()
        .filter(|r| r["ruleId"] == "VLB-SECRET")
        .map(|r| {
            r["locations"][0]["physicalLocation"]["region"]["startLine"]
                .as_u64()
                .unwrap()
        })
        .collect();
    secret_lines.sort_unstable();
    assert_eq!(secret_lines, vec![1, 1, 2]);
    let pem_results: Vec<&Value> = results
        .iter()
        .filter(|r| {
            r["locations"][0]["physicalLocation"]["artifactLocation"]["uri"] == "deploy%20key.pem"
        })
        .collect();
    assert_eq!(pem_results.len(), 2, "{pem_results:?}");
    for expected in ["VLB-SECRET", "VLB-ARTIFACT"] {
        assert!(
            pem_results.iter().any(|r| r["ruleId"] == expected),
            "missing {expected} for deploy key.pem: {pem_results:?}"
        );
    }
    // Fingerprints are unique per finding here.
    let mut fps: Vec<&str> = results
        .iter()
        .map(|r| {
            r["partialFingerprints"]["vibelint-readiness/v1"]
                .as_str()
                .unwrap()
        })
        .collect();
    fps.sort_unstable();
    let before = fps.len();
    fps.dedup();
    assert_eq!(fps.len(), before, "fingerprints must be stable and unique");

    // No SARIF evidence/snippet fields and no raw secret values anywhere.
    for res in results {
        assert!(res.get("relatedLocations").is_none());
        let region = &res["locations"][0]["physicalLocation"]["region"];
        if region.is_object() {
            assert!(
                region.get("snippet").is_none(),
                "snippets are forbidden: {}",
                pretty(res)
            );
        }
        assert!(res["properties"].get("evidence").is_none());
    }
    let token = high_token();
    for text in [&sarif_text, &json_text] {
        for secret in [token.as_str(), "hunter2hunter2", "verySecretEnvValue123"] {
            assert!(
                !text.contains(secret),
                "raw secret leaked into report output"
            );
        }
    }
    // Text, Markdown and HTML outputs share the same no-secret guarantee.
    for format in ["text", "markdown", "html", "compact"] {
        let (c, out, _) = readiness(&t.path, &["readiness", ".", "--format", format]);
        assert_eq!(c, 1, "format {format}");
        for secret in [token.as_str(), "hunter2hunter2", "verySecretEnvValue123"] {
            assert!(
                !out.contains(secret),
                "raw secret leaked into {format} output"
            );
        }
        assert!(
            out.contains("Release Readiness") || out.contains("VibeLint"),
            "{format}"
        );
    }
    // The fixture's absolute path never appears in the SARIF document.
    let root_name = t.path.file_name().unwrap().to_string_lossy().to_string();
    assert!(
        !sarif_text.contains(&root_name),
        "machine path leaked into SARIF"
    );
}

#[test]
fn readiness_baseline_waives_non_secrets_and_never_auto_waives_high_secrets() {
    let t = TempDir::new("readiness-baseline");
    write_release_docs(&t.path);
    t.write(".gitignore", ".env\ntarget/\n");
    t.write(
        "Cargo.toml",
        "[package]\nname=\"baseline-demo\"\nversion=\"0.1.0\"\n",
    );
    t.write(
        "Cargo.lock",
        "[[package]]\nname = \"baseline-demo\"\nversion = \"0.1.0\"\n",
    );
    let token = high_token();
    t.write(
        "src/lib.rs",
        &format!("pub const TOKEN: &str = \"{token}\";\npub fn ok() -> u32 {{ 1 }}\n"),
    );
    t.write("tests/it.rs", "#[test] fn t() {}\n");
    t.write("report.html", "<html><body>generated</body></html>\n");
    t.write(".env", "API_KEY=abcdefghijklmnop123456\n");

    let (c_raw, raw_text, e_raw) = readiness(&t.path, &["readiness", ".", "--format", "json"]);
    assert_eq!(c_raw, 1, "stderr: {e_raw}");
    let raw: Value = serde_json::from_str(&raw_text).unwrap();
    assert_eq!(raw["status"], "blocked");
    assert!(raw.get("exceptions").is_none());
    let raw_findings = raw["findings"].as_array().unwrap();
    let secret = raw_findings
        .iter()
        .find(|f| f["kind"] == "secret" && f["severity"] == "high")
        .expect("high-confidence secret finding");
    let secret_fp = secret["fingerprint"].as_str().unwrap().to_string();
    let secret_paths: Vec<&str> = raw_findings
        .iter()
        .filter(|f| f["kind"] == "secret")
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(secret_paths, vec!["src/lib.rs"]);
    assert_eq!(secret["line"], 1);
    let env = raw_findings.iter().find(|f| f["kind"] == "env").unwrap();
    let artifact = raw_findings
        .iter()
        .find(|f| f["kind"] == "artifact")
        .unwrap();
    assert!(raw_findings.iter().all(|f| f.get("status").is_none()));
    let raw_score = raw["score"].as_u64().unwrap();

    let baseline = t.join("readiness-baseline.json");
    let report_after = t.join("after-baseline.json");
    let (c_base, _, e_base) = readiness(
        &t.path,
        &[
            "readiness",
            ".",
            "--format",
            "json",
            "--write-baseline",
            baseline.to_str().unwrap(),
            "--expires",
            "2099-12-31",
            "--reason",
            "legacy release triage",
            "-o",
            report_after.to_str().unwrap(),
        ],
    );
    assert_eq!(c_base, 1, "secret keeps the project blocked: {e_base}");
    assert!(
        e_base.contains("high-confidence secret finding(s) were not added to the baseline"),
        "stderr: {e_base}"
    );
    assert!(e_base.contains("wrote baseline with 2 exception(s)"));
    let baseline_text = std::fs::read_to_string(&baseline).unwrap();
    assert!(
        !baseline_text.contains(&token),
        "baseline leaked the secret"
    );
    let file: Value = serde_json::from_str(&baseline_text).unwrap();
    assert_eq!(file["schema_version"], "1.0");
    let entries = file["exceptions"].as_array().unwrap();
    assert_eq!(entries.len(), 2, "{}", pretty(&file));
    assert!(entries.iter().all(|e| e["kind"] != "secret"));
    assert!(entries
        .iter()
        .all(|e| e["fingerprint"] != secret_fp.as_str()));
    let fps: Vec<&str> = entries
        .iter()
        .map(|e| e["fingerprint"].as_str().unwrap())
        .collect();
    assert!(fps.contains(&env["fingerprint"].as_str().unwrap()));
    assert!(fps.contains(&artifact["fingerprint"].as_str().unwrap()));
    assert!(entries
        .iter()
        .all(|e| e["reason"] == "legacy release triage"));
    assert!(entries.iter().all(|e| e["expires"] == "2099-12-31"));

    // Apply the baseline: non-secret findings are waived, the secret stays active.
    let waived_path = t.join("waived.json");
    let (c_w, _, e_w) = readiness(
        &t.path,
        &[
            "readiness",
            ".",
            "--format",
            "json",
            "--exceptions",
            baseline.to_str().unwrap(),
            "-o",
            waived_path.to_str().unwrap(),
        ],
    );
    assert_eq!(c_w, 1, "the secret still blocks: {e_w}");
    let waived: Value =
        serde_json::from_str(&std::fs::read_to_string(&waived_path).unwrap()).unwrap();
    assert_eq!(waived["status"], "blocked");
    let w_findings = waived["findings"].as_array().unwrap();
    let w_secret = w_findings.iter().find(|f| f["kind"] == "secret").unwrap();
    assert!(
        w_secret.get("status").is_none(),
        "active secret must stay unwaived"
    );
    assert!(w_secret.get("exception").is_none());
    for kind in ["env", "artifact"] {
        let f = w_findings.iter().find(|f| f["kind"] == kind).unwrap();
        assert_eq!(f["status"], "waived", "{kind}");
        assert_eq!(f["exception"]["reason"], "legacy release triage");
        assert_eq!(f["exception"]["expires"], "2099-12-31");
        assert_eq!(f["exception"]["expired"], false);
    }
    let summary = &waived["exceptions"];
    assert_eq!(summary["total"], 2);
    assert_eq!(summary["valid"], 2);
    assert_eq!(summary["expired"], 0);
    assert_eq!(summary["waived"], 2);
    assert_eq!(summary["reactivated"], 0);
    assert_eq!(summary["unmatched"], 0);
    assert_eq!(summary["evaluated_on"].as_str().unwrap().len(), 10);
    let check = |report: &Value, id: &str| -> Value {
        report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(check(&raw, "secrets")["status"], "fail");
    assert_eq!(check(&waived, "secrets")["status"], "fail");
    assert_eq!(check(&raw, "release_files")["status"], "warn");
    assert_eq!(check(&waived, "release_files")["status"], "pass");
    assert!(
        waived["score"].as_u64().unwrap() > raw_score,
        "waiving non-secret findings must improve the score"
    );
    // Markdown output explains the waiver and the evaluated date.
    let (c_md, md, _) = readiness(
        &t.path,
        &[
            "readiness",
            ".",
            "--format",
            "markdown",
            "--exceptions",
            baseline.to_str().unwrap(),
        ],
    );
    assert_eq!(c_md, 1);
    assert!(
        md.contains("2 waived, 0 reactivated after expiry, 0 expired"),
        "{md}"
    );
    assert!(
        md.contains("[waived until 2099-12-31; reason: legacy release triage]"),
        "{md}"
    );
    assert!(!md.contains(&token));

    // Waived findings become SARIF suppressions; the active secret is not suppressed.
    let sarif_path = t.join("waived.sarif");
    let (c_s, _, e_s) = readiness(
        &t.path,
        &[
            "readiness",
            ".",
            "--format",
            "sarif",
            "--exceptions",
            baseline.to_str().unwrap(),
            "-o",
            sarif_path.to_str().unwrap(),
        ],
    );
    assert_eq!(c_s, 1, "stderr: {e_s}");
    let sarif_text = std::fs::read_to_string(&sarif_path).unwrap();
    assert!(!sarif_text.contains(&token));
    let sarif: Value = serde_json::from_str(&sarif_text).unwrap();
    let results = sarif["runs"][0]["results"].as_array().unwrap();
    let secret_res = results
        .iter()
        .find(|r| r["ruleId"] == "VLB-SECRET")
        .unwrap();
    assert_eq!(secret_res["properties"]["status"], "active");
    assert!(secret_res.get("suppressions").is_none());
    for rule in ["VLB-ENV", "VLB-ARTIFACT"] {
        let res = results.iter().find(|r| r["ruleId"] == rule).unwrap();
        assert_eq!(res["properties"]["status"], "waived");
        assert_eq!(res["properties"]["expires"], "2099-12-31");
        assert_eq!(res["properties"]["exceptionExpired"], false);
        assert_eq!(res["suppressions"][0]["kind"], "external");
        assert_eq!(res["suppressions"][0]["status"], "accepted");
        assert_eq!(
            res["suppressions"][0]["justification"],
            "legacy release triage"
        );
    }
    let run_props = &sarif["runs"][0]["properties"];
    assert_eq!(run_props["score"], waived["score"]);
    assert_eq!(run_props["exceptions"]["waived"], 2);
}

#[test]
fn readiness_exceptions_expire_reactivate_and_reject_invalid_files() {
    let t = TempDir::new("readiness-exceptions");
    write_release_docs(&t.path);
    t.write(".gitignore", "node_modules/\n");
    write_clean_ts_project(&t.path);
    t.write(".env", "API_KEY=abcdefghijklmnop123456\n");
    t.write("report.html", "<html><body>generated</body></html>\n");

    let (c_raw, raw_text, e_raw) = readiness(&t.path, &["readiness", ".", "--format", "json"]);
    assert_eq!(c_raw, 1, "stderr: {e_raw}");
    let raw: Value = serde_json::from_str(&raw_text).unwrap();
    assert_eq!(raw["status"], "blocked");
    let raw_score = raw["score"].as_u64().unwrap();
    let check = |report: &Value, id: &str| -> Value {
        report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(check(&raw, "release_files")["status"], "fail");
    assert_eq!(check(&raw, "secrets")["status"], "pass");
    let findings = raw["findings"].as_array().unwrap();
    let kinds: Vec<&str> = findings
        .iter()
        .map(|f| f["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, vec!["env", "artifact"]);
    let env_fp = findings[0]["fingerprint"].as_str().unwrap().to_string();
    let art_fp = findings[1]["fingerprint"].as_str().unwrap().to_string();
    assert_eq!(findings[0]["path"], ".env");
    assert_eq!(findings[0]["severity"], "high");
    assert_eq!(findings[1]["path"], "report.html");

    // Fingerprints must be stable across runs.
    let (_, raw_again, _) = readiness(&t.path, &["readiness", ".", "--format", "json"]);
    let raw_again: Value = serde_json::from_str(&raw_again).unwrap();
    assert_eq!(raw_again["findings"], raw["findings"]);

    // CLI baseline: blocked until waived, because the report itself still has active findings.
    let baseline = t.join("baseline.json");
    let baseline_report = t.join("with-baseline.json");
    let (c_b, _, e_b) = readiness(
        &t.path,
        &[
            "readiness",
            ".",
            "--format",
            "json",
            "--write-baseline",
            baseline.to_str().unwrap(),
            "--expires",
            "2099-12-31",
            "--reason",
            "scheduled cleanup",
            "-o",
            baseline_report.to_str().unwrap(),
        ],
    );
    assert_eq!(c_b, 1, "stderr: {e_b}");
    assert!(e_b.contains("wrote baseline with 2 exception(s)"), "{e_b}");
    assert!(
        !e_b.contains("high-confidence secret"),
        "no secret should be skipped: {e_b}"
    );
    let file: Value = serde_json::from_str(&std::fs::read_to_string(&baseline).unwrap()).unwrap();
    assert_eq!(file["exceptions"].as_array().unwrap().len(), 2);

    let waived_path = t.join("waived.json");
    let (c_w, _, e_w) = readiness(
        &t.path,
        &[
            "readiness",
            ".",
            "--format",
            "json",
            "--exceptions",
            baseline.to_str().unwrap(),
            "-o",
            waived_path.to_str().unwrap(),
        ],
    );
    assert_eq!(
        c_w, 0,
        "waived blockers should stop failing the gate: {e_w}"
    );
    let waived: Value =
        serde_json::from_str(&std::fs::read_to_string(&waived_path).unwrap()).unwrap();
    assert_ne!(waived["status"], "blocked");
    assert_eq!(check(&waived, "release_files")["status"], "pass");
    let waived_score = waived["score"].as_u64().unwrap();
    assert!(waived_score > raw_score, "{waived_score} vs {raw_score}");
    assert_eq!(waived["exceptions"]["waived"], 2);
    assert_eq!(waived["exceptions"]["valid"], 2);
    assert_eq!(waived["exceptions"]["expired"], 0);
    assert!(waived["exceptions"]["evaluated_on"].as_str().unwrap().len() == 10);
    assert!(waived["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["status"] == "waived" && f["exception"]["expired"] == false));

    // Expired exceptions: the finding is reported as reactivated and the score returns to raw.
    let expired_file = t.join("expired.json");
    write_exception_file(
        &expired_file,
        &[
            (&env_fp, "expired cleanup", "2020-01-01"),
            (&art_fp, "expired cleanup", "2020-01-01"),
        ],
    );
    let expired_path = t.join("expired-report.json");
    let (c_e, _, e_e) = readiness(
        &t.path,
        &[
            "readiness",
            ".",
            "--format",
            "json",
            "--exceptions",
            expired_file.to_str().unwrap(),
            "-o",
            expired_path.to_str().unwrap(),
        ],
    );
    assert_eq!(c_e, 1, "stderr: {e_e}");
    let expired: Value =
        serde_json::from_str(&std::fs::read_to_string(&expired_path).unwrap()).unwrap();
    assert_eq!(expired["status"], "blocked");
    assert_eq!(expired["score"], raw_score);
    assert_eq!(check(&expired, "release_files")["status"], "fail");
    assert_eq!(expired["exceptions"]["expired"], 2);
    assert_eq!(expired["exceptions"]["valid"], 0);
    assert_eq!(expired["exceptions"]["waived"], 0);
    assert_eq!(expired["exceptions"]["reactivated"], 2);
    for f in expired["findings"].as_array().unwrap() {
        assert_eq!(f["status"], "expired");
        assert_eq!(f["exception"]["expired"], true);
        assert_eq!(f["exception"]["expires"], "2020-01-01");
        assert_eq!(f["exception"]["reason"], "expired cleanup");
    }
    let (c_txt, txt, _) = readiness(
        &t.path,
        &[
            "readiness",
            ".",
            "--format",
            "text",
            "--exceptions",
            expired_file.to_str().unwrap(),
        ],
    );
    assert_eq!(c_txt, 1);
    assert!(
        txt.contains("expired exception from 2020-01-01; reactivated"),
        "{txt}"
    );
    assert!(
        txt.contains("0 waived, 2 reactivated after expiry, 2 expired"),
        "{txt}"
    );

    // Mixed: one valid waiver, one expired and one unmatched valid entry.
    let mixed_file = t.join("mixed.json");
    write_exception_file(
        &mixed_file,
        &[
            (&env_fp, "valid cleanup", "2099-12-31"),
            (&art_fp, "expired cleanup", "2020-01-01"),
            ("RF-0000000000000000", "fixed elsewhere", "2099-12-31"),
        ],
    );
    let mixed_path = t.join("mixed-report.json");
    let (c_m, _, e_m) = readiness(
        &t.path,
        &[
            "readiness",
            ".",
            "--format",
            "json",
            "--exceptions",
            mixed_file.to_str().unwrap(),
            "-o",
            mixed_path.to_str().unwrap(),
        ],
    );
    assert_eq!(c_m, 0, "only a warning remains: {e_m}");
    let mixed: Value =
        serde_json::from_str(&std::fs::read_to_string(&mixed_path).unwrap()).unwrap();
    assert_eq!(mixed["exceptions"]["total"], 3);
    assert_eq!(mixed["exceptions"]["valid"], 2);
    assert_eq!(mixed["exceptions"]["expired"], 1);
    assert_eq!(mixed["exceptions"]["waived"], 1);
    assert_eq!(mixed["exceptions"]["reactivated"], 1);
    assert_eq!(mixed["exceptions"]["unmatched"], 1);
    assert_eq!(check(&mixed, "release_files")["status"], "warn");
    let mixed_score = mixed["score"].as_u64().unwrap();
    assert!(
        raw_score < mixed_score && mixed_score < waived_score,
        "raw={raw_score} mixed={mixed_score} waived={waived_score}"
    );

    // Invalid exception files fail before any scan output is produced.
    let invalid_cases: Vec<(&str, String, &str)> = vec![
        ("bad-json.json", "{not json".into(), "invalid exception file"),
        (
            "schema.json",
            "{\"schema_version\":\"2.0\",\"exceptions\":[]}".into(),
            "unsupported exception schema_version",
        ),
        (
            "upper.json",
            "{\"schema_version\":\"1.0\",\"exceptions\":[{\"fingerprint\":\"RF-0123456789ABCDEF\",\"reason\":\"x\",\"expires\":\"2099-01-01\"}]}".into(),
            "lowercase hex",
        ),
        (
            "dup.json",
            format!(
                "{{\"schema_version\":\"1.0\",\"exceptions\":[{{\"fingerprint\":\"{env_fp}\",\"reason\":\"a\",\"expires\":\"2099-01-01\"}},{{\"fingerprint\":\"{env_fp}\",\"reason\":\"b\",\"expires\":\"2099-02-02\"}}]}}"
            ),
            "duplicate exception fingerprint",
        ),
        (
            "date.json",
            format!(
                "{{\"schema_version\":\"1.0\",\"exceptions\":[{{\"fingerprint\":\"{env_fp}\",\"reason\":\"x\",\"expires\":\"2099-02-30\"}}]}}"
            ),
            "invalid expiry",
        ),
        (
            "empty-reason.json",
            format!(
                "{{\"schema_version\":\"1.0\",\"exceptions\":[{{\"fingerprint\":\"{env_fp}\",\"reason\":\"   \",\"expires\":\"2099-01-01\"}}]}}"
            ),
            "non-empty reason",
        ),
        (
            "unknown-field.json",
            format!(
                "{{\"schema_version\":\"1.0\",\"exceptions\":[{{\"fingerprint\":\"{env_fp}\",\"reason\":\"x\",\"expires\":\"2099-01-01\",\"owner\":\"me\"}}]}}"
            ),
            "invalid exception file",
        ),
        (
            "bad-fp.json",
            "{\"schema_version\":\"1.0\",\"exceptions\":[{\"fingerprint\":\"RF-123\",\"reason\":\"x\",\"expires\":\"2099-01-01\"}]}".into(),
            "RF- followed by 16 lowercase hex",
        ),
    ];
    for (i, (name, body, needle)) in invalid_cases.iter().enumerate() {
        let bad = t.join(name);
        std::fs::write(&bad, body).unwrap();
        let out = t.path.join(format!("invalid-out-{i}.json"));
        let (c, _, e) = readiness(
            &t.path,
            &[
                "readiness",
                ".",
                "--format",
                "json",
                "--exceptions",
                bad.to_str().unwrap(),
                "-o",
                out.to_str().unwrap(),
            ],
        );
        assert_eq!(c, 2, "{name} should be rejected: {e}");
        assert!(e.contains("exceptions could not be loaded"), "{name}: {e}");
        assert!(e.contains(needle), "{name}: expected `{needle}` in: {e}");
        assert!(!out.exists(), "{name}: report must not be written");
    }
    let missing = t.join("no-such-exceptions.json");
    let (c, _, e) = readiness(
        &t.path,
        &["readiness", ".", "--exceptions", missing.to_str().unwrap()],
    );
    assert_eq!(c, 2);
    assert!(e.contains("exceptions could not be loaded"), "{e}");

    // Baseline argument validation also happens before scanning or writing anything.
    let never_report = t.join("never-written.json");
    let never_baseline = t.join("never-written-baseline.json");
    let out_str = never_report.to_str().unwrap();
    let base_str = never_baseline.to_str().unwrap();
    let arg_cases: Vec<(Vec<&str>, &str)> = vec![
        (
            vec!["readiness", ".", "--write-baseline", base_str],
            "--write-baseline needs --expires",
        ),
        (
            vec![
                "readiness",
                ".",
                "--write-baseline",
                base_str,
                "--expires",
                "2020-01-01",
                "--reason",
                "old",
                "-o",
                out_str,
            ],
            "must be after today",
        ),
        (
            vec![
                "readiness",
                ".",
                "--write-baseline",
                base_str,
                "--expires",
                "2099-13-40",
                "--reason",
                "bad date",
                "-o",
                out_str,
            ],
            "invalid --expires",
        ),
        (
            vec![
                "readiness",
                ".",
                "--write-baseline",
                base_str,
                "--expires",
                "2099-12-31",
                "--reason",
                "   ",
                "-o",
                out_str,
            ],
            "--reason must not be empty",
        ),
        (
            vec![
                "readiness",
                ".",
                "--write-baseline",
                base_str,
                "--expires",
                "2099-12-31",
                "--reason",
                "same path",
                "-o",
                base_str,
            ],
            "must use different files",
        ),
    ];
    for (args, needle) in arg_cases {
        let (c, _, e) = readiness(&t.path, &args);
        assert_eq!(c, 2, "{args:?}: {e}");
        assert!(e.contains(needle), "{args:?}: expected `{needle}` in: {e}");
        assert!(
            !never_report.exists(),
            "{args:?}: report must not be written"
        );
        assert!(
            !never_baseline.exists(),
            "{args:?}: baseline must not be written"
        );
    }
}

fn complex_ts(a: &str, b: &str) -> String {
    let mut s = format!("export function {a}(x: number, y: number) {{\n  let total = x * 3 + y;\n");
    for i in 1..=11 {
        s.push_str(&format!("  if (total > {i}) {{ total += {i}; }}\n"));
    }
    s.push_str("  return total;\n}\n");
    s.push_str(&format!(
        "export function {b}(x: number, y: number) {{\n  let total = x * 3 + y;\n"
    ));
    for i in 1..=11 {
        s.push_str(&format!("  if (total > {i}) {{ total += {i}; }}\n"));
    }
    s.push_str("  return total;\n}\n");
    s
}

fn write_sarif_fixture_files(dir: &Path, current: bool) {
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("package.json"),
        "{\"name\":\"sarif-demo\",\"main\":\"src/main.ts\",\"dependencies\":{}}\n",
    )
    .unwrap();
    std::fs::write(dir.join("vibelint.toml"), "entries = [\"src/main.ts\"]\n").unwrap();
    let main_ts = if current {
        "import { workA } from \"./complex\";\nimport { dupOne } from \"./dupA\";\nimport { usedHelper } from \"./helpers\";\nconsole.log(workA(2, 3), dupOne(4), usedHelper(7));\n"
    } else {
        "import { workA, workB } from \"./complex\";\nimport { dupOne } from \"./dupA\";\nimport { dupTwo } from \"./dupB\";\nimport { usedHelper } from \"./helpers\";\nconsole.log(workA(2, 3), workB(2, 3), dupOne(4), dupTwo(5), usedHelper(7));\n"
    };
    std::fs::write(dir.join("src/main.ts"), main_ts).unwrap();
    std::fs::write(dir.join("src/complex.ts"), complex_ts("workA", "workB")).unwrap();
    std::fs::write(
        dir.join("src/dupA.ts"),
        "export function dupOne(a: number, b: number) {\n  const x = a * 3 + b;\n  const y = x * 2 - a;\n  return x > 10 ? y : x + y;\n}\n",
    )
    .unwrap();
    if !current {
        std::fs::write(
            dir.join("src/dupB.ts"),
            "export function dupTwo(a: number, b: number) {\n  const x = a * 3 + b;\n  const y = x * 2 - a;\n  return x > 10 ? y : x + y;\n}\n",
        )
        .unwrap();
    }
    std::fs::write(
        dir.join("src/helpers.ts"),
        "export function usedHelper(a: number) {\n  return a + 1;\n}\n\nfunction unusedHelper(b: number) {\n  return b * 3;\n}\n",
    )
    .unwrap();
    if current {
        std::fs::write(
            dir.join("src/fresh.ts"),
            "export function freshUnused(a: number) {\n  return a + 42;\n}\n",
        )
        .unwrap();
    } else {
        std::fs::write(
            dir.join("src/orphan.ts"),
            "export function orphan(a: number) {\n  return a * 2 + 1;\n}\n",
        )
        .unwrap();
    }
}

fn level_for(severity: &str) -> &'static str {
    match severity {
        "high" => "error",
        "medium" => "warning",
        _ => "note",
    }
}

#[test]
fn sarif_code_reports_are_deterministic_relative_and_mark_diff_states() {
    let t = TempDir::new("sarif-code");
    write_sarif_fixture_files(&t.path, false);
    let base_snapshot = TempDir::new("sarif-snap-base");
    copy_dir(&t.path, &base_snapshot.path);

    let json_scan = run_in(
        &t.path,
        &["scan", ".", "--format", "json", "--no-cache"],
        &[],
    );
    assert_eq!(code(&json_scan), 0, "{}", stderr(&json_scan));
    let scan_report: Value = serde_json::from_str(&stdout(&json_scan)).unwrap();
    let scan_findings = scan_report["findings"].as_array().unwrap();
    let rule_set: Vec<&str> = scan_findings
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    for needed in ["CPLX001", "DUP001", "DEAD001", "DEAD002"] {
        assert!(
            rule_set.contains(&needed),
            "fixture must emit {needed}: {rule_set:?}"
        );
    }

    let s1 = t.join("scan1.sarif");
    let s2 = t.join("scan2.sarif");
    for (out, threads) in [(&s1, "1"), (&s2, "4")] {
        let o = run_in(
            &t.path,
            &[
                "scan",
                ".",
                "--format",
                "sarif",
                "--no-cache",
                "--threads",
                threads,
                "-o",
                out.to_str().unwrap(),
            ],
            &[],
        );
        assert_eq!(code(&o), 0, "threads={threads}: {}", stderr(&o));
    }
    let sarif_text = std::fs::read_to_string(&s1).unwrap();
    assert_eq!(
        sarif_text,
        std::fs::read_to_string(&s2).unwrap(),
        "SARIF output must not depend on worker thread count"
    );
    let sarif: Value = serde_json::from_str(&sarif_text).unwrap();
    assert_eq!(sarif["version"], "2.1.0");
    let run = &sarif["runs"][0];
    assert_eq!(run["tool"]["driver"]["name"], "VibeLint");
    assert_eq!(run["tool"]["driver"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(run["automationDetails"]["id"], "vibelint/scan");
    let rule_ids: Vec<&str> = run["tool"]["driver"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    for id in [
        "DEAD001", "DEAD002", "DUP001", "CPLX001", "DEP001", "DEP002",
    ] {
        assert!(rule_ids.contains(&id), "missing rule {id}");
    }
    let results = run["results"].as_array().unwrap();
    assert_eq!(results.len(), scan_findings.len());
    let mut scan_fingerprints: std::collections::BTreeMap<(String, String, String), String> =
        std::collections::BTreeMap::new();
    for (res, f) in results.iter().zip(scan_findings) {
        assert_eq!(res["ruleId"], f["rule_id"]);
        let rid = f["rule_id"].as_str().unwrap();
        assert_eq!(
            res["ruleIndex"].as_u64().unwrap() as usize,
            rule_ids.iter().position(|r| *r == rid).unwrap(),
            "ruleIndex must match the rules array"
        );
        assert_eq!(res["kind"], "fail");
        assert_eq!(res["level"], level_for(f["severity"].as_str().unwrap()));
        assert_eq!(res["message"]["text"], f["message"]);
        assert!(
            res.get("baselineState").is_none(),
            "scan results have no diff state"
        );
        assert_eq!(res["properties"]["findingId"], f["id"]);
        assert_eq!(res["properties"]["status"], f["status"]);
        assert_eq!(res["properties"]["severity"], f["severity"]);
        let fp = res["partialFingerprints"]["vibelint/v1"].as_str().unwrap();
        assert!(
            fp.len() == 32
                && fp
                    .chars()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        let uri = res["locations"][0]["physicalLocation"]["artifactLocation"]["uri"]
            .as_str()
            .unwrap();
        assert_eq!(uri, f["location"]["path"].as_str().unwrap());
        assert!(!uri.starts_with('/') && !uri.contains('\\') && !uri.contains(':'));
        let line = f["location"]["line"].as_u64().unwrap();
        assert_eq!(
            res["locations"][0]["physicalLocation"]["region"]["startLine"],
            line
        );
        assert!(
            scan_fingerprints
                .insert(
                    (
                        rid.to_string(),
                        uri.to_string(),
                        f["message"].as_str().unwrap().to_string()
                    ),
                    fp.to_string()
                )
                .is_none(),
            "scan fixture findings must be unique per (rule, path, message)"
        );
    }
    // Related locations (duplicates) are reported without snippets or evidence.
    let dup = results.iter().find(|r| r["ruleId"] == "DUP001").unwrap();
    let related = dup["relatedLocations"].as_array().unwrap();
    assert!(!related.is_empty());
    assert!(related
        .iter()
        .all(|r| r["physicalLocation"]["artifactLocation"]["uri"].is_string()));
    for res in results {
        let region = &res["locations"][0]["physicalLocation"]["region"];
        if region.is_object() {
            assert!(region.get("snippet").is_none());
        }
        assert!(res["properties"].get("evidence").is_none());
        assert!(!res["message"]["text"].as_str().unwrap().is_empty());
    }
    assert!(
        !sarif_text.contains("snippet"),
        "SARIF must not embed code snippets"
    );
    let root_name = t.path.file_name().unwrap().to_string_lossy().to_string();
    assert!(
        !sarif_text.contains(&root_name),
        "machine path leaked into SARIF"
    );
    // A scan SARIF report is identical when rendered through the compare path
    // against the same tree, apart from mode metadata.
    let self_cmp = t.join("self-compare.sarif");
    let o = run_in(
        &t.path,
        &[
            "compare",
            ".",
            ".",
            "--format",
            "sarif",
            "--no-cache",
            "-o",
            self_cmp.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let cmp: Value = serde_json::from_str(&std::fs::read_to_string(&self_cmp).unwrap()).unwrap();
    assert_eq!(
        cmp["runs"][0]["automationDetails"]["id"],
        "vibelint/compare"
    );
    let cmp_results = cmp["runs"][0]["results"].as_array().unwrap();
    for res in cmp_results {
        assert_eq!(
            res["baselineState"], "unchanged",
            "the same tree compared with itself has only pre-existing findings"
        );
        let key = (
            res["ruleId"].as_str().unwrap().to_string(),
            res["locations"][0]["physicalLocation"]["artifactLocation"]["uri"]
                .as_str()
                .unwrap()
                .to_string(),
            res["message"]["text"].as_str().unwrap().to_string(),
        );
        assert_eq!(
            res["partialFingerprints"]["vibelint/v1"].as_str().unwrap(),
            scan_fingerprints[&key].as_str(),
            "fingerprints must be stable between scan and compare"
        );
    }

    // Diff mode: introduced, existing and resolved findings map to SARIF baseline states.
    if !git_available() {
        eprintln!("git not available; skipping the diff SARIF part");
        return;
    }
    write_sarif_fixture_files(&t.path, false);
    git_init(&t.path);
    git_commit_all(&t.path, "base");
    std::fs::remove_file(t.path.join("src/dupB.ts")).unwrap();
    write_sarif_fixture_files(&t.path, true);

    let current_sarif_path = t.join("current.sarif");
    let current_scan = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "sarif",
            "--no-cache",
            "-o",
            current_sarif_path.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code(&current_scan), 0, "{}", stderr(&current_scan));
    let current_sarif: Value =
        serde_json::from_str(&std::fs::read_to_string(&current_sarif_path).unwrap()).unwrap();
    let mut current_fingerprints: std::collections::BTreeMap<(String, String, String), String> =
        std::collections::BTreeMap::new();
    for res in current_sarif["runs"][0]["results"].as_array().unwrap() {
        current_fingerprints.insert(
            (
                res["ruleId"].as_str().unwrap().to_string(),
                res["locations"][0]["physicalLocation"]["artifactLocation"]["uri"]
                    .as_str()
                    .unwrap()
                    .to_string(),
                res["message"]["text"].as_str().unwrap().to_string(),
            ),
            res["partialFingerprints"]["vibelint/v1"]
                .as_str()
                .unwrap()
                .to_string(),
        );
    }
    let json_diff = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert_eq!(code(&json_diff), 0, "{}", stderr(&json_diff));
    let diff_report: Value = serde_json::from_str(&stdout(&json_diff)).unwrap();
    let diff_findings = diff_report["findings"].as_array().unwrap();
    let summary = &diff_report["summary"];
    assert!(
        summary["introduced"].as_u64().unwrap() >= 1,
        "{}",
        pretty(summary)
    );
    assert!(
        summary["resolved"].as_u64().unwrap() >= 1,
        "{}",
        pretty(summary)
    );
    assert!(
        summary["existing"].as_u64().unwrap() >= 1,
        "{}",
        pretty(summary)
    );

    let d1 = t.join("diff1.sarif");
    let d2 = t.join("diff2.sarif");
    for (out, extra) in [(&d1, vec![]), (&d2, vec!["--threads", "1"])] {
        let mut args = vec![
            "diff",
            ".",
            "--base",
            "HEAD",
            "--format",
            "sarif",
            "-o",
            out.to_str().unwrap(),
        ];
        args.extend(extra);
        let o = run_in(&t.path, &args, &[]);
        assert_eq!(code(&o), 0, "{}", stderr(&o));
    }
    let diff_sarif_text = std::fs::read_to_string(&d1).unwrap();
    assert_eq!(diff_sarif_text, std::fs::read_to_string(&d2).unwrap());
    let diff_sarif: Value = serde_json::from_str(&diff_sarif_text).unwrap();
    let drun = &diff_sarif["runs"][0];
    assert_eq!(drun["automationDetails"]["id"], "vibelint/diff");
    assert_eq!(drun["versionControlProvenance"][0]["revisionId"], "HEAD");
    let dresults = drun["results"].as_array().unwrap();
    assert_eq!(dresults.len(), diff_findings.len());
    let mut states = std::collections::BTreeSet::new();
    for (res, f) in dresults.iter().zip(diff_findings) {
        assert_eq!(res["ruleId"], f["rule_id"]);
        assert_eq!(res["properties"]["findingId"], f["id"]);
        let status = f["status"].as_str().unwrap();
        let expected = match status {
            "introduced" => Some("new"),
            "existing" => Some("unchanged"),
            "resolved" => Some("absent"),
            _ => None,
        };
        assert_eq!(
            res.get("baselineState").and_then(|v| v.as_str()),
            expected,
            "status {status}: {}",
            pretty(res)
        );
        if let Some(state) = expected {
            states.insert(state);
        }
        let fp = res["partialFingerprints"]["vibelint/v1"].as_str().unwrap();
        assert_eq!(fp.len(), 32);
        if status != "resolved" {
            let key = (
                res["ruleId"].as_str().unwrap().to_string(),
                res["locations"][0]["physicalLocation"]["artifactLocation"]["uri"]
                    .as_str()
                    .unwrap()
                    .to_string(),
                res["message"]["text"].as_str().unwrap().to_string(),
            );
            assert_eq!(
                current_fingerprints.get(&key).map(String::as_str),
                Some(fp),
                "fingerprint changed between scan and diff for {key:?}"
            );
        }
    }
    for state in ["new", "unchanged", "absent"] {
        assert!(
            states.contains(state),
            "missing baselineState {state}: {states:?}"
        );
    }

    // Compare two folders without Git: same baseline states and stable fingerprints.
    let cur_snapshot = TempDir::new("sarif-snap-cur");
    copy_dir(&t.path, &cur_snapshot.path);
    let compare_sarif = t.join("compare.sarif");
    let o = run_in(
        &t.path,
        &[
            "compare",
            base_snapshot.path.to_str().unwrap(),
            cur_snapshot.path.to_str().unwrap(),
            "--format",
            "sarif",
            "--no-cache",
            "-o",
            compare_sarif.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let compare_sarif: Value =
        serde_json::from_str(&std::fs::read_to_string(&compare_sarif).unwrap()).unwrap();
    assert_eq!(
        compare_sarif["runs"][0]["automationDetails"]["id"],
        "vibelint/compare"
    );
    let cresults = compare_sarif["runs"][0]["results"].as_array().unwrap();
    let cstates: std::collections::BTreeSet<&str> = cresults
        .iter()
        .filter_map(|r| r["baselineState"].as_str())
        .collect();
    for state in ["new", "unchanged", "absent"] {
        assert!(
            cstates.contains(state),
            "compare SARIF missing {state}: {cstates:?}"
        );
    }
}

#[test]
fn init_generates_config_workflow_and_hooks_and_is_idempotent_without_force() {
    let t = TempDir::new("init-basic");
    t.write(
        "src/app.ts",
        "export function run(x: number) { return x + 1; }\nconsole.log(run(1));\n",
    );

    let o = run_in(
        &t.path,
        &[
            "init",
            ".",
            "--dry-run",
            "--github-workflow",
            "--hook",
            "pre-commit",
            "--hook",
            "pre-push",
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let out = stdout(&o);
    assert!(out.contains("create vibelint.toml"), "{out}");
    assert!(
        out.contains("create .github/workflows/vibelint.yml"),
        "{out}"
    );
    assert!(out.contains("create .githooks/pre-commit"), "{out}");
    assert!(out.contains("create .githooks/pre-push"), "{out}");
    assert!(
        out.contains("Dry run: no files were written and no hooks were installed."),
        "{out}"
    );
    for rel in [
        "vibelint.toml",
        ".github/workflows/vibelint.yml",
        ".githooks/pre-commit",
        ".githooks/pre-push",
    ] {
        assert!(!t.exists(rel), "dry run must not create {rel}");
    }

    // Duplicate --hook flags collapse to one generated hook.
    let o = run_in(
        &t.path,
        &[
            "init",
            ".",
            "--github-workflow",
            "--hook",
            "pre-push",
            "--hook",
            "pre-commit",
            "--hook",
            "pre-commit",
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let out = stdout(&o);
    assert!(out.contains("wrote vibelint.toml"), "{out}");
    assert!(
        out.contains("wrote .github/workflows/vibelint.yml"),
        "{out}"
    );
    assert!(out.contains("wrote .githooks/pre-commit"), "{out}");
    assert!(out.contains("wrote .githooks/pre-push"), "{out}");
    assert!(
        out.contains("4 file(s) written, 0 existing file(s) kept, 0 hook(s) installed."),
        "{out}"
    );
    assert!(
        out.contains("Hint: enable generated hooks with `git config core.hooksPath .githooks`, or re-run with --install-hooks --yes."),
        "{out}"
    );

    let config = t.read("vibelint.toml");
    assert!(config.contains("Generated by `vibelint init`"));
    assert!(config.contains("scan_mode = \"smart\""));
    assert!(config.contains("generated_mode = \"exclude\""));
    let workflow = t.read(".github/workflows/vibelint.yml");
    let version = env!("CARGO_PKG_VERSION");
    assert!(
        workflow.contains(&format!("uses: zyron-orion/VibeLint@v{version}")),
        "{workflow}"
    );
    assert!(
        workflow
            .contains("uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4.4.0"),
        "{workflow}"
    );
    assert!(workflow.contains("fetch-depth: 0"));
    assert!(workflow.contains("permissions:\n  contents: read"));
    assert!(workflow.contains("pull_request:"));
    let pre_commit = t.read(".githooks/pre-commit");
    let pre_push = t.read(".githooks/pre-push");
    assert!(pre_commit.starts_with("#!/bin/sh\n"));
    assert!(pre_push.starts_with("#!/bin/sh\n"));
    for hook in [&pre_commit, &pre_push] {
        assert!(hook.contains("VIBELINT_SKIP_HOOKS"));
        assert!(hook.contains("--fail-on high"));
        assert!(hook.contains("exec vibelint scan . --scan-mode smart --fail-on high"));
    }
    assert!(pre_commit.contains("vibelint diff . --base HEAD --fail-on high"));
    assert!(pre_push.contains("'@{u}^{commit}'"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for rel in [".githooks/pre-commit", ".githooks/pre-push"] {
            let mode = std::fs::metadata(t.join(rel)).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111, "{rel} should be executable");
        }
        let mode = std::fs::metadata(t.join("vibelint.toml"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0, "config must not be executable");
    }

    // The generated configuration is accepted by the scanner.
    let scan = run_in(
        &t.path,
        &["scan", ".", "--format", "json", "--no-cache"],
        &[],
    );
    assert_eq!(code(&scan), 0, "{}", stderr(&scan));
    let report: Value = serde_json::from_str(&stdout(&scan)).unwrap();
    assert_eq!(report["scope"]["mode"], "smart");

    // Without --force existing files are kept verbatim.
    t.write("vibelint.toml", "# custom config\nmax_complexity = 5\n");
    let o = run_in(&t.path, &["init", ".", "--hook", "pre-commit"], &[]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let out = stdout(&o);
    assert!(
        out.contains("skip vibelint.toml (exists; use --force to replace)"),
        "{out}"
    );
    assert!(
        out.contains("skip .githooks/pre-commit (exists; use --force to replace)"),
        "{out}"
    );
    assert!(
        out.contains("0 file(s) written, 2 existing file(s) kept"),
        "{out}"
    );
    assert_eq!(
        t.read("vibelint.toml"),
        "# custom config\nmax_complexity = 5\n"
    );

    // --force replaces them with the canonical templates.
    let o = run_in(&t.path, &["init", ".", "--force"], &[]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let out = stdout(&o);
    assert!(out.contains("overwrite vibelint.toml"), "{out}");
    assert!(
        out.contains("1 file(s) written, 0 existing file(s) kept"),
        "{out}"
    );
    assert_eq!(t.read("vibelint.toml"), config);

    // Nonexistent or non-directory targets are rejected before writing.
    let file_target = t.join("src/app.ts");
    let o = run(&["init", file_target.to_str().unwrap()]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("is not a directory"), "{}", stderr(&o));
    let missing = t.join("no-such-dir");
    let o = run(&["init", missing.to_str().unwrap()]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("cannot be read"), "{}", stderr(&o));

    // --install-hooks requires at least one generated hook.
    let o = run(&["init", t.path.to_str().unwrap(), "--install-hooks", "--yes"]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(
        stderr(&o).contains("--install-hooks needs at least one --hook"),
        "{}",
        stderr(&o)
    );

    // Hook installation outside a Git repository is refused explicitly.
    let o = run_in(
        &t.path,
        &[
            "init",
            ".",
            "--hook",
            "pre-commit",
            "--install-hooks",
            "--yes",
        ],
        &[],
    );
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(
        stderr(&o).contains("hook installation is not available"),
        "{}",
        stderr(&o)
    );
    assert!(!t.exists(".git/hooks/pre-commit"));
    assert_eq!(t.read(".githooks/pre-commit"), pre_commit);

    // --help documents init and the dry-run/force/confirmation flags.
    let h = run(&["init", "--help"]);
    assert_eq!(code(&h), 0);
    let help = stdout(&h);
    for needle in [
        "--dry-run",
        "--force",
        "--github-workflow",
        "--hook",
        "--install-hooks",
        "--yes",
    ] {
        assert!(help.contains(needle), "init help missing {needle}: {help}");
    }
}

fn try_symlink_file(src: &Path, dst: &Path) -> bool {
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_file(src, dst).is_ok()
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(src, dst).is_ok()
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (src, dst);
        false
    }
}

fn try_symlink_dir(src: &Path, dst: &Path) -> bool {
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_dir(src, dst).is_ok()
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(src, dst).is_ok()
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (src, dst);
        false
    }
}

#[test]
fn init_refuses_symlink_targets_and_special_paths() {
    let outside = TempDir::new("init-outside");
    outside.write("secret.toml", "# outside file\n");
    outside.write("outside-dir-marker", "x\n");

    // Symlinked target file.
    let proj = TempDir::new("init-symlink-file");
    if try_symlink_file(
        &outside.join("secret.toml"),
        &proj.path.join("vibelint.toml"),
    ) {
        let o = run_in(&proj.path, &["init", "."], &[]);
        assert_eq!(code(&o), 2, "{}", stderr(&o));
        assert!(stderr(&o).contains("symbolic link"), "{}", stderr(&o));
        assert_eq!(outside.read("secret.toml"), "# outside file\n");
        assert!(!proj.exists("vibelint.toml.tmp"));
    } else {
        eprintln!("note: file symlinks not permitted here; skipping file symlink case");
    }

    // Symlinked parent directory (.github -> outside directory).
    let proj = TempDir::new("init-symlink-dir");
    if try_symlink_dir(&outside.path, &proj.path.join(".github")) {
        let o = run_in(&proj.path, &["init", ".", "--github-workflow"], &[]);
        assert_eq!(code(&o), 2, "{}", stderr(&o));
        assert!(stderr(&o).contains("symbolic link"), "{}", stderr(&o));
        assert!(!outside.exists("workflows/vibelint.yml"));
        // Preflight rejects before any other file is written.
        assert!(!proj.exists("vibelint.toml"), "no partial initialization");
    } else {
        eprintln!("note: directory symlinks not permitted here; skipping directory symlink case");
    }

    // A directory occupying a generated file path is a conflict, not overwritten.
    let proj = TempDir::new("init-dir-conflict");
    std::fs::create_dir_all(proj.path.join("vibelint.toml")).unwrap();
    let o = run_in(&proj.path, &["init", "."], &[]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("not a regular file"), "{}", stderr(&o));
    assert!(proj.path.join("vibelint.toml").is_dir());

    // A file where a parent directory should be is also a conflict.
    let proj = TempDir::new("init-parent-file");
    proj.write(".github", "not a directory\n");
    let o = run_in(&proj.path, &["init", ".", "--github-workflow"], &[]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains("is not a directory"), "{}", stderr(&o));
    assert!(!proj.exists("vibelint.toml"), "no partial initialization");
    assert_eq!(proj.read(".github"), "not a directory\n");
}

#[test]
fn init_installs_hooks_only_after_confirmation_into_shared_git_dir() {
    let t = TempDir::new("init-git");
    std::fs::create_dir_all(t.join("src")).unwrap();
    std::fs::write(t.join("src/app.ts"), "console.log(1);\n").unwrap();

    // A plain git directory is enough; no git binary is required.
    std::fs::create_dir_all(t.join(".git/hooks")).unwrap();

    // Non-interactive run without --yes must not install or write anything.
    let o = run_in(
        &t.path,
        &["init", ".", "--hook", "pre-commit", "--install-hooks"],
        &[],
    );
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(
        stderr(&o).contains("hook installation needs explicit confirmation"),
        "{}",
        stderr(&o)
    );
    assert!(!t.exists(".githooks/pre-commit"));
    assert!(!t.exists(".git/hooks/pre-commit"));

    // Explicit --yes installs both the generated hook and the Git hook.
    let o = run_in(
        &t.path,
        &[
            "init",
            ".",
            "--hook",
            "pre-commit",
            "--install-hooks",
            "--yes",
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let out = stdout(&o);
    assert!(out.contains("install hook .git/hooks/pre-commit"), "{out}");
    assert!(
        out.contains("installed hook .git/hooks/pre-commit"),
        "{out}"
    );
    assert!(out.contains("1 hook(s) installed"), "{out}");
    let hook = t.read(".githooks/pre-commit");
    assert_eq!(t.read(".git/hooks/pre-commit"), hook);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(t.join(".git/hooks/pre-commit"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111);
    }

    // A second run without --force keeps the existing generated hook and does
    // not touch the installed copy when it was changed locally.
    t.write(".git/hooks/pre-commit", "# locally adjusted hook\n");
    let o = run_in(
        &t.path,
        &[
            "init",
            ".",
            "--hook",
            "pre-commit",
            "--install-hooks",
            "--yes",
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let out = stdout(&o);
    assert!(
        out.contains("skip hook .git/hooks/pre-commit (generated hook .githooks/pre-commit exists; use --force)"),
        "{out}"
    );
    assert_eq!(t.read(".git/hooks/pre-commit"), "# locally adjusted hook\n");
    assert_eq!(t.read(".githooks/pre-commit"), hook);

    // With --force both the generated hook and the installed hook are replaced.
    let o = run_in(
        &t.path,
        &[
            "init",
            ".",
            "--hook",
            "pre-commit",
            "--install-hooks",
            "--yes",
            "--force",
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let out = stdout(&o);
    assert!(
        out.contains("overwrite hook .git/hooks/pre-commit"),
        "{out}"
    );
    assert_eq!(t.read(".git/hooks/pre-commit"), hook);

    // An unrelated pre-existing custom hook is never overwritten without --force.
    let t2 = TempDir::new("init-git-custom-hook");
    std::fs::create_dir_all(t2.join(".git/hooks")).unwrap();
    t2.write(".git/hooks/pre-push", "#!/bin/sh\n# custom hook\nexit 0\n");
    let o = run_in(
        &t2.path,
        &[
            "init",
            ".",
            "--hook",
            "pre-push",
            "--install-hooks",
            "--yes",
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let out = stdout(&o);
    assert!(
        out.contains("skip hook .git/hooks/pre-push (exists; use --force to replace)"),
        "{out}"
    );
    assert!(out.contains("0 hook(s) installed"), "{out}");
    assert_eq!(
        t2.read(".git/hooks/pre-push"),
        "#!/bin/sh\n# custom hook\nexit 0\n"
    );
    assert!(t2.exists(".githooks/pre-push"));

    // Linked worktree: the `.git` file points at the worktree metadata, and
    // `commondir` redirects hooks to the shared repository's hooks directory.
    let wt = TempDir::new("init-worktree");
    let common_git = wt.path.join("repo/.git");
    std::fs::create_dir_all(common_git.join("hooks")).unwrap();
    let wt_gitdir = common_git.join("worktrees/wt");
    std::fs::create_dir_all(&wt_gitdir).unwrap();
    std::fs::write(wt_gitdir.join("commondir"), "../..\n").unwrap();
    let linked = wt.path.join("linked");
    std::fs::create_dir_all(&linked).unwrap();
    std::fs::write(
        linked.join(".git"),
        format!(
            "gitdir: {}\n",
            wt_gitdir.to_string_lossy().replace('\\', "/")
        ),
    )
    .unwrap();
    let expected_dir = std::fs::canonicalize(&common_git).unwrap().join("hooks");
    assert_eq!(
        vibelint::init::hooks_dir_for(&linked).unwrap(),
        expected_dir
    );
    let o = run(&[
        "init",
        linked.to_str().unwrap(),
        "--hook",
        "pre-push",
        "--install-hooks",
        "--yes",
    ]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let out = stdout(&o);
    assert!(out.contains("install hook .git/hooks/pre-push"), "{out}");
    assert!(linked.join(".githooks/pre-push").is_file());
    assert!(common_git.join("hooks/pre-push").is_file());
    assert_eq!(
        std::fs::read_to_string(common_git.join("hooks/pre-push")).unwrap(),
        std::fs::read_to_string(linked.join(".githooks/pre-push")).unwrap()
    );
    assert!(!wt_gitdir.join("hooks/pre-push").exists());
    assert!(!linked.join(".git/hooks").exists());

    // A `.git` file without a gitdir pointer cannot be used for installation.
    let broken = TempDir::new("init-broken-gitfile");
    std::fs::write(broken.path.join(".git"), "not a gitdir pointer\n").unwrap();
    let o = run_in(
        &broken.path,
        &[
            "init",
            ".",
            "--hook",
            "pre-commit",
            "--install-hooks",
            "--yes",
        ],
        &[],
    );
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(
        stderr(&o).contains("hook installation is not available"),
        "{}",
        stderr(&o)
    );
    assert!(!broken.exists("vibelint.toml"));
}
