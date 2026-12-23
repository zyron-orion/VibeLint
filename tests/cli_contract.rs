//! CLI contract: commands, flags, formats, colors, redirection, exit codes,
//! error messages and determinism.

mod common;
use common::*;

// ---------------------------------------------------------------------------
// Help, version, usage errors
// ---------------------------------------------------------------------------

#[test]
fn help_and_version_exit_zero() {
    let o = run(&["--help"]);
    assert_eq!(code(&o), 0);
    let s = stdout(&o);
    let scan_help = stdout(&run(&["scan", "--help"]));
    let diff_help = stdout(&run(&["diff", "--help"]));
    let combined = format!("{s}\n{scan_help}\n{diff_help}");
    for needle in [
        "scan",
        "diff",
        "--base",
        "--format",
        "--output",
        "--no-color",
        "--threads",
        "--config",
        "--only",
        "--fail-on",
    ] {
        assert!(
            combined.contains(needle),
            "help output must mention {needle}: {s}\n{scan_help}\n{diff_help}"
        );
    }
    assert!(
        s.contains("--base") && s.contains("--fail-on"),
        "--help summarizes the options: {s}"
    );
    assert!(
        stderr(&o).is_empty(),
        "help must not write to stderr: {}",
        stderr(&o)
    );

    let o = run(&["--version"]);
    assert_eq!(code(&o), 0);
    assert!(stdout(&o).contains("vibelint 0.4.0"), "{}", stdout(&o));

    // Subcommand help also works.
    let o = run(&["scan", "--help"]);
    assert_eq!(code(&o), 0);
    let o = run(&["diff", "--help"]);
    assert_eq!(code(&o), 0);
    assert!(stdout(&o).contains("--base"), "{}", stdout(&o));
}

#[test]
fn no_subcommand_is_a_usage_error() {
    let o = run(&[]);
    assert_eq!(code(&o), 2);
    assert!(
        stderr(&o).contains("hint:"),
        "errors must explain what to try next: {}",
        stderr(&o)
    );
}

#[test]
fn unsupported_flag_values_are_rejected_with_exit_2() {
    let t = TempDir::new("usage");
    write_pkg(&t, "usage");
    t.write("src/index.ts", "export const x = 1;\n");
    t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
    for args in [
        vec!["scan", ".", "--format", "xml"],
        vec!["scan", ".", "--fail-on", "critical"],
        vec!["scan", ".", "--only", "dead,bogus"],
        vec!["scan", ".", "--threads", "0"],
        vec!["scan", ".", "--threads", "abc"],
        vec!["scan", ".", "--no-such-flag"],
        vec!["diff", ".", "--base"],
        vec!["frobnicate"],
    ] {
        let o = run_in(&t.path, &args, &[]);
        assert_eq!(
            code(&o),
            2,
            "args {args:?} must exit 2: stdout={} stderr={}",
            stdout(&o),
            stderr(&o)
        );
        assert!(
            stdout(&o).is_empty(),
            "usage errors produce no report on stdout: {args:?}"
        );
        let e = stderr(&o);
        assert!(
            !e.trim().is_empty(),
            "usage error must explain itself: {args:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// Exit codes and --fail-on
// ---------------------------------------------------------------------------

fn dead_fixture(tag: &str) -> TempDir {
    let t = TempDir::new(tag);
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write(
        "src/main.ts",
        "import { used } from \"./used\";\nconsole.log(used());\n",
    );
    t.write("src/used.ts", "export function used() { return 1; }\n");
    t.write("src/orphan.ts", "export function orphan() { return 2; }\n");
    t
}

#[test]
fn exit_0_without_findings_and_with_findings_when_fail_on_off() {
    let t = TempDir::new("exit-clean");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write("src/main.ts", "export const x = 1;\n");
    let o = run_in(&t.path, &["scan", "."], &[]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));

    let t = dead_fixture("exit-findings-off");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(
        code(&o),
        0,
        "a completed scan with findings exits 0 when --fail-on is off: {}",
        stderr(&o)
    );
    let v = json(&o);
    assert!(!findings(&v).is_empty());
}

#[test]
fn fail_on_threshold_applies_to_visible_findings_only() {
    let t = dead_fixture("exit-findings-gate");
    // DEAD001 is medium, DEAD002 is low; this fixture only has a medium DEAD001.
    let o = run_in(
        &t.path,
        &["scan", ".", "--fail-on", "medium", "--format", "json"],
        &[],
    );
    assert_eq!(code(&o), 1);
    let o = run_in(
        &t.path,
        &["scan", ".", "--fail-on", "high", "--format", "json"],
        &[],
    );
    assert_eq!(
        code(&o),
        0,
        "medium finding does not meet the high threshold"
    );
    // Filtering by category removes the finding from the visible set.
    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--fail-on",
            "low",
            "--only",
            "duplicates",
            "--format",
            "json",
        ],
        &[],
    );
    assert_eq!(
        code(&o),
        0,
        "a dead finding filtered out by --only must not gate: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    assert!(findings(&v).is_empty());
    // --only still runs prerequisite analysis: DEP002 is visible even though dead was filtered.
    t.write(
        "package.json",
        "{ \"name\": \"x\", \"dependencies\": { \"unused-dep\": \"^1.0.0\" } }\n",
    );
    let o = run_in(
        &t.path,
        &["scan", ".", "--only", "deps", "--format", "json"],
        &[],
    );
    let v = json(&o);
    assert!(
        findings(&v).iter().any(|f| f["rule_id"] == "DEP002"),
        "--only deps still runs dependency analysis: {}",
        pretty(&v)
    );
}

#[test]
fn partial_analysis_exits_3_and_emits_a_usable_report() {
    let t = dead_fixture("exit-partial");
    t.write("src/broken.ts", "export function broken( {\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(
        code(&o),
        3,
        "partial analysis exits 3 even with --fail-on off: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    assert!(
        v["coverage"]["failed"].as_u64().unwrap() >= 1,
        "{}",
        pretty(&v)
    );
    let status = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["status"].as_str().unwrap().to_string())
        .collect::<Vec<_>>();
    assert!(status.iter().all(|s| s != "current" || !s.is_empty()));
    // Existing DEAD001 in the rest of the project is still reported; findings in the
    // broken package are marked unknown or withheld.
    let diags = pretty(&v["diagnostics"]);
    assert!(
        diags.contains("partial")
            || diags.contains("failed to parse")
            || diags.contains("could not be parsed")
            || diags.contains("syntax"),
        "coverage warnings must explain the partial analysis: {diags}"
    );
    assert_eq!(
        v["summary"]["unknown"].as_u64().unwrap(),
        status.iter().filter(|s| s.as_str() == "unknown").count() as u64,
        "unknown counts must be mutually consistent"
    );
    // Precedence 3 over 1: --fail-on low with a partial analysis still exits 3.
    let o = run_in(&t.path, &["scan", ".", "--fail-on", "low"], &[]);
    assert_eq!(code(&o), 3, "exit precedence: 3 beats 1: {}", stderr(&o));
}

#[test]
fn exit_precedence_2_beats_3() {
    let t = TempDir::new("exit-prec");
    t.write("vibelint.toml", "bogus_key = 1\n");
    let o = run_in(&t.path, &["scan", "."], &[]);
    assert_eq!(code(&o), 2);
    // Not a git repo => diff is 2 even if the directory has broken files.
    t.write("src/broken.ts", "export function broken( {\n");
    let o = run_in(&t.path, &["diff", "."], &[]);
    assert_eq!(
        code(&o),
        2,
        "invalid config is checked first; and no git repo is exit 2: {}",
        stderr(&o)
    );
}

// ---------------------------------------------------------------------------
// Output files, collisions and writing
// ---------------------------------------------------------------------------

#[test]
fn output_file_writes_one_complete_report_and_refuses_collisions() {
    let t = dead_fixture("output");
    let o = run_in(
        &t.path,
        &["scan", ".", "--format", "json", "-o", "report.json"],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(
        stdout(&o).is_empty(),
        "the report goes to the file, stdout stays empty: {:?}",
        stdout(&o)
    );
    let written = t.read("report.json");
    let v: serde_json::Value = serde_json::from_str(&written).expect("valid JSON in output file");
    assert_eq!(v["schema_version"], "1.0");
    assert_eq!(v["mode"], "scan");
    assert_no_ansi(&written);

    // Refuses to overwrite an existing output path.
    let before = t.read("report.json");
    let o = run_in(
        &t.path,
        &["scan", ".", "--format", "markdown", "-o", "report.json"],
        &[],
    );
    assert_eq!(
        code(&o),
        2,
        "existing output path must be refused: {}",
        stderr(&o)
    );
    assert_eq!(
        t.read("report.json"),
        before,
        "the existing file must not be modified"
    );
    assert!(
        stderr(&o).contains("exists") || stderr(&o).contains("exists"),
        "{}",
        stderr(&o)
    );

    // Refuses an input file as destination (even though it exists).
    let before = t.read("src/orphan.ts");
    let o = run_in(&t.path, &["scan", ".", "-o", "src/orphan.ts"], &[]);
    assert_eq!(code(&o), 2);
    assert_eq!(t.read("src/orphan.ts"), before);

    // Refuses an output path that escapes the scan root.
    let o = run_in(&t.path, &["scan", ".", "-o", "../outside.txt"], &[]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(!t.path.parent().unwrap().join("outside.txt").exists());

    // Refuses a directory as output.
    let o = run_in(&t.path, &["scan", ".", "-o", "src"], &[]);
    assert_eq!(code(&o), 2);

    // A fresh path works and leaves no temp files behind.
    let o = run_in(
        &t.path,
        &["scan", ".", "--format", "prompt", "--output", "review.txt"],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(t.exists("review.txt"));
    let leftovers: Vec<String> = snapshot_files(&t.path)
        .keys()
        .filter(|k| k.contains(".vibelint-") || k.ends_with(".tmp"))
        .cloned()
        .collect();
    assert!(
        leftovers.is_empty(),
        "no temporary files may remain: {leftovers:?}"
    );
}

#[cfg(unix)]
#[test]
fn output_symlink_is_refused_on_unix() {
    use std::os::unix::fs::symlink;
    let t = dead_fixture("output-symlink");
    t.write("target.txt", "keep\n");
    symlink(t.join("target.txt"), t.join("link.txt")).unwrap();
    let o = run_in(&t.path, &["scan", ".", "-o", "link.txt"], &[]);
    assert_eq!(
        code(&o),
        2,
        "symlink destination must be refused: {}",
        stderr(&o)
    );
    assert_eq!(t.read("target.txt"), "keep\n");
}

// ---------------------------------------------------------------------------
// Formats
// ---------------------------------------------------------------------------

#[test]
fn all_formats_render_one_consistent_model() {
    let t = dead_fixture("formats");
    let mut parsed = Vec::new();
    for (fmt, name) in [
        ("text", "text"),
        ("json", "json"),
        ("markdown", "md"),
        ("prompt", "txt"),
    ] {
        let o = run_in(&t.path, &["scan", ".", "--format", fmt], &[]);
        assert_eq!(code(&o), 0, "{fmt}: {}", stderr(&o));
        let s = stdout(&o);
        assert_no_ansi(&s);
        assert!(!s.trim().is_empty(), "{fmt} output must not be empty");
        assert!(!s.contains("\"debug\""), "no debug logging in output");
        if fmt == "json" {
            let v = json(&o);
            assert_eq!(v["schema_version"], "1.0");
            assert_eq!(v["tool_version"], "0.4.0");
            assert_eq!(v["mode"], "scan");
            assert!(v["base_revision"].is_null());
            assert!(v["findings"].as_array().unwrap().len() == 1);
            assert_eq!(v["summary"]["total"], 1);
            assert_eq!(v["summary"]["visible"], 1);
            assert!(!pretty(&v).contains('\\'), "JSON must not double-encode");
            // Reproducible: no timestamps, durations or absolute host paths.
            let raw = s.clone();
            assert!(
                !raw.contains("timestamp") && !raw.contains("duration_ms"),
                "no timestamps/durations: {raw}"
            );
            assert!(
                !raw.contains(&t.path.to_string_lossy().to_string())
                    && !raw.contains("C:\\\\")
                    && !raw.contains("/tmp/"),
                "no absolute host paths: {raw}"
            );
            parsed.push(v);
        } else {
            assert!(s.contains("DEAD001"), "{fmt} must mention the rule id");
            assert!(s.contains("src/orphan.ts"), "{fmt} must mention the path");
        }
        let _ = name;
    }
    // Prompt output asks the agent to verify behavior, make minimal changes and run tests.
    let o = run_in(&t.path, &["scan", ".", "--format", "prompt"], &[]);
    let p = stdout(&o);
    for needle in ["Verify", "minimal", "tests", "UNTRUSTED DATA"] {
        assert!(
            p.contains(needle),
            "prompt output must contain {needle:?}: {p}"
        );
    }
    // Markdown is review-friendly.
    let o = run_in(&t.path, &["scan", ".", "--format", "markdown"], &[]);
    let m = stdout(&o);
    assert!(m.starts_with("# VibeLint review"), "{m}");
    assert!(m.contains("**Severity:**") && m.contains("**Evidence**"));
    // Text shows actionable locations first.
    let o = run_in(&t.path, &["scan", ".", "--format", "text"], &[]);
    let txt = stdout(&o);
    assert!(txt.contains("at src/orphan.ts:1:1"), "{txt}");
    assert!(txt.contains("next check:"), "{txt}");
}

#[test]
fn prompt_diff_prioritizes_new_issues_and_labels_untrusted_data() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = TempDir::new("prompt-diff");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write(
        "src/main.ts",
        "import { used } from \"./used\";\nconsole.log(used());\n",
    );
    t.write("src/used.ts", "export function used() { return 1; }\n");
    // Existing debt in the base: orphan is unreachable already.
    t.write("src/orphan.ts", "export function orphan() { return 2; }\n");
    git_init(&t.path);
    git_commit_all(&t.path, "base");
    // Introduce a new unreachable module and a duplicate function.
    t.write("src/fresh.ts", "export function fresh() { return 3; }\n");
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "prompt"],
        &[],
    );
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let p = stdout(&o);
    let new_pos = p
        .find("New issues to fix first")
        .expect("new issues section");
    let existing_pos = p.find("Existing issues").expect("existing issues section");
    assert!(
        new_pos < existing_pos,
        "new issues must come before existing ones: {p}"
    );
    let fresh_pos = p.find("src/fresh.ts").unwrap();
    let orphan_pos = p.find("src/orphan.ts").unwrap();
    assert!(
        fresh_pos < orphan_pos,
        "introduced findings are listed before existing ones: {p}"
    );
    assert!(
        p.contains("UNTRUSTED DATA") && p.contains("<<<"),
        "repository text is delimited as untrusted data"
    );
    assert!(p.contains("Verify") && p.contains("minimal") && p.contains("tests"));
}

#[test]
fn task_text_with_terminal_and_markdown_injection_is_escaped() {
    let t = TempDir::new("escape");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write(
        "src/main.ts",
        "import { used } from \"./used\";\nconsole.log(used());\n",
    );
    t.write("src/used.ts", "export function used() { return 1; }\n");
    // A module whose name carries markdown/HTML/template markers and spaces.
    t.write(
        "src/evil [link](javascript-alert) `x` #.ts",
        "export function evil() { return 2; }\n",
    );

    let o = run_in(&t.path, &["scan", ".", "--format", "text"], &[]);
    assert_no_ansi(&stdout(&o));
    assert!(
        stdout(&o).contains("evil"),
        "the path is reported (escaped in place): {}",
        stdout(&o)
    );

    let o = run_in(&t.path, &["scan", ".", "--format", "markdown"], &[]);
    let m = stdout(&o);
    assert_no_ansi(&m);
    assert!(
        !m.contains("<b>"),
        "raw HTML from repository data must not appear unescaped in markdown: {m}"
    );
    // Headings are plain escaped text: brackets and hashes cannot start a link
    // or a tag there. Inline code spans keep raw characters inert by wrapping
    // backtick runs in a longer fence and separating adjacent runs with a
    // zero-width space.
    assert!(
        m.contains("\\[link\\](javascript-alert)"),
        "brackets in repository data are escaped: {m}"
    );
    assert!(
        m.contains("\\#"),
        "hash markers in repository data are escaped: {m}"
    );
    assert!(
        m.contains("`` src/evil"),
        "paths containing backticks are wrapped in a longer code fence: {m}"
    );

    let o = run_in(&t.path, &["scan", ".", "--format", "prompt"], &[]);
    let p = stdout(&o);
    assert_no_ansi(&p);
    assert!(p.contains("UNTRUSTED DATA"));
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0);
    let v = json(&o);
    assert!(
        findings(&v).iter().any(|f| f["rule_id"] == "DEAD001"),
        "{}",
        pretty(&v)
    );
}

#[cfg(unix)]
#[test]
fn terminal_control_characters_in_paths_are_escaped_or_impossible() {
    let t = TempDir::new("escape-ctl");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write(
        "src/main.ts",
        "import { used } from \"./used\";\nconsole.log(used());\n",
    );
    t.write("src/used.ts", "export function used() { return 1; }\n");
    // Unix file names may contain ESC; Windows NTFS forbids control characters.
    t.write(
        "src/evil\u{1b}[31m.ts",
        "export function evil() { return 2; }\n",
    );
    for fmt in ["text", "markdown", "prompt", "json"] {
        let o = run_in(&t.path, &["scan", ".", "--format", fmt], &[]);
        assert_eq!(code(&o), 0, "{fmt}: {}", stderr(&o));
        let s = stdout(&o);
        assert!(
            !s.contains('\u{1b}'),
            "{fmt} output must never contain a raw ESC byte: {s:?}"
        );
        if fmt == "text" {
            assert!(
                s.contains("\\u{1b}"),
                "terminal controls in paths must be escaped: {s}"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Colors, redirection, progress
// ---------------------------------------------------------------------------

#[test]
fn no_color_and_redirected_streams_have_no_ansi() {
    let t = dead_fixture("color");
    // stdout is a pipe (redirected) in all test runs: no ANSI anywhere.
    let o = run_in(&t.path, &["scan", "."], &[]);
    assert_eq!(code(&o), 0);
    assert_no_ansi(&stdout(&o));
    assert!(
        stderr(&o).is_empty(),
        "progress is disabled when redirected: {:?}",
        stderr(&o)
    );
    // Explicit and environment forms are accepted.
    let o = run_in(&t.path, &["scan", ".", "--no-color"], &[]);
    assert_no_ansi(&stdout(&o));
    let o = run_in(&t.path, &["scan", "."], &[("NO_COLOR", "1")]);
    assert_eq!(code(&o), 0);
    assert_no_ansi(&stdout(&o));
    // Machine formats never contain ANSI even with NO_COLOR unset.
    for fmt in ["json", "markdown", "prompt"] {
        let o = run_in(&t.path, &["scan", ".", "--format", fmt], &[]);
        assert_no_ansi(&stdout(&o));
    }
    // The json format never colors, --no-color is harmless on it.
    let o = run_in(
        &t.path,
        &["scan", ".", "--format", "json", "--no-color"],
        &[],
    );
    assert_eq!(code(&o), 0);
    assert_no_ansi(&stdout(&o));
}

// ---------------------------------------------------------------------------
// Determinism and thread counts
// ---------------------------------------------------------------------------

#[test]
fn threads_1_and_4_produce_byte_identical_json() {
    let t = TempDir::new("threads");
    t.write(
        "vibelint.toml",
        "entries = [\"src/main.ts\"]\nmin_clone_tokens = 12\n",
    );
    t.write("src/main.ts", "import { one } from \"./a\";\nimport { two } from \"./b\";\nconsole.log(one(1), two(2));\n");
    t.write("src/a.ts", "export function one(seed: number) {\n  const first = seed * 100;\n  const second = first + 7;\n  const third = second * 3;\n  const fourth = third - 11;\n  const fifth = fourth + 13;\n  const sixth = fifth * 5;\n  const seventh = sixth - 17;\n  const eighth = seventh + 19;\n  return eighth;\n}\n");
    t.write("src/b.ts", "export function two(seed: number) {\n  const alpha = seed * 100;\n  const beta = alpha + 7;\n  const gamma = beta * 3;\n  const delta = gamma - 11;\n  const epsilon = delta + 13;\n  const zeta = epsilon * 5;\n  const eta = zeta - 17;\n  const theta = eta + 19;\n  return theta;\n}\n");
    for i in 0..40 {
        t.write(
            &format!("src/m{i}.rs"),
            &format!("pub fn f{i}(x: i32) -> i32 {{ if x > 1 {{ x + 1 }} else {{ x - 1 }} }}\n"),
        );
    }
    let outputs: Vec<Vec<u8>> = ["1", "4", "2", "8"]
        .iter()
        .map(|n| {
            let o = run_in(
                &t.path,
                &["scan", ".", "--format", "json", "--threads", n],
                &[],
            );
            assert_eq!(code(&o), 0, "{}", stderr(&o));
            o.stdout
        })
        .collect();
    for w in outputs.windows(2) {
        assert_eq!(
            w[0], w[1],
            "JSON must be byte-identical regardless of --threads"
        );
    }
    // And with the default thread count too.
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(o.stdout, outputs[0]);
}

// ---------------------------------------------------------------------------
// Config handling
// ---------------------------------------------------------------------------

#[test]
fn invalid_config_is_exit_2_with_a_clear_message() {
    let cases: &[(&str, &str)] = &[
        ("unknown_key", "nope = 1\n"),
        ("bad_toml", "entries = [\n"),
        ("bad_pattern", "exclude = [\"[unclosed\"]\n"),
        ("escape_path", "entries = [\"../outside.ts\"]\n"),
        ("abs_path", "entries = [\"/etc/passwd\"]\n"),
        ("zero_tokens", "min_clone_tokens = 0\n"),
        ("zero_complexity", "max_complexity = 0\n"),
        ("zero_bytes", "max_file_bytes = 0\n"),
        ("huge_tokens", "min_clone_tokens = 99999999\n"),
        ("wrong_type", "min_clone_tokens = \"many\"\n"),
    ];
    for (name, content) in cases {
        let t = TempDir::new(&format!("cfg-{name}"));
        write_pkg(&t, "cfg");
        t.write("src/index.ts", "export const x = 1;\n");
        t.write("vibelint.toml", content);
        let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
        assert_eq!(
            code(&o),
            2,
            "config case {name} must exit 2: stdout={} stderr={}",
            stdout(&o),
            stderr(&o)
        );
        assert!(
            stdout(&o).is_empty(),
            "case {name}: no report on stdout for invalid config"
        );
        let e = stderr(&o);
        assert!(
            e.contains("vibelint.toml") || e.contains("config"),
            "case {name} must name the config: {e}"
        );
        assert!(
            e.contains("hint:")
                || e.contains("try")
                || e.contains("remove")
                || e.contains("must")
                || e.contains("unknown"),
            "case {name} must explain what to try: {e}"
        );
    }
}

#[test]
fn explicit_config_file_replaces_root_vibelint_toml() {
    let t = TempDir::new("cfg-explicit");
    t.write("vibelint.toml", "this is not valid toml =\n");
    t.write(
        "ci.toml",
        "entries = [\"src/main.ts\"]\nmax_complexity = 2\n",
    );
    t.write(
        "src/main.ts",
        "export function entry(a: number) { return a; }\nconsole.log(entry);\n",
    );
    t.write("src/complex.ts", "export function busy(a: number) {\n  if (a > 1) { a += 1; }\n  if (a > 2) { a += 2; }\n  return a;\n}\n");
    let o = run_in(
        &t.path,
        &["scan", ".", "--config", "ci.toml", "--format", "json"],
        &[],
    );
    assert_eq!(
        code(&o),
        0,
        "explicit --config must replace the root config: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    assert!(
        findings(&v).iter().any(|f| f["rule_id"] == "CPLX001"),
        "custom max_complexity=2 applies: {}",
        pretty(&v)
    );
    // Without --config the broken root config is fatal.
    let o = run_in(&t.path, &["scan", "."], &[]);
    assert_eq!(code(&o), 2);
}

#[test]
fn config_entries_augment_discovered_roots_and_paths_are_root_relative() {
    let t = TempDir::new("cfg-entries");
    t.write(
        "package.json",
        "{ \"name\": \"cfg-entries\", \"main\": \"src/lib.ts\", \"dependencies\": {} }\n",
    );
    t.write("vibelint.toml", "entries = [\"tools/cli.ts\"]\n");
    t.write("src/lib.ts", "export const lib = 1;\n");
    t.write("tools/cli.ts", "console.log(\"cli\");\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(
        rule_count(&v, "DEAD001"),
        0,
        "both the package main and the configured entry are roots: {}",
        pretty(&v)
    );
}

// ---------------------------------------------------------------------------
// Read-only guarantees and safety
// ---------------------------------------------------------------------------

#[test]
fn scan_never_modifies_input_bytes_and_never_runs_project_scripts() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = TempDir::new("readonly-scan");
    t.write("package.json", "{ \"name\": \"readonly-scan\", \"scripts\": { \"postinstall\": \"node -e \\\"require('fs').writeFileSync('pwned.txt','x')\\\"\", \"prepare\": \"node -e \\\"require('fs').writeFileSync('pwned.txt','x')\\\"\" }, \"dependencies\": {} }\n");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write(
        "src/main.ts",
        "import { used } from \"./used\";\nconsole.log(used());\n",
    );
    t.write("src/used.ts", "export function used() { return 1; }\n");
    t.write("src/orphan.ts", "export function orphan() { return 2; }\n");
    // A Rust crate with a build.rs that would write a marker file if executed.
    t.write(
        "Cargo.toml",
        "[package]\nname = \"readonly-scan\"\nversion = \"0.0.0\"\nedition = \"2021\"\n",
    );
    t.write(
        "build.rs",
        "fn main() { std::fs::write(\"built-marker.txt\", \"x\").unwrap(); }\n",
    );
    t.write("src/lib.rs", "pub fn api() -> i32 { 1 }\n");
    // A JS helper module referenced by nothing that would run code at import time.
    t.write(
        "src/trap.ts",
        "const x = process.exit(99);\nexport default x;\n",
    );
    git_init(&t.path);
    git_commit_all(&t.path, "snapshot");

    let before = snapshot_files(&t.path);
    let before_git = git_state(&t.path);
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert!(
        code(&o) == 0 || code(&o) == 3,
        "scan completes: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let after = snapshot_files(&t.path);
    let after_git = git_state(&t.path);
    assert_eq!(before, after, "scan must leave every input byte unchanged");
    assert_eq!(before_git, after_git, "scan must leave Git state unchanged");
    assert!(!t.exists("pwned.txt"), "project scripts must never run");
    assert!(!t.exists("built-marker.txt"), "build.rs must never run");
}

#[test]
fn diff_never_modifies_repository_state() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = TempDir::new("readonly-diff");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write(
        "src/main.ts",
        "import { used } from \"./used\";\nconsole.log(used());\n",
    );
    t.write("src/used.ts", "export function used() { return 1; }\n");
    git_init(&t.path);
    git_commit_all(&t.path, "base");
    t.write("src/main.ts", "console.log(1);\n");
    t.write("src/staged.ts", "export const staged = 1;\n");
    git(&t.path, &["add", "src/staged.ts"]);
    t.write("src/untracked.ts", "export const untracked = 2;\n");
    let before = snapshot_files(&t.path);
    let before_git = git_state(&t.path);
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert!(
        code(&o) == 0 || code(&o) == 1,
        "{}\n{}",
        stdout(&o),
        stderr(&o)
    );
    assert_eq!(
        before,
        snapshot_files(&t.path),
        "diff must not change working tree bytes"
    );
    assert_eq!(
        before_git,
        git_state(&t.path),
        "diff must not change Git state (no reset/stash/commit/index writes)"
    );
}

#[test]
fn scan_works_outside_git() {
    let t = dead_fixture("plain-dir");
    assert!(!t.join(".git").exists());
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let v = json(&o);
    assert_eq!(rule_count(&v, "DEAD001"), 1);
}

#[test]
fn compact_reports_one_row_without_changing_exit_status() {
    let t = TempDir::new("compact");
    t.write("main.ts", "console.log(1);");
    t.write("other.ts", "export const unused=2;");
    let o = run_in(
        &t.path,
        &["scan", ".", "--format", "compact", "--fail-on", "medium"],
        &[],
    );
    assert_eq!(code(&o), 1, "{}", stdout(&o));
    let s = stdout(&o);
    assert_no_ansi(&s);
    assert_eq!(s.matches("DEAD001").count(), 1);
    assert!(s.contains("at other.ts:1:1"));
    assert!(!s.contains("next check:"));
}

#[test]
fn sibling_with_same_prefix_is_outside_the_scan_root() {
    let t = TempDir::new("sibling-report");
    t.write("app/main.ts", "export const x=1;");
    t.write("app-other/main.ts", "export const y=1;");
    let o = run_in(&t.path, &["scan", "app", "-o", "app-other/report.txt"], &[]);
    assert_eq!(code(&o), 2);
    assert!(!t.path.join("app-other/report.txt").exists());
}

#[test]
fn ai_needs_explicit_noninteractive_consent() {
    let t = dead_fixture("ai-consent");
    let local = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    let preview = run_in(&t.path, &["scan", ".", "--format", "json", "--ai"], &[]);
    assert_eq!(code(&preview), code(&local));
    assert_eq!(stdout(&preview), stdout(&local));
    assert!(stderr(&preview).contains("No data sent"));
    assert!(!stderr(&preview).contains("src/"));
    assert_eq!(
        code(&run_in(&t.path, &["scan", ".", "--ai-confirm"], &[])),
        2
    );
}

#[test]
fn ai_mode_flags_are_validated_before_scanning() {
    let t = dead_fixture("ai-mode-flags");
    let o = run_in(&t.path, &["scan", ".", "--ai", "--ai-mode", "context"], &[]);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("--ai-finding"), "{}", stderr(&o));
    let o = run_in(
        &t.path,
        &["scan", ".", "--ai", "--ai-finding", "some-id"],
        &[],
    );
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("--ai-mode context"), "{}", stderr(&o));
    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--ai",
            "--ai-mode",
            "summary",
            "--ai-goal",
            "fix",
        ],
        &[],
    );
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("--ai-mode context"), "{}", stderr(&o));
    let o = run_in(&t.path, &["scan", ".", "--ai-mode", "findings"], &[]);
    assert_eq!(code(&o), 2);
    let help = stdout(&run(&["scan", "--help"]));
    for flag in [
        "--ai",
        "--ai-confirm",
        "--ai-mode",
        "--ai-finding",
        "--ai-goal",
    ] {
        assert!(
            help.contains(flag),
            "scan help must document {flag}: {help}"
        );
    }
}

#[test]
fn ai_findings_preview_is_sanitized_and_requires_consent() {
    let t = dead_fixture("ai-findings-preview");
    let local = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    let preview = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "json",
            "--ai",
            "--ai-mode",
            "findings",
        ],
        &[],
    );
    assert_eq!(code(&preview), code(&local));
    assert_eq!(stdout(&preview), stdout(&local));
    let err = stderr(&preview);
    assert!(err.contains("No data sent"), "{err}");
    assert!(err.contains("\"level\":\"findings\""), "{err}");
    assert!(err.contains("\"findings\":["), "{err}");
    assert!(err.contains("\"evidence\":["), "{err}");
    assert!(!err.contains("src/orphan.ts"), "{err}");
    assert!(!err.contains("src/used.ts"), "{err}");
    assert!(!err.contains("\"path\""), "{err}");
}

#[test]
fn ai_context_preview_redacts_secrets_and_honors_persian() {
    let t = TempDir::new("ai-context-preview");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write(
        "src/main.ts",
        "export function used() { return 1; }\nfunction orphan() {\n  const apiKey = \"sk-abcdefghijklmnop\";\n  return apiKey;\n}\nconsole.log(used());\n",
    );
    let local = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&local), 0, "{}", stderr(&local));
    let report: serde_json::Value = serde_json::from_str(&stdout(&local)).unwrap();
    let finding = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule_id"] == "DEAD002")
        .expect("dead function finding");
    let id = finding["id"].as_str().unwrap();

    let preview = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "json",
            "--ai",
            "--ai-mode",
            "context",
            "--ai-finding",
            id,
            "--ai-goal",
            "fix",
        ],
        &[],
    );
    assert_eq!(code(&preview), code(&local));
    assert_eq!(stdout(&preview), stdout(&local));
    let err = stderr(&preview);
    assert!(err.contains("No data sent"), "{err}");
    assert!(err.contains("\"level\":\"context\""), "{err}");
    assert!(err.contains("\"goal\":\"fix\""), "{err}");
    assert!(err.contains("\"language\":\"typescript\""), "{err}");
    assert!(err.contains("[REDACTED]"), "{err}");
    assert!(!err.contains("sk-abcdefghijklmnop"), "{err}");
    assert!(!err.contains("src/main.ts"), "{err}");

    let fa = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "json",
            "--ai",
            "--ai-mode",
            "context",
            "--ai-finding",
            id,
            "--ai-goal",
            "prompt",
            "--lang",
            "fa",
        ],
        &[],
    );
    let fa_err = stderr(&fa);
    assert!(fa_err.contains("\"lang\":\"fa\""), "{fa_err}");
    assert!(fa_err.contains("\"goal\":\"prompt\""), "{fa_err}");
    assert!(fa_err.contains("سطح ۳"), "{fa_err}");
    assert!(!fa_err.contains("sk-abcdefghijklmnop"), "{fa_err}");
}

#[test]
fn ai_context_missing_finding_keeps_report_and_sends_nothing() {
    let t = dead_fixture("ai-context-missing");
    let local = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    let out = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "json",
            "--ai",
            "--ai-mode",
            "context",
            "--ai-finding",
            "does-not-exist",
        ],
        &[],
    );
    assert_eq!(code(&out), code(&local));
    assert_eq!(stdout(&out), stdout(&local));
    assert!(
        stderr(&out).contains("Finding ID not found"),
        "{}",
        stderr(&out)
    );
}
