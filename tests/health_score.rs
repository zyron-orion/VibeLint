//! Integration tests for the v0.3.0 health score through the real CLI.

mod common;

use common::*;

/// Write a clean TypeScript project with `modules` reachable modules. Every
/// module has a clone-eligible function with unique literals so the project
/// has no findings.
fn clean_project(t: &TempDir, modules: usize) {
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    write_pkg(t, "clean-fixture");
    let mut imports = String::new();
    let mut calls = Vec::new();
    for i in 0..modules {
        t.write(
            &format!("src/mod{i}.ts"),
            &format!(
                "export function compute{i}(a: number, b: number) {{\n  const x = a * {a} + b;\n  const y = x * {b} + {i};\n  const z = y - x + {c};\n  if (z > {d}) {{\n    return z + {e};\n  }}\n  return z * 2 + {f};\n}}\n",
                a = i * 3 + 3,
                b = i * 5 + 7,
                c = i + 1,
                d = i * 11 + 10,
                e = i * 13 + 2,
                f = i * 17 + 4,
            ),
        );
        imports.push_str(&format!("import {{ compute{i} }} from \"./mod{i}\";\n"));
        calls.push(format!("compute{i}({i}, {})", i + 1));
    }
    t.write(
        "src/main.ts",
        &format!(
            "{imports}const values = [{}];\nconsole.log(values.reduce((a, b) => a + b, 0));\n",
            calls.join(", ")
        ),
    );
}

fn scan_json(t: &TempDir, extra: &[&str]) -> (serde_json::Value, i32, String) {
    let mut args = vec!["scan", ".", "--format", "json"];
    args.extend_from_slice(extra);
    let o = run_in(&t.path, &args, &[]);
    let text = stdout(&o);
    let v: serde_json::Value = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("bad json: {e}\n{text}\n{}", stderr(&o)));
    (v, code(&o), text)
}

#[test]
fn clean_project_scores_100_with_a_plus_and_breakdown() {
    let t = TempDir::new("health-clean");
    clean_project(&t, 3);
    let (v, c, _) = scan_json(&t, &[]);
    assert_eq!(c, 0);
    let h = &v["health"];
    assert_eq!(h["algorithm_version"], "1.0");
    assert_eq!(h["status"], "scored");
    assert_eq!(h["score"], 100);
    assert_eq!(h["grade"], "A+");
    assert_eq!(h["provisional"], false);
    assert_eq!(h["categories"].as_array().unwrap().len(), 4);
    let contributions: u64 = h["categories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["contribution"].as_u64().unwrap())
        .sum();
    assert_eq!(contributions, 100);
    for cat in h["categories"].as_array().unwrap() {
        assert!(cat["explanation"].as_str().unwrap().contains("/100"));
        assert!(!cat["suggestions"].as_array().unwrap().is_empty());
    }
    assert!(h["inputs"]["logical_lines"].as_u64().unwrap() >= 30);
    assert!(h["inputs"]["functions"].as_u64().unwrap() >= 4);
    assert!(h["disclaimer"]
        .as_str()
        .unwrap()
        .contains("not a guarantee"));
    // DEP002 is not applicable (no package dependencies) and is marked as such instead of scoring 100 silently.
    let deps = h["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["category"] == "deps")
        .unwrap();
    let dep002 = deps["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["rule_id"] == "DEP002")
        .unwrap();
    assert_eq!(dep002["applicable"], false);
    assert!(dep002["note"]
        .as_str()
        .unwrap()
        .contains("no measurable direct runtime dependencies"));
}

#[test]
fn empty_repository_is_insufficient_not_100() {
    let t = TempDir::new("health-empty");
    t.write("README.md", "# nothing to analyze here\n");
    let (v, c, _) = scan_json(&t, &[]);
    assert_eq!(c, 0);
    let h = &v["health"];
    assert_eq!(h["status"], "insufficient");
    assert!(h["score"].is_null());
    assert!(h["grade"].is_null());
    assert!(h["notes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n.as_str().unwrap().contains("Insufficient data")));
    for cat in h["categories"].as_array().unwrap() {
        assert!(cat["score"].is_null());
        assert_eq!(cat["contribution"], 0);
    }
}

#[test]
fn tiny_project_below_thirty_logical_lines_is_insufficient() {
    let t = TempDir::new("health-tiny");
    t.write("src/a.ts", "export function hi() { return 1; }\n");
    let (v, _, _) = scan_json(&t, &[]);
    let h = &v["health"];
    assert_eq!(h["status"], "insufficient");
    assert!(h["score"].is_null());
    assert!(h["notes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n.as_str().unwrap().contains("logical line")));
}

#[test]
fn dead_code_lowers_the_dead_category_and_overall_score() {
    let t = TempDir::new("health-dead");
    clean_project(&t, 3);
    t.write(
        "src/orphan.ts",
        "export function orphanValue(a: number, b: number) {\n  const x = a * 41 + b;\n  const y = x - 19;\n  return y * 3 + 7;\n}\n",
    );
    let (v, _, _) = scan_json(&t, &[]);
    let h = &v["health"];
    assert_eq!(h["status"], "scored");
    let score = h["score"].as_u64().unwrap();
    assert!(score < 100, "score={score}");
    let dead = h["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["category"] == "dead")
        .unwrap();
    assert!(dead["score"].as_u64().unwrap() < 100);
    assert!(dead["findings"].as_u64().unwrap() >= 1);
    // Clean fixture without the orphan scores 100, so the drop is caused by the finding.
    let t2 = TempDir::new("health-clean-ref");
    clean_project(&t2, 3);
    let (v2, _, _) = scan_json(&t2, &[]);
    assert_eq!(v2["health"]["score"], 100);
}

#[test]
fn duplicates_lower_the_duplicates_category() {
    let t = TempDir::new("health-dup");
    clean_project(&t, 3);
    let body = "export function cloneOne(a: number, b: number) {\n  const x = a * 99 + b;\n  const y = x * 13 + 5;\n  const z = y - x + 3;\n  if (z > 77) {\n    return z + 11;\n  }\n  return z * 2 + 17;\n}\n";
    t.write("src/cloneA.ts", body);
    t.write("src/cloneB.ts", &body.replace("cloneOne", "cloneTwo"));
    // Make every module (including both clones) reachable so only DUP001 fires.
    t.write(
        "src/main.ts",
        "import { compute0 } from \"./mod0\";\nimport { compute1 } from \"./mod1\";\nimport { compute2 } from \"./mod2\";\nimport { cloneOne } from \"./cloneA\";\nimport { cloneTwo } from \"./cloneB\";\nconsole.log(compute0(1, 2), compute1(3, 4), compute2(5, 6), cloneOne(3, 4), cloneTwo(5, 6));\n",
    );
    let (v, _, _) = scan_json(&t, &[]);
    let h = &v["health"];
    assert_eq!(rule_count(&v, "DUP001"), 1);
    assert!(
        rule_count(&v, "DEAD001") == 0,
        "fixture must keep clones reachable"
    );
    let dup = h["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["category"] == "duplicates")
        .unwrap();
    assert!(dup["score"].as_u64().unwrap() < 100);
    assert_eq!(dup["rules"][0]["findings"], 1);
    assert!(h["score"].as_u64().unwrap() < 100);
}

#[test]
fn complex_function_lowers_the_complexity_category() {
    let t = TempDir::new("health-complex");
    clean_project(&t, 3);
    let mut body = String::from("export function tangled(a: number) {\n  let total = 0;\n");
    for i in 0..12 {
        body.push_str(&format!("  if (a > {i}) {{\n    total += {i};\n  }}\n"));
    }
    body.push_str("  return total;\n}\n");
    t.write("src/tangled.ts", &body);
    t.write(
        "src/main.ts",
        "import { tangled } from \"./tangled\";\nconsole.log(tangled(5));\n",
    );
    let (v, _, _) = scan_json(&t, &[]);
    let h = &v["health"];
    assert_eq!(rule_count(&v, "CPLX001"), 1);
    let cplx = h["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["category"] == "complexity")
        .unwrap();
    assert!(cplx["score"].as_u64().unwrap() < 100);
    let rule = &cplx["rules"][0];
    assert!(
        rule["weighted_findings"].as_f64().unwrap() > 1.0,
        "magnitude scales with score over limit"
    );
}

#[test]
fn partial_analysis_is_provisional_and_capped_at_94() {
    let t = TempDir::new("health-partial");
    clean_project(&t, 3);
    t.write_bytes("src/broken.ts", &[0xff, 0xfe, 0x00, 0xd8]);
    let (v, c, _) = scan_json(&t, &[]);
    assert_eq!(c, 3, "partial analysis keeps exit code 3");
    let h = &v["health"];
    assert_eq!(h["status"], "partial");
    assert_eq!(h["provisional"], true);
    assert_eq!(h["score"], 94);
    assert_eq!(h["grade"], "A");
    assert!(h["notes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n.as_str().unwrap().contains("capped at 94")));
}

#[test]
fn parse_failures_with_no_surviving_files_are_insufficient() {
    let t = TempDir::new("health-all-failed");
    t.write_bytes("src/broken.ts", &[0xff, 0xfe, 0x00, 0xd8]);
    let (v, c, _) = scan_json(&t, &[]);
    assert_eq!(c, 3);
    let h = &v["health"];
    assert_eq!(h["status"], "insufficient");
    assert!(h["score"].is_null());
    assert_eq!(h["inputs"]["failed_files"], 1);
}

#[test]
fn disabled_categories_via_only_are_excluded_not_treated_as_clean() {
    let t = TempDir::new("health-only");
    clean_project(&t, 3);
    t.write(
        "src/orphan.ts",
        "export function orphanValue(a: number, b: number) {\n  const x = a * 41 + b;\n  const y = x - 19;\n  return y * 3 + 7;\n}\n",
    );
    let (v, _, _) = scan_json(&t, &["--only", "dead"]);
    let h = &v["health"];
    let dead = h["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["category"] == "dead")
        .unwrap();
    let dup = h["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["category"] == "duplicates")
        .unwrap();
    assert!(dead["applicable"].as_bool().unwrap());
    assert_eq!(dup["applicable"], false);
    assert!(dup["score"].is_null());
    assert_eq!(dup["contribution"], 0);
    assert_eq!(dup["rules"][0]["note"], "disabled by --only");
    assert!(h["score"].as_u64().unwrap() < 100);
    // Overall score equals the single enabled category's contribution.
    assert_eq!(
        h["score"].as_u64().unwrap(),
        h["categories"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["contribution"].as_u64().unwrap())
            .sum::<u64>()
    );
    // With only a clean, non-dead category enabled the disabled dead findings don't leak in.
    let (v2, _, _) = scan_json(&t, &["--only", "duplicates"]);
    assert_eq!(v2["health"]["score"], 100);
    assert!(v2["health"]["notes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n.as_str().unwrap().contains("disabled by --only")));
}

#[test]
fn large_and_small_projects_with_the_same_rate_score_similarly() {
    let small = TempDir::new("health-small");
    clean_project(&small, 8);
    // One unreachable module in the small project.
    for i in 0..1 {
        small.write(
            &format!("src/orphan{i}.ts"),
            &format!("export function orphan{i}(a: number) {{\n  const x = a * {} + 1;\n  const y = x * 3 + 2;\n  return y - 4;\n}}\n", i * 7 + 5),
        );
    }
    let large = TempDir::new("health-large");
    clean_project(&large, 80);
    for i in 0..10 {
        large.write(
            &format!("src/orphan{i}.ts"),
            &format!("export function orphan{i}(a: number) {{\n  const x = a * {} + 1;\n  const y = x * 3 + 2;\n  return y - 4;\n}}\n", i * 7 + 5),
        );
    }
    let (vs, _, _) = scan_json(&small, &[]);
    let (vl, _, _) = scan_json(&large, &[]);
    let ss = vs["health"]["score"].as_u64().unwrap() as i64;
    let sl = vl["health"]["score"].as_u64().unwrap() as i64;
    assert!(ss < 100 && sl < 100);
    assert!(
        sl <= ss,
        "smoothing must not punish the large project: small={ss} large={sl}"
    );
    assert!(
        (ss - sl).abs() <= 12,
        "similar rates should score similarly: small={ss} large={sl}"
    );
}

#[test]
fn mixed_language_polyglot_scores_and_stays_deterministic() {
    let poly = fixtures().join("polyglot");
    let a = run(&["scan", poly.to_str().unwrap(), "--format", "json"]);
    let b = run(&[
        "scan",
        poly.to_str().unwrap(),
        "--format",
        "json",
        "--threads",
        "4",
    ]);
    assert_eq!(code(&a), 0, "{}", stderr(&a));
    assert_eq!(
        stdout(&a),
        stdout(&b),
        "JSON must be byte-identical across runs and thread counts"
    );
    let v = json(&a);
    let h = &v["health"];
    assert_eq!(h["status"], "scored");
    let score = h["score"].as_u64().unwrap();
    assert!(score < 100);
    let langs = h["inputs"]["languages"].as_object().unwrap();
    for lang in ["go", "java", "python"] {
        assert!(
            langs.get(lang).and_then(|x| x.as_u64()).unwrap_or(0) > 0,
            "{lang}"
        );
    }
    assert!(h["inputs"]["cycle_capable_modules"].as_u64().unwrap() > 0);
}

#[test]
fn diff_mode_health_reflects_current_tree() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = TempDir::new("health-diff");
    clean_project(&t, 3);
    git_init(&t.path);
    git_commit_all(&t.path, "base");
    t.write(
        "src/orphan.ts",
        "export function orphanValue(a: number, b: number) {\n  const x = a * 41 + b;\n  const y = x - 19;\n  return y * 3 + 7;\n}\n",
    );
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let v = json(&o);
    assert_eq!(v["mode"], "diff");
    let h = &v["health"];
    assert!(
        h["score"].as_u64().unwrap() < 100,
        "current tree has a new unreachable module"
    );
    assert_eq!(h["status"], "scored");
    // Scan of the same tree gives the same health object.
    let s = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    let sv = json(&s);
    assert_eq!(
        v["health"], sv["health"],
        "diff health must match a scan of the current tree"
    );
}

#[test]
fn markdown_text_and_prompt_render_the_health_score() {
    let t = TempDir::new("health-formats");
    clean_project(&t, 3);
    let md = stdout(&run_in(
        &t.path,
        &["scan", ".", "--format", "markdown"],
        &[],
    ));
    assert!(md.contains("## Health score"));
    assert!(md.contains("**100/100 · Grade A+ (Excellent)**"));
    assert!(md.contains("algorithm `health-v1.0`"));
    assert!(md.contains("| Category | Score | Grade | Weight | Contribution | Findings |"));
    assert!(md.contains("The health score is an indicator of the issues VibeLint can detect"));
    let txt = stdout(&run_in(
        &t.path,
        &["scan", ".", "--format", "text", "--no-color"],
        &[],
    ));
    assert!(txt.contains("Health: 100/100 (A+, Excellent) · algorithm health-v1.0"));
    assert!(txt.contains("dead"));
    assert!(txt.contains("contribution"));
    let compact = stdout(&run_in(
        &t.path,
        &["scan", ".", "--format", "compact", "--no-color"],
        &[],
    ));
    assert!(compact.contains("Health: 100/100 (A+, Excellent)"));
}

#[test]
fn insufficient_markdown_says_so_instead_of_100() {
    let t = TempDir::new("health-md-empty");
    t.write("notes.txt", "nothing\n");
    let md = stdout(&run_in(
        &t.path,
        &["scan", ".", "--format", "markdown"],
        &[],
    ));
    assert!(md.contains("**Insufficient data**"));
    assert!(!md.contains("**100/100"));
}
