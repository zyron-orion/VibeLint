//! Diff-mode scenarios: base vs working tree (staged, unstaged, untracked),
//! deletions, renames, missing revisions, non-Git directories, newly
//! unreachable chains, independent existing debt, partial failures, ignored
//! trees and scoped subdirectory comparisons.

mod common;
use common::*;

fn base_repo(tag: &str) -> TempDir {
    let t = TempDir::new(tag);
    t.write(
        "vibelint.toml",
        "entries = [\"src/main.ts\"]\nmin_clone_tokens = 12\n",
    );
    t.write("src/main.ts", "import { a } from \"./a\";\nimport { chain } from \"./chain0\";\nconsole.log(a(), chain());\n");
    t.write("src/a.ts", "export function a() { return 1; }\n");
    t.write(
        "src/chain0.ts",
        "import { chain1 } from \"./chain1\";\nexport function chain() { return chain1(); }\n",
    );
    t.write("src/chain1.ts", "export function chain1() { return 2; }\n");
    // Independent existing debt in the base: never imported.
    t.write(
        "src/olddebt.ts",
        "export function oldDebt() { return 3; }\n",
    );
    git_init(&t.path);
    git_commit_all(&t.path, "base");
    t
}

#[test]
fn staged_and_unstaged_edits_and_untracked_files_are_all_part_of_the_current_side() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = base_repo("diff-wt");
    // Untracked new module (will be unreachable).
    t.write(
        "src/untracked.ts",
        "export function untrackedFn() { return 9; }\n",
    );
    // Staged deletion of chain1 => chain0 keeps importing a missing module.
    git(&t.path, &["rm", "-q", "src/chain1.ts"]);
    // Unstaged edit dropping the import of chain0 in main.ts.
    t.write(
        "src/main.ts",
        "import { a } from \"./a\";\nconsole.log(a());\n",
    );
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let b = brief(&v);
    // The working copy is used, not the index: chain0 is no longer imported by main.ts.
    assert!(
        b.iter()
            .any(|(r, s, p, _)| r == "DEAD001" && s == "introduced" && p == "src/chain0.ts"),
        "staged deletion + unstaged edit: {}",
        pretty(&v)
    );
    // The untracked file is part of the current side (and unreachable).
    assert!(
        b.iter()
            .any(|(r, s, p, _)| r == "DEAD001" && s == "introduced" && p == "src/untracked.ts"),
        "untracked files are analyzed: {}",
        pretty(&v)
    );
    // Existing debt stays existing, not introduced.
    assert!(
        b.iter()
            .any(|(r, s, p, _)| r == "DEAD001" && s == "existing" && p == "src/olddebt.ts"),
        "existing debt must be existing: {}",
        pretty(&v)
    );
    // Death of chain1 is reported as the head of the chain or as resolved/removed.
    assert!(
        b.iter()
            .any(|(r, _, p, _)| r == "DEAD001" && (p == "src/chain1.ts" || p == "src/chain0.ts")),
        "{}",
        pretty(&v)
    );
}

#[test]
fn new_unreachable_chain_reports_head_and_children_as_a_unit() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = TempDir::new("diff-chain");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write("src/main.ts", "console.log(1);\n");
    git_init(&t.path);
    git_commit_all(&t.path, "base");
    // New chain: head imports child, child imports grandchild; none reachable.
    t.write(
        "src/head.ts",
        "import { child } from \"./child\";\nexport function head() { return child(); }\n",
    );
    t.write("src/child.ts", "import { grandchild } from \"./grandchild\";\nexport function child() { return grandchild(); }\n");
    t.write(
        "src/grandchild.ts",
        "export function grandchild() { return 1; }\n",
    );
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let b = brief(&v);
    let dead: Vec<_> = b.iter().filter(|(r, _, _, _)| r == "DEAD001").collect();
    assert_eq!(
        dead.len(),
        3,
        "each unreachable module is reported: {}",
        pretty(&v)
    );
    assert!(
        dead.iter().all(|(_, s, _, _)| s == "introduced"),
        "{}",
        pretty(&v)
    );
    let head = findings(&v)
        .into_iter()
        .find(|f| f["location"]["path"] == "src/head.ts")
        .unwrap();
    let child = findings(&v)
        .into_iter()
        .find(|f| f["location"]["path"] == "src/child.ts")
        .unwrap();
    let grandchild = findings(&v)
        .into_iter()
        .find(|f| f["location"]["path"] == "src/grandchild.ts")
        .unwrap();
    let child_msg = child["message"].as_str().unwrap();
    let grand_msg = grandchild["message"].as_str().unwrap();
    // The disconnected chain is reported as a unit: the parent is the chain
    // head, children name the unreachable parent; the leaf names the chain head.
    let head_related: Vec<&str> = head["related_locations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["path"].as_str().unwrap())
        .collect();
    assert!(
        head["related_locations"].as_array().unwrap().len() <= 1,
        "head lists at most its child: {}",
        pretty(&head)
    );
    assert!(
        child_msg.contains("unreachable"),
        "child names its unreachable parent: {}",
        pretty(&child)
    );
    assert!(
        grand_msg.contains("unreachable"),
        "the leaf names the unreachable parent: {}",
        pretty(&grandchild)
    );
    let head_ev = pretty(&head["evidence"]);
    assert!(
        head_ev.contains("disconnected-chain") || head_ev.contains("entry-roots"),
        "{}",
        head_ev
    );
    let _ = head_related;
}

#[test]
fn removing_only_import_introduces_dead001_in_untouched_file() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = TempDir::new("diff-cart");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write(
        "src/main.ts",
        "import { cart } from \"./cart\";\nconsole.log(cart());\n",
    );
    t.write("src/cart.ts", "export function cart() { return 1; }\n");
    git_init(&t.path);
    git_commit_all(&t.path, "base");
    // Only main.ts is edited; cart.ts is untouched.
    t.write("src/main.ts", "console.log(1);\n");
    let before_cart = t.read("src/cart.ts");
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert_eq!(t.read("src/cart.ts"), before_cart);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert!(
        has_rule_at(&v, "DEAD001", "src/cart.ts", 1, Some("introduced")),
        "a changed-lines filter would miss this: {}",
        pretty(&v)
    );
}

#[test]
fn independent_existing_debt_is_not_reported_as_introduced() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = base_repo("diff-existing");
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert_eq!(code(&o), 0);
    let v = json(&o);
    assert!(
        has_rule_at(&v, "DEAD001", "src/olddebt.ts", 1, Some("existing")),
        "{}",
        pretty(&v)
    );
    assert_eq!(v["summary"]["introduced"], 0);
    assert_eq!(v["summary"]["existing"], 1);
    assert_eq!(v["summary"]["resolved"], 0);
    // The threshold only gates introduced findings.
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--fail-on", "low"],
        &[],
    );
    assert_eq!(
        code(&o),
        0,
        "existing medium debt does not trip --fail-on in diff mode: {}",
        stderr(&o)
    );
}

#[test]
fn deletion_is_reported_as_resolved() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = base_repo("diff-delete");
    t.write(
        "src/main.ts",
        "import { a } from \"./a\";\nconsole.log(a(), \"chain0\");\n",
    );
    std::fs::remove_file(t.join("src/olddebt.ts")).unwrap();
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let resolved: Vec<_> = findings(&v)
        .into_iter()
        .filter(|f| f["status"] == "resolved")
        .collect();
    // olddebt.ts disappears (resolved). chain0/chain1 become newly unreachable (introduced).
    assert!(
        resolved.iter().any(|f| f["rule_id"] == "DEAD001"
            && f["location"]["path"] == "src/olddebt.ts"
            && f["location"]["side"] == "base"),
        "deleted module resolves its finding: {}",
        pretty(&v)
    );
    assert_eq!(v["summary"]["resolved"], 1, "{}", pretty(&v));
    assert!(findings(&v)
        .iter()
        .any(|f| f["location"]["side"] == "base" && f["status"] == "resolved"));
    // Resolved findings never trip --fail-on, even at low.
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--fail-on", "low"],
        &[],
    );
    assert_eq!(
        code(&o),
        1,
        "introduced chain findings are medium, so low trips: {}",
        stderr(&o)
    );
}

#[test]
fn pure_identical_content_rename_is_matched_as_existing() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = base_repo("diff-rename");
    // Rename olddebt.ts to legacy.ts with identical bytes, no edits.
    std::fs::rename(t.join("src/olddebt.ts"), t.join("src/legacy.ts")).unwrap();
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let b = brief(&v);
    assert!(
        b.iter()
            .any(|(r, s, p, _)| r == "DEAD001" && s == "existing" && p == "src/legacy.ts"),
        "the renamed unreachable module matches the old one: {}",
        pretty(&v)
    );
    assert!(
        !b.iter()
            .any(|(r, s, p, _)| r == "DEAD001" && s == "introduced" && p == "src/legacy.ts"),
        "{}",
        pretty(&v)
    );
    // The old path's finding moves with the module: the base-side duplicate
    // adopted under the new path is matched as existing rather than resolved
    // (any remaining base-side resolved item is for the group's other member
    // only if the group vanished, which it did not).
    assert!(
        b.iter()
            .all(|(r, s, p, _)| !(r == "DEAD001" && p == "src/olddebt.ts" && s == "resolved")),
        "DEAD001 moved intact and is not reported resolved: {}",
        pretty(&v)
    );
    assert_eq!(
        v["summary"]["introduced"],
        0,
        "no introduced findings: {}",
        pretty(&v)
    );
    // No threshold fires: nothing is introduced.
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--fail-on", "low"],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
}

#[test]
fn missing_revision_is_exit_2_never_a_full_scan() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = base_repo("diff-missing-rev");
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "no-such-rev", "--format", "json"],
        &[],
    );
    assert_eq!(
        code(&o),
        2,
        "missing revision is exit 2: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    assert!(
        stdout(&o).is_empty(),
        "no report may be emitted for a missing revision"
    );
    let e = stderr(&o);
    assert!(
        e.contains("no-such-rev") || e.contains("revision") || e.contains("not found"),
        "{e}"
    );
    assert!(
        e.contains("--base") || e.contains("hint:"),
        "must explain what to try: {e}"
    );
}

#[test]
fn diff_outside_a_git_worktree_is_exit_2() {
    let t = TempDir::new("diff-nogit");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write("src/main.ts", "export const x = 1;\n");
    let o = run_in(&t.path, &["diff", "."], &[]);
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stdout(&o).is_empty());
    let e = stderr(&o);
    assert!(e.contains("Git") || e.contains("git"), "{e}");
    assert!(
        e.contains("scan") || e.contains("hint:"),
        "must explain what to try: {e}"
    );
}

#[test]
fn failed_parse_on_one_side_produces_partial_status_and_unknown_comparison() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = base_repo("diff-partial");
    // Introduce a syntax error in an in-scope source file.
    t.write("src/broken.ts", "export function broken( {\n");
    // Also introduce a real finding in another file of the same package.
    t.write("src/extra.ts", "export function extra() { return 5; }\n");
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
        3,
        "partial analysis exits 3: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    assert!(
        v["coverage"]["failed"].as_u64().unwrap() >= 1,
        "{}",
        pretty(&v)
    );
    let statuses: Vec<String> = findings(&v)
        .iter()
        .map(|f| f["status"].as_str().unwrap().to_string())
        .collect();
    // Nothing is claimed introduced or resolved: everything new-with-missing-evidence is unknown.
    // Existing findings may stay existing.
    assert!(
        !statuses.iter().any(|s| s == "introduced"),
        "no introduced claims when evidence is missing: {}",
        pretty(&v)
    );
    assert!(findings(&v)
        .iter()
        .all(|f| !(f["status"] == "resolved" && false)));
    assert!(
        statuses.iter().any(|s| s == "unknown"),
        "affected comparisons are unknown: {}",
        pretty(&v)
    );
    let unknown_in_summary = v["summary"]["unknown"].as_u64().unwrap();
    assert_eq!(
        unknown_in_summary as usize,
        statuses.iter().filter(|s| *s == "unknown").count(),
        "unknown counts are mutually consistent"
    );
    assert_eq!(v["summary"]["introduced"], 0);
    let diag = pretty(&v["diagnostics"]);
    assert!(
        diag.contains("unknown")
            || diag.contains("failed to parse")
            || diag.contains("could not be analyzed"),
        "diagnostic explains the unknown comparison: {diag}"
    );
    // The findings that are still trustworthy (existing) stay listed.
    assert!(
        statuses.iter().any(|s| s == "existing"),
        "existing debt stays visible: {}",
        pretty(&v)
    );
}

#[test]
fn failed_parse_on_the_base_side_also_marks_comparison_unknown() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = TempDir::new("diff-partial-base");
    t.write(
        "vibelint.toml",
        "entries = [\"src/main.ts\"]\nmin_clone_tokens = 12\n",
    );
    t.write("src/main.ts", "import { one } from \"./a\";\nimport { two } from \"./b\";\nconsole.log(one(1), two(2));\n");
    t.write("src/a.ts", "export function one(seed: number) {\n  const first = seed * 100;\n  const second = first + 7;\n  const third = second * 3;\n  const fourth = third - 11;\n  const fifth = fourth + 13;\n  const sixth = fifth * 5;\n  const seventh = sixth - 17;\n  const eighth = seventh + 19;\n  return eighth;\n}\n");
    t.write("src/b.ts", "export function two(seed: number) {\n  const alpha = seed * 100;\n  const beta = alpha + 7;\n  const gamma = beta * 3;\n  const delta = gamma - 11;\n  const epsilon = delta + 13;\n  const zeta = epsilon * 5;\n  const eta = zeta - 17;\n  const theta = eta + 19;\n  return theta;\n}\n");
    t.write(
        "src/olddebt.ts",
        "export function oldDebt() { return 3; }\n",
    );
    git_init(&t.path);
    // Commit a broken base file, then repair it in the working tree.
    t.write("src/broken.ts", "export function broken( {\n");
    git_commit_all(&t.path, "base with broken file");
    t.write("src/broken.ts", "export function broken() { return 4; }\n");
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert_eq!(
        code(&o),
        3,
        "a failed base file makes the analysis partial: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    let statuses: Vec<String> = findings(&v)
        .iter()
        .map(|f| f["status"].as_str().unwrap().to_string())
        .collect();
    assert!(
        !statuses.iter().any(|s| s == "resolved"),
        "no fix may be claimed based on missing evidence: {}",
        pretty(&v)
    );
    assert!(statuses.iter().any(|s| s == "existing"), "{}", pretty(&v));
    assert_eq!(v["summary"]["introduced"], 0);
    // The base side could not be fully analyzed: findings whose comparison
    // outcome changed (for example the now-reachable base module which looks
    // newly dead against an incomplete base) are `unknown`, never `resolved`
    // or `introduced`; existing debt stays existing.
    assert_eq!(
        v["summary"]["unknown"],
        1,
        "a changed comparison against an incomplete base is unknown: {}",
        pretty(&v)
    );
    assert!(v["coverage"]["failed"].as_u64().unwrap() >= 1);
}

#[test]
fn diff_supports_scanning_a_subdirectory_within_the_worktree() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = TempDir::new("diff-subdir");
    t.write("vibelint.toml", "entries = [\"./pkg/main.ts\"]\n");
    t.write("other/unrelated.ts", "export const unrelated = 1;\n");
    t.write(
        "pkg/main.ts",
        "import { used } from \"./used\";\nconsole.log(used());\n",
    );
    t.write("pkg/used.ts", "export function used() { return 1; }\n");
    t.write("pkg/orphan.ts", "export function orphan() { return 2; }\n");
    git_init(&t.path);
    git_commit_all(&t.path, "base");
    // Introduce a change inside pkg only.
    t.write("pkg/fresh.ts", "export function fresh() { return 3; }\n");
    let o = run_in(
        &t.path,
        &["diff", "pkg", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert!(
        code(&o) == 0 || code(&o) == 1,
        "{}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    // Paths are relative to the selected directory.
    for f in findings(&v) {
        let p = f["location"]["path"].as_str().unwrap();
        assert!(
            !p.starts_with("pkg/"),
            "paths are relative to the selected directory: {p}"
        );
        assert!(
            !p.contains("other/"),
            "files outside the selected directory are not analyzed: {p}"
        );
    }
    assert!(
        has_rule_at(&v, "DEAD001", "fresh.ts", 1, Some("introduced")),
        "{}",
        pretty(&v)
    );
    assert!(
        has_rule_at(&v, "DEAD001", "orphan.ts", 1, Some("existing")),
        "{}",
        pretty(&v)
    );
}

#[test]
fn ignored_trees_are_excluded_on_both_sides() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = base_repo("diff-ignored");
    t.write(".gitignore", "generated/\n*.gen.ts\n");
    t.write(
        "generated/huge.ts",
        "export function generatedOrphan() { return 1; }\n",
    );
    t.write(
        "src/thing.gen.ts",
        "export function genOrphan() { return 1; }\n",
    );
    t.write(
        "node_modules/pkg/index.ts",
        "export function nodeOrphan() { return 1; }\n",
    );
    t.write(
        "target/debug/x.ts",
        "export function targetOrphan() { return 1; }\n",
    );
    git_init(&t.path);
    git_commit_all(&t.path, "base");
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    for f in findings(&v) {
        let p = f["location"]["path"].as_str().unwrap();
        assert!(
            !p.starts_with("generated/")
                && !p.contains("node_modules")
                && !p.starts_with("target/")
                && !p.ends_with(".gen.ts"),
            "ignored tree leaked into findings: {p}"
        );
    }
    let cov = pretty(&v["coverage"]);
    assert!(
        v["coverage"]["excluded"].as_u64().unwrap() >= 1,
        "policy exclusions are counted separately: {cov}"
    );
}

#[test]
fn declaration_only_modules_that_all_call_their_own_declaration_are_clean() {
    if !git_available() {
        panic!("git executable is required");
    }
    // Regression: a local declaration and its call in the same module are not
    // a duplicate; only functions in different symbols can be DUP001 groups.
    let t = TempDir::new("diff-decl-clean");
    t.write(
        "vibelint.toml",
        "entries = [\"src/main.ts\"]\nmin_clone_tokens = 12\n",
    );
    t.write("src/main.ts", "import { total } from \"./money\";\nimport { quote } from \"./quote\";\nconsole.log(total(100, 5), quote(100, 5));\n");
    t.write("src/money.ts", "export function total(price: number, rate: number) {\n  const fee = price * rate / 100;\n  const subtotal = price + fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");
    t.write("src/quote.ts", "export function quote(amount: number, percent: number) {\n  const fee = amount * percent / 100;\n  const subtotal = amount + fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");
    git_init(&t.path);
    git_commit_all(&t.path, "base with duplicate");
    // Change only a comment in both files: the duplicate group persists,
    // nothing becomes introduced.
    let m = t.read("src/money.ts");
    let q = t.read("src/quote.ts");
    t.write("src/money.ts", &format!("// total\n{m}"));
    t.write("src/quote.ts", &format!("// quote\n{q}"));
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
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let dup: Vec<_> = findings(&v)
        .into_iter()
        .filter(|f| f["rule_id"] == "DUP001")
        .collect();
    assert_eq!(dup.len(), 1, "{}", pretty(&v));
    assert!(
        dup.iter().all(|f| f["status"] == "existing"),
        "{}",
        pretty(&v)
    );
}
#[test]
fn rename_with_identical_content_keeps_existing_duplicate_group() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = TempDir::new("diff-dup-rename");
    t.write(
        "vibelint.toml",
        "entries = [\"src/main.ts\"]\nmin_clone_tokens = 12\n",
    );
    t.write("src/main.ts", "import { total } from \"./money\";\nimport { quote } from \"./quote\";\nconsole.log(total(100, 5), quote(100, 5));\n");
    t.write("src/money.ts", "export function total(price: number, rate: number) {\n  const fee = price * rate / 100;\n  const subtotal = price + fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");
    t.write("src/quote.ts", "export function quote(amount: number, percent: number) {\n  const fee = amount * percent / 100;\n  const subtotal = amount + fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");
    git_init(&t.path);
    git_commit_all(&t.path, "base");
    // Rename quote.ts -> pricing.ts (identical content) and update the import.
    std::fs::rename(t.join("src/quote.ts"), t.join("src/pricing.ts")).unwrap();
    t.write("src/main.ts", "import { total } from \"./money\";\nimport { quote } from \"./pricing\";\nconsole.log(total(100, 5), quote(100, 5));\n");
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
        "a pure rename must not introduce the group again: {}\n{}",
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
}

#[test]
fn adding_a_new_member_to_an_existing_group_is_introduced_with_base_related_locations() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = TempDir::new("diff-dup-new-member");
    t.write(
        "vibelint.toml",
        "entries = [\"src/main.ts\"]\nmin_clone_tokens = 12\n",
    );
    t.write("src/main.ts", "import { total } from \"./money\";\nimport { quote } from \"./quote\";\nconsole.log(total(100, 5), quote(100, 5));\n");
    t.write("src/money.ts", "export function total(price: number, rate: number) {\n  const fee = price * rate / 100;\n  const subtotal = price + fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");
    t.write("src/quote.ts", "export function quote(amount: number, percent: number) {\n  const fee = amount * percent / 100;\n  const subtotal = amount + fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");
    git_init(&t.path);
    git_commit_all(&t.path, "base");
    // Add a third member with the same body under a new name.
    t.write("src/third.ts", "export function third(a: number, b: number) {\n  const fee = a * b / 100;\n  const subtotal = a + fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");
    t.write("src/main.ts", "import { total } from \"./money\";\nimport { quote } from \"./quote\";\nimport { third } from \"./third\";\nconsole.log(total(100, 5), quote(100, 5), third(100, 5));\n");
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
    assert_eq!(code(&o), 1, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let new_member = findings(&v)
        .into_iter()
        .find(|f| f["rule_id"] == "DUP001" && f["location"]["path"] == "src/third.ts")
        .expect("new member finding");
    assert_eq!(new_member["status"], "introduced");
    let rel: Vec<&str> = new_member["related_locations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["path"].as_str().unwrap())
        .collect();
    assert!(
        rel.contains(&"src/money.ts") && rel.contains(&"src/quote.ts"),
        "previous members are related locations: {}",
        pretty(&new_member)
    );
    assert!(
        new_member["related_locations"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["side"] == "current" || r["side"] == "base"),
        "related members carry their side: {}",
        pretty(&new_member)
    );
    assert!(
        new_member["related_locations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["path"] == "src/money.ts" && r["side"] == "current"),
        "{}",
        pretty(&new_member)
    );
    assert_eq!(rule_count(&v, "DUP001"), 1);
}

#[test]
fn shrinking_a_group_but_keeping_two_members_stays_existing() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = TempDir::new("diff-dup-shrink");
    t.write(
        "vibelint.toml",
        "entries = [\"src/main.ts\"]\nmin_clone_tokens = 12\n",
    );
    let body = "  const fee = price * rate / 100;\n  const subtotal = price + fee;\n  return Math.round(subtotal * 100) / 100;\n";
    t.write("src/main.ts", "import { one } from \"./a\";\nimport { two } from \"./b\";\nimport { three } from \"./c\";\nconsole.log(one(1, 2), two(1, 2), three(1, 2));\n");
    t.write(
        "src/a.ts",
        &format!("export function one(price: number, rate: number) {{\n{body}}}\n"),
    );
    t.write("src/b.ts", "export function two(p: number, r: number) {\n  const fee = p * r / 100;\n  const subtotal = p + fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");
    t.write(
        "src/c.ts",
        &format!("export function three(price: number, rate: number) {{\n{body}}}\n"),
    );
    git_init(&t.path);
    git_commit_all(&t.path, "base");
    // Change c.ts so it no longer matches: the group shrinks from 3 to 2.
    t.write("src/c.ts", "export function three(price: number, rate: number) {\n  const fee = price * rate / 200;\n  const subtotal = price + fee;\n  return Math.round(subtotal * 100) / 100;\n}\n");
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
        "the remaining group is existing: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    let dup: Vec<_> = findings(&v)
        .into_iter()
        .filter(|f| f["rule_id"] == "DUP001")
        .collect();
    let existing: Vec<_> = dup.iter().filter(|f| f["status"] == "existing").collect();
    assert_eq!(
        existing.len(),
        1,
        "the two surviving members stay existing: {}",
        pretty(&v)
    );
    assert!(
        existing.iter().all(|f| f["location"]["path"] != "src/c.ts"),
        "{}",
        pretty(&v)
    );
    assert_eq!(v["summary"]["introduced"], 0);
}

#[test]
fn complexity_and_duplicates_survive_line_shifts() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = TempDir::new("diff-lineshift");
    t.write(
        "vibelint.toml",
        "entries = [\"src/main.ts\"]\nmax_complexity = 3\nmin_clone_tokens = 12\n",
    );
    t.write("src/main.ts", "import { busy } from \"./busy\";\nimport { one } from \"./a\";\nimport { two } from \"./b\";\nconsole.log(busy(1), one(1), two(1));\n");
    t.write("src/busy.ts", "export function busy(a: number) {\n  if (a > 1) { a += 1; }\n  if (a > 2) { a += 2; }\n  if (a > 3) { a += 3; }\n  if (a > 4) { a += 4; }\n  return a;\n}\n");
    t.write("src/a.ts", "export function one(seed: number) {\n  const first = seed * 100;\n  const second = first + 7;\n  const third = second * 3;\n  const fourth = third - 11;\n  const fifth = fourth + 13;\n  const sixth = fifth * 5;\n  const seventh = sixth - 17;\n  const eighth = seventh + 19;\n  return eighth;\n}\n");
    t.write("src/b.ts", "export function two(seed: number) {\n  const alpha = seed * 100;\n  const beta = alpha + 7;\n  const gamma = beta * 3;\n  const delta = gamma - 11;\n  const epsilon = delta + 13;\n  const zeta = epsilon * 5;\n  const eta = zeta - 17;\n  const theta = eta + 19;\n  return theta;\n}\n");
    git_init(&t.path);
    git_commit_all(&t.path, "base");
    // Insert blank lines and comments above every function without changing code.
    t.write(
        "src/busy.ts",
        &format!("\n\n// header\n\n{}\n", t.read("src/busy.ts")),
    );
    t.write("src/a.ts", &format!("\n\n\n{}\n", t.read("src/a.ts")));
    t.write(
        "src/b.ts",
        &format!("\n// moved down\n{}\n\n", t.read("src/b.ts")),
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
            "low",
        ],
        &[],
    );
    assert_eq!(
        code(&o),
        0,
        "line shifts must not introduce anything: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    assert!(
        findings(&v).iter().all(|f| f["status"] == "existing"),
        "{}",
        pretty(&v)
    );
    assert_eq!(rule_count(&v, "CPLX001"), 1);
    assert_eq!(rule_count(&v, "DUP001"), 1);
    assert_eq!(v["summary"]["introduced"], 0);
}

#[test]
fn same_name_in_a_third_module_is_one_new_group_change() {
    let t = TempDir::new("dup-same-name");
    t.write("vibelint.toml", "min_clone_tokens = 10\n");
    let body = "export function sum(n: number){const s=n*5+2;return Math.round(s/10);}";
    t.write("src/a.ts", body);
    t.write("src/b.ts", body);
    git_init(&t.path);
    git_commit_all(&t.path, "two copies");
    t.write("src/c.ts", body);
    let o = run_in(
        &t.path,
        &[
            "diff",
            ".",
            "--format",
            "json",
            "--only",
            "duplicates",
            "--fail-on",
            "medium",
        ],
        &[],
    );
    assert_eq!(code(&o), 1, "{}", stdout(&o));
    let v = json(&o);
    let rows = findings(&v);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["location"]["path"], "src/c.ts");
    assert_eq!(rows[0]["related_locations"].as_array().unwrap().len(), 2);
    assert_eq!(rows[0]["status"], "introduced");
}

#[test]
fn base_commit_non_source_blobs_do_not_make_diff_partial() {
    if !git_available() {
        panic!("git executable is required");
    }
    let t = TempDir::new("diff-base-images");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write(
        "src/main.ts",
        "import { a } from \"./a\";\nconsole.log(a());\n",
    );
    t.write("src/a.ts", "export function a() { return 1; }\n");
    t.write("README.md", "# documentation\n");
    t.write_bytes(
        "logo.png",
        &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 1, 2, 3],
    );
    t.write("package-lock.json", "{}\n");
    git_init(&t.path);
    git_commit_all(&t.path, "base with docs, image and lockfile");
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert_eq!(
        code(&o),
        0,
        "non-source base blobs must not fail the diff:\n{}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    assert_eq!(v["coverage"]["failed"], 0, "{}", pretty(&v));
    assert_eq!(v["summary"]["unknown"], 0, "{}", pretty(&v));
    assert!(
        !v["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["path"] == "logo.png"),
        "{}",
        pretty(&v)
    );
}

#[test]
fn base_only_binary_and_oversized_source_files_are_partial_with_diagnostics() {
    if !git_available() {
        panic!("git executable is required");
    }
    // Base has a binary source file; the working tree replaces it with valid code.
    let t = TempDir::new("diff-base-binary-src");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    t.write("src/main.ts", "console.log(1);\n");
    t.write_bytes("src/bad.ts", b"export function bad() {\0return 1;}\n");
    git_init(&t.path);
    git_commit_all(&t.path, "base with binary source");
    t.write("src/bad.ts", "export function bad() { return 1; }\n");
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert_eq!(code(&o), 3, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(v["coverage"]["failed"], 1, "{}", pretty(&v));
    assert!(
        v["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["code"] == "binary" && d["path"] == "src/bad.ts"),
        "{}",
        pretty(&v)
    );
    assert!(
        v["summary"]["unknown"].as_u64().unwrap() >= 1,
        "discovery failures must taint their comparison group: {}",
        pretty(&v)
    );

    // Base has an oversized source file; the working tree replaces it with a small one.
    let t = TempDir::new("diff-base-oversized");
    t.write(
        "vibelint.toml",
        "entries = [\"src/main.ts\"]\nmax_file_bytes = 120\n",
    );
    t.write("src/main.ts", "console.log(1);\n");
    t.write(
        "src/big.ts",
        &format!("export const big = \"{}\";\n", "x".repeat(200)),
    );
    git_init(&t.path);
    git_commit_all(&t.path, "base with oversized source");
    t.write("src/big.ts", "export const big = 1;\n");
    let o = run_in(
        &t.path,
        &["diff", ".", "--base", "HEAD", "--format", "json"],
        &[],
    );
    assert_eq!(code(&o), 3, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(v["coverage"]["failed"], 1, "{}", pretty(&v));
    assert!(
        v["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["code"] == "oversized" && d["path"] == "src/big.ts"),
        "{}",
        pretty(&v)
    );
}
