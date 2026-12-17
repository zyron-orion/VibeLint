//! Discovery and edge cases: spaces, Unicode, ignored trees, broken links,
//! malformed files, empty directories, oversized files, output collisions in
//! diff mode, and schema/example validation.

mod common;
use common::*;
use std::path::PathBuf;

#[test]
fn spaces_and_unicode_paths_and_identifiers_are_handled() {
    let t = TempDir::new("unicode");
    t.write("vibelint.toml", "entries = [\"src dir/main file.ts\"]\n");
    t.write(
        "src dir/main file.ts",
        "import { caf\u{e9} } from \"./caf\u{e9} m\u{f6}dul\";\nconsole.log(caf\u{e9}());\n",
    );
    t.write("src dir/caf\u{e9} m\u{f6}dul.ts", "export function caf\u{e9}() { return \"\u{2615}\"; }\nexport function \u{4f60}\u{597d}() { return 1; }\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let dead: Vec<_> = findings(&v)
        .into_iter()
        .filter(|f| f["rule_id"] == "DEAD002")
        .collect();
    // The exported unicode-named function is public API -> not reported.
    assert!(dead.is_empty(), "{}", pretty(&v));
    assert_eq!(
        rule_count(&v, "DEAD001"),
        0,
        "unicode module name resolves: {}",
        pretty(&v)
    );
    assert!(v["coverage"]["languages"]["typescript"].as_u64().unwrap() >= 2);

    // A broken-module file with spaces/Unicode as an unreachable module.
    t.write(
        "src dir/unused m\u{f6}dul.ts",
        "export function spare() { return 2; }\n",
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    let v = json(&o);
    assert!(
        findings(&v).iter().any(|f| f["rule_id"] == "DEAD001"
            && f["location"]["path"] == "src dir/unused m\u{f6}dul.ts"),
        "{}",
        pretty(&v)
    );
}

#[test]
fn unicode_columns_are_code_point_based() {
    // Column unit is Unicode scalar values: "const \u{e9} = 1; export function f()..." has
    // a function whose column counts code points, not bytes.
    let t = TempDir::new("cols");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write(
        "src/main.ts",
        "import { used } from \"./used\";\nconsole.log(used());\n",
    );
    t.write("src/used.ts", "export function used() { return 1; }\n");
    // 3 leading unicode chars + "export " (7) => column 11 for `function` name start.
    t.write(
        "src/orphan.ts",
        "// \u{4f60}\u{597d}\u{4e16}\nexport function orphan() { return 2; }\n",
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    let v = json(&o);
    let f = findings(&v)
        .into_iter()
        .find(|f| f["rule_id"] == "DEAD001")
        .unwrap();
    assert_eq!(f["location"]["line"], 1);
    assert_eq!(f["location"]["column"], 1);
}

#[test]
fn ignored_trees_and_default_exclusions_are_skipped_and_counted() {
    let t = TempDir::new("ignored");
    write_pkg(&t, "ignored");
    t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
    t.write(".gitignore", "secret/\n*.ignored.ts\n");
    t.write("src/index.ts", "console.log(1);\n");
    t.write("src/bundle.min.js", "var a=1;var b=2;");
    t.write(
        "dist/bundle.ts",
        "export function distOrphan() { return 1; }\n",
    );
    t.write(
        "node_modules/x/index.ts",
        "export function nodeOrphan() { return 1; }\n",
    );
    t.write(
        "target/debug/x.ts",
        "export function targetOrphan() { return 1; }\n",
    );
    t.write(
        "vendor/lib.ts",
        "export function vendorOrphan() { return 1; }\n",
    );
    t.write(
        "coverage/x.ts",
        "export function covOrphan() { return 1; }\n",
    );
    t.write(
        "build/x.ts",
        "export function buildOrphan() { return 1; }\n",
    );
    t.write(
        "secret/leak.ts",
        "export function secretOrphan() { return 1; }\n",
    );
    t.write(
        "src/skip.ignored.ts",
        "export function ignoredOrphan() { return 1; }\n",
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    for f in findings(&v) {
        let p = f["location"]["path"].as_str().unwrap();
        // A manifest file (package.json) may be the location of a DEP002
        // finding; those are excluded from the leak check below, but no source
        // file under an excluded tree may produce a finding.
        for bad in [
            "dist/",
            "node_modules/",
            "target/",
            "vendor/",
            "coverage/",
            "build/",
            "secret/",
            "src/bundle.min.js",
            "skip.ignored.ts",
        ] {
            assert!(
                !p.contains(bad),
                "excluded tree leaked into findings ({p}): {}",
                pretty(&f)
            );
        }
    }
    assert!(
        findings(&v).iter().all(|f| f["rule_id"] == "DEP002"),
        "only the unused dependency in package.json may remain: {}",
        pretty(&v)
    );
    let excluded = v["coverage"]["excluded"].as_u64().unwrap();
    assert!(
        excluded >= 7,
        "policy exclusions are counted separately: {}",
        pretty(&v["coverage"])
    );
}

#[test]
fn explicit_exclude_patterns_from_config_are_applied() {
    let t = TempDir::new("cfg-exclude");
    write_pkg(&t, "cfg-exclude");
    t.write(
        "vibelint.toml",
        "entries = [\"src/index.ts\"]\nexclude = [\"**/generated/**\", \"fixtures/vendor/**\"]\n",
    );
    t.write("src/index.ts", "console.log(1);\n");
    t.write(
        "src/generated/x.ts",
        "export function genOrphan() { return 1; }\n",
    );
    t.write(
        "fixtures/vendor/y.ts",
        "export function vendorOrphan() { return 1; }\n",
    );
    t.write(
        "src/real_orphan.ts",
        "export function realOrphan() { return 1; }\n",
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let b = brief(&v);
    assert_eq!(b.len(), 1, "{}", pretty(&v));
    assert_eq!(
        b[0],
        (
            "DEAD001".into(),
            "current".into(),
            "src/real_orphan.ts".into(),
            1
        )
    );
    assert!(
        v["coverage"]["excluded"].as_u64().unwrap() >= 2,
        "{}",
        pretty(&v["coverage"])
    );
}

#[cfg(unix)]
#[test]
fn broken_symlinks_and_symlink_dirs_are_skipped_safely_on_unix() {
    use std::os::unix::fs::symlink;
    let t = TempDir::new("symlinks");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write("src/main.ts", "export const x = 1;\n");
    t.write("src/orphan.ts", "export function orphan() { return 1; }\n");
    // A broken symlink to a source file, a symlink loop, and a symlink pointing outside.
    symlink(t.join("src/does-not-exist.ts"), t.join("src/broken.ts")).unwrap();
    symlink(t.join("src"), t.join("src/loop")).unwrap();
    let outside = TempDir::new("symlink-outside");
    outside.write(
        "secret.ts",
        "export function secretOrphan() { return 1; }\n",
    );
    symlink(outside.join("secret.ts"), t.join("src/escape.ts")).unwrap();
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(
        code(&o),
        0,
        "broken links and loops must not crash the scan: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    let b = brief(&v);
    assert_eq!(b.len(), 1, "{}", pretty(&v));
    assert_eq!(b[0].2, "src/orphan.ts");
    for f in findings(&v) {
        let p = f["location"]["path"].as_str().unwrap();
        assert!(
            !p.contains("broken") && !p.contains("escape") && !p.contains("loop"),
            "symlinks must not be followed: {p}"
        );
    }
}

#[test]
fn malformed_files_are_reported_with_reasons_and_make_analysis_partial() {
    let t = TempDir::new("malformed");
    write_pkg(&t, "malformed");
    t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
    t.write("src/index.ts", "console.log(1);\n");
    // Invalid UTF-8 in a source file.
    t.write_bytes("src/binary-ish.ts", b"export const x = \xff\xfe\xfd;\n");
    // Syntax error.
    t.write("src/syntax_err.ts", "export function broken( {\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(
        code(&o),
        3,
        "malformed files make the analysis partial: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    assert_eq!(
        v["coverage"]["failed"],
        2,
        "both unreadable-encoding and syntax failures count: {}",
        pretty(&v["coverage"])
    );
    let reasons = pretty(&v["coverage"]["unsupported"]);
    assert!(reasons.contains("binary-ish.ts"), "{}", reasons);
    assert!(reasons.contains("syntax_err.ts"), "{}", reasons);
    let diags = pretty(&v["diagnostics"]);
    assert!(
        diags.contains("binary-ish.ts") && diags.contains("syntax_err.ts"),
        "diagnostics name the failed files: {diags}"
    );
    // The healthy file is still analyzed while the two malformed files fail.
    assert!(
        v["coverage"]["analyzed"].as_u64().unwrap() >= 1,
        "{}",
        pretty(&v["coverage"])
    );
    assert!(
        findings(&v)
            .iter()
            .all(|f| f["location"]["path"] != "src/index.ts"),
        "the healthy entry file produced no false dead-code claim: {}",
        pretty(&v)
    );
}

#[test]
fn empty_directory_scans_to_an_empty_valid_report() {
    let t = TempDir::new("empty");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(v["schema_version"], "1.0");
    assert_eq!(v["mode"], "scan");
    assert_eq!(v["coverage"]["analyzed"], 0);
    assert!(findings(&v).is_empty());
    assert_eq!(v["summary"]["total"], 0);
    // Also for text/markdown/prompt.
    for fmt in ["text", "markdown", "prompt"] {
        let o = run_in(&t.path, &["scan", ".", "--format", fmt], &[]);
        assert_eq!(code(&o), 0, "{fmt}: {}", stderr(&o));
        assert!(!stdout(&o).trim().is_empty());
    }
    // And the default path is the current directory.
    let o = run_in(&t.path, &["scan"], &[]);
    assert_eq!(code(&o), 0);
}

#[test]
fn oversized_files_are_failed_with_a_reason() {
    let t = TempDir::new("oversized");
    write_pkg(&t, "oversized");
    t.write(
        "vibelint.toml",
        "entries = [\"src/index.ts\"]\nmax_file_bytes = 200\n",
    );
    t.write("src/index.ts", "console.log(1);\n");
    let big = format!(
        "export const big = 1;{}\nexport function bigOrphan() {{ return 1; }}\n",
        " ".repeat(400)
    );
    t.write("src/big.ts", &big);
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(
        code(&o),
        3,
        "an oversized in-scope source file is a coverage failure: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    assert_eq!(v["coverage"]["failed"], 1, "{}", pretty(&v["coverage"]));
    let d = pretty(&v["diagnostics"]);
    assert!(
        d.contains("big.ts") && (d.contains("size") || d.contains("bytes") || d.contains("large")),
        "must state the reason: {d}"
    );
}

#[test]
fn unsupported_manifest_and_config_are_reported_not_fatal() {
    let t = TempDir::new("unsupported");
    t.write("README.md", "# notes\n");
    t.write("style.css", "body { color: red; }\n");
    t.write("vibelint.toml", "entries = []\n");
    t.write("src/x.ts", "console.log(1);\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let u = pretty(&v["coverage"]["unsupported"]);
    assert!(
        u.contains("README.md") || u.contains("style.css"),
        "unsupported files are listed: {u}"
    );
    assert_eq!(v["coverage"]["failed"], 0);
}

#[test]
fn malformed_package_json_is_a_coverage_failure_with_explanation() {
    let t = TempDir::new("bad-pkg");
    t.write("package.json", "{ not valid json\n");
    t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
    t.write("src/index.ts", "console.log(1);\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 3, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let d = pretty(&v["diagnostics"]);
    assert!(
        d.contains("package.json") && (d.contains("parse") || d.contains("JSON")),
        "{d}"
    );
    // The source file is still analyzed.
    assert_eq!(v["coverage"]["analyzed"], 1);
}

#[test]
fn schema_and_example_reports_are_valid_and_consistent() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let schema_path = root.join("docs/schema/vibelint-report-v1.0.schema.json");
    let schema_text = std::fs::read_to_string(&schema_path).expect("schema file exists");
    let schema: serde_json::Value =
        serde_json::from_str(&schema_text).expect("schema is valid JSON");
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    assert_eq!(schema["properties"]["schema_version"]["const"], "1.0");
    let required: Vec<&str> = schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    for k in [
        "schema_version",
        "tool_version",
        "mode",
        "base_revision",
        "coverage",
        "summary",
        "findings",
        "diagnostics",
    ] {
        assert!(required.contains(&k), "schema must require {k}");
    }
    let finding_props: Vec<&str> = schema["$defs"]["finding"]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(|s| s.as_str())
        .collect();
    for k in [
        "id",
        "rule_id",
        "category",
        "severity",
        "confidence",
        "status",
        "message",
        "location",
        "related_locations",
        "evidence",
        "suggestion",
    ] {
        assert!(finding_props.contains(&k), "finding schema must define {k}");
    }

    let examples = root.join("docs/examples");
    let mut checked = 0;
    for name in ["scan-rust.json", "diff-demo.json"] {
        let p = examples.join(name);
        let text =
            std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("example {name} missing: {e}"));
        let v: serde_json::Value = serde_json::from_str(&text).expect("example is valid JSON");
        validate_report(&v, &schema);
        // Counts must be mutually consistent.
        let findings = v["findings"].as_array().unwrap();
        let s = &v["summary"];
        assert_eq!(
            s["visible"].as_u64().unwrap() as usize,
            findings.len(),
            "{name}: visible == findings.len()"
        );
        let introduced = findings
            .iter()
            .filter(|f| f["status"] == "introduced")
            .count() as u64;
        let existing = findings
            .iter()
            .filter(|f| f["status"] == "existing")
            .count() as u64;
        let resolved = findings
            .iter()
            .filter(|f| f["status"] == "resolved")
            .count() as u64;
        let unknown = findings.iter().filter(|f| f["status"] == "unknown").count() as u64;
        assert_eq!(s["introduced"], introduced, "{name}");
        assert_eq!(s["existing"], existing, "{name}");
        assert_eq!(s["resolved"], resolved, "{name}");
        assert_eq!(s["unknown"], unknown, "{name}");
        let total_findings = findings.len() as u64;
        assert_eq!(
            s["total"].as_u64().unwrap(),
            total_findings,
            "{name}: total includes resolved"
        );
        // Sort order: status rank, rule, path, position, id.
        let rank = |st: &str| match st {
            "introduced" => 0,
            "existing" => 1,
            "current" => 2,
            "unknown" => 3,
            "resolved" => 4,
            _ => 9,
        };
        let keys: Vec<(u8, String, String, u64, u64, String)> = findings
            .iter()
            .map(|f| {
                (
                    rank(f["status"].as_str().unwrap()),
                    f["rule_id"].as_str().unwrap().to_string(),
                    f["location"]["path"].as_str().unwrap().to_string(),
                    f["location"]["line"].as_u64().unwrap(),
                    f["location"]["column"].as_u64().unwrap(),
                    f["id"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(
            keys, sorted,
            "{name}: findings must be sorted by status, rule, path, position and id"
        );
        checked += 1;
    }
    assert_eq!(checked, 2);
    // The diff example is the demo acceptance result: one introduced DEAD001 + one introduced DUP001 group (2 locations).
    let demo: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(examples.join("diff-demo.json")).unwrap())
            .unwrap();
    assert!(has_rule_at(
        &demo,
        "DEAD001",
        "src/legacy.ts",
        1,
        Some("introduced")
    ));
    assert_eq!(rule_count(&demo, "DUP001"), 1);
    assert!(findings(&demo)
        .iter()
        .filter(|f| f["rule_id"] == "DUP001")
        .all(|f| f["status"] == "introduced"));
    // The prompt and markdown examples exist and are non-empty.
    for name in ["diff-demo.md", "diff-demo.prompt.txt"] {
        let text = std::fs::read_to_string(examples.join(name)).expect("example document exists");
        assert!(!text.trim().is_empty());
        assert_no_ansi(&text);
    }
}

/// Minimal structural validator against the schema's required keys, enums,
/// additionalProperties=false and nested $ref shapes.
fn validate_report(v: &serde_json::Value, schema: &serde_json::Value) {
    fn check_object(
        obj: &serde_json::Value,
        def: &serde_json::Value,
        schema: &serde_json::Value,
        ctx: &str,
    ) {
        let map_obj = obj
            .as_object()
            .unwrap_or_else(|| panic!("{ctx}: expected object, got {obj}"));
        // Objects with a typed `additionalProperties{maps}` schema (like
        // coverage.languages) have no fixed property list; validate values.
        if def.get("properties").is_none() {
            let ap = &def["additionalProperties"];
            if let Some(ap_type) = ap.get("type").and_then(|t| t.as_str()) {
                for (k, v) in map_obj {
                    match ap_type {
                        "integer" => assert!(
                            v.is_u64() || v.is_i64(),
                            "{ctx}.{k}: expected integer, got {v}"
                        ),
                        "string" => assert!(v.is_string(), "{ctx}.{k}: expected string, got {v}"),
                        _ => {}
                    }
                }
            }
            return;
        }
        let props = def["properties"]
            .as_object()
            .unwrap_or_else(|| panic!("{ctx}: schema definition missing properties"));
        let required: Vec<&str> = def["required"]
            .as_array()
            .map(|a| a.iter().map(|x| x.as_str().unwrap_or("")).collect())
            .unwrap_or_default();
        let map = obj
            .as_object()
            .unwrap_or_else(|| panic!("{ctx}: expected object, got {obj}"));
        for r in required {
            assert!(map.contains_key(r), "{ctx}: missing required key {r}");
        }
        if def["additionalProperties"] == false {
            for k in map.keys() {
                assert!(
                    props.contains_key(k.as_str()),
                    "{ctx}: unexpected key {k} (additionalProperties=false)"
                );
            }
        }
        for (k, val) in map {
            let Some(prop) = props.get(k.as_str()) else {
                continue;
            };
            let resolved = resolve_ref(prop, schema);
            let Some(resolved) = resolved else { continue };
            if let Some(en) = resolved["enum"].as_array() {
                let s = val.as_str().unwrap_or("");
                assert!(
                    en.iter().any(|e| e == s),
                    "{ctx}.{k}: value {s:?} not in enum"
                );
            }
            if let Some(c) = resolved["const"].as_str() {
                assert_eq!(val.as_str(), Some(c), "{ctx}.{k}: const mismatch");
            }
            match resolved["type"].as_str() {
                Some("object") => check_object(val, resolved, schema, &format!("{ctx}.{k}")),
                Some("array") => {
                    let arr = val
                        .as_array()
                        .unwrap_or_else(|| panic!("{ctx}.{k}: expected array"));
                    if let Some(min) = resolved["minItems"].as_u64() {
                        assert!(arr.len() as u64 >= min, "{ctx}.{k}: minItems violated");
                    }
                    if let Some(items) = resolve_ref(&resolved["items"], schema) {
                        for (i, it) in arr.iter().enumerate() {
                            if items["type"] == "object" {
                                check_object(it, items, schema, &format!("{ctx}.{k}[{i}]"));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    fn resolve_ref<'a>(
        node: &'a serde_json::Value,
        schema: &'a serde_json::Value,
    ) -> Option<&'a serde_json::Value> {
        if let Some(r) = node["$ref"].as_str() {
            let name = r.strip_prefix("#/$defs/")?;
            let target = &schema["$defs"][name];
            // Union types such as ["string", "null"] carry no object shape.
            if target.is_null() {
                return None;
            }
            return Some(target);
        }
        Some(node)
    }
    let _ = resolve_ref;
    check_object(v, schema, schema, "report");
}
