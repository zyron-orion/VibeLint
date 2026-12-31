//! Tests for the composite GitHub Action: action.yml contract and the actual
//! behavior of scripts/action-run.sh against locally built binaries.

mod common;

use common::*;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn posix(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn find_bash() -> PathBuf {
    if cfg!(windows) {
        for candidate in [
            r"C:\Program Files\Git\bin\bash.exe",
            r"C:\Program Files\Git\usr\bin\bash.exe",
        ] {
            let p = PathBuf::from(candidate);
            if p.is_file() {
                return p;
            }
        }
        panic!("Git Bash is required to test the action script on Windows");
    }
    PathBuf::from("bash")
}

fn find_python() -> Option<&'static str> {
    for candidate in ["python3", "python"] {
        let ok = Command::new(candidate)
            .args(["-c", "import json,sys; sys.exit(0)"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            return Some(candidate);
        }
    }
    None
}

fn write_clean_project(dir: &Path) {
    let t = TempDir::new("unused");
    let _ = t;
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("vibelint.toml"), "entries = [\"src/main.ts\"]\n").unwrap();
    std::fs::write(
        dir.join("package.json"),
        "{ \"name\": \"action-fixture\", \"private\": true, \"dependencies\": {} }\n",
    )
    .unwrap();
    let mut imports = String::new();
    let mut calls = Vec::new();
    for i in 0..3 {
        std::fs::write(
            dir.join(format!("src/mod{i}.ts")),
            format!(
                "export function compute{i}(a: number, b: number) {{\n  const x = a * {a} + b;\n  const y = x * {b} + {i};\n  const z = y - x + {c};\n  if (z > {d}) {{\n    return z + {e};\n  }}\n  return z * 2 + {f};\n}}\n",
                a = i * 3 + 3,
                b = i * 5 + 7,
                c = i + 1,
                d = i * 11 + 10,
                e = i * 13 + 2,
                f = i * 17 + 4,
            ),
        )
        .unwrap();
        imports.push_str(&format!("import {{ compute{i} }} from \"./mod{i}\";\n"));
        calls.push(format!("compute{i}({i}, {})", i + 1));
    }
    std::fs::write(
        dir.join("src/main.ts"),
        format!(
            "{imports}const values = [{}];\nconsole.log(values.reduce((a, b) => a + b, 0));\n",
            calls.join(", ")
        ),
    )
    .unwrap();
}

fn write_orphan_project(dir: &Path) {
    write_clean_project(dir);
    std::fs::write(
        dir.join("src/orphan.ts"),
        "export function orphanValue(a: number, b: number) {\n  const x = a * 41 + b;\n  const y = x - 19;\n  return y * 3 + 7;\n}\n",
    )
    .unwrap();
}

struct ActionResult {
    output: Output,
    outputs: std::collections::BTreeMap<String, String>,
    summary: String,
}

impl ActionResult {
    fn code(&self) -> i32 {
        code(&self.output)
    }
    fn log(&self) -> String {
        format!("{}{}", stdout(&self.output), stderr(&self.output))
    }
    fn output(&self, key: &str) -> Option<&str> {
        self.outputs.get(key).map(|s| s.as_str())
    }
}

fn run_action(workspace: &Path, runner_temp: &Path, env: &[(&str, &str)]) -> ActionResult {
    let bash = find_bash();
    let script = repo_root().join("scripts/action-run.sh");
    let out_file = runner_temp.join(format!(
        "github-output-{}.txt",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let sum_file = out_file.with_extension("summary.md");
    std::fs::write(&out_file, "").unwrap();
    std::fs::write(&sum_file, "").unwrap();
    let mut cmd = Command::new(&bash);
    cmd.arg(posix(&script))
        .env("GITHUB_WORKSPACE", posix(workspace))
        .env("RUNNER_TEMP", posix(runner_temp))
        .env("RUNNER_OS", "Linux")
        .env("RUNNER_ARCH", "X64")
        .env("GITHUB_OUTPUT", posix(&out_file))
        .env("GITHUB_STEP_SUMMARY", posix(&sum_file))
        .env("INPUT_PATH", ".")
        .env("INPUT_MODE", "scan")
        .env("INPUT_BASE_PATH", "")
        .env("INPUT_FAIL_ON", "off")
        .env("INPUT_FORMAT", "html")
        .env("INPUT_UPLOAD_ARTIFACT", "true")
        .env("INPUT_PR_COMMENT", "false")
        .env("INPUT_ROAST", "false")
        .env("INPUT_LANG", "en")
        .env("INPUT_VIBELINT_BIN", posix(Path::new(bin())))
        .env_remove("INPUT_BASE")
        .env_remove("INPUT_MIN_HEALTH_SCORE")
        .env_remove("GITHUB_EVENT_NAME")
        .env_remove("GITHUB_BASE_REF")
        .env_remove("GITHUB_EVENT_PATH")
        .env_remove("EVENT_BEFORE")
        .env_remove("EVENT_BASE_SHA");
    for (k, v) in env {
        cmd.env(k, v);
    }
    let output = cmd.output().expect("run action-run.sh");
    let mut outputs = std::collections::BTreeMap::new();
    for line in std::fs::read_to_string(&out_file)
        .unwrap_or_default()
        .lines()
    {
        if let Some((k, v)) = line.split_once('=') {
            outputs.insert(k.to_string(), v.to_string());
        }
    }
    let summary = std::fs::read_to_string(&sum_file).unwrap_or_default();
    ActionResult {
        output,
        outputs,
        summary,
    }
}

// ---------------------------------------------------------------------------
// Schema and static contract checks
// ---------------------------------------------------------------------------

#[test]
fn action_yml_declares_contract_and_security_constraints() {
    let action = std::fs::read_to_string(repo_root().join("action.yml")).unwrap();
    assert!(action.contains("using: composite"));
    for input in [
        "path:",
        "mode:",
        "base:",
        "base-path:",
        "fail-on:",
        "min-health-score:",
        "roast:",
        "lang:",
        "format:",
        "upload-artifact:",
        "pr-comment:",
        "version:",
        "vibelint-bin:",
    ] {
        assert!(
            action.contains(&format!("  {input}")),
            "missing input {input}"
        );
    }
    for out in [
        "health-score:",
        "grade:",
        "total-findings:",
        "introduced-findings:",
        "dead-code-count:",
        "duplicate-count:",
        "complexity-count:",
        "analysis-status:",
        "report-path:",
    ] {
        assert!(action.contains(&format!("  {out}")), "missing output {out}");
    }
    assert!(
        !action.contains("pull_request_target"),
        "untrusted pull_request_target is forbidden"
    );
    assert!(
        action.contains("actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02"),
        "external action must be pinned to an immutable SHA"
    );
    // Expressions must be mapped through env, never interpolated into a shell run body.
    let run_lines: Vec<&str> = action.lines().filter(|l| l.contains("run:")).collect();
    for line in &run_lines {
        assert!(
            !line.contains("${{"),
            "run line must not interpolate expressions directly: {line}"
        );
    }
    assert!(action.contains("$GITHUB_ACTION_PATH/scripts/action-run.sh"));
    // No permissions block is declared here; job permissions stay with the caller (read-only by default).
    assert!(
        !action.contains("\npermissions:"),
        "the action must not declare its own permissions"
    );
    assert!(
        action.contains("pull-requests: write"),
        "the pr-comment input documents the required permission"
    );
    let runner = std::fs::read_to_string(repo_root().join("scripts/action-run.sh")).unwrap();
    assert!(runner.contains("EVENT_BASE_SHA"));
    assert!(
        runner.contains("fetch-depth: 0"),
        "shallow clone guidance must be explicit"
    );
    assert!(
        !runner.contains("git fetch"),
        "the action must not fetch remote history itself"
    );
    assert!(action.contains("compare"));
    assert!(action.contains("sarif"), "format input must document SARIF");
    assert!(action.contains("base-path"));
    assert!(runner.contains("INPUT_BASE_PATH"));
    assert!(runner.contains("sarif) EXT=\"sarif\""));
}

// ---------------------------------------------------------------------------
// Scan mode
// ---------------------------------------------------------------------------

#[test]
fn scan_mode_passes_clean_project_and_writes_outputs_and_summary() {
    if find_python().is_none() {
        panic!("python3 or python is required to test the action script");
    }
    let t = TempDir::new("action-clean");
    let ws = t.join("repo");
    let rt = t.join("runner");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&rt).unwrap();
    write_clean_project(&ws);
    let r = run_action(&ws, &rt, &[]);
    assert_eq!(r.code(), 0, "{}", r.log());
    assert_eq!(r.output("health-score"), Some("100"));
    assert_eq!(r.output("grade"), Some("A+"));
    assert_eq!(r.output("total-findings"), Some("0"));
    assert_eq!(r.output("introduced-findings"), Some("0"));
    assert_eq!(r.output("dead-code-count"), Some("0"));
    assert_eq!(r.output("duplicate-count"), Some("0"));
    assert_eq!(r.output("complexity-count"), Some("0"));
    assert_eq!(r.output("analysis-status"), Some("complete"));
    let report_path = r.output("report-path").unwrap();
    assert_eq!(report_path, ".vibelint-action/vibelint-report.html");
    let full = ws.join(report_path);
    assert!(full.is_file(), "report file missing at {}", full.display());
    let html = std::fs::read_to_string(&full).unwrap();
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("VibeLint"));
    assert!(r.summary.contains("## VibeLint"));
    assert!(r.summary.contains("| Health score | 100/100 |"));
    assert!(r.summary.contains("**Result: passed**"));
    assert!(r.summary.contains("Mode: `scan`"));
}

#[test]
fn markdown_and_json_report_formats_are_honored() {
    if find_python().is_none() {
        panic!("python3 or python is required");
    }
    let t = TempDir::new("action-formats");
    let ws = t.join("repo");
    let rt = t.join("runner");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&rt).unwrap();
    write_clean_project(&ws);
    let r = run_action(&ws, &rt, &[("INPUT_FORMAT", "markdown")]);
    assert_eq!(r.code(), 0, "{}", r.log());
    let path = r.output("report-path").unwrap().to_string();
    assert!(path.ends_with(".md"), "{path}");
    assert!(std::fs::read_to_string(ws.join(&path))
        .unwrap()
        .contains("## Health score"));

    let r = run_action(&ws, &rt, &[("INPUT_FORMAT", "json")]);
    assert_eq!(r.code(), 0, "{}", r.log());
    let path = r.output("report-path").unwrap().to_string();
    assert!(path.ends_with(".json"));
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(ws.join(&path)).unwrap()).unwrap();
    assert_eq!(v["health"]["score"], 100);
}

#[test]
fn fail_on_gate_fails_with_exit_1_and_still_writes_summary_and_outputs() {
    if find_python().is_none() {
        panic!("python3 or python is required");
    }
    let t = TempDir::new("action-failon");
    let ws = t.join("repo");
    let rt = t.join("runner");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&rt).unwrap();
    copy_dir(&fixtures().join("polyglot"), &ws.join("poly"));
    let r = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_PATH", "poly"),
            ("INPUT_FAIL_ON", "medium"),
            ("INPUT_FORMAT", "markdown"),
        ],
    );
    assert_eq!(r.code(), 1, "{}", r.log());
    assert!(r.summary.contains("**Result: failed**"));
    assert!(r.summary.contains("fail-on threshold (medium)"));
    assert_eq!(r.output("analysis-status"), Some("complete"));
    let total: u32 = r.output("total-findings").unwrap().parse().unwrap();
    assert!(total >= 11);
    assert_ne!(r.output("dead-code-count"), Some("0"));
    assert_ne!(r.output("duplicate-count"), Some("0"));
    let report = ws.join(r.output("report-path").unwrap());
    assert!(
        report.is_file(),
        "report must still be written when the gate fails"
    );
    assert!(std::fs::read_to_string(&report)
        .unwrap()
        .contains("## Health score"));
}

#[test]
fn health_score_gate_passes_above_and_fails_below_and_on_insufficient_data() {
    if find_python().is_none() {
        panic!("python3 or python is required");
    }
    let t = TempDir::new("action-healthgate");
    let ws = t.join("repo");
    let rt = t.join("runner");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&rt).unwrap();
    write_orphan_project(&ws);
    let clean = run_action(&ws, &rt, &[("INPUT_MIN_HEALTH_SCORE", "10")]);
    assert_eq!(clean.code(), 0, "{}", clean.log());
    let score: u32 = clean.output("health-score").unwrap().parse().unwrap();
    assert!(score < 100);

    let strict = run_action(
        &ws,
        &rt,
        &[("INPUT_MIN_HEALTH_SCORE", &(score + 1).to_string())],
    );
    assert_eq!(strict.code(), 1, "{}", strict.log());
    assert!(strict.summary.contains("below min-health-score"));
    assert_eq!(
        strict.output("health-score"),
        Some(score.to_string().as_str())
    );

    // Insufficient data must fail a health gate explicitly, not pass silently.
    let empty_ws = t.join("empty-repo");
    std::fs::create_dir_all(&empty_ws).unwrap();
    std::fs::write(empty_ws.join("README.md"), "nothing\n").unwrap();
    let insufficient = run_action(&empty_ws, &rt, &[("INPUT_MIN_HEALTH_SCORE", "50")]);
    assert_eq!(insufficient.code(), 1, "{}", insufficient.log());
    assert_eq!(insufficient.output("analysis-status"), Some("insufficient"));
    assert_eq!(insufficient.output("health-score"), Some(""));
    assert_eq!(insufficient.output("grade"), Some("n/a"));
    assert!(insufficient
        .summary
        .contains("insufficient analyzable data"));
    // Without a health gate, insufficient data alone is reported as a notice, not a failure.
    let no_gate = run_action(&empty_ws, &rt, &[]);
    assert_eq!(no_gate.code(), 0, "{}", no_gate.log());
    assert!(no_gate.summary.contains("n/a (insufficient data)"));
    assert!(no_gate.log().contains("insufficient analyzable data"));
}

#[test]
fn partial_analysis_exits_3_and_reports_partial_status() {
    if find_python().is_none() {
        panic!("python3 or python is required");
    }
    let t = TempDir::new("action-partial");
    let ws = t.join("repo");
    let rt = t.join("runner");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&rt).unwrap();
    write_clean_project(&ws);
    std::fs::write(ws.join("src/broken.ts"), [0xffu8, 0xfe, 0x00, 0xd8]).unwrap();
    let r = run_action(&ws, &rt, &[]);
    assert_eq!(r.code(), 3, "{}", r.log());
    assert_eq!(r.output("analysis-status"), Some("partial"));
    assert!(r.summary.contains("**Result: failed**"));
    assert!(r.summary.contains("partial"));
    let report = ws.join(r.output("report-path").unwrap());
    assert!(report.is_file());
}

#[test]
fn roast_and_language_inputs_reach_the_report() {
    if find_python().is_none() {
        panic!("python3 or python is required");
    }
    let t = TempDir::new("action-roast");
    let ws = t.join("repo");
    let rt = t.join("runner");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&rt).unwrap();
    write_clean_project(&ws);
    let r = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_FORMAT", "json"),
            ("INPUT_ROAST", "true"),
            ("INPUT_LANG", "fa"),
        ],
    );
    assert_eq!(r.code(), 0, "{}", r.log());
    let v: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(ws.join(r.output("report-path").unwrap())).unwrap(),
    )
    .unwrap();
    assert_eq!(v["roast"]["language"], "fa");
    assert_eq!(v["roast"]["category"], "clean");
}

// ---------------------------------------------------------------------------
// Diff mode
// ---------------------------------------------------------------------------

#[test]
fn diff_mode_introduced_findings_gate_and_base_resolution() {
    if !git_available() || find_python().is_none() {
        panic!("git and python are required to test the action");
    }
    let t = TempDir::new("action-diff");
    let ws = t.join("repo");
    let rt = t.join("runner");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&rt).unwrap();
    write_clean_project(&ws);
    git_init(&ws);
    git_commit_all(&ws, "base");
    let base_sha = git(&ws, &["rev-parse", "HEAD"]).trim().to_string();
    write_orphan_project(&ws);

    // Explicit base: one introduced finding, under medium threshold (DEAD001 is medium).
    let r = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_MODE", "diff"),
            ("INPUT_BASE", "HEAD"),
            ("INPUT_FAIL_ON", "high"),
            ("INPUT_FORMAT", "json"),
        ],
    );
    assert_eq!(r.code(), 0, "{}", r.log());
    assert_eq!(r.output("introduced-findings"), Some("1"));
    assert!(r.summary.contains("Mode: `diff` against `HEAD`"));
    let report = ws.join(r.output("report-path").unwrap());
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&report).unwrap()).unwrap();
    assert_eq!(v["health"]["status"], "scored");

    // Threshold at medium fails on the introduced medium finding.
    let r = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_MODE", "diff"),
            ("INPUT_BASE", "HEAD"),
            ("INPUT_FAIL_ON", "medium"),
        ],
    );
    assert_eq!(r.code(), 1, "{}", r.log());
    assert!(r.summary.contains("Introduced findings"));
    assert!(r.summary.contains("**Result: failed**"));

    // Auto-detected base on push events via EVENT_BEFORE.
    let r = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_MODE", "diff"),
            ("GITHUB_EVENT_NAME", "push"),
            ("EVENT_BEFORE", &base_sha),
        ],
    );
    assert_eq!(r.code(), 0, "{}", r.log());
    assert!(r
        .summary
        .contains(&format!("Mode: `diff` against `{base_sha}`")));

    // Missing base revision fails explicitly.
    let r = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_MODE", "diff"),
            ("INPUT_BASE", "0123456789abcdef0123456789abcdef01234567"),
        ],
    );
    assert_eq!(r.code(), 2, "{}", r.log());
    assert!(
        r.log().contains("not available in this local clone"),
        "{}",
        r.log()
    );

    // Pull request without a local base branch gives explicit fetch-depth guidance.
    let r = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_MODE", "diff"),
            ("GITHUB_EVENT_NAME", "pull_request"),
            ("GITHUB_BASE_REF", "main"),
        ],
    );
    assert_eq!(r.code(), 2, "{}", r.log());
    assert!(r.log().contains("fetch-depth: 0"), "{}", r.log());
}

#[test]
fn diff_mode_on_non_git_directory_fails_with_exit_2_and_summary() {
    if find_python().is_none() {
        panic!("python3 or python is required");
    }
    let t = TempDir::new("action-nogit");
    let ws = t.join("repo");
    let rt = t.join("runner");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&rt).unwrap();
    write_clean_project(&ws);
    let r = run_action(&ws, &rt, &[("INPUT_MODE", "diff"), ("INPUT_BASE", "HEAD")]);
    assert_eq!(r.code(), 2, "{}", r.log());
    assert_eq!(r.output("analysis-status"), Some("error"));
    assert!(r.summary.contains("Analysis failed"));
}

// ---------------------------------------------------------------------------
// Compare mode
// ---------------------------------------------------------------------------

fn add_extra_orphan(dir: &Path) {
    std::fs::write(
        dir.join("src/extra.ts"),
        "export function extraOrphan(name: string, times: number) {\n  let out = name;\n  for (let i = 0; i < times; i += 1) {\n    out = out + \"-\" + i;\n  }\n  return out;\n}\n",
    )
    .unwrap();
}

/// `snapshots/base` has one existing orphan; `snapshots/current` keeps it and
/// adds a second orphan file, so the comparison has one existing and one
/// introduced finding.
fn prepare_compare_repo(ws: &Path) {
    let base = ws.join("snapshots/base");
    let current = ws.join("snapshots/current");
    write_orphan_project(&base);
    copy_dir(&base, &current);
    add_extra_orphan(&current);
}

fn zip_directory_named(src: &Path, zip_path: &Path, wrapper: &str) {
    use std::io::Write as _;

    fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect(&p, out);
            } else if p.is_file() {
                out.push(p);
            }
        }
    }

    let file = std::fs::File::create(zip_path).unwrap();
    let mut zw = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut files = Vec::new();
    collect(src, &mut files);
    files.sort();
    for p in files {
        let rel = p
            .strip_prefix(src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        zw.start_file(format!("{wrapper}/{rel}"), opts).unwrap();
        zw.write_all(&std::fs::read(&p).unwrap()).unwrap();
    }
    zw.finish().unwrap();
}

#[test]
fn compare_mode_reports_metrics_and_gates_introduced_findings_only() {
    if find_python().is_none() {
        panic!("python3 or python is required to test the action");
    }
    let t = TempDir::new("action-compare");
    let ws = t.join("repo");
    let rt = t.join("runner");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&rt).unwrap();
    prepare_compare_repo(&ws);

    // One introduced and one pre-existing medium finding, gated at high: passes.
    let r = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_MODE", "compare"),
            ("INPUT_PATH", "snapshots/current"),
            ("INPUT_BASE_PATH", "snapshots/base"),
            ("INPUT_FORMAT", "json"),
            ("INPUT_FAIL_ON", "high"),
        ],
    );
    assert_eq!(r.code(), 0, "{}", r.log());
    assert_eq!(r.output("introduced-findings"), Some("1"));
    assert_eq!(r.output("total-findings"), Some("2"));
    assert_eq!(r.output("dead-code-count"), Some("2"));
    assert_eq!(r.output("duplicate-count"), Some("0"));
    assert_eq!(r.output("complexity-count"), Some("0"));
    assert_eq!(r.output("analysis-status"), Some("complete"));
    let score: u32 = r.output("health-score").unwrap().parse().unwrap();
    assert!(score < 100, "dead code should lower the score: {score}");
    assert_ne!(r.output("grade"), Some("n/a"));
    assert_eq!(
        r.output("report-path"),
        Some(".vibelint-action/vibelint-report.json")
    );
    assert!(r.summary.contains("Mode: `compare`"), "{}", r.summary);
    assert!(
        r.summary.contains("| Introduced findings | 1 |"),
        "{}",
        r.summary
    );
    assert!(r.summary.contains("| Added files | 1 |"), "{}", r.summary);
    assert!(r.summary.contains("| Removed files | 0 |"), "{}", r.summary);
    assert!(r.summary.contains("| Changed files | 0 |"), "{}", r.summary);
    assert!(
        r.summary.contains("| Fixed findings | 0 |"),
        "{}",
        r.summary
    );
    assert!(r.summary.contains("**Result: passed**"), "{}", r.summary);
    let report = ws.join(r.output("report-path").unwrap());
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&report).unwrap()).unwrap();
    assert_eq!(v["mode"], "compare");
    assert_eq!(v["base_revision"], "base -> current");
    assert_eq!(v["health"]["status"], "scored");
    assert_eq!(v["summary"]["introduced"], 1);
    assert_eq!(v["summary"]["existing"], 1);
    assert_eq!(v["summary"]["resolved"], 0);
    let cmp = &v["comparison"];
    assert_eq!(cmp["base_label"], "base");
    assert_eq!(cmp["current_label"], "current");
    assert_eq!(cmp["new_findings"], 1);
    assert_eq!(cmp["fixed_findings"], 0);
    assert_eq!(cmp["remaining_findings"], 1);
    assert_eq!(cmp["added_files"], 1);
    assert_eq!(cmp["removed_files"], 0);
    assert_eq!(cmp["changed_files"], 0);
    assert_eq!(cmp["added_paths"], serde_json::json!(["src/extra.ts"]));
    assert!(cmp["removed_paths"].as_array().unwrap().is_empty());
    assert!(cmp["changed_paths"].as_array().unwrap().is_empty());

    // The introduced medium finding trips a medium gate and still writes its report.
    let failed = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_MODE", "compare"),
            ("INPUT_PATH", "snapshots/current"),
            ("INPUT_BASE_PATH", "snapshots/base"),
            ("INPUT_FORMAT", "markdown"),
            ("INPUT_FAIL_ON", "medium"),
        ],
    );
    assert_eq!(failed.code(), 1, "{}", failed.log());
    assert_eq!(failed.output("introduced-findings"), Some("1"));
    assert_eq!(failed.output("analysis-status"), Some("complete"));
    assert_eq!(
        failed.output("report-path"),
        Some(".vibelint-action/vibelint-report.md")
    );
    assert!(
        failed.summary.contains("**Result: failed**"),
        "{}",
        failed.summary
    );
    assert!(
        failed.summary.contains("fail-on threshold (medium)"),
        "{}",
        failed.summary
    );
    assert!(ws.join(failed.output("report-path").unwrap()).is_file());

    // Existing findings alone never trip the compare gate, even at medium.
    let existing_only = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_MODE", "compare"),
            ("INPUT_PATH", "snapshots/current"),
            ("INPUT_BASE_PATH", "snapshots/current"),
            ("INPUT_FORMAT", "json"),
            ("INPUT_FAIL_ON", "medium"),
        ],
    );
    assert_eq!(existing_only.code(), 0, "{}", existing_only.log());
    assert_eq!(existing_only.output("introduced-findings"), Some("0"));
    assert_eq!(existing_only.output("total-findings"), Some("2"));
    assert!(
        existing_only.summary.contains("**Result: passed**"),
        "{}",
        existing_only.summary
    );
    assert!(
        existing_only
            .summary
            .contains("| Introduced findings | 0 |"),
        "{}",
        existing_only.summary
    );
    let eo: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(ws.join(existing_only.output("report-path").unwrap())).unwrap(),
    )
    .unwrap();
    assert_eq!(eo["summary"]["introduced"], 0);
    assert_eq!(eo["summary"]["existing"], 2);
    assert_eq!(eo["comparison"]["new_findings"], 0);
    assert_eq!(eo["comparison"]["remaining_findings"], 2);
    assert_eq!(eo["comparison"]["added_files"], 0);
    assert_eq!(eo["comparison"]["removed_files"], 0);
    assert_eq!(eo["comparison"]["changed_files"], 0);

    // Reversing the snapshots resolves a finding; fixed findings do not gate either.
    let reverse = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_MODE", "compare"),
            ("INPUT_PATH", "snapshots/base"),
            ("INPUT_BASE_PATH", "snapshots/current"),
            ("INPUT_FORMAT", "json"),
            ("INPUT_FAIL_ON", "medium"),
        ],
    );
    assert_eq!(reverse.code(), 0, "{}", reverse.log());
    assert_eq!(reverse.output("introduced-findings"), Some("0"));
    assert_eq!(reverse.output("total-findings"), Some("2"));
    assert!(
        reverse.summary.contains("| Removed files | 1 |"),
        "{}",
        reverse.summary
    );
    assert!(
        reverse.summary.contains("| Fixed findings | 1 |"),
        "{}",
        reverse.summary
    );
    let rv: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(ws.join(reverse.output("report-path").unwrap())).unwrap(),
    )
    .unwrap();
    assert_eq!(rv["summary"]["introduced"], 0);
    assert_eq!(rv["summary"]["resolved"], 1);
    assert_eq!(rv["comparison"]["new_findings"], 0);
    assert_eq!(rv["comparison"]["fixed_findings"], 1);
    assert_eq!(rv["comparison"]["added_files"], 0);
    assert_eq!(rv["comparison"]["removed_files"], 1);
    assert_eq!(
        rv["comparison"]["removed_paths"],
        serde_json::json!(["src/extra.ts"])
    );
}

#[test]
fn compare_mode_writes_sarif_and_accepts_archive_snapshots() {
    if find_python().is_none() {
        panic!("python3 or python is required to test the action");
    }
    let t = TempDir::new("action-compare-sarif");
    let ws = t.join("repo");
    let rt = t.join("runner");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&rt).unwrap();
    prepare_compare_repo(&ws);

    let r = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_MODE", "compare"),
            ("INPUT_PATH", "snapshots/current"),
            ("INPUT_BASE_PATH", "snapshots/base"),
            ("INPUT_FORMAT", "sarif"),
        ],
    );
    assert_eq!(r.code(), 0, "{}", r.log());
    assert_eq!(r.output("introduced-findings"), Some("1"));
    assert_eq!(
        r.output("report-path"),
        Some(".vibelint-action/vibelint-report.sarif")
    );
    assert!(r.summary.contains("Mode: `compare`"), "{}", r.summary);
    assert!(
        r.summary
            .contains("Report: `.vibelint-action/vibelint-report.sarif`"),
        "{}",
        r.summary
    );
    let report = ws.join(r.output("report-path").unwrap());
    let sarif: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&report).unwrap()).unwrap();
    assert!(sarif["$schema"].as_str().unwrap().contains("sarif-2.1.0"));
    assert_eq!(sarif["version"], "2.1.0");
    let run = &sarif["runs"][0];
    assert_eq!(run["tool"]["driver"]["name"], "VibeLint");
    assert_eq!(run["tool"]["driver"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(run["automationDetails"]["id"], "vibelint/compare");
    let results = run["results"].as_array().unwrap();
    assert_eq!(results.len(), 2);
    let states: std::collections::BTreeSet<&str> = results
        .iter()
        .filter_map(|r| r["baselineState"].as_str())
        .collect();
    let expected: std::collections::BTreeSet<&str> = ["new", "unchanged"].into_iter().collect();
    assert_eq!(states, expected);
    let new_result = results
        .iter()
        .find(|r| r["baselineState"] == "new")
        .unwrap();
    assert_eq!(new_result["ruleId"], "DEAD001");
    assert_eq!(new_result["level"], "warning");
    assert_eq!(
        new_result["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "src/extra.ts"
    );
    assert!(new_result["partialFingerprints"]["vibelint/v1"].is_string());
    let raw_sarif = std::fs::read_to_string(&report).unwrap();
    assert!(
        !raw_sarif.contains("orphanValue"),
        "SARIF must not embed source snippets"
    );

    // Archives are accepted for both snapshots without Git.
    let snapshots = ws.join("snapshots");
    let base_zip = snapshots.join("base.zip");
    let current_zip = snapshots.join("current.zip");
    zip_directory_named(&snapshots.join("base"), &base_zip, "snapshot");
    zip_directory_named(&snapshots.join("current"), &current_zip, "snapshot");
    let archived = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_MODE", "compare"),
            ("INPUT_PATH", "snapshots/current.zip"),
            ("INPUT_BASE_PATH", "snapshots/base.zip"),
            ("INPUT_FORMAT", "json"),
            ("INPUT_FAIL_ON", "medium"),
        ],
    );
    assert_eq!(archived.code(), 1, "{}", archived.log());
    assert_eq!(archived.output("introduced-findings"), Some("1"));
    assert_eq!(archived.output("total-findings"), Some("2"));
    let v: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(ws.join(archived.output("report-path").unwrap())).unwrap(),
    )
    .unwrap();
    assert_eq!(v["mode"], "compare");
    assert_eq!(v["base_revision"], "base.zip -> current.zip");
    assert_eq!(v["summary"]["introduced"], 1);
    assert_eq!(v["summary"]["existing"], 1);
    assert_eq!(v["comparison"]["added_files"], 1);
    assert_eq!(
        v["comparison"]["added_paths"],
        serde_json::json!(["src/extra.ts"])
    );
    assert_eq!(v["comparison"]["new_findings"], 1);
    assert_eq!(v["comparison"]["remaining_findings"], 1);
    assert!(!serde_json::to_string(&v)
        .unwrap()
        .contains("vibelint-archive-"));
}

#[test]
fn compare_mode_requires_a_safe_base_path_inside_the_workspace() {
    if find_python().is_none() {
        panic!("python3 or python is required to test the action");
    }
    let t = TempDir::new("action-compare-paths");
    let ws = t.join("repo");
    let rt = t.join("runner");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&rt).unwrap();
    prepare_compare_repo(&ws);
    let outside = t.join("outside");
    write_clean_project(&outside);

    // Missing base-path is rejected before any analysis or report directory.
    let missing = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_MODE", "compare"),
            ("INPUT_PATH", "snapshots/current"),
        ],
    );
    assert_eq!(missing.code(), 2, "{}", missing.log());
    assert!(
        missing
            .log()
            .contains("base-path is required in compare mode"),
        "{}",
        missing.log()
    );
    assert!(missing.log().contains("::error::"), "{}", missing.log());
    assert!(!ws.join(".vibelint-action").exists());

    let invalid = [
        ("../outside", "'..' is not allowed"),
        ("snapshots/../../outside", "'..' is not allowed"),
        ("/etc", "Pass a path relative to the repository root"),
        ("C:/Windows", "Pass a path relative to the repository root"),
        (
            "\\\\server\\share",
            "Pass a path relative to the repository root",
        ),
        ("does-not-exist", "does not exist in the repository"),
        ("base\ncurrent", "control characters are not allowed"),
    ];
    for (raw, expected) in invalid {
        let r = run_action(
            &ws,
            &rt,
            &[
                ("INPUT_MODE", "compare"),
                ("INPUT_PATH", "snapshots/current"),
                ("INPUT_BASE_PATH", raw),
            ],
        );
        assert_eq!(
            r.code(),
            2,
            "base-path {raw:?} must be rejected:\n{}",
            r.log()
        );
        assert!(
            r.log().contains(expected),
            "base-path {raw:?} error:\n{}",
            r.log()
        );
        assert!(
            !ws.join(".vibelint-action").exists(),
            "no run should happen for base-path {raw:?}"
        );
    }

    // A symlink inside the repository that points outside is rejected too.
    let link = ws.join("linked-base");
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(&outside, &link).is_ok();
    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_dir(&outside, &link).is_ok();
    #[cfg(not(any(unix, windows)))]
    let linked = false;
    if linked {
        let r = run_action(
            &ws,
            &rt,
            &[
                ("INPUT_MODE", "compare"),
                ("INPUT_PATH", "snapshots/current"),
                ("INPUT_BASE_PATH", "linked-base"),
            ],
        );
        assert_eq!(r.code(), 2, "{}", r.log());
        assert!(
            r.log()
                .contains("resolves outside the repository workspace"),
            "{}",
            r.log()
        );
        assert!(!ws.join(".vibelint-action").exists());
        let _ = std::fs::remove_dir(&link);
    }

    // A regular non-archive file is accepted by input validation and then
    // rejected by VibeLint's snapshot loader with an explicit error.
    let regular = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_MODE", "compare"),
            ("INPUT_PATH", "snapshots/current/package.json"),
            ("INPUT_BASE_PATH", "snapshots/base"),
        ],
    );
    assert_eq!(regular.code(), 2, "{}", regular.log());
    assert_eq!(regular.output("analysis-status"), Some("error"));
    assert_eq!(regular.output("report-path"), Some(""));

    // base-path is ignored outside compare mode.
    let ignored = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_PATH", "snapshots/current"),
            ("INPUT_MODE", "scan"),
            ("INPUT_BASE_PATH", "../outside"),
        ],
    );
    assert_eq!(ignored.code(), 0, "{}", ignored.log());
    assert!(ws
        .join("snapshots/current/.vibelint-action/vibelint-report.html")
        .is_file());
}

// ---------------------------------------------------------------------------
// Input validation, untrusted content and PR comments
// ---------------------------------------------------------------------------

#[test]
fn invalid_inputs_are_rejected_with_exit_2() {
    if find_python().is_none() {
        panic!("python3 or python is required");
    }
    let t = TempDir::new("action-invalid");
    let ws = t.join("repo");
    let rt = t.join("runner");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&rt).unwrap();
    write_clean_project(&ws);
    let cases: Vec<Vec<(&str, &str)>> = vec![
        vec![("INPUT_MODE", "frobnicate")],
        vec![("INPUT_FAIL_ON", "critical")],
        vec![("INPUT_FORMAT", "xml")],
        vec![("INPUT_LANG", "de")],
        vec![("INPUT_ROAST", "yes")],
        vec![("INPUT_PR_COMMENT", "maybe")],
        vec![("INPUT_UPLOAD_ARTIFACT", "1")],
        vec![("INPUT_MIN_HEALTH_SCORE", "101")],
        vec![("INPUT_MIN_HEALTH_SCORE", "abc")],
        vec![("INPUT_MIN_HEALTH_SCORE", "-1")],
        vec![("INPUT_PATH", "../outside")],
        vec![("INPUT_PATH", "/etc")],
        vec![("INPUT_PATH", "does-not-exist")],
        vec![("INPUT_BASE", "--upload-pack=touch /tmp/pwned")],
        vec![("INPUT_BASE", "HEAD; rm -rf /")],
        vec![("INPUT_MODE", "diff"), ("INPUT_BASE", "-h")],
    ];
    for env in cases {
        let r = run_action(&ws, &rt, &env);
        assert_eq!(
            r.code(),
            2,
            "input {env:?} should be rejected with exit 2:\n{}",
            r.log()
        );
        assert!(
            r.log().contains("::error::"),
            "validation error must be annotated: {}",
            r.log()
        );
        assert!(
            !ws.join(".vibelint-action").exists(),
            "no run should happen for {env:?}"
        );
    }
    // Unsupported runner fails explicitly instead of pretending to work.
    let r = run_action(&ws, &rt, &[("RUNNER_OS", "Windows")]);
    assert_eq!(r.code(), 2);
    assert!(r.log().contains("unsupported runner OS"), "{}", r.log());
    let r = run_action(&ws, &rt, &[("RUNNER_ARCH", "ARM64")]);
    assert_eq!(r.code(), 2);
    assert!(
        r.log().contains("unsupported runner architecture"),
        "{}",
        r.log()
    );
}

#[test]
fn untrusted_repository_content_is_not_interpolated_into_summary() {
    if find_python().is_none() {
        panic!("python3 or python is required");
    }
    let t = TempDir::new("action-untrusted");
    let ws = t.join("repo");
    let rt = t.join("runner");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&rt).unwrap();
    write_clean_project(&ws);
    // A hostile file name and path: the action summary only uses numeric/enum values.
    let hostile = "src/evil_[click](x)_dead.ts";
    std::fs::write(
        ws.join(hostile),
        "export function evil(a: number) {\n  return a + 1;\n}\n",
    )
    .unwrap();
    let r = run_action(&ws, &rt, &[("INPUT_FORMAT", "markdown")]);
    assert_eq!(r.code(), 0, "{}", r.log());
    assert!(
        !r.summary.contains("evil_"),
        "summary leaked repository text: {}",
        r.summary
    );
    assert!(
        !r.summary.contains("[click]"),
        "summary leaked repository text: {}",
        r.summary
    );
    assert!(r.summary.contains("Dead code"));
    // The generated report file keeps repository text as data (no raw HTML injection).
    let report = std::fs::read_to_string(ws.join(r.output("report-path").unwrap())).unwrap();
    assert!(!report.contains("<script>alert(1)</script"));
}

#[test]
fn pr_comment_is_opt_in_and_skips_gracefully_without_events_or_permissions() {
    if find_python().is_none() {
        panic!("python3 or python is required");
    }
    let t = TempDir::new("action-prcomment");
    let ws = t.join("repo");
    let rt = t.join("runner");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&rt).unwrap();
    write_clean_project(&ws);

    // Opted in on a non-PR event: analysis still passes, comment is skipped with a note.
    let r = run_action(&ws, &rt, &[("INPUT_PR_COMMENT", "true")]);
    assert_eq!(r.code(), 0, "{}", r.log());
    assert!(r.log().contains("not a pull_request event"), "{}", r.log());

    // Opted in on a PR event with a fake `gh` that fails (permission denied / forked PR).
    let fake_bin = t.join("fakebin");
    std::fs::create_dir_all(&fake_bin).unwrap();
    std::fs::write(
        fake_bin.join("gh"),
        "#!/bin/sh\ncase \"$*\" in *issues/*/comments*) echo 'gh: Resource not accessible by integration' >&2; exit 1;; esac\nexit 0\n",
    )
    .unwrap();
    let event = t.join("event.json");
    std::fs::write(&event, "{ \"pull_request\": { \"number\": 42 } }").unwrap();
    let mut path_env = format!(
        "{}:{}",
        posix(&fake_bin),
        std::env::var("PATH").unwrap_or_default()
    );
    if cfg!(windows) {
        // Git Bash expects POSIX-style PATH entries for the fake script; keep both separator styles for python/git.
        path_env = format!("{};{}", posix(&fake_bin), path_env);
    }
    let r = run_action(
        &ws,
        &rt,
        &[
            ("INPUT_PR_COMMENT", "true"),
            ("GITHUB_EVENT_NAME", "pull_request"),
            ("GITHUB_EVENT_PATH", &posix(&event)),
            ("GITHUB_REPOSITORY", "example/repo"),
            ("PATH", &path_env),
        ],
    );
    assert_eq!(
        r.code(),
        0,
        "permission failure must not change the analysis result:\n{}",
        r.log()
    );
    assert!(
        r.log().contains("PR comment could not be posted")
            || r.log().contains("gh CLI is not available"),
        "expected a graceful comment warning:\n{}",
        r.log()
    );
    assert!(
        r.log().contains("Analysis results are unaffected"),
        "{}",
        r.log()
    );
}
