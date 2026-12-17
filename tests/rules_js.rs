//! Rule-level regression cases for JavaScript/TypeScript/JSX/TSX: live
//! references (JSX, exports, barrels, type-only imports, side-effect imports,
//! literal dynamic imports, computed imports), duplicate normalization
//! boundaries, complexity thresholds, runtime cycles and unused packages.

mod common;
use common::*;

fn clean_js_fixture(tag: &str) -> TempDir {
    let t = TempDir::new(tag);
    write_pkg(&t, "clean-fixture");
    t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
    t.write(
        "src/util.ts",
        "export function double(x: number) { return x * 2; }\nexport const label = \"u\";\n",
    );
    t.write(
        "src/index.ts",
        "import { double, label } from \"./util\";\nconsole.log(double(2), label);\n",
    );
    t
}

// ---------------------------------------------------------------------------
// Clean fixtures for JS, JSX, TS and TSX
// ---------------------------------------------------------------------------

#[test]
fn clean_js_jsx_ts_tsx_fixtures_have_no_findings() {
    let t = TempDir::new("clean-families");
    write_pkg(&t, "clean-families");
    t.write(
        "vibelint.toml",
        "entries = [\"src/index.ts\", \"src/index.mjs\", \"src/entry2.mjs\"]\n",
    );
    // TypeScript
    t.write(
        "src/util.ts",
        "export function double(x: number) { return x * 2; }\nexport const label = \"u\";\n",
    );
    t.write(
        "src/index.ts",
        "import { double, label } from \"./util\";\nconsole.log(double(2), label);\n",
    );
    // JavaScript (ESM)
    t.write(
        "src/helper.mjs",
        "export function wrap(value) { return { value, ready: true }; }\n",
    );
    t.write(
        "src/index.mjs",
        "import { wrap } from \"./helper.mjs\";\nconsole.log(wrap(1).value);\n",
    );
    // TSX with a React component rendered through JSX, plus JSX (plain) component
    t.write(
        "src/component.tsx",
        "export function Badge({ text }: { text: string }) { return <span>{text}</span>; }\n",
    );
    t.write("src/app.tsx", "import { Badge } from \"./component\";\nexport function App() { return <Badge text=\"ok\" />; }\n");
    t.write("src/plain.jsx", "import { Badge } from \"./component\";\nexport function Plain() { return <Badge text=\"plain\" />; }\n");
    t.write(
        "src/entry2.mjs",
        "import { Plain } from \"./plain.jsx\";\nconsole.log(Plain);\n",
    );

    let o = run_in(
        &t.path,
        &["scan", ".", "--format", "json", "--fail-on", "low"],
        &[],
    );
    assert_eq!(
        code(&o),
        0,
        "clean fixtures must have no findings: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    assert!(findings(&v).is_empty(), "{}", pretty(&v));
    let langs = &v["coverage"]["languages"];
    assert_eq!(v["coverage"]["failed"], 0, "{}", pretty(&v));
    assert!(langs["typescript"].as_u64().unwrap() >= 1);
    assert!(langs["javascript"].as_u64().unwrap() >= 1);
    assert!(langs["tsx"].as_u64().unwrap() >= 1, "{}", pretty(&v));
    assert!(langs["jsx"].as_u64().unwrap() >= 1, "{}", pretty(&v));
}

#[test]
fn used_react_component_rendered_only_as_jsx_is_not_dead() {
    let t = TempDir::new("react-jsx");
    write_pkg(&t, "react-app");
    t.write("vibelint.toml", "entries = [\"src/main.tsx\"]\n");
    t.write(
        "src/Widget.tsx",
        "export function Widget() { return <div>widget</div>; }\n",
    );
    t.write("src/main.tsx", "import { Widget } from \"./Widget\";\nexport function App() { return <Widget />; }\nconsole.log(App);\n");
    let o = run_in(
        &t.path,
        &["scan", ".", "--format", "json", "--fail-on", "low"],
        &[],
    );
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert!(
        findings(&v).is_empty(),
        "a component used only as a JSX tag must be live: {}",
        pretty(&v)
    );
}

#[test]
fn unused_private_function_is_reported() {
    let t = clean_js_fixture("unused-private");
    t.write("src/util.ts", "export function double(x: number) { return x * 2; }\nexport const label = \"u\";\nfunction neverCalled() { return 41; }\nfunction onlySelf() { return onlySelf(); }\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let dead: Vec<_> = findings(&v)
        .into_iter()
        .filter(|f| f["rule_id"] == "DEAD002")
        .collect();
    assert_eq!(
        dead.len(),
        2,
        "unused private and self-only: {}",
        pretty(&v)
    );
    assert!(
        dead.iter()
            .any(|f| f["message"].as_str().unwrap().contains("neverCalled")),
        "{}\n{}",
        stdout(&o),
        stderr(&o)
    );
    assert!(
        dead.iter()
            .any(|f| f["message"].as_str().unwrap().contains("onlySelf")),
        "a self-call alone does not prove external use: {}",
        pretty(&v)
    );
    for d in &dead {
        assert_eq!(d["severity"], "low");
        assert_eq!(d["location"]["path"], "src/util.ts");
        assert_eq!(d["category"], "dead");
    }
    // Exported functions are public API and are never DEAD002 candidates.
    assert!(dead
        .iter()
        .all(|d| !d["message"].as_str().unwrap().contains("double")));
}

#[test]
fn barrel_export_keeps_referenced_modules_live() {
    let t = TempDir::new("barrel");
    write_pkg(&t, "barrel");
    t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
    t.write(
        "src/components/index.ts",
        "export { Button } from \"./button\";\n",
    );
    t.write("src/components/button.ts", "export function Button() { return \"button\"; }\nexport function unusedButtonHelper() { return 1; }\n");
    t.write(
        "src/index.ts",
        "import { Button } from \"./components\";\nconsole.log(Button());\n",
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(
        rule_count(&v, "DEAD001"),
        0,
        "barrel re-export chain must be reachable: {}",
        pretty(&v)
    );
    // The module is reachable; only the module-level unused export is not a DEAD002 (exports are guarded).
    assert!(findings(&v).is_empty(), "{}", pretty(&v));
}

#[test]
fn type_only_import_keeps_type_live_but_is_not_a_runtime_cycle() {
    let t = TempDir::new("type-only");
    write_pkg(&t, "type-only");
    t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
    t.write("src/index.ts", "import type { Shape } from \"./types\";\nconst s: Shape = { area: 1 };\nconsole.log(s.area);\n");
    t.write("src/types.ts", "export interface Shape { area: number; }\nexport type Alias = Shape;\nexport function runtimeHelper() { return 1; }\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(
        rule_count(&v, "DEAD001"),
        0,
        "type-only import still makes types.ts live: {}",
        pretty(&v)
    );
    assert_eq!(
        rule_count(&v, "DEP001"),
        0,
        "type-only edges never form runtime cycles"
    );

    // A type-only edge in a cycle does not create a DEP001, and both remain live.
    let t2 = TempDir::new("type-cycle");
    write_pkg(&t2, "type-cycle");
    t2.write("vibelint.toml", "entries = [\"src/a.ts\"]\n");
    t2.write("src/a.ts", "import type { B } from \"./b\";\nexport type A = { b?: B };\nexport function a() { return 1; }\n");
    t2.write("src/b.ts", "import type { A } from \"./a\";\nexport type B = { a?: A };\nexport function b() { return 2; }\n");
    let o = run_in(&t2.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(
        rule_count(&v, "DEP001"),
        0,
        "type-only cycle must not be reported: {}",
        pretty(&v)
    );
    assert_eq!(rule_count(&v, "DEAD001"), 0, "{}", pretty(&v));
}

#[test]
fn side_effect_import_is_reachable() {
    let t = TempDir::new("side-effect");
    write_pkg(&t, "side-effect");
    t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
    t.write(
        "src/index.ts",
        "import \"./polyfill\";\nconsole.log(\"ready\");\n",
    );
    t.write("src/polyfill.ts", "console.log(\"installed\");\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert!(
        findings(&v).is_empty(),
        "a side-effect import makes the module reachable: {}",
        pretty(&v)
    );
}

#[test]
fn literal_dynamic_import_is_reachable() {
    let t = TempDir::new("dyn-import");
    write_pkg(&t, "dyn-import");
    t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
    t.write(
        "src/index.ts",
        "export async function load() { const m = await import(\"./lazy\"); return m.lazy; }\n",
    );
    t.write(
        "src/lazy.ts",
        "export const lazy = 1;\nexport function lazyUnused() { return 2; }\n",
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(
        rule_count(&v, "DEAD001"),
        0,
        "a literal dynamic import is a known edge: {}",
        pretty(&v)
    );
    assert!(findings(&v).is_empty(), "{}", pretty(&v));
}

#[test]
fn unresolved_computed_import_suppresses_unsupported_claims() {
    let t = TempDir::new("computed-import");
    write_pkg(&t, "computed-import");
    t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
    t.write("src/index.ts", "export async function load(name: string) { const m = await import(`./plugins/${name}`); return m; }\nconsole.log(load);\n");
    t.write(
        "src/plugins/alpha.ts",
        "export function alpha() { return 1; }\n",
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(
        rule_count(&v, "DEAD001"),
        0,
        "a computed import could reach any module; DEAD001 must be suppressed: {}",
        pretty(&v)
    );
    // The limitation must be explained.
    let diag = pretty(&v["diagnostics"]);
    assert!(
        v["diagnostics"].as_array().unwrap().iter().any(|d| {
            let c = d["code"].as_str().unwrap();
            let m = d["message"].as_str().unwrap();
            c.contains("dynamic")
                || c.contains("unresolved")
                || c.contains("unresolved-evidence")
                || m.contains("dynamic import")
        }),
        "computed import limitation must be explained: {diag}"
    );
    // Rules with adequate evidence still run: DEP002 can still fire for an unused package.
    t.write("package.json", "{ \"name\": \"computed-import\", \"dependencies\": { \"never-imported-pkg\": \"^1.0.0\" } }\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    let _v = json(&o);
    // Note: under the computed dynamic import in the same package, DEP002's
    // "complete evidence" requirement is not met in this package (a computed
    // import can load any package), so DEP002 is silent here by design. Prove
    // DEP002 still fires when its own evidence is complete: a second package
    // in the same scan, with no computed import, reports its unused dependency.
    t.write(
        "other/package.json",
        "{ \"name\": \"other-pkg\", \"dependencies\": { \"other-unused\": \"^1.0.0\" } }\n",
    );
    t.write("other/index.ts", "export const other = 1;\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    let v = json(&o);
    let dep2: Vec<_> = findings(&v)
        .into_iter()
        .filter(|f| f["rule_id"] == "DEP002")
        .collect();
    assert_eq!(
        dep2.len(),
        1,
        "DEP002 still has adequate evidence in the clean package: {}",
        pretty(&v)
    );
    assert_eq!(dep2[0]["location"]["path"], "other/package.json");
    // And the tainted package itself never gets a DEP002 claim.
    assert!(dep2.iter().all(|f| f["location"]["path"] != "package.json"));
}

#[test]
fn no_entry_point_skips_dead001_and_explains_how_to_supply_entries() {
    let t = TempDir::new("no-entry");
    write_pkg(&t, "no-entry");
    t.write("src/widget.ts", "export function widget() { return 1; }\n");
    t.write("src/other.ts", "export function other() { return 2; }\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(rule_count(&v, "DEAD001"), 0, "{}", pretty(&v));
    let diags = v["diagnostics"].as_array().unwrap();
    let d = diags
        .iter()
        .find(|d| d["code"] == "no-entry")
        .expect("a no-entry diagnostic");
    let msg = d["message"].as_str().unwrap();
    assert!(
        msg.contains("entries"),
        "must explain how to supply entries: {msg}"
    );
    assert!(
        msg.contains("vibelint.toml") || msg.contains("package.json"),
        "how to supply entries: {msg}"
    );
    // Adding entries establishes both roots.
    t.write(
        "vibelint.toml",
        "entries = [\"src/widget.ts\", \"src/other.ts\"]\n",
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    let v = json(&o);
    assert_eq!(
        rule_count(&v, "DEAD001"),
        0,
        "declared entries remove the claims: {}",
        pretty(&v)
    );
}

// ---------------------------------------------------------------------------
// DUP001 normalization boundaries
// ---------------------------------------------------------------------------

fn dup_fixture(tag: &str) -> TempDir {
    let t = TempDir::new(tag);
    t.write(
        "vibelint.toml",
        "entries = [\"src/entry.ts\"]\nmin_clone_tokens = 12\n",
    );
    t.write("src/entry.ts", "import { first } from \"./a\";\nimport { second } from \"./b\";\nconsole.log(first(1), second(2));\n");
    t
}

const BODY_A: &str = "export function first(seed: number) {\n  const first = seed * 100;\n  const second = first + 7;\n  const third = second * 3;\n  const fourth = third - 11;\n  const fifth = fourth + 13;\n  const sixth = fifth * 5;\n  const seventh = sixth - 17;\n  const eighth = seventh + 19;\n  return eighth;\n}\n";
const BODY_B_RENAMED: &str = "export function second(seed: number) {\n  const alpha = seed * 100;\n  const beta = alpha + 7;\n  const gamma = beta * 3;\n  const delta = gamma - 11;\n  const epsilon = delta + 13;\n  const zeta = epsilon * 5;\n  const eta = zeta - 17;\n  const theta = eta + 19;\n  return theta;\n}\n";

#[test]
fn renamed_bound_names_form_one_introduced_duplicate_group() {
    let t = dup_fixture("dup-renamed");
    t.write("src/a.ts", BODY_A);
    t.write("src/b.ts", BODY_B_RENAMED);
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let dup: Vec<_> = findings(&v)
        .into_iter()
        .filter(|f| f["rule_id"] == "DUP001")
        .collect();
    assert_eq!(dup.len(), 1, "{}", pretty(&v));
    for d in &dup {
        assert_eq!(d["severity"], "medium");
        assert_eq!(d["confidence"], "high");
        assert_eq!(d["related_locations"].as_array().unwrap().len(), 1);
    }
    let ev = pretty(&dup[0]["evidence"]);
    assert!(ev.contains("structural match"), "{ev}");
    assert!(
        ev.contains("Behavior differs")
            || ev.contains("behavior may differ")
            || ev.contains("behavior may differ")
            || ev.contains("may differ"),
        "must label as structural match: {ev}"
    );
}

#[test]
fn changed_operator_prevents_duplicate_match() {
    let t = dup_fixture("dup-op");
    t.write("src/a.ts", BODY_A);
    t.write(
        "src/b.ts",
        &BODY_B_RENAMED.replace("seed * 100", "seed + 100"),
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(
        rule_count(&v, "DUP001"),
        0,
        "a changed operator must not match: {}",
        pretty(&v)
    );
}

#[test]
fn changed_literal_prevents_duplicate_match() {
    let t = dup_fixture("dup-lit");
    t.write("src/a.ts", BODY_A);
    t.write(
        "src/b.ts",
        &BODY_B_RENAMED.replace("seed * 100", "seed * 101"),
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(
        rule_count(&v, "DUP001"),
        0,
        "a changed literal must not match: {}",
        pretty(&v)
    );
}

#[test]
fn distinct_free_calls_do_not_duplicate() {
    let t = dup_fixture("dup-free");
    t.write("src/a.ts", "import { render } from \"./render\";\nexport function first(seed: number) {\n  const first = seed * 100;\n  const second = first + 7;\n  const third = second * 3;\n  const fourth = third - 11;\n  const fifth = fourth + 13;\n  const sixth = fifth * 5;\n  const seventh = render(sixth);\n  return seventh + 19;\n}\n");
    t.write("src/b.ts", "import { format } from \"./format\";\nexport function second(seed: number) {\n  const alpha = seed * 100;\n  const beta = alpha + 7;\n  const gamma = beta * 3;\n  const delta = gamma - 11;\n  const epsilon = delta + 13;\n  const zeta = epsilon * 5;\n  const eta = format(zeta);\n  return eta + 19;\n}\n");
    t.write(
        "src/render.ts",
        "export function render(v: number) { return v + 1; }\n",
    );
    t.write(
        "src/format.ts",
        "export function format(v: number) { return v - 1; }\n",
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(
        rule_count(&v, "DUP001"),
        0,
        "distinct free-identifier calls are preserved: {}",
        pretty(&v)
    );
}

#[test]
fn tiny_wrappers_are_below_the_token_threshold() {
    let t = TempDir::new("dup-tiny");
    t.write("vibelint.toml", "entries = [\"src/entry.ts\"]\n");
    t.write(
        "src/entry.ts",
        "import { one } from \"./a\";\nimport { two } from \"./b\";\nconsole.log(one(), two());\n",
    );
    t.write(
        "src/a.ts",
        "export function one(x: number) { return x + 1; }\n",
    );
    t.write(
        "src/b.ts",
        "export function two(x: number) { return x + 1; }\n",
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(
        rule_count(&v, "DUP001"),
        0,
        "tiny wrappers are below the default minimum of 20 tokens: {}",
        pretty(&v)
    );
}

#[test]
fn three_member_clone_group_reports_each_member_once() {
    let t = TempDir::new("dup-three");
    t.write(
        "vibelint.toml",
        "entries = [\"src/entry.ts\"]\nmin_clone_tokens = 12\n",
    );
    t.write("src/entry.ts", "import { one } from \"./a\";\nimport { two, three } from \"./b\";\nconsole.log(one(1), two(2), three(3));\n");
    t.write("src/a.ts", &BODY_A.replace("first", "one"));
    t.write(
        "src/b.ts",
        &format!(
            "{}\n{}",
            BODY_B_RENAMED.replace("second", "two"),
            BODY_B_RENAMED.replace("second", "three").as_str()
        ),
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let dup: Vec<_> = findings(&v)
        .into_iter()
        .filter(|f| f["rule_id"] == "DUP001")
        .collect();
    assert_eq!(dup.len(), 1, "each group reported once: {}", pretty(&v));
    for d in &dup {
        let rel = d["related_locations"].as_array().unwrap();
        assert_eq!(
            rel.len(),
            2,
            "each member lists the other two: {}",
            pretty(d)
        );
        let ev = pretty(&d["evidence"]);
        assert!(ev.contains("3 functions share"), "{ev}");
    }
    let mut names: Vec<_> = std::iter::once(&dup[0]["location"])
        .chain(dup[0]["related_locations"].as_array().unwrap())
        .map(|l| l["path"].as_str().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, vec!["src/a.ts", "src/b.ts", "src/b.ts"]);
}

// ---------------------------------------------------------------------------
// CPLX001
// ---------------------------------------------------------------------------

fn ifs(n: usize) -> String {
    (1..=n)
        .map(|i| format!("  if (a > {i}) r += {i};\n"))
        .collect()
}

#[test]
fn complexity_at_limit_is_not_reported_and_one_over_is() {
    let t = TempDir::new("cplx");
    t.write(
        "vibelint.toml",
        "entries = [\"src/entry.ts\"]\nmax_complexity = 10\n",
    );
    t.write(
        "src/entry.ts",
        "export function entry(a: number) { return a; }\nconsole.log(entry);\n",
    );
    // Base complexity is 1, each `if` adds 1: 9 ifs -> complexity 10 (at the
    // limit, not reported), 10 ifs -> complexity 11 (reported).
    let at_limit = format!(
        "export function atLimit(a: number) {{\n  let r = 0;\n{}  return r;\n}}\n",
        ifs(9)
    );
    let over = format!(
        "export function overLimit(a: number) {{\n  let r = 0;\n{}  return r;\n}}\n",
        ifs(10)
    );
    t.write("src/a.ts", &at_limit);
    t.write("src/b.ts", &over);
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let c: Vec<_> = findings(&v)
        .into_iter()
        .filter(|f| f["rule_id"] == "CPLX001")
        .collect();
    assert!(
        c.iter()
            .any(|f| f["message"].as_str().unwrap().contains("overLimit")),
        "{}",
        pretty(&v)
    );
    assert!(
        c.iter()
            .all(|f| !f["message"].as_str().unwrap().contains("atLimit")),
        "at the limit (10) must not be reported: {}",
        pretty(&v)
    );
    let over_f = c
        .iter()
        .find(|f| f["location"]["path"] == "src/b.ts")
        .unwrap();
    assert_eq!(over_f["severity"], "low");
    let ev = pretty(&over_f["evidence"]);
    assert!(ev.contains("11") && ev.contains("10"), "{ev}");
    let _ = over;
}

#[test]
fn complexity_counts_documented_constructs_and_excludes_nested_bodies() {
    let t = TempDir::new("cplx-constructs");
    t.write(
        "vibelint.toml",
        "entries = [\"src/entry.ts\"]\nmax_complexity = 3\n",
    );
    t.write(
        "src/entry.ts",
        "export function entry(a: number) { return a; }\nconsole.log(entry);\n",
    );
    // if(1) + for(1) + && (1) => 1 + 3 = 4 > 3
    t.write("src/a.ts", "export function mixed(items: number[]) {\n  let t = 0;\n  for (const i of items) {\n    if (i > 0 && t < 10) {\n      t += i;\n    }\n  }\n  return t;\n}\n");
    // nested function bodies are excluded from the parent: parent = 1 + 1(if) = 2; inner = 1 + 2(ifs) = 3 (at limit)
    t.write("src/b.ts", "export function parent(a: number) {\n  if (a > 0) {\n    const inner = (b: number) => {\n      if (b > 1) { return 1; }\n      if (b > 2) { return 2; }\n      return 0;\n    };\n    return inner(a);\n  }\n  return 0;\n}\n");
    // try/catch adds 1; conditional expression adds 1 => 1 + 2 = 3 (at limit)
    t.write("src/c.ts", "export function guarded(a: number) {\n  try {\n    return a > 0 ? 1 : 0;\n  } catch {\n    return -1;\n  }\n}\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let c: Vec<_> = findings(&v)
        .into_iter()
        .filter(|f| f["rule_id"] == "CPLX001")
        .collect();
    assert_eq!(
        c.len(),
        1,
        "only mixed exceeds the limit of 3: {}",
        pretty(&v)
    );
    assert_eq!(c[0]["location"]["path"], "src/a.ts");
    assert!(
        c[0]["message"].as_str().unwrap().contains("complexity 4"),
        "{}",
        pretty(&c[0])
    );
}

// ---------------------------------------------------------------------------
// DEP001 runtime cycles (JS/TS coverage)
// ---------------------------------------------------------------------------

#[test]
fn runtime_cycle_is_reported_once_with_a_closed_path() {
    let t = TempDir::new("dep-cycle");
    t.write("vibelint.toml", "entries = [\"src/a.ts\"]\n");
    t.write(
        "src/a.ts",
        "import { b } from \"./b\";\nexport function a() { return b(); }\n",
    );
    t.write(
        "src/b.ts",
        "import { c } from \"./c\";\nexport function b() { return c(); }\n",
    );
    t.write(
        "src/c.ts",
        "import { a } from \"./a\";\nexport function c() { return a(); }\n",
    );
    let o = run_in(
        &t.path,
        &["scan", ".", "--format", "json", "--fail-on", "medium"],
        &[],
    );
    assert_eq!(
        code(&o),
        1,
        "DEP001 is medium severity: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    let d: Vec<_> = findings(&v)
        .into_iter()
        .filter(|f| f["rule_id"] == "DEP001")
        .collect();
    assert_eq!(
        d.len(),
        1,
        "one finding per strongly connected component: {}",
        pretty(&v)
    );
    assert_eq!(d[0]["severity"], "medium");
    assert_eq!(d[0]["category"], "deps");
    let ev = pretty(&d[0]["evidence"]);
    assert!(ev.contains("cycle-path"), "{ev}");
    assert!(
        ev.contains("src/a.ts") && ev.contains("src/b.ts") && ev.contains("src/c.ts"),
        "closed path lists all members: {ev}"
    );
    assert!(ev.contains("members"), "{ev}");
}

#[test]
fn acyclic_graph_has_no_cycle_finding() {
    let t = TempDir::new("dep-acyclic");
    t.write("vibelint.toml", "entries = [\"src/a.ts\"]\n");
    t.write(
        "src/a.ts",
        "import { b } from \"./b\";\nexport function a() { return b(); }\n",
    );
    t.write(
        "src/b.ts",
        "import { c } from \"./c\";\nexport function b() { return c(); }\n",
    );
    t.write("src/c.ts", "export function c() { return 1; }\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(rule_count(&v, "DEP001"), 0, "{}", pretty(&v));
}

// ---------------------------------------------------------------------------
// DEP002 unused packages
// ---------------------------------------------------------------------------

#[test]
fn unused_direct_runtime_package_is_reported_and_used_package_is_not() {
    let t = TempDir::new("dep-pkg");
    t.write("package.json", "{ \"name\": \"dep-pkg\", \"dependencies\": { \"used-pkg\": \"^1.0.0\", \"unused-pkg\": \"^1.0.0\", \"sub-used\": \"^1.0.0\" }, \"devDependencies\": { \"unused-dev\": \"^1.0.0\" } }\n");
    t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
    t.write(
        "src/index.ts",
        "import { thing } from \"used-pkg\";\nimport \"sub-used/subpath\";\nconsole.log(thing);\n",
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let d: Vec<_> = findings(&v)
        .into_iter()
        .filter(|f| f["rule_id"] == "DEP002")
        .collect();
    assert_eq!(
        d.len(),
        1,
        "only unused-pkg (subpath imports count as use): {}",
        pretty(&v)
    );
    assert_eq!(d[0]["severity"], "low");
    assert!(
        d[0]["message"].as_str().unwrap().contains("unused-pkg"),
        "{}",
        pretty(&d[0])
    );
    assert_eq!(d[0]["location"]["path"], "package.json");
    assert_eq!(d[0]["location"]["line"], 1);
    assert_eq!(d[0]["location"]["column"], 1);
    let ev = pretty(&d[0]["evidence"]);
    assert!(ev.contains("imports") || ev.contains("scope"), "{ev}");
}

#[test]
fn dep002_is_skipped_when_import_evidence_is_incomplete() {
    let t = TempDir::new("dep-pkg-uncertain");
    t.write(
        "package.json",
        "{ \"name\": \"dep-pkg-uncertain\", \"dependencies\": { \"maybe-used\": \"^1.0.0\" } }\n",
    );
    t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
    t.write("src/index.ts", "export async function load(name: string) { return await import(name); }\nconsole.log(load);\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert_eq!(
        rule_count(&v, "DEP002"),
        0,
        "a computed dynamic import makes package usage uncertain: {}",
        pretty(&v)
    );
}

#[test]
fn js_extensions_resolve_to_ts_sources_and_preserve_dead_code_detection() {
    let t = TempDir::new("ts-esm");
    t.write("src/main.ts", "import {run} from './run.js'; run();");
    t.write("src/run.ts", "export function run(){}");
    t.write("src/spare.ts", "export const spare=1;");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    let v = json(&o);
    assert_eq!(rule_count(&v, "DEAD001"), 1, "{}", pretty(&v));
    assert!(has_rule_at(&v, "DEAD001", "src/spare.ts", 1, None));
}

#[test]
fn jsx_spread_props_reference_local_function() {
    let t = TempDir::new("jsx-spread");
    t.write(
        "src/main.tsx",
        "function props(){return {id:'hello'}}; export const app = <div {...props()} />;",
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0);
    assert_eq!(rule_count(&json(&o), "DEAD002"), 0);
}
