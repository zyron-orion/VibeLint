//! End-to-end tests for the v0.4.0 completion features: smart/custom scope,
//! ignored findings, non-Git snapshot comparison, release readiness, new
//! tree-sitter language adapters and framework-aware entry roots.

mod common;

use common::*;
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};

fn scan(t: &TempDir, extra: &[&str]) -> (Value, i32, String) {
    let mut args = vec!["scan", ".", "--format", "json", "--no-cache"];
    args.extend_from_slice(extra);
    let o = run_in(&t.path, &args, &[]);
    let text = stdout(&o);
    let v: Value = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("invalid json: {e}\nstdout: {text}\nstderr: {}", stderr(&o)));
    (v, code(&o), text)
}

fn warnings_for<'a>(v: &'a Value, code_name: &str) -> Vec<&'a Value> {
    v["diagnostics"]
        .as_array()
        .map(|a| a.iter().filter(|d| d["code"] == code_name).collect())
        .unwrap_or_default()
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

#[test]
fn smart_full_and_custom_scope_keep_excluded_files_visible() {
    let t = TempDir::new("scope-modes");
    t.write(
        "package.json",
        "{\"name\":\"scope-demo\",\"main\":\"src/main.ts\"}\n",
    );
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write(
        "src/main.ts",
        "import { workA } from \"./complex\";\nconsole.log(workA(2, 3));\n",
    );
    t.write("src/complex.ts", &complex_ts("workA", "workB"));
    t.write("tests/complex.test.ts", &complex_ts("testA", "testB"));
    t.write(
        "bench/perf.ts",
        "function benchOnly() { return 1; }\nconsole.log(benchOnly());\n",
    );
    t.write("fixtures/data.ts", "function fixtureOnly() { return 2; }\n");
    t.write("examples/demo.ts", "function demoOnly() { return 3; }\n");
    t.write(
        "report.html",
        "<html><body>generated report</body></html>\n",
    );

    let (smart, c1, _) = scan(&t, &["--scan-mode", "smart"]);
    assert_eq!(c1, 0, "{}", pretty(&smart));
    assert_eq!(smart["scope"]["mode"], "smart");
    let groups: Vec<(String, u64)> = smart["scope"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| {
            (
                g["class"].as_str().unwrap().to_string(),
                g["files"].as_u64().unwrap(),
            )
        })
        .collect();
    for class in [
        "tests",
        "benchmarks",
        "fixtures",
        "samples",
        "generated_report",
    ] {
        assert!(
            groups.iter().any(|(c, n)| c == class && *n >= 1),
            "missing scope group {class}: {groups:?}"
        );
    }
    assert!(smart["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| !f["location"]["path"]
            .as_str()
            .unwrap()
            .starts_with("tests/")));
    assert!(smart["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["rule_id"] == "CPLX001" && f["location"]["path"] == "src/complex.ts"));
    let snippet = &smart["snippets"];
    assert!(snippet.as_object().map(|m| !m.is_empty()).unwrap_or(false));
    assert!(pretty(snippet).contains("if (total >"));
    assert!(smart["scan_stats"]["candidate_files"].is_u64());
    assert!(
        smart["scan_stats"].get("elapsed_ms").is_none(),
        "timing must stay out of serialized reports so output is deterministic"
    );
    // Scope exclusions do not count as analysis failures.
    assert_eq!(smart["coverage"]["failed"], 0);

    let (full, c2, _) = scan(&t, &["--scan-mode", "full"]);
    assert_eq!(c2, 0, "{}", pretty(&full));
    assert_eq!(full["scope"]["mode"], "full");
    assert_eq!(full["scope"]["excluded_files"], 0);
    let full_analyzed = full["coverage"]["analyzed"].as_u64().unwrap();
    let smart_analyzed = smart["coverage"]["analyzed"].as_u64().unwrap();
    assert!(
        full_analyzed > smart_analyzed,
        "full={full_analyzed} smart={smart_analyzed}"
    );
    assert!(full["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["location"]["path"] == "tests/complex.test.ts"));

    let (custom, c3, _) = scan(
        &t,
        &[
            "--scan-mode",
            "custom",
            "--include",
            "src/**",
            "--include",
            "tests/**",
        ],
    );
    assert_eq!(c3, 0, "{}", pretty(&custom));
    assert_eq!(custom["scope"]["mode"], "custom");
    let langs = &custom["coverage"]["languages"];
    assert!(langs.get("typescript").is_some());
    let custom_paths: Vec<&str> = custom["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["location"]["path"].as_str().unwrap())
        .collect();
    assert!(custom_paths.iter().any(|p| p.starts_with("src/")));
    assert!(custom_paths
        .iter()
        .all(|p| !p.starts_with("bench/") && !p.starts_with("examples/")));

    let (lang_only, c4, _) = scan(&t, &["--scan-mode", "custom", "--language", "rust"]);
    assert_eq!(c4, 0, "{}", pretty(&lang_only));
    assert!(lang_only["scope"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .any(|g| g["class"] == "language_filter"));
    assert!(lang_only["coverage"]["languages"]
        .get("typescript")
        .is_none());
}

#[test]
fn ignored_findings_are_suppressed_by_rule_path_and_id_selector() {
    let t = TempDir::new("ignore-selector");
    t.write(
        "package.json",
        "{\"name\":\"ignore-demo\",\"main\":\"src/main.ts\"}\n",
    );
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write(
        "src/main.ts",
        "import { workA, workB } from \"./complex\";\nconsole.log(workA(1, 2), workB(1, 2));\n",
    );
    t.write("src/complex.ts", &complex_ts("workA", "workB"));
    let (plain, c0, _) = scan(&t, &[]);
    assert_eq!(c0, 0);
    assert!(plain["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["rule_id"] == "CPLX001"));
    let finding_id = plain["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule_id"] == "CPLX001")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let (by_rule, c1, _) = scan(&t, &["--ignore", "CPLX001"]);
    assert_eq!(c1, 0);
    assert!(by_rule["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["rule_id"] != "CPLX001"));
    assert!(!warnings_for(&by_rule, "ignored-findings").is_empty());

    let (by_path, c2, _) = scan(&t, &["--ignore", "CPLX001:src/complex.ts"]);
    assert_eq!(c2, 0);
    assert!(by_path["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["rule_id"] != "CPLX001"));

    let (by_other_path, c3, _) = scan(&t, &["--ignore", "CPLX001:src/other.ts"]);
    assert_eq!(c3, 0);
    assert!(by_other_path["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["rule_id"] == "CPLX001"));

    let (by_id, _c4, _) = scan(&t, &["--ignore", &finding_id]);
    assert!(by_id["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["id"] != finding_id.as_str()));
    let before_cplx = plain["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "CPLX001")
        .count();
    let after_cplx = by_id["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "CPLX001")
        .count();
    assert_eq!(after_cplx + 1, before_cplx);
}

fn list_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for ent in std::fs::read_dir(dir).unwrap().flatten() {
        let p = ent.path();
        if p.is_dir() {
            list_files(&p, out);
        } else if p.is_file() {
            out.push(p);
        }
    }
}

fn zip_folder(src: &Path, zip_path: &Path) {
    let file = std::fs::File::create(zip_path).unwrap();
    let mut zw = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut files = Vec::new();
    list_files(src, &mut files);
    files.sort();
    for p in files {
        let rel = p
            .strip_prefix(src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        zw.start_file(format!("Snapshot/{rel}"), opts).unwrap();
        zw.write_all(&std::fs::read(&p).unwrap()).unwrap();
    }
    zw.finish().unwrap();
}

#[test]
fn compare_folders_and_archives_without_git_reports_deltas_and_changes() {
    let root = TempDir::new("compare-demo");
    let base = root.join("base");
    let current = root.join("current");
    std::fs::create_dir_all(base.join("src")).unwrap();
    std::fs::create_dir_all(current.join("src")).unwrap();
    for (dir, with_dup_removed) in [(&base, false), (&current, true)] {
        std::fs::write(
            dir.join("package.json"),
            "{\"name\":\"compare-demo\",\"main\":\"src/main.ts\"}\n",
        )
        .unwrap();
        std::fs::write(dir.join("vibelint.toml"), "entries = [\"src/main.ts\"]\n").unwrap();
        let mut main =
            "import { workA, workB } from \"./complex\";\nconsole.log(workA(2, 3)".to_string();
        if !with_dup_removed {
            main.push_str(", workB(2, 3)");
        }
        main.push_str(");\n");
        std::fs::write(dir.join("src/main.ts"), main).unwrap();
        let body = complex_ts("workA", "workB");
        let complex = if with_dup_removed {
            body.split("export function workB")
                .next()
                .unwrap()
                .to_string()
        } else {
            body
        };
        std::fs::write(dir.join("src/complex.ts"), complex).unwrap();
    }
    std::fs::write(
        current.join("src/extra.ts"),
        "export function extraUnused() { return 9; }\n",
    )
    .unwrap();
    std::fs::write(base.join("src/removed.ts"), "export const removed = 1;\n").unwrap();

    let base_zip = root.join("base.zip");
    let current_zip = root.join("current.zip");
    zip_folder(&base, &base_zip);
    zip_folder(&current, &current_zip);

    let run_compare = |a: &Path, b: &Path, name: &str| -> Value {
        let out = root.join(name);
        let o = run(&[
            "compare",
            a.to_str().unwrap(),
            b.to_str().unwrap(),
            "--format",
            "json",
            "-o",
            out.to_str().unwrap(),
        ]);
        assert_eq!(code(&o), 0, "compare failed: {}", stderr(&o));
        let text = std::fs::read_to_string(&out).unwrap();
        serde_json::from_str(&text).unwrap()
    };
    let folder = run_compare(&base, &current, "folder-compare.json");
    let zipped = run_compare(&base_zip, &current_zip, "zip-compare.json");
    assert_eq!(folder["mode"], "compare");
    let cmp = &folder["comparison"];
    assert!(cmp["base"].is_object() && cmp["current"].is_object());
    assert!(cmp["new_findings"].as_u64().unwrap() >= 1);
    assert!(cmp["fixed_findings"].as_u64().unwrap() >= 1);
    assert!(cmp["remaining_findings"].is_u64());
    assert_eq!(cmp["added_files"], 1);
    assert_eq!(cmp["removed_files"], 1);
    assert!(cmp["changed_files"].as_u64().unwrap() >= 1);
    assert!(pretty(&cmp["added_paths"]).contains("src/extra.ts"));
    assert!(pretty(&cmp["removed_paths"]).contains("src/removed.ts"));
    assert!(pretty(&cmp["changed_paths"]).contains("src/complex.ts"));
    assert!(cmp["impact"].as_str().unwrap().contains("Findings"));
    let rules: Vec<&str> = folder["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert!(rules.contains(&"CPLX001"));
    assert!(folder["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["rule_id"] == "DEAD001" && f["status"] == "introduced"));
    assert!(folder["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["rule_id"] == "DUP001" && f["status"] == "resolved"));
    assert!(!pretty(&folder).contains("vibelint-archive-"));
    assert!(!pretty(&zipped).contains("vibelint-archive-"));
    assert_eq!(cmp["new_findings"], zipped["comparison"]["new_findings"]);
    assert_eq!(
        cmp["fixed_findings"],
        zipped["comparison"]["fixed_findings"]
    );
    assert_eq!(
        cmp["changed_files"], zipped["comparison"]["changed_files"],
        "zip and folder comparison must see the same changed file count"
    );
    assert_eq!(
        folder["findings"].as_array().unwrap().len(),
        zipped["findings"].as_array().unwrap().len()
    );
}

#[test]
fn release_readiness_reports_secrets_hygiene_and_local_advisory_matches() {
    let t = TempDir::new("readiness");
    t.write(
        "README.md",
        "# Demo\n\nA small project with enough documentation for the release readiness check.\n",
    );
    t.write(
        "LICENSE",
        "MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software.\n",
    );
    t.write(".gitignore", "target/\n.env\n");
    t.write(".env", "API_KEY=abcdefghijklmnop123456\n");
    t.write(
        "Cargo.toml",
        "[package]\nname=\"readiness-demo\"\nversion=\"0.1.0\"\n",
    );
    t.write(
        "Cargo.lock",
        "[[package]]\nname = \"badcrate\"\nversion = \"1.2.3\"\n",
    );
    t.write(
        "src/lib.rs",
        "const TOKEN: &str = \"ghp_\x31234567890abcdefghijklmnopqrstuvwxyz\";\npub fn ok() -> u32 { 1 }\n",
    );
    t.write("tests/it.rs", "#[test] fn t() {}\n");
    t.write("report.html", "<html><body>generated</body></html>\n");
    let adv = t.join("advisories.json");
    std::fs::write(
        &adv,
        "{\"advisories\":[{\"id\":\"ADV-1\",\"ecosystem\":\"cargo\",\"package\":\"badcrate\",\"versions\":[\"1.2.3\"],\"summary\":\"test advisory\"}]}",
    )
    .unwrap();
    let out = t.join("readiness.json");
    let o = run(&[
        "readiness",
        t.path.to_str().unwrap(),
        "--format",
        "json",
        "--advisory-db",
        adv.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
    ]);
    assert_eq!(
        code(&o),
        1,
        "blocked readiness should exit 1: {}",
        stderr(&o)
    );
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    let ids: Vec<&str> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    for id in [
        "documentation",
        "license",
        "git_config",
        "dependencies",
        "secrets",
        "release_files",
        "vulnerabilities",
        "tests",
        "code_health",
    ] {
        assert!(ids.contains(&id), "missing readiness check {id}: {ids:?}");
    }
    assert_eq!(report["status"], "blocked");
    assert!(report["score"].as_u64().unwrap() <= 100);
    let findings = report["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["kind"] == "secret" && f["severity"] == "high"));
    assert!(findings.iter().any(|f| f["kind"] == "vulnerability"));
    assert!(findings
        .iter()
        .any(|f| f["kind"] == "artifact" && f["path"] == "report.html"));
    assert!(findings
        .iter()
        .any(|f| f["kind"] == "env" && f["path"] == ".env"));
    let secrets_check = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "secrets")
        .unwrap();
    assert_eq!(secrets_check["status"], "fail");
    let html = run(&["readiness", t.path.to_str().unwrap(), "--format", "html"]);
    assert_eq!(code(&html), 1);
    assert!(stdout(&html).contains("Release Readiness"));
    assert!(stdout(&html).contains("Secret Detection"));
}

#[test]
fn new_language_adapters_extract_complexity_and_duplicates_without_unsupported_files() {
    let t = TempDir::new("languages-extra");
    let tifs = (1..=11)
        .map(|i| format!("  if (x > {i}) {{ x += {}; }}\n", i + 1))
        .collect::<String>();
    t.write(
        "Main.kt",
        &format!(
            "fun complexKotlin(a: Int, b: Int): Int {{\n  var x = a + b\n{tifs}  return x\n}}\n"
        ),
    );
    t.write(
        "Main.swift",
        &format!("func complexSwift(_ a: Int, _ b: Int) -> Int {{\n  var x = a + b\n{tifs}  return x\n}}\n"),
    );
    t.write(
        "lib.dart",
        &format!("int complexDart(int a, int b) {{\n  var x = a + b;\n{tifs}  return x;\n}}\n"),
    );
    let lua_ifs = (1..=11)
        .map(|i| format!("  if x > {i} then x = x + {} end\n", i + 1))
        .collect::<String>();
    t.write(
        "main.lua",
        &format!("function complexLua(a, b)\n  local x = a + b\n{lua_ifs}  return x\nend\n"),
    );
    t.write(
        "Main.scala",
        &format!("def complexScala(a: Int, b: Int): Int = {{\n  var x = a + b\n{tifs}  x\n}}\n"),
    );
    let sh_ifs = (1..=11)
        .map(|i| format!("  if [ \"$x\" -gt {i} ]; then x=$((x+{})); fi\n", i + 1))
        .collect::<String>();
    t.write(
        "run.sh",
        &format!("complex_shell() {{\n  local x=$1\n{sh_ifs}  echo \"$x\"\n}}\n"),
    );
    let ps_ifs = (1..=11)
        .map(|i| format!("  if ($x -gt {i}) {{ $x += {} }}\n", i + 1))
        .collect::<String>();
    t.write(
        "run.ps1",
        &format!("function Complex-PowerShell {{\n  param([int]$a, [int]$b)\n  $x = $a + $b\n{ps_ifs}  return $x\n}}\n"),
    );
    t.write(
        "main.c",
        &format!("int complex_c(int a, int b) {{\n  int x = a + b;\n{tifs}  return x;\n}}\n"),
    );
    t.write(
        "main.cpp",
        &format!("int complex_cpp(int a, int b) {{\n  int x = a + b;\n{tifs}  return x;\n}}\n"),
    );
    let php_ifs = (1..=11)
        .map(|i| format!("  if ($x > {i}) {{ $x += {}; }}\n", i + 1))
        .collect::<String>();
    t.write(
        "main.php",
        &format!(
            "<?php\nfunction complex_php($a, $b) {{\n  $x = $a + $b;\n{php_ifs}  return $x;\n}}\n"
        ),
    );
    let rb_ifs = (1..=11)
        .map(|i| format!("  if x > {i} then x += {} end\n", i + 1))
        .collect::<String>();
    t.write(
        "main.rb",
        &format!("def complex_ruby(a, b)\n  x = a + b\n{rb_ifs}  x\nend\n"),
    );
    t.write(
        "Program.cs",
        &format!("class Demo {{\n  int ComplexCsharp(int a, int b) {{\n    int x = a + b;\n{tifs}    return x;\n  }}\n}}\n"),
    );
    let dup = format!(
        "fun duplicatedKotlin(a: Int, b: Int): Int {{\n  var x = a + b\n{tifs}  return x\n}}\n"
    );
    t.write("A.kt", &dup);
    t.write("B.kt", &format!("{dup}fun keep() = 1\n"));

    let (v, c, _) = scan(&t, &["--scan-mode", "full"]);
    assert_eq!(c, 0, "{}", pretty(&v));
    assert_eq!(v["coverage"]["failed"], 0);
    assert!(v["coverage"]["unsupported"].as_array().unwrap().is_empty());
    for lang in [
        "c",
        "cpp",
        "csharp",
        "php",
        "ruby",
        "kotlin",
        "swift",
        "dart",
        "lua",
        "scala",
        "shell",
        "powershell",
    ] {
        assert_eq!(
            v["coverage"]["languages"][lang],
            if lang == "kotlin" { 3 } else { 1 },
            "language {lang} count mismatch: {}",
            pretty(&v["coverage"]["languages"])
        );
    }
    let cplx_paths: Vec<&str> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "CPLX001")
        .map(|f| f["location"]["path"].as_str().unwrap())
        .collect();
    for path in [
        "Main.kt",
        "Main.swift",
        "lib.dart",
        "main.lua",
        "Main.scala",
        "run.sh",
        "run.ps1",
        "main.c",
        "main.cpp",
        "main.php",
        "main.rb",
        "Program.cs",
    ] {
        assert!(
            cplx_paths.contains(&path),
            "no CPLX001 for {path}: {cplx_paths:?}"
        );
    }
    let dup = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule_id"] == "DUP001")
        .unwrap_or_else(|| panic!("expected Kotlin duplicate: {}", pretty(&v)));
    assert!(pretty(&dup["evidence"]).contains("kotlin"));
}

#[test]
fn framework_route_files_become_reachability_roots() {
    let t = TempDir::new("framework-next");
    t.write(
        "package.json",
        "{\"name\":\"next-demo\",\"private\":true}\n",
    );
    t.write("next.config.js", "module.exports = {};\n");
    t.write(
        "pages/index.tsx",
        "import { Used } from \"../components/Used\";\nexport default function Home() { return <main>{Used()}</main>; }\n",
    );
    t.write(
        "components/Used.tsx",
        "export function Used() { return <span>ok</span>; }\n",
    );
    t.write(
        "components/Dead.tsx",
        "export function Dead() { return <span>unused</span>; }\n",
    );
    let (v, c, _) = scan(&t, &["--scan-mode", "full"]);
    assert_eq!(c, 0, "{}", pretty(&v));
    let dead_paths: Vec<&str> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "DEAD001")
        .map(|f| f["location"]["path"].as_str().unwrap())
        .collect();
    assert!(!dead_paths.contains(&"pages/index.tsx"), "{dead_paths:?}");
    assert!(
        !dead_paths.contains(&"components/Used.tsx"),
        "{dead_paths:?}"
    );
    assert!(
        dead_paths.contains(&"components/Dead.tsx"),
        "{dead_paths:?}"
    );
    let project = &v["projects"][0];
    assert!(
        project["frameworks"]
            .as_array()
            .map(|a| a.iter().any(|x| x == "Next.js"))
            .unwrap_or(false),
        "expected Next.js framework: {}",
        pretty(project)
    );
}

#[test]
fn config_scan_mode_and_ignores_participate_in_cache_keys() {
    let t = TempDir::new("scope-cache");
    t.write(
        "package.json",
        "{\"name\":\"cache-scope\",\"main\":\"src/main.ts\"}\n",
    );
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write(
        "src/main.ts",
        "import { workA } from \"./complex\";\nconsole.log(workA(1, 2));\n",
    );
    t.write("src/complex.ts", &complex_ts("workA", "workB"));
    t.write(
        "tests/check.test.ts",
        "function testOnly() { return 1; }\nconsole.log(testOnly());\n",
    );
    let cache = TempDir::new("scope-cache-store");
    let cache_dir = cache.path.to_str().unwrap();
    let env = [("VIBELINT_CACHE_DIR", cache_dir)];
    let run_scan = |args: &[&str]| {
        let mut all = vec!["scan", ".", "--format", "json"];
        all.extend_from_slice(args);
        run_in(&t.path, &all, &env)
    };
    let smart = run_scan(&["--scan-mode", "smart"]);
    assert_eq!(code(&smart), 0, "{}", stderr(&smart));
    let smart_v: Value = serde_json::from_str(&stdout(&smart)).unwrap();
    let full = run_scan(&["--scan-mode", "full"]);
    assert_eq!(code(&full), 0, "{}", stderr(&full));
    let full_v: Value = serde_json::from_str(&stdout(&full)).unwrap();
    assert_ne!(smart_v["scope"]["mode"], full_v["scope"]["mode"]);
    assert!(
        full_v["coverage"]["analyzed"].as_u64().unwrap()
            > smart_v["coverage"]["analyzed"].as_u64().unwrap()
    );
    let entries = std::fs::read_dir(&cache.path)
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().map(|x| x == "json").unwrap_or(false))
        .count();
    assert!(
        entries >= 2,
        "scope changes must not reuse one cached report"
    );
}
