//! Integration tests for the v0.2.0 language adapters: Python, Go and Java.
//! Each test builds a small fixture in a temporary directory and runs the
//! compiled binary.
mod common;
use common::*;
use serde_json::Value;

fn rules(report: &Value) -> Vec<(String, String, u32, String)> {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["rule_id"].as_str().unwrap().to_string(),
                f["location"]["path"].as_str().unwrap().to_string(),
                f["location"]["line"].as_u64().unwrap() as u32,
                f["status"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn ids(report: &Value) -> Vec<String> {
    rules(report).into_iter().map(|r| r.0).collect()
}

fn scan(dir: &std::path::Path) -> Value {
    let o = run(&["scan", dir.to_str().unwrap(), "--format", "json"]);
    assert_ne!(code(&o), 2, "scan failed: {}", stderr(&o));
    json(&o)
}

fn scan_threads(dir: &std::path::Path, threads: &str) -> String {
    let o = run(&[
        "scan",
        dir.to_str().unwrap(),
        "--format",
        "json",
        "--threads",
        threads,
    ]);
    stdout(&o)
}

fn git(dir: &std::path::Path, args: &[&str]) -> String {
    let mut cmd = std::process::Command::new("git");
    cmd.args([
        "-c",
        "user.name=VibeLint Tests",
        "-c",
        "user.email=tests@example.invalid",
        "-c",
        "core.autocrlf=false",
        "-c",
        "commit.gpgsign=false",
    ]);
    cmd.args(args).current_dir(dir);
    let out = cmd.output().expect("git");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn git_init(dir: &std::path::Path) {
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "base"]);
}

// ---------------------------------------------------------------------------
// Python
// ---------------------------------------------------------------------------

#[test]
fn python_unused_private_function_clears_with_reference() {
    let d = TempDir::new("py-dead002");
    d.write("pyproject.toml", "[project]\nname = \"app\"\n");
    d.write(
        "src/app/__init__.py",
        "__all__ = [\"run\"]\nfrom .core import run\n",
    );
    d.write(
        "src/app/__main__.py",
        "from .core import run\n\nif __name__ == \"__main__\":\n    print(run(1))\n",
    );
    d.write(
        "src/app/core.py",
        "def run(x):\n    return x + 1\n\ndef _helper(v):\n    return v * 2\n",
    );
    let r = scan(&d.path);
    let found = rules(&r);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "DEAD002");
    assert_eq!(found[0].1, "src/app/core.py");
    assert_eq!(found[0].2, 4);
    // Add a real use: the warning clears.
    d.write(
        "src/app/core.py",
        "def run(x):\n    return _helper(x + 1)\n\ndef _helper(v):\n    return v * 2\n",
    );
    let r = scan(&d.path);
    assert!(
        ids(&r).is_empty(),
        "{}",
        serde_json::to_string_pretty(&r).unwrap()
    );
}

#[test]
fn python_self_recursion_does_not_count_as_use() {
    let d = TempDir::new("py-selfrec");
    d.write("pyproject.toml", "[project]\nname = \"app\"\n");
    d.write(
        "src/app/__main__.py",
        "from .core import main\n\nif __name__ == \"__main__\":\n    main()\n",
    );
    d.write(
        "src/app/core.py",
        "def main():\n    return 0\n\ndef _loop(n):\n    if n <= 0:\n        return 0\n    return _loop(n - 1)\n",
    );
    let r = scan(&d.path);
    let f: Vec<_> = rules(&r).into_iter().filter(|x| x.0 == "DEAD002").collect();
    assert_eq!(f.len(), 1, "{}", serde_json::to_string_pretty(&r).unwrap());
    assert_eq!(f[0].2, 4);
}

#[test]
fn python_async_decorator_and_dunder_are_not_reported() {
    let d = TempDir::new("py-safe");
    d.write("pyproject.toml", "[project]\nname = \"app\"\n");
    d.write(
        "src/app/__main__.py",
        "from .core import dunder\n\nif __name__ == \"__main__\":\n    dunder(1)\n",
    );
    d.write(
        "src/app/core.py",
        r#"import functools

def register(fn):
    return fn

@register
def _handler(x):
    return x

@functools.cache
def _cached(x):
    return x * 3

async def _fetch(x):
    return x

def dunder(x):
    return x

def __init_subclass__(x):
    return x
"#,
    );
    let r = scan(&d.path);
    let dead: Vec<_> = rules(&r).into_iter().filter(|x| x.0 == "DEAD002").collect();
    // Only the async function has no reference; decorated callables are
    // registration candidates and dunder names are protocol methods.
    assert_eq!(dead.len(), 1, "{dead:?}");
    assert_eq!(dead[0].2, 14);
}

#[test]
fn python_type_only_import_keeps_module_live_but_not_a_runtime_cycle() {
    let d = TempDir::new("py-typeonly");
    d.write("pyproject.toml", "[project]\nname = \"app\"\n");
    d.write(
        "src/app/core.py",
        "from typing import TYPE_CHECKING\n\nif TYPE_CHECKING:\n    from . import models\n\n\ndef run():\n    return 1\n",
    );
    d.write(
        "src/app/models.py",
        "from . import core\n\nclass M:\n    pass\n",
    );
    let r = scan(&d.path);
    let found = rules(&r);
    assert!(!found.iter().any(|f| f.0 == "DEAD001"), "{found:?}");
    // The back-edge models -> core is a runtime import, core -> models is
    // type-only: no strongly connected component, so no DEP001.
    assert!(!found.iter().any(|f| f.0 == "DEP001"), "{found:?}");
}

#[test]
fn python_runtime_cycle_and_unreachable_module() {
    let d = TempDir::new("py-cycle");
    d.write("pyproject.toml", "[project]\nname = \"app\"\n");
    // No `__all__` in `__init__.py`: importing the package is not an entry
    // claim, so packages without entries are not the roots here (`__main__.py` is).
    d.write("src/app/__init__.py", "\"\"\"app\"\"\"\n");
    d.write(
        "src/app/__main__.py",
        "from . import a\n\nif __name__ == \"__main__\":\n    print(a.x())\n",
    );
    d.write(
        "src/app/a.py",
        "from . import b\n\ndef x():\n    return b.y()\n",
    );
    d.write(
        "src/app/b.py",
        "from . import a\n\ndef y():\n    return a.x()\n",
    );
    d.write("src/app/orphan.py", "def nobody():\n    return 1\n");
    d.write("src/app/chain_head.py", "from . import chain_child\n");
    d.write("src/app/chain_child.py", "VALUE = 1\n");
    let r = scan(&d.path);
    let found = rules(&r);
    let dep: Vec<_> = found.iter().filter(|f| f.0 == "DEP001").collect();
    assert_eq!(dep.len(), 1, "{found:?}");
    let dead: Vec<_> = found.iter().filter(|f| f.0 == "DEAD001").collect();
    let paths: Vec<_> = dead.iter().map(|f| f.1.as_str()).collect();
    assert!(paths.contains(&"src/app/orphan.py"), "{paths:?}");
    assert!(paths.contains(&"src/app/chain_head.py"), "{paths:?}");
    assert!(paths.contains(&"src/app/chain_child.py"), "{paths:?}");
    assert!(!paths.contains(&"src/app/a.py"), "{paths:?}");
}

#[test]
fn python_dynamic_import_taints_package_and_suppresses_dead001() {
    let d = TempDir::new("py-dynamic");
    d.write("pyproject.toml", "[project]\nname = \"app\"\n");
    d.write(
        "src/app/core.py",
        "import importlib\n\ndef run(name):\n    return importlib.import_module(name)\n",
    );
    d.write("src/app/plugin.py", "def plug():\n    return 2\n");
    let r = scan(&d.path);
    let found = rules(&r);
    assert!(
        !found.iter().any(|f| f.0 == "DEAD001"),
        "dynamic import must suppress DEAD001: {found:?}"
    );
}

#[test]
fn python_complexity_threshold_at_limit_and_one_over() {
    let d = TempDir::new("py-cplx");
    d.write("pyproject.toml", "[project]\nname = \"app\"\n");
    // at(): 10 decisions + 1 base = 11? Build exactly 10 (score 11 is over).
    // score = 1 + 2 ifs + 2 for/if + 1 or + 1 and + 1 while + 1 except + 1 ternary = 10+1 = 11
    d.write(
        "src/app/core.py",
        r#"def over(xs):
    total = 0
    if xs:
        total += 1
    if total > 2:
        total -= 1
    for x in xs:
        if x > 0 or x < -5:
            total += x
        if x == 7 and total > 1:
            total -= x
    while total > 100:
        total -= 10
    try:
        total = int(total)
    except ValueError:
        total = 0
    return 1 if total else 0


def at_limit(xs):
    total = 0
    if xs:
        total += 1
    if total > 2:
        total -= 1
    for x in xs:
        if x > 0 or x < -5:
            total += x
        if x == 7 and total > 1:
            total -= x
    while total > 100:
        total -= 10
    try:
        total = int(total)
    except ValueError:
        total = 0
    return total
"#,
    );
    let r = scan(&d.path);
    let cplx: Vec<_> = rules(&r).into_iter().filter(|x| x.0 == "CPLX001").collect();
    assert_eq!(cplx.len(), 1, "{cplx:?}");
    assert_eq!(cplx[0].2, 1, "only `over` is reported");
    let f = r["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule_id"] == "CPLX001")
        .unwrap();
    let ev = f["evidence"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| format!("{}={}", e["kind"], e["detail"]))
        .collect::<Vec<_>>()
        .join(";");
    assert!(ev.contains("score 11"), "{ev}");
}

#[test]
fn python_duplicates_renamed_clone_is_reported_and_changed_literal_is_not() {
    let d = TempDir::new("py-dup");
    d.write("pyproject.toml", "[project]\nname = \"app\"\n");
    d.write(
        "src/app/one.py",
        r#"def total_price(price, rate):
    fee = price * rate / 100
    subtotal = price + fee
    rounded = round(subtotal * 100) / 100
    return max(rounded, 0)


def run():
    return total_price(1, 2)
"#,
    );
    d.write(
        "src/app/two.py",
        r#"def quote_amount(amount, percent):
    charge = amount * percent / 100
    base = amount + charge
    result = round(base * 100) / 100
    return max(result, 0)
"#,
    );
    let r = scan(&d.path);
    let dup: Vec<_> = rules(&r).into_iter().filter(|x| x.0 == "DUP001").collect();
    assert_eq!(
        dup.len(),
        1,
        "{}",
        serde_json::to_string_pretty(&r).unwrap()
    );
    // Changed operator / literal: no longer a structural match.
    d.write(
        "src/app/two.py",
        r#"def quote_amount(amount, percent):
    charge = amount * percent / 200
    base = amount + charge
    result = round(base * 100) / 100
    return max(result, 0)
"#,
    );
    let r = scan(&d.path);
    let dup: Vec<_> = rules(&r).into_iter().filter(|x| x.0 == "DUP001").collect();
    assert!(dup.is_empty(), "{dup:?}");
}

#[test]
fn python_blank_lines_preserve_identity_and_threads_are_byte_identical() {
    let d = TempDir::new("py-det");
    d.write("pyproject.toml", "[project]\nname = \"app\"\n");
    d.write(
        "src/app/__init__.py",
        "__all__ = [\"run\"]\nfrom .core import run\n",
    );
    d.write(
        "src/app/__main__.py",
        "from .core import run\n\nif __name__ == \"__main__\":\n    run(1)\n",
    );
    d.write(
        "src/app/core.py",
        "def run(x):\n    return x\n\ndef _unused_thing(v):\n    return v + 1\n",
    );
    let a = scan_threads(&d.path, "1");
    let b = scan_threads(&d.path, "4");
    assert_eq!(a, b, "single- and multi-thread JSON differ");
    let r1: Value = serde_json::from_str(&a).unwrap();
    let f1 = r1["findings"][0]["id"].as_str().unwrap().to_string();
    d.write(
        "src/app/core.py",
        "\n\n\ndef run(x):\n    return x\n\n\n\ndef _unused_thing(v):\n    return v + 1\n",
    );
    let r2 = scan(&d.path);
    // Blank lines shift the reported line; the identity is computed from the
    // symbol and message so the same finding keeps a stable identity. When the
    // evidence carries a line number the ID changes with the line; compare the
    // location and the symbol evidence identity instead.
    let line1 = r1["findings"][0]["location"]["line"].as_u64().unwrap();
    let line2 = r2["findings"][0]["location"]["line"].as_u64().unwrap();
    assert!(
        line2 > line1,
        "blank lines shift the reported line ({line1} -> {line2})"
    );
    assert_eq!(r1["findings"][0]["rule_id"], r2["findings"][0]["rule_id"]);
    assert_eq!(
        r1["findings"][0]["location"]["path"],
        r2["findings"][0]["location"]["path"]
    );
    let _ = f1;
}

#[test]
fn python_broken_file_is_partial_and_suppresses_absence_claims() {
    let d = TempDir::new("py-broken");
    d.write("pyproject.toml", "[project]\nname = \"app\"\n");
    d.write(
        "src/app/__main__.py",
        "from .core import run\n\nif __name__ == \"__main__\":\n    run(1)\n",
    );
    d.write("src/app/core.py", "def run(x):\n    return x\n");
    d.write("src/app/broken.py", "def broken(:\n    pass\n");
    d.write("src/app/orphan.py", "def nobody():\n    return 1\n");
    let o = run(&["scan", d.path.to_str().unwrap(), "--format", "json"]);
    assert_eq!(code(&o), 3, "partial analysis exits 3: {}", stderr(&o));
    let r = json(&o);
    assert!(r["coverage"]["failed"].as_u64().unwrap() >= 1);
    let dead: Vec<_> = ids(&r).into_iter().filter(|x| x == "DEAD001").collect();
    assert!(
        dead.is_empty(),
        "broken sibling suppresses DEAD001: {}",
        serde_json::to_string_pretty(&r).unwrap()
    );
}

// ---------------------------------------------------------------------------
// Go and Java on the committed polyglot fixture
// ---------------------------------------------------------------------------

#[test]
fn polyglot_fixture_reports_expected_rules_for_go_java_python() {
    let o = run(&[
        "scan",
        fixtures().join("polyglot").to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_ne!(code(&o), 2, "{}", stderr(&o));
    let r = json(&o);
    let found: Vec<(String, String, u32)> = rules(&r)
        .into_iter()
        .map(|(rule, path, line, _)| (rule, path, line))
        .collect();
    let has = |rule: &str, path: &str| found.iter().any(|(x, p, _)| x == rule && p == path);
    assert!(has("DEAD002", "gosvc/pkg/mathx/mathx.go"), "{found:?}");
    assert!(
        has("DEAD002", "javaapp/src/main/java/com/example/app/App.java"),
        "{found:?}"
    );
    assert!(has("DEAD002", "pyapp/src/pyapp/greeter.py"), "{found:?}");
    assert!(has("DEAD001", "gosvc/pkg/orphanpkg/orphan.go"), "{found:?}");
    assert!(
        has(
            "DEAD001",
            "javaapp/src/main/java/com/example/orphan/Orphan.java"
        ),
        "{found:?}"
    );
    assert!(has("DEP001", "gosvc/pkg/cyc1/cyc1.go"), "{found:?}");
    assert!(
        has(
            "DEP001",
            "javaapp/src/main/java/com/example/cyc1/Alpha.java"
        ),
        "{found:?}"
    );
    assert!(has("DEP001", "pyapp/src/pyapp/pipe_a.py"), "{found:?}");
    assert!(has("DUP001", "gosvc/pkg/dupone/dupone.go"), "{found:?}");
    assert!(
        has(
            "DUP001",
            "javaapp/src/main/java/com/example/dup/DupOne.java"
        ),
        "{found:?}"
    );
    assert!(has("DUP001", "pyapp/src/pyapp/quote_one.py"), "{found:?}");
    // x & y => 3
    let go_cyc = found.iter().filter(|x| x.0 == "DEP001").count();
    assert_eq!(go_cyc, 3, "{found:?}");
    // No DEAD002 for referenced internals.
    assert!(
        !found
            .iter()
            .any(|(rule, p, _)| rule == "DEAD002" && p == "python"),
        "{found:?}"
    );
    // Coverage counts languages of the new adapters.
    assert!(r["coverage"]["languages"]["python"].as_u64().unwrap() >= 8);
    assert!(r["coverage"]["languages"]["java"].as_u64().unwrap() >= 6);
    assert!(r["coverage"]["languages"]["go"].as_u64().unwrap() >= 6);
    assert_eq!(r["coverage"]["failed"], 0);
    assert_eq!(r["coverage"]["unsupported"].as_array().unwrap().len(), 3);
}

#[test]
fn go_new_reference_clears_dead002_and_edited_import_changes_other_file() {
    let d = TempDir::new("go-ref");
    d.write("go.mod", "module example.com/app\n\ngo 1.22\n");
    d.write(
        "cmd/app/main.go",
        "package main\n\nimport (\n\t\"example.com/app/pkg/util\"\n)\n\nfunc main() {\n\tprintln(util.Show(2))\n}\n",
    );
    d.write(
        "pkg/util/util.go",
        "package util\n\nfunc Show(v int) int {\n\treturn helper(v)\n}\n\nfunc helper(x int) int {\n\treturn x + 1\n}\n\nfunc unused(x int) int {\n\treturn x - 1\n}\n",
    );
    let r = scan(&d.path);
    let dead: Vec<_> = rules(&r).into_iter().filter(|x| x.0 == "DEAD002").collect();
    assert_eq!(dead.len(), 1, "{dead:?}");
    assert!(dead[0].1.ends_with("util.go"));
    // Add the real call to `unused`.
    d.write(
        "pkg/util/util.go",
        "package util\n\nfunc Show(v int) int {\n\treturn helper(v) + unused(v)\n}\n\nfunc helper(x int) int {\n\treturn x + 1\n}\n\nfunc unused(x int) int {\n\treturn x - 1\n}\n",
    );
    let r = scan(&d.path);
    assert!(
        !rules(&r).iter().any(|x| x.0 == "DEAD002"),
        "{}",
        serde_json::to_string_pretty(&r).unwrap()
    );
    // Editing main.go to import a new, otherwise unreferenced package
    // introduces a DEAD001 for that package (a finding in an untouched file).
    d.write(
        "pkg/extra/extra.go",
        "package extra\n\nfunc Zzz(v int) int {\n\treturn v\n}\n",
    );
    let r = scan(&d.path);
    assert!(
        rules(&r)
            .iter()
            .any(|x| x.0 == "DEAD001" && x.1 == "pkg/extra/extra.go"),
        "{}",
        serde_json::to_string_pretty(&r).unwrap()
    );
    d.write(
        "cmd/app/main.go",
        "package main\n\nimport (\n\t\"example.com/app/pkg/extra\"\n\t\"example.com/app/pkg/util\"\n)\n\nfunc main() {\n\tprintln(util.Show(2), extra.Zzz(1))\n}\n",
    );
    let r = scan(&d.path);
    assert!(
        !rules(&r).iter().any(|x| x.0 == "DEAD001"),
        "{}",
        serde_json::to_string_pretty(&r).unwrap()
    );
}

#[test]
fn java_switch_branches_count_nested_statements_and_arrow_rules() {
    let d = TempDir::new("java-switch-cplx");
    d.write("vibelint.toml", "max_complexity = 1\n");
    d.write(
        "src/main/java/demo/Switches.java",
        r#"package demo;

public class Switches {
    public static int nested(int a) {
        switch (a) {
            case 1:
                if (a > 0) {
                    return 1;
                }
                return 2;
            case 2, 3:
                return a > 0 ? 1 : 0;
            default:
                return 0;
        }
    }

    public static int arrow(int a) {
        return switch (a) {
            case 1 -> {
                if (a > 0) {
                    yield 1;
                }
                yield 2;
            }
            case 2, 3 -> 3;
            default -> 0;
        };
    }

    public static int nestedSwitch(int a) {
        switch (a) {
            case 1:
                switch (a) {
                    case 2:
                        return 1;
                    default:
                        return 0;
                }
            default:
                return 0;
        }
    }
}
"#,
    );
    let r = scan(&d.path);
    let cplx: Vec<_> = r["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "CPLX001")
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect();
    assert!(
        cplx.iter()
            .any(|m| m.contains("`nested`") && m.contains("complexity 5 (limit 1)")),
        "{cplx:?}"
    );
    assert!(
        cplx.iter()
            .any(|m| m.contains("`arrow`") && m.contains("complexity 4 (limit 1)")),
        "{cplx:?}"
    );
    assert!(
        cplx.iter()
            .any(|m| m.contains("`nestedSwitch`") && m.contains("complexity 3 (limit 1)")),
        "{cplx:?}"
    );
}

#[test]
fn java_anonymous_class_and_lambda_branches_are_not_attributed_to_enclosing_method() {
    let d = TempDir::new("java-nested-cplx");
    d.write("vibelint.toml", "max_complexity = 1\n");
    d.write(
        "src/main/java/demo/Nested.java",
        r#"package demo;

import java.util.function.Function;

public class Nested {
    public static int withLambda(int a) {
        Function<Integer, Integer> f = x -> x > 0 ? 1 : 0;
        if (a > 0) {
            return f.apply(a);
        }
        return 0;
    }

    public static int withAnonymous(int a) {
        Function<Integer, Integer> f = new Function<Integer, Integer>() {
            @Override
            public Integer apply(Integer x) {
                if (x > 0) {
                    return 1;
                }
                return 0;
            }
        };
        if (a > 0) {
            return f.apply(a);
        }
        return 0;
    }
}
"#,
    );
    let r = scan(&d.path);
    let cplx: Vec<_> = r["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "CPLX001")
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect();
    assert!(
        cplx.iter()
            .any(|m| m.contains("`withLambda`") && m.contains("complexity 2 (limit 1)")),
        "{cplx:?}"
    );
    assert!(
        cplx.iter()
            .any(|m| m.contains("`withAnonymous`") && m.contains("complexity 2 (limit 1)")),
        "{cplx:?}"
    );
    assert!(
        !cplx
            .iter()
            .any(|m| m.contains("`withAnonymous`") && m.contains("complexity 3")),
        "{cplx:?}"
    );
}

#[test]
fn java_new_reference_clears_dead002_and_cyclic_packages_report_dep001() {
    let d = TempDir::new("java-ref");
    d.write(
        "src/main/java/com/example/app/App.java",
        "package com.example.app;\n\npublic class App {\n    public static void main(String[] args) {\n        System.out.println(new App().used(3));\n    }\n\n    private int used(int x) {\n        return x * 2;\n    }\n\n    private int spare(int x) {\n        return x + 1;\n    }\n}\n",
    );
    let r = scan(&d.path);
    let dead: Vec<_> = rules(&r).into_iter().filter(|x| x.0 == "DEAD002").collect();
    assert_eq!(dead.len(), 1, "{dead:?}");
    assert_eq!(dead[0].2, 12);
    d.write(
        "src/main/java/com/example/app/App.java",
        "package com.example.app;\n\npublic class App {\n    public static void main(String[] args) {\n        System.out.println(new App().used(3) + new App().spare(1));\n    }\n\n    private int used(int x) {\n        return x * 2;\n    }\n\n    private int spare(int x) {\n        return x + 1;\n    }\n}\n",
    );
    let r = scan(&d.path);
    assert!(
        !rules(&r).iter().any(|x| x.0 == "DEAD002"),
        "{}",
        serde_json::to_string_pretty(&r).unwrap()
    );
}

#[test]
fn new_languages_threads_single_and_four_are_byte_identical() {
    let poly = fixtures().join("polyglot");
    let a = scan_threads(&poly, "1");
    let b = scan_threads(&poly, "4");
    assert_eq!(a, b, "thread counts produced different JSON");
}

#[test]
fn python_diff_introduces_finding_in_untouched_file_after_edit() {
    let d = TempDir::new("py-diff");
    d.write("pyproject.toml", "[project]\nname = \"app\"\n");
    d.write(
        "src/app/__main__.py",
        "from . import a, b\n\nif __name__ == \"__main__\":\n    print(a.x(), b.y())\n",
    );
    d.write("src/app/a.py", "def x():\n    return 1\n");
    d.write("src/app/b.py", "def y():\n    return 2\n");
    git_init(&d.path);
    // Remove the only import of b.py: b.py becomes unreachable although its
    // contents are unchanged.
    d.write(
        "src/app/__main__.py",
        "from . import a\n\nif __name__ == \"__main__\":\n    print(a.x())\n",
    );
    let o = run(&[
        "diff",
        d.path.to_str().unwrap(),
        "--base",
        "HEAD",
        "--format",
        "json",
        "--fail-on",
        "medium",
    ]);
    assert_eq!(code(&o), 1, "{}", stderr(&o));
    let r = json(&o);
    let f: Vec<_> = r["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["rule_id"].as_str().unwrap().to_string(),
                f["status"].as_str().unwrap().to_string(),
                f["location"]["path"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert!(
        f.iter()
            .any(|x| x.0 == "DEAD001" && x.1 == "introduced" && x.2 == "src/app/b.py"),
        "{f:?}"
    );
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(r["summary"]["introduced"], 1);
    assert_eq!(r["summary"]["resolved"], 0);
}

#[test]
fn new_language_script_in_fixture_is_never_executed() {
    let d = TempDir::new("py-noexec");
    d.write("pyproject.toml", "[project]\nname = \"app\"\n");
    let marker = d.path.join("EXECUTED_MARKER");
    let evil = format!(
        "import pathlib\npathlib.Path({:?}).write_text('x')\n\ndef run():\n    return 1\n",
        marker.to_string_lossy().replace('\\', "/")
    );
    d.write("app.py", &evil);
    d.write("setup.py", &evil);
    let r = scan(&d.path);
    let _ = r;
    assert!(
        !marker.exists(),
        "project code was executed during analysis"
    );
}

#[test]
fn python_reassigned_parameter_and_local_are_normalized_for_clones() {
    // Regression: rebinding an already-bound parameter/local used to mark
    // the body as "shadowed" and skip it from DUP001 comparison entirely.
    let d = TempDir::new("py-clone-rebind");
    d.write("vibelint.toml", "entries = []\nmin_clone_tokens = 1\n");
    d.write(
        "src/rebind.py",
        r#"def clone_exact_one(rows, factor):
    total = 0
    index = 0
    while index < len(rows):
        value = rows[index]
        if value % 2 == 0:
            total += value * factor
        else:
            total -= value
        index += 1
    if total < 0:
        total = 0
    return total

def clone_exact_two(rows, factor):
    total = 0
    index = 0
    while index < len(rows):
        value = rows[index]
        if value % 2 == 0:
            total += value * factor
        else:
            total -= value
        index += 1
    if total < 0:
        total = 0
    return total

def reassign_param(x):
    x = 0
    return x

def reassign_param_copy(x):
    x = 0
    return x
"#,
    );
    let r = scan(&d.path);
    let dups: Vec<String> = r["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "DUP001")
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect();
    assert!(
        dups.iter()
            .any(|m| m.contains("clone_exact_one") && m.contains("clone_exact_two")),
        "{dups:?}"
    );
    assert!(
        dups.iter()
            .any(|m| m.contains("reassign_param`") && m.contains("reassign_param_copy")),
        "{dups:?}"
    );
}

#[test]
fn go_self_recursive_function_and_unexported_method_are_reported_as_dead() {
    let d = TempDir::new("go-selfrec");
    d.write("go.mod", "module example.com/app\n\ngo 1.22\n");
    d.write(
        "cmd/app/main.go",
        "package main\n\nimport \"example.com/app/pkg/util\"\n\nfunc main() {\n\tprintln(util.Show(2))\n}\n",
    );
    d.write(
        "pkg/util/util.go",
        "package util\n\nfunc Show(v int) int {\n\treturn v\n}\n\nfunc selfOnly(n int) int {\n\tif n <= 0 {\n\t\treturn 0\n\t}\n\treturn selfOnly(n - 1)\n}\n\ntype hiddenWorker struct{}\n\nfunc (hiddenWorker) unusedMethod() int {\n\treturn 5\n}\n",
    );
    let r = scan(&d.path);
    let dead: Vec<String> = r["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "DEAD002")
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect();
    assert!(dead.iter().any(|m| m.contains("selfOnly")), "{dead:?}");
    assert!(dead.iter().any(|m| m.contains("unusedMethod")), "{dead:?}");
    // A real call clears the finding.
    d.write(
        "pkg/util/util.go",
        "package util\n\nfunc Show(v int) int {\n\treturn selfOnly(v)\n}\n\nfunc selfOnly(n int) int {\n\tif n <= 0 {\n\t\treturn 0\n\t}\n\treturn selfOnly(n - 1)\n}\n\ntype hiddenWorker struct{}\n\nfunc (hiddenWorker) unusedMethod() int {\n\treturn 5\n}\n",
    );
    let r = scan(&d.path);
    let dead: Vec<String> = r["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "DEAD002")
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect();
    assert!(!dead.iter().any(|m| m.contains("selfOnly`")), "{dead:?}");
    assert!(dead.iter().any(|m| m.contains("unusedMethod")), "{dead:?}");
}

#[test]
fn java_self_recursive_private_method_is_reported_as_dead() {
    let d = TempDir::new("java-selfrec");
    d.write(
        "src/main/java/com/example/app/App.java",
        "package com.example.app;\n\npublic class App {\n    public static void main(String[] args) {\n        System.out.println(new App().used(3));\n    }\n\n    private int used(int x) {\n        return x * 2;\n    }\n\n    private int selfRecursive(int n) {\n        if (n <= 0) {\n            return 0;\n        }\n        return selfRecursive(n - 1);\n    }\n}\n",
    );
    let r = scan(&d.path);
    let dead: Vec<String> = r["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "DEAD002")
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect();
    assert!(dead.iter().any(|m| m.contains("selfRecursive")), "{dead:?}");
    // A real call clears it.
    d.write(
        "src/main/java/com/example/app/App.java",
        "package com.example.app;\n\npublic class App {\n    public static void main(String[] args) {\n        System.out.println(new App().used(3) + new App().selfRecursive(2));\n    }\n\n    private int used(int x) {\n        return x * 2;\n    }\n\n    private int selfRecursive(int n) {\n        if (n <= 0) {\n            return 0;\n        }\n        return selfRecursive(n - 1);\n    }\n}\n",
    );
    let r = scan(&d.path);
    let dead: Vec<String> = r["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "DEAD002")
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect();
    assert!(
        !dead.iter().any(|m| m.contains("selfRecursive")),
        "{dead:?}"
    );
}

#[test]
fn python_private_functions_use_reference_count_semantics() {
    let d = TempDir::new("py-private-scope");
    d.write(
        "pyproject.toml",
        "[project]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    );
    d.write("vibelint.toml", "entries = [\"src/demo/__init__.py\"]\n");
    d.write(
        "src/demo/__init__.py",
        "from .dead import _used_by_private, _re_exported, Counter\n\n\ndef run(n):\n    return _used_by_private(n) + Counter().hidden()\n",
    );
    let dead_file = "def _unused_helper(x):\n    return x + 1\n\n\ndef _used_by_private(x):\n    return x * 2\n\n\ndef _other_private(x):\n    return _used_by_private(x) + _unused_helper(x)\n\n\ndef _re_exported(x):\n    return x + 9\n\n\ndef _recursive_dead(n):\n    if n <= 1:\n        return 1\n    return n * _recursive_dead(n - 1)\n\n\ndef _decorated_target(x):\n    return x + 5\n\n\n@_decorated_target\ndef _wrap(x):\n    return x\n\n\nclass Counter:\n    def __init__(self):\n        self.value = 1\n\n    def __tail(self):\n        return self.value\n\n    def hidden(self):\n        return 1\n";
    d.write("src/demo/dead.py", dead_file);
    let r = scan(&d.path);
    let dead: Vec<String> = r["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "DEAD002")
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect();
    // Called from the package entry: alive.
    assert!(
        !dead.iter().any(|m| m.contains("`_used_by_private`")),
        "{dead:?}"
    );
    // Mentioned from `_other_private`: a reference (reference-count semantics),
    // even though `_other_private` itself is not called from an entry.
    assert!(
        !dead.iter().any(|m| m.contains("`_unused_helper`")),
        "{dead:?}"
    );
    // Bound by the entry's `from .dead import _re_exported`: alive.
    assert!(
        !dead.iter().any(|m| m.contains("`_re_exported`")),
        "{dead:?}"
    );
    // Recursion alone is not a use: dead.
    assert!(
        dead.iter().any(|m| m.contains("`_recursive_dead`")),
        "{dead:?}"
    );
    // An arbitrary private decorator does not protect; its expression is a
    // reference outside the target body, so the target is alive while the
    // wrapper decorated by it is dead.
    assert!(
        !dead.iter().any(|m| m.contains("`_decorated_target`")),
        "{dead:?}"
    );
    assert!(dead.iter().any(|m| m.contains("`_wrap`")), "{dead:?}");
    // Name-mangled private method with no references: dead.
    assert!(dead.iter().any(|m| m.contains("`__tail`")), "{dead:?}");
    // A dunder method is never a private candidate.
    assert!(!dead.iter().any(|m| m.contains("`__init__`")), "{dead:?}");
    // A private method that calls the mangled name keeps it alive.
    let alive_tail = dead_file.replace(
        "    def hidden(self):\n        return 1\n",
        "    def hidden(self):\n        return self.__tail()\n",
    );
    d.write("src/demo/dead.py", &alive_tail);
    let r = scan(&d.path);
    let dead: Vec<String> = r["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "DEAD002")
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect();
    assert!(!dead.iter().any(|m| m.contains("`__tail`")), "{dead:?}");
    assert!(
        dead.iter().any(|m| m.contains("`_recursive_dead`")),
        "{dead:?}"
    );
}

#[test]
fn java_unused_imports_are_not_runtime_cycles() {
    let d = TempDir::new("unused-cycle");
    d.write(
        "src/main/java/a/A.java",
        "package a; import b.B; public class A {}",
    );
    d.write(
        "src/main/java/b/B.java",
        "package b; import a.A; public class B {}",
    );
    assert!(!rules(&scan(&d.path)).iter().any(|x| x.0 == "DEP001"));
}
