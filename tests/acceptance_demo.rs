//! Demo acceptance case from the prompt (section 08): a temporary Git
//! repository with the baseline files, a commit, then the described edits.

mod common;
use common::*;
use serde_json::Value;

fn baseline_repo(tag: &str) -> TempDir {
    let t = TempDir::new(tag);
    t.write(
        "vibelint.toml",
        "entries = [\"src/main.ts\"]\nmin_clone_tokens = 12\n",
    );
    t.write("src/money.ts", "export function total(price: number, rate: number) {\n  const fee = price * rate / 100;\n  const subtotal = price + fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");
    t.write(
        "src/legacy.ts",
        "export function legacy() { return \"v1\"; }\n",
    );
    t.write("src/main.ts", "import { total } from \"./money\";\nimport { legacy } from \"./legacy\";\nconsole.log(total(100, 5), legacy());\n");
    git_init(&t.path);
    git_commit_all(&t.path, "base");
    t
}

fn apply_demo_edit(t: &TempDir) {
    t.write("src/main.ts", "import { total } from \"./money\";\nimport { quote } from \"./quote\";\nconsole.log(total(100, 5), quote(100, 5));\n");
    t.write("src/quote.ts", "export function quote(amount: number, percent: number) {\n  const fee = amount * percent / 100;\n  const subtotal = amount + fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");
}

#[test]
fn demo_base_has_no_findings_and_is_clean() {
    if !git_available() {
        panic!("git executable is required for the demo acceptance test");
    }
    let t = baseline_repo("demo-base");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "stderr: {}", stderr(&o));
    let v = json(&o);
    assert!(
        findings(&v).is_empty(),
        "baseline must be clean: {}",
        pretty(&v)
    );
    assert_eq!(v["coverage"]["failed"], 0);
    assert_eq!(v["coverage"]["analyzed"], 3);
}

#[test]
fn demo_diff_introduces_dead001_and_dup001_with_evidence() {
    if !git_available() {
        panic!("git executable is required for the demo acceptance test");
    }
    let t = baseline_repo("demo-diff");
    apply_demo_edit(&t);

    let o = run_in(
        &t.path,
        &[
            "diff",
            ".",
            "--base",
            "HEAD",
            "--format",
            "json",
            "--fail-on",
            "medium",
        ],
        &[],
    );
    assert_eq!(
        code(&o),
        1,
        "stdout: {}\nstderr: {}",
        stdout(&o),
        stderr(&o)
    );
    assert_no_ansi(&stdout(&o));
    let v = json(&o);
    assert_eq!(v["mode"], "diff");
    assert_eq!(v["base_revision"], "HEAD");
    assert_eq!(v["coverage"]["failed"], 0);

    let f = findings(&v);
    assert_eq!(
        f.len(),
        2,
        "exactly the DEAD001 and the DUP001 group: {}",
        pretty(&v)
    );
    // One introduced DEAD001 on legacy.ts, file-level position.
    let dead: Vec<&Value> = f.iter().filter(|x| x["rule_id"] == "DEAD001").collect();
    assert_eq!(dead.len(), 1);
    assert_eq!(dead[0]["status"], "introduced");
    assert_eq!(dead[0]["category"], "dead");
    assert_eq!(dead[0]["severity"], "medium");
    assert_eq!(dead[0]["location"]["path"], "src/legacy.ts");
    assert_eq!(dead[0]["location"]["line"], 1);
    assert_eq!(dead[0]["location"]["column"], 1);
    assert_eq!(dead[0]["location"]["side"], "current");
    assert!(!dead[0]["evidence"].as_array().unwrap().is_empty());
    let ev_text = pretty(&dead[0]["evidence"]);
    assert!(ev_text.contains("entry-roots"), "evidence: {ev_text}");
    assert!(ev_text.contains("reachable-path"), "evidence: {ev_text}");

    // One introduced DUP001 group linking money.ts and quote.ts.
    let dup: Vec<&Value> = f.iter().filter(|x| x["rule_id"] == "DUP001").collect();
    assert_eq!(dup.len(), 1, "one finding per group: {}", pretty(&v));
    for d in &dup {
        assert_eq!(d["status"], "introduced");
        assert_eq!(d["category"], "duplicates");
        assert_eq!(d["severity"], "medium");
        assert_eq!(d["confidence"], "high");
        let loc = d["location"]["path"].as_str().unwrap();
        assert!(
            loc == "src/money.ts" || loc == "src/quote.ts",
            "unexpected DUP location {loc}"
        );
        let rel: Vec<&str> = d["related_locations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["path"].as_str().unwrap())
            .collect();
        if loc == "src/money.ts" {
            assert_eq!(rel, vec!["src/quote.ts"]);
        } else {
            assert_eq!(rel, vec!["src/money.ts"]);
        }
        let ev = pretty(&d["evidence"]);
        assert!(ev.contains("structural match"), "evidence: {ev}");
        assert!(ev.contains("tokens"), "evidence: {ev}");
        assert!(ev.contains("group-key"), "evidence: {ev}");
        // Related locations are other members of the same group.
        assert_eq!(d["related_locations"][0]["side"], "current");
        assert_eq!(d["related_locations"][0]["line"], 1);
    }
    // No other rule fires in this fixture.
    for x in &f {
        assert!(
            matches!(x["rule_id"].as_str().unwrap(), "DEAD001" | "DUP001"),
            "unexpected rule: {}",
            pretty(x)
        );
    }
    // Summary counts are consistent.
    assert_eq!(v["summary"]["visible"], 2);
    assert_eq!(v["summary"]["introduced"], 2);
    assert_eq!(v["summary"]["existing"], 0);
    assert_eq!(v["summary"]["resolved"], 0);
    assert_eq!(v["summary"]["unknown"], 0);
    assert_eq!(v["summary"]["by_rule"]["DEAD001"], 1);
    assert_eq!(v["summary"]["by_rule"]["DUP001"], 1);
}

#[test]
fn demo_diff_change_divisor_drops_dup001_keeps_dead001() {
    if !git_available() {
        panic!("git executable is required for the demo acceptance test");
    }
    let t = baseline_repo("demo-divisor");
    apply_demo_edit(&t);
    // Change only the divisor in the new fee calculation from 100 to 200.
    let q = t.read("src/quote.ts");
    assert!(q.contains("const fee = amount * percent / 100;"));
    t.write(
        "src/quote.ts",
        &q.replacen(
            "const fee = amount * percent / 100;",
            "const fee = amount * percent / 200;",
            1,
        ),
    );

    let o = run_in(
        &t.path,
        &[
            "diff",
            ".",
            "--base",
            "HEAD",
            "--format",
            "json",
            "--fail-on",
            "medium",
        ],
        &[],
    );
    assert_eq!(
        code(&o),
        1,
        "stdout: {}\nstderr: {}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    assert_eq!(
        rule_count(&v, "DUP001"),
        0,
        "DUP001 must disappear: {}",
        pretty(&v)
    );
    assert!(
        has_rule_at(&v, "DEAD001", "src/legacy.ts", 1, Some("introduced")),
        "DEAD001 must remain: {}",
        pretty(&v)
    );
    assert_eq!(findings(&v).len(), 1);
}

#[test]
fn demo_diff_restore_legacy_while_using_quote_is_clean() {
    if !git_available() {
        panic!("git executable is required for the demo acceptance test");
    }
    // The prompt's third step builds on the second (divisor changed to 200),
    // restores the old import and call while continuing to use quote; expect
    // exit 0 and no introduced findings.
    let t = baseline_repo("demo-restore-clean");
    apply_demo_edit(&t);
    let q = t.read("src/quote.ts");
    t.write(
        "src/quote.ts",
        &q.replacen(
            "const fee = amount * percent / 100;",
            "const fee = amount * percent / 200;",
            1,
        ),
    );
    t.write("src/main.ts", "import { total } from \"./money\";\nimport { legacy } from \"./legacy\";\nimport { quote } from \"./quote\";\nconsole.log(total(100, 5), legacy(), quote(100, 5));\n");
    let o = run_in(
        &t.path,
        &[
            "diff",
            ".",
            "--base",
            "HEAD",
            "--format",
            "json",
            "--fail-on",
            "medium",
        ],
        &[],
    );
    assert_eq!(
        code(&o),
        0,
        "stdout: {}\nstderr: {}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    assert!(
        findings(&v).iter().all(|f| f["status"] != "introduced"),
        "no introduced findings expected: {}",
        pretty(&v)
    );
    assert_eq!(v["summary"]["introduced"], 0);
    assert_eq!(rule_count(&v, "DEAD001"), 0, "{}", pretty(&v));
    assert_eq!(rule_count(&v, "DUP001"), 0, "{}", pretty(&v));
}

#[test]
fn demo_restore_legacy_but_keep_clone_is_only_reported_as_dup() {
    if !git_available() {
        panic!("git executable is required for the demo acceptance test");
    }
    // Variant: restore the legacy import while quote.ts still duplicates
    // money.ts. DEAD001 is cleared; the clone group is genuinely introduced
    // relative to the base (quote.ts is new) and fires the medium threshold.
    let t = baseline_repo("demo-restore-dup");
    apply_demo_edit(&t);
    t.write("src/main.ts", "import { total } from \"./money\";\nimport { legacy } from \"./legacy\";\nimport { quote } from \"./quote\";\nconsole.log(total(100, 5), legacy(), quote(100, 5));\n");
    let o = run_in(
        &t.path,
        &[
            "diff",
            ".",
            "--base",
            "HEAD",
            "--format",
            "json",
            "--fail-on",
            "medium",
        ],
        &[],
    );
    assert_eq!(
        code(&o),
        1,
        "stdout: {}\nstderr: {}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    assert_eq!(rule_count(&v, "DEAD001"), 0, "{}", pretty(&v));
    assert_eq!(rule_count(&v, "DUP001"), 1, "{}", pretty(&v));
    assert!(
        findings(&v).iter().all(|f| f["status"] == "introduced"),
        "{}",
        pretty(&v)
    );
}

#[test]
fn demo_existing_duplicate_group_stays_existing_after_blank_lines() {
    if !git_available() {
        panic!("git executable is required for the demo acceptance test");
    }
    // Separate temporary test: commit the duplicated version, then add blank
    // lines above the clone; the group remains existing and no threshold fires.
    let t = TempDir::new("demo-committed-dup");
    t.write(
        "vibelint.toml",
        "entries = [\"src/main.ts\"]\nmin_clone_tokens = 12\n",
    );
    t.write("src/money.ts", "export function total(price: number, rate: number) {\n  const fee = price * rate / 100;\n  const subtotal = price + fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");
    t.write("src/quote.ts", "export function quote(amount: number, percent: number) {\n  const fee = amount * percent / 100;\n  const subtotal = amount + fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");
    t.write("src/main.ts", "import { total } from \"./money\";\nimport { quote } from \"./quote\";\nconsole.log(total(100, 5), quote(100, 5));\n");
    git_init(&t.path);
    git_commit_all(&t.path, "committed duplicate");

    let o = run_in(
        &t.path,
        &[
            "diff",
            ".",
            "--base",
            "HEAD",
            "--format",
            "json",
            "--fail-on",
            "low",
        ],
        &[],
    );
    assert_eq!(
        code(&o),
        0,
        "unchanged committed duplicate must not fire any threshold: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    let dup: Vec<_> = findings(&v)
        .into_iter()
        .filter(|f| f["rule_id"] == "DUP001")
        .collect();
    assert_eq!(dup.len(), 1, "{}", pretty(&v));
    for d in &dup {
        assert_eq!(d["status"], "existing", "{}", pretty(d));
    }
    assert_eq!(v["summary"]["introduced"], 0);

    // Insert blank lines above the clone in both files.
    let m = t.read("src/money.ts");
    let q = t.read("src/quote.ts");
    t.write("src/money.ts", &format!("\n\n\n{m}"));
    t.write("src/quote.ts", &format!("\n\n{q}"));
    let o = run_in(
        &t.path,
        &[
            "diff",
            ".",
            "--base",
            "HEAD",
            "--format",
            "json",
            "--fail-on",
            "low",
        ],
        &[],
    );
    assert_eq!(
        code(&o),
        0,
        "blank lines must not introduce findings: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    let dup: Vec<_> = findings(&v)
        .into_iter()
        .filter(|f| f["rule_id"] == "DUP001")
        .collect();
    assert_eq!(dup.len(), 1, "{}", pretty(&v));
    for d in &dup {
        assert_eq!(
            d["status"],
            "existing",
            "line shifts must not change status: {}",
            pretty(d)
        );
    }
    assert_eq!(v["summary"]["introduced"], 0);
    assert_eq!(v["summary"]["existing"], 1);
}

#[test]
fn demo_diff_does_not_modify_repository_state() {
    if !git_available() {
        panic!("git executable is required for the demo acceptance test");
    }
    let t = baseline_repo("demo-readonly");
    apply_demo_edit(&t);
    let before_files = snapshot_files(&t.path);
    let before_git = git_state(&t.path);
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert_eq!(
        code(&o),
        0,
        "stdout: {}\nstderr: {}",
        stdout(&o),
        stderr(&o)
    );
    let after_files = snapshot_files(&t.path);
    let after_git = git_state(&t.path);
    assert_eq!(
        before_files, after_files,
        "diff must not modify working tree bytes"
    );
    assert_eq!(before_git, after_git, "diff must not modify Git state");
}
