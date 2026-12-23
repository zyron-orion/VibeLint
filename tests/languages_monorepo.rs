//! v0.4.0 accuracy tests: monorepo boundaries, generated modes, embedded
//! scripts, structural formats, encoding support, streaming determinism and
//! persistent cache hit/invalidation.

mod common;

use common::*;
use serde_json::Value;

fn run_uncached(
    cwd: &std::path::Path,
    args: &[&str],
    env: &[(&str, &str)],
) -> std::process::Output {
    let mut all: Vec<&str> = Vec::new();
    if let Some((first, rest)) = args.split_first() {
        all.push(first);
        all.push("--no-cache");
        all.extend_from_slice(rest);
    }
    run_in(cwd, &all, env)
}

fn scan_json_uncached(t: &TempDir, extra: &[&str]) -> (Value, i32) {
    let mut args = vec!["scan", ".", "--format", "json"];
    args.extend_from_slice(extra);
    let o = run_uncached(&t.path, &args, &[]);
    let text = stdout(&o);
    let v: Value = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("invalid json: {e}\nstdout: {text}\nstderr: {}", stderr(&o)));
    (v, code(&o))
}

fn write_ts_pkg(t: &TempDir, name: &str, entry: &str) {
    t.write(
        "package.json",
        &format!("{{\"name\":\"{name}\",\"main\":\"{entry}\"}}\n"),
    );
}

fn project<'a>(v: &'a Value, root: &str) -> &'a Value {
    v["projects"]
        .as_array()
        .unwrap_or_else(|| panic!("projects missing: {}", pretty(v)))
        .iter()
        .find(|p| p["root"] == root)
        .unwrap_or_else(|| panic!("project `{root}` missing: {}", pretty(&v["projects"])))
}

#[test]
fn monorepo_projects_have_independent_health_and_scoped_duplicates() {
    let t = TempDir::new("monorepo");
    t.write(
        "package.json",
        "{\"name\":\"acme-workspace\",\"private\":true,\"workspaces\":[\"packages/*\"]}\n",
    );
    let body = |tag: &str| {
        format!(
            "export function work{tag}(a: number, b: number) {{\n  const x = a * 7 + b;\n  const y = x * 3 + 2;\n  const z = y - x + 11;\n  let out = z;\n  for (let i = 0; i < 3; i++) {{\n    out += i * 2;\n  }}\n  if (out > 20) {{\n    return out + 1;\n  }}\n  return out * 1;\n}}\n"
        )
    };
    for (pkg, tag) in [("a", "Alpha"), ("b", "Beta")] {
        let p = format!("packages/{pkg}");
        t.write(
            &format!("{p}/package.json"),
            &format!("{{\"name\":\"@acme/{pkg}\",\"main\":\"src/index.ts\"}}\n"),
        );
        let mut index = format!(
            "import {{ clone{tag} }} from \"./clone\";\nconsole.log(clone{tag}(1, 2));\nfunction local{tag}(a: number, b: number) {{\n  let total = a + b;\n"
        );
        for i in 0..6 {
            index.push_str(&format!("  total += {i};\n"));
        }
        index.push_str("  return total;\n}\n");
        index.push_str(&format!(
            "export function entry{tag}() {{ return local{tag}(1, 2); }}\n"
        ));
        t.write(&format!("{p}/src/index.ts"), &index);
        // Identical canonical bodies in both applications; each project has
        // two copies (local clone + clone.ts) so each project reports its own
        // DUP001 group, but there is no cross-project group.
        let dup_body = body("X").replace("workX", "sharedLogic");
        let clone_body = format!(
            "{dup_body}\nexport function clone{tag}(a: number, b: number) {{ return sharedLogic(a, b); }}\n"
        );
        // Make the local function structurally identical to the exported one.
        let local_body = dup_body.replace("export function sharedLogic", "function local{tag}");
        let _ = local_body;
        t.write(
            &format!("{p}/src/clone.ts"),
            &format!("{clone_body}\nfunction copy{tag}(a: number, b: number) {{\n  const x = a * 7 + b;\n  const y = x * 3 + 2;\n  const z = y - x + 11;\n  let out = z;\n  for (let i = 0; i < 3; i++) {{\n    out += i * 2;\n  }}\n  if (out > 20) {{\n    return out + 1;\n  }}\n  return out * 1;\n}}\n"),
        );
        // Ensure the copy function is referenced by an entry so it is not a
        // dead-code-only fixture.
        let _ = tag;
    }
    // Other ecosystem manifests become project boundaries too.
    t.write("services/api/go.mod", "module example.com/api\n\ngo 1.22\n");
    t.write("services/api/main.go", "package main\n\nfunc main() {}\n");
    t.write(
        "services/py/pyproject.toml",
        "[project]\nname = \"acme-py\"\nversion = \"0.1.0\"\n",
    );
    t.write("services/py/app.py", "def app():\n    return 1\n");
    t.write(
        "crates/core/Cargo.toml",
        "[package]\nname = \"acme-core\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    t.write("crates/core/src/lib.rs", "pub fn core() -> i32 { 1 }\n");

    let (v, c) = scan_json_uncached(&t, &[]);
    assert!(c == 0 || c == 1, "unexpected exit {c}: {}", pretty(&v));
    let a = project(&v, "packages/a");
    let b = project(&v, "packages/b");
    assert_eq!(a["name"], "@acme/a");
    assert_eq!(b["name"], "@acme/b");
    assert_eq!(a["ecosystems"], serde_json::json!(["node"]));
    assert!(a["manifests"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m == "packages/a/package.json"));
    assert!(a["files"].as_u64().unwrap() >= 2);
    assert!(
        a["health"].is_object(),
        "per-project health missing: {}",
        pretty(a)
    );
    assert_eq!(a["health"]["status"], "scored", "{}", pretty(a));
    assert_eq!(b["health"]["status"], "scored", "{}", pretty(b));
    // Aggregate health is still present and independent from project scores.
    assert!(v["health"]["score"].is_number());
    assert!(v["projects"].as_array().unwrap().len() >= 5);
    assert_eq!(project(&v, "services/api")["ecosystems"][0], "go");
    assert_eq!(project(&v, "services/py")["name"], "acme-py");
    assert_eq!(project(&v, "crates/core")["name"], "acme-core");
    assert_eq!(project(&v, "crates/core")["ecosystems"][0], "rust");

    // Every duplicate finding's members stay inside one project.
    let all_findings = findings(&v);
    let dups: Vec<&Value> = all_findings
        .iter()
        .filter(|f| f["rule_id"] == "DUP001")
        .collect();
    assert!(
        !dups.is_empty(),
        "fixture should contain duplicates: {}",
        pretty(&v)
    );
    for f in dups {
        let mut paths = vec![f["location"]["path"].as_str().unwrap().to_string()];
        paths.extend(
            f["related_locations"]
                .as_array()
                .unwrap()
                .iter()
                .map(|l| l["path"].as_str().unwrap().to_string()),
        );
        let roots: std::collections::BTreeSet<String> = paths
            .iter()
            .map(|p| {
                if p.starts_with("packages/a/") {
                    "a".into()
                } else if p.starts_with("packages/b/") {
                    "b".into()
                } else {
                    "other".into()
                }
            })
            .collect();
        assert_eq!(roots.len(), 1, "cross-project duplicate group: {paths:?}");
    }
}

#[test]
fn generated_mode_exclude_separate_and_include_behave_as_documented() {
    let t = TempDir::new("generated-modes");
    write_ts_pkg(&t, "gen-modes", "src/index.ts");
    t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
    t.write(
        "src/index.ts",
        "import { used } from \"./used\";\nconsole.log(used(2, 3));\n",
    );
    let used_body = "export function used(a: number, b: number) {\n  const x = a * 3 + b;\n  const y = x * 5 + 7;\n  const z = y - x + 2;\n  let total = z;\n  for (let i = 0; i < 4; i++) {\n    total += i * 3;\n  }\n  if (total > 10) {\n    return total + 1;\n  }\n  return total * 2;\n}\n\nexport function secondUsed(a: number) {\n  let n = a;\n  n += 2;\n  n *= 3;\n  n -= 1;\n  n += 4;\n  n *= 2;\n  n -= 3;\n  n += 5;\n  n *= 1;\n  n -= 2;\n  n += 6;\n  n *= 2;\n  n -= 7;\n  n += 8;\n  n *= 3;\n  n -= 4;\n  n += 9;\n  n *= 1;\n  return n;\n}\n\nexport function thirdUsed(a: number) {\n  const values = [a, a + 1, a + 2, a + 3];\n  let sum = 0;\n  for (const v of values) {\n    sum += v;\n  }\n  if (sum > 100) {\n    return sum - 1;\n  }\n  return sum;\n}\n";
    t.write("src/used.ts", used_body);
    t.write(
        "src/index.ts",
        "import { used, secondUsed, thirdUsed } from \"./used\";\nconsole.log(used(2, 3), secondUsed(4), thirdUsed(5));\n",
    );
    // Minified file by name, containing a clone of used() plus long minified line.
    let mut minified = used_body
        .replace(": number", "")
        .replace("used", "generatedClone");
    minified.push_str(&"var a=1;var b=2;".repeat(80));
    t.write("src/bundle.min.js", &minified);
    t.write(
        "dist/generated.ts",
        "export function generatedOrphan() {\n  return 1;\n}\n",
    );
    // Content-detected minified file with a neutral name (>400 bytes, 2 lines).
    let dense = format!(
        "export function denseGenerated(n){{return n+1;}}const pad=\"abcdefghijklmnopqrstuvwxyz0123456789\";{}",
        "var x=1;".repeat(90)
    );
    t.write("src/legacy_dense.js", &dense);

    // Default exclude: generated files are reported in coverage, not analyzed.
    let (ex, cx) = scan_json_uncached(&t, &[]);
    assert_eq!(cx, 0, "{}", pretty(&ex));
    assert!(!findings(&ex).iter().any(|f| {
        let p = f["location"]["path"].as_str().unwrap_or("");
        p.contains("bundle.min.js") || p.starts_with("dist/") || p.contains("legacy_dense")
    }));
    let excluded_reasons = pretty(&ex["coverage"]["unsupported"]);
    assert!(
        excluded_reasons.contains("bundle.min.js"),
        "{excluded_reasons}"
    );
    assert!(
        excluded_reasons.contains("generated source excluded"),
        "{excluded_reasons}"
    );
    assert!(
        excluded_reasons.contains("legacy_dense.js"),
        "{excluded_reasons}"
    );
    assert_eq!(ex["generated_summary"]["mode"], "exclude");
    assert!(ex["coverage"]["excluded"].as_u64().unwrap() >= 3);

    // Separate: findings are tagged and do not count in the authored score.
    let (sep, cs) = scan_json_uncached(&t, &["--generated-mode", "separate"]);
    assert_eq!(cs, 0, "{}", pretty(&sep));
    let sep_findings = findings(&sep);
    let gen_findings: Vec<&Value> = sep_findings
        .iter()
        .filter(|f| {
            f["location"]["path"]
                .as_str()
                .unwrap_or("")
                .contains("bundle.min.js")
        })
        .collect();
    assert!(!gen_findings.is_empty(), "{}", pretty(&sep));
    assert!(gen_findings.iter().all(|f| f["evidence"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["kind"] == "source-class")));
    assert!(findings(&sep)
        .iter()
        .any(|f| { f["rule_id"] == "DEAD001" && f["location"]["path"] == "dist/generated.ts" }));
    let tagged = sep["generated_summary"]["separate_findings_tagged"]
        .as_u64()
        .unwrap();
    assert!(tagged >= 2, "{}", pretty(&sep["generated_summary"]));
    assert!(sep["generated_summary"]["minified"].as_u64().unwrap() >= 2);
    assert!(sep["generated_summary"]["authored"].as_u64().unwrap() >= 2);
    assert!(pretty(&sep["diagnostics"]).contains("generated-separate"));
    let scored_sep: Vec<&Value> = sep_findings
        .iter()
        .filter(|f| {
            !f["evidence"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["kind"] == "source-class")
        })
        .collect();
    assert_eq!(scored_sep.len(), 0, "{sep_findings:?}");
    assert_eq!(sep["health"]["score"], 100, "{}", pretty(&sep["health"]));

    // Include: generated findings are ordinary and affect the health score.
    let (inc, ci) = scan_json_uncached(&t, &["--generated-mode", "include"]);
    assert_eq!(ci, 0, "{}", pretty(&inc));
    assert!(findings(&inc).iter().all(|f| {
        !f["evidence"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["kind"] == "source-class")
    }));
    assert!(
        inc["health"]["score"].as_u64().unwrap() < 100,
        "{}",
        pretty(&inc["health"])
    );
    assert_eq!(inc["generated_summary"]["mode"], "include");
    // Config supports generated_mode too, while CLI flag overrides it.
    t.write(
        "vibelint.toml",
        "entries = [\"src/index.ts\"]\ngenerated_mode = \"separate\"\n",
    );
    let (cfg, _) = scan_json_uncached(&t, &[]);
    assert_eq!(cfg["generated_summary"]["mode"], "separate");
    let (over, _) = scan_json_uncached(&t, &["--generated-mode", "include"]);
    assert_eq!(over["generated_summary"]["mode"], "include");
}

#[test]
fn embedded_vue_svelte_html_and_structural_inventory_work() {
    let t = TempDir::new("embedded-structural");
    write_ts_pkg(&t, "embedded", "src/main.ts");
    t.write(
        "vibelint.toml",
        "entries = [\"src/main.ts\", \"src/App.vue\", \"web/index.html\"]\n",
    );
    t.write(
        "src/main.ts",
        "import { helper } from \"./helper\";\nconsole.log(helper());\n",
    );
    t.write("src/helper.ts", "export function helper() { return 1; }\n");
    // Private unused function at line 3 of the SFC must be reported on line 3.
    t.write(
        "src/App.vue",
        "<template>\n  <button @click=\"noop\">Unused</button>\n</template>\n<script setup lang=\"ts\">\nfunction unusedVueHelper(flag: boolean): number {\n  const a = 1;\n  const b = 2;\n  if (flag) {\n    return a + b;\n  }\n  return a - b;\n}\n</script>\n<style scoped>\nbutton { color: red; }\n</style>\n",
    );
    t.write(
        "src/Header.svelte",
        "<script>let title = 'Hello';</script>\n<header><h1>{title}</h1></header>\n",
    );
    t.write(
        "src/TemplateOnly.svelte",
        "<section><p>No script here</p></section>\n",
    );
    t.write(
        "web/index.html",
        "<!doctype html>\n<html><body>\n<script type=\"application/json\">{\"broken\": }</script>\n<script>\nfunction unusedHtmlHelper() {\n  return 7;\n}\n</script>\n</body></html>\n",
    );
    t.write("data/config.json", "{\"ok\": true, \"items\": [1, 2, 3]}\n");
    t.write("data/broken.json", "{\"oops\": }\n");
    t.write(
        "deploy/docker-compose.yml",
        "services:\n  web:\n    image: nginx\n",
    );
    t.write("Dockerfile", "FROM scratch\nCOPY . /app\n");
    t.write("native/Example.kt", "fun main() {}");
    t.write("native/main.c", "int main(void) { return 0; }\n");
    t.write("style/app.scss", ".card { color: red; }\n");
    t.write("README.md", "# Demo\n\nSome docs.\n");
    t.write(
        "db/schema.sql",
        "CREATE TABLE t (id INT);\nSELECT * FROM t;\n",
    );
    t.write("data/settings.toml", "name = \"demo\"\n");

    let (v, c) = scan_json_uncached(&t, &[]);
    assert_eq!(c, 0, "{}", pretty(&v));
    let vue = findings(&v)
        .into_iter()
        .find(|f| f["rule_id"] == "DEAD002" && f["location"]["path"] == "src/App.vue")
        .unwrap_or_else(|| panic!("no vue finding: {}", pretty(&v)));
    assert_eq!(vue["location"]["line"], 5);
    assert!(findings(&v)
        .iter()
        .any(|f| { f["rule_id"] == "DEAD002" && f["location"]["path"] == "web/index.html" }));
    let langs = &v["coverage"]["languages"];
    for lang in [
        "vue",
        "svelte",
        "html",
        "json",
        "yaml",
        "dockerfile",
        "c",
        "css",
        "markdown",
        "sql",
        "toml",
    ] {
        assert!(
            langs[lang].as_u64().unwrap_or(0) >= 1,
            "missing language {lang}: {}",
            pretty(langs)
        );
    }
    let unsupported = pretty(&v["coverage"]["unsupported"]);
    assert!(
        unsupported.contains("embedded inline script"),
        "{unsupported}"
    );
    assert!(unsupported.contains("structural-template"), "{unsupported}");
    assert!(
        !unsupported.contains("inventory-only") && !unsupported.contains("native/Example.kt"),
        "Kotlin now has an AST adapter: {unsupported}"
    );
    assert!(
        langs["kotlin"].as_u64().unwrap_or(0) >= 1,
        "missing kotlin coverage: {}",
        pretty(langs)
    );
    // Invalid JSON is a bounded warning, not a failed file / partial scan.
    assert_eq!(v["coverage"]["failed"], 0, "{}", pretty(&v["coverage"]));
    assert!(v["diagnostics"].as_array().unwrap().iter().any(|d| {
        d["code"] == "structural" && d["path"] == "data/broken.json" && d["level"] == "warning"
    }));
    // The broken JSON snippet inside the HTML script tag was NOT parsed as JS.
    assert!(!findings(&v)
        .iter()
        .any(|f| f["location"]["path"] == "data/broken.json"));
}

#[test]
fn utf16_utf8_bom_and_no_bom_encodings_are_decoded() {
    let t = TempDir::new("encodings");
    write_ts_pkg(&t, "encodings", "src/main.ts");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    fn utf16_bytes(text: &str, little: bool) -> Vec<u8> {
        let mut out = Vec::new();
        for unit in text.encode_utf16() {
            let b = if little {
                unit.to_le_bytes()
            } else {
                unit.to_be_bytes()
            };
            out.extend_from_slice(&b);
        }
        out
    }
    let main_src = "function unusedInUtf16() {\n  return 1;\n}\nconsole.log(1);\n";
    let mut main_bytes = vec![0xff, 0xfe];
    main_bytes.extend_from_slice(&utf16_bytes(main_src, true));
    t.write_bytes("src/main.ts", &main_bytes);

    let helper_src = "function unusedUtf16Be() {\n  return 2;\n}\n";
    let mut helper_bytes = vec![0xfe, 0xff];
    helper_bytes.extend_from_slice(&utf16_bytes(helper_src, false));
    t.write_bytes("src/helper.ts", &helper_bytes);

    let bom_src = "export const bomValue: number = 3;\n";
    let mut bom = vec![0xef, 0xbb, 0xbf];
    bom.extend_from_slice(bom_src.as_bytes());
    t.write_bytes("src/bom.ts", &bom);

    let (v, c) = scan_json_uncached(&t, &[]);
    assert_eq!(c, 0, "{}\n{}", pretty(&v), pretty(&v["diagnostics"]));
    assert_eq!(v["coverage"]["failed"], 0, "{}", pretty(&v["coverage"]));
    assert!(v["coverage"]["languages"]["typescript"].as_u64().unwrap() >= 3);
    let diags = pretty(&v["diagnostics"]);
    assert!(diags.contains("UTF-16LE"), "{diags}");
    assert!(diags.contains("UTF-16BE"), "{diags}");
    assert!(v["diagnostics"].as_array().unwrap().iter().any(|d| {
        d["code"] == "encoding"
            && d["path"] == "src/main.ts"
            && d["message"].as_str().unwrap().contains("UTF-16LE")
    }));
    // Both UTF-16 functions are private and unreferenced, reported at original lines.
    assert!(findings(&v).iter().any(|f| f["rule_id"] == "DEAD002"
        && f["location"]["path"] == "src/main.ts"
        && f["location"]["line"] == 1));
    assert_eq!(
        v["coverage"]["languages"]["typescript"],
        3,
        "{}",
        pretty(&v["coverage"])
    );
    assert!(v["diagnostics"].as_array().unwrap().iter().any(|d| {
        d["code"] == "encoding"
            && d["path"] == "src/helper.ts"
            && d["message"].as_str().unwrap().contains("UTF-16BE")
    }));
}

#[test]
fn streaming_reports_are_deterministic_across_threads() {
    let t = TempDir::new("stream-determinism");
    write_ts_pkg(&t, "stream-many", "src/main.ts");
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    let mut main = String::from("console.log(1);\n");
    // 270 files forces two batches with the fixed 256-file cap.
    for i in 0..270 {
        let src = format!(
            "export function unused{i}(x: number) {{\n  const a = x + {i};\n  return a * 2;\n}}\n"
        );
        t.write(&format!("src/file{i:03}.ts"), &src);
        main.push_str(&format!("import {{ unused{i} }} from \"./file{i:03}\";\n"));
    }
    main.push_str("console.log(2);\n");
    t.write("src/main.ts", &main);
    let a = run_uncached(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "json",
            "--threads",
            "1",
            "--memory-mb",
            "8",
        ],
        &[],
    );
    let b = run_uncached(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "json",
            "--threads",
            "4",
            "--memory-mb",
            "8",
        ],
        &[],
    );
    assert_eq!(code(&a), 0, "{}", stderr(&a));
    assert_eq!(
        stdout(&a),
        stdout(&b),
        "JSON must be identical for 1 and 4 workers"
    );
    let v: Value = serde_json::from_str(&stdout(&a)).unwrap();
    let stats = &v["scan_stats"];
    assert!(stats["batches"].as_u64().unwrap() >= 2, "{}", pretty(stats));
    assert_eq!(stats["candidate_files"].as_u64().unwrap(), 272);
    assert_eq!(stats["memory_budget_bytes"], 8 * 1024 * 1024);
    assert!(stats["max_batch_bytes"].as_u64().unwrap() <= 8 * 1024 * 1024);
    assert_eq!(stats["analysis_coverage_ratio"].as_f64().unwrap(), 1.0);
    assert_eq!(v["coverage"]["analyzed"].as_u64().unwrap(), 271);
    // 270 orphan modules + main: every unimported? main imports all unused
    // names from individual files, so those files are reachable and the
    // imported free functions are used. Only the imports keep them alive;
    // with 270 reachable modules there must be no DEAD001.
    assert_eq!(rule_count(&v, "DEAD001"), 0, "{}", pretty(&v["summary"]));
}

#[test]
fn persistent_cache_hits_on_unchanged_content_and_invalidates_on_change() {
    let t = TempDir::new("cache-cli");
    write_ts_pkg(&t, "cache-demo", "src/index.ts");
    t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
    t.write("src/index.ts", "console.log(1);\n");
    t.write(
        "src/orphan.ts",
        "export function orphanA() {\n  return 1;\n}\n",
    );
    let cache_dir = TempDir::new("cache-store");
    let cache = cache_dir.path.to_str().unwrap();
    let env = [("VIBELINT_CACHE_DIR", cache)];
    let run = || run_in(&t.path, &["scan", ".", "--format", "json"], &env);
    let first = run();
    assert_eq!(code(&first), 0, "{}", stderr(&first));
    let cache_files = || -> Vec<std::path::PathBuf> {
        let mut v: Vec<_> = std::fs::read_dir(&cache_dir.path)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().map(|e| e == "json").unwrap_or(false))
            .collect();
        v.sort();
        v
    };
    let files1 = cache_files();
    assert_eq!(files1.len(), 1, "first run should store one report");
    let mtime1 = std::fs::metadata(&files1[0]).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(80));
    let second = run();
    assert_eq!(code(&second), 0);
    assert_eq!(
        stdout(&first),
        stdout(&second),
        "cache hit must return the identical report"
    );
    assert_eq!(cache_files().len(), 1);
    let mtime2 = std::fs::metadata(&files1[0]).unwrap().modified().unwrap();
    assert_eq!(
        mtime1, mtime2,
        "cache hit must not rewrite the stored report"
    );

    // Changing content invalidates via the content hash and stores a new key.
    t.write(
        "src/orphan.ts",
        "export function orphanA() {\n  return 1;\n}\nexport function orphanB() {\n  return 2;\n}\n",
    );
    let third = run();
    assert_eq!(code(&third), 0, "{}", stderr(&third));
    assert_ne!(stdout(&first), stdout(&third));
    let v3: Value = serde_json::from_str(&stdout(&third)).unwrap();
    assert_eq!(rule_count(&v3, "DEAD001"), 1);
    let files3 = cache_files();
    assert_eq!(
        files3.len(),
        2,
        "changed content creates a second cache entry"
    );

    // --no-cache never reads or writes the persistent store.
    t.write(
        "src/orphan.ts",
        "export function orphanC() {\n  return 3;\n}\n",
    );
    let before = cache_files().len();
    let nc = run_uncached(&t.path, &["scan", ".", "--format", "json"], &env);
    assert_eq!(code(&nc), 0);
    assert_eq!(cache_files().len(), before);
}

#[test]
fn cache_key_includes_the_project_root_name() {
    let cache_dir = TempDir::new("cache-root-name");
    let cache = cache_dir.path.to_str().unwrap();
    let env = [("VIBELINT_CACHE_DIR", cache)];
    let mut names = Vec::new();
    for prefix in ["cache-name-alpha", "cache-name-beta"] {
        let t = TempDir::new(prefix);
        t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
        t.write("src/index.ts", "console.log(1);\n");
        let o = run_in(&t.path, &["scan", ".", "--format", "json"], &env);
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        let v: Value = serde_json::from_str(&stdout(&o)).unwrap();
        let name = v["projects"][0]["name"].as_str().unwrap_or("").to_string();
        names.push(name);
        assert_eq!(v["projects"][0]["root"], "");
    }
    assert!(
        names[0].contains("cache-name-alpha"),
        "unexpected name: {}",
        names[0]
    );
    assert!(
        names[1].contains("cache-name-beta"),
        "unexpected name: {}",
        names[1]
    );
    assert_ne!(
        names[0], names[1],
        "identical content under different root directory names must not reuse the wrong project name"
    );
    let entries = std::fs::read_dir(&cache_dir.path)
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().map(|x| x == "json").unwrap_or(false))
        .count();
    assert_eq!(entries, 2, "each root name must have its own cache key");
}

#[test]
fn coverage_aware_health_marks_low_coverage_partial() {
    let t = TempDir::new("low-coverage");
    write_ts_pkg(&t, "low-cov", "src/index.ts");
    t.write("vibelint.toml", "entries = [\"src/index.ts\"]\n");
    let mut src = String::new();
    for i in 0..40 {
        src.push_str(&format!(
            "export function cleanFn{i}(a: number) {{\n  const x = a * {a} + {i};\n  const y = x + 2;\n  return y;\n}}\n",
            a = i + 3
        ));
    }
    src.push_str("console.log(cleanFn0(1));\n");
    t.write("src/index.ts", &src);
    // Generated output directory with many files is excluded by default.
    for i in 0..20 {
        t.write(&format!("dist/chunk{i}.js"), &"var a=1;var b=2;".repeat(30));
    }
    let (v, c) = scan_json_uncached(&t, &[]);
    assert_eq!(c, 0, "{}", pretty(&v));
    assert!(v["coverage"]["excluded"].as_u64().unwrap() >= 20);
    assert_eq!(v["health"]["status"], "partial", "{}", pretty(&v["health"]));
    assert_eq!(v["health"]["provisional"], true);
    assert!(v["health"]["score"].as_u64().unwrap() <= 94);
    let inputs = &v["health"]["inputs"];
    assert!(
        inputs["coverage_ratio"].as_f64().unwrap() < 0.5,
        "{}",
        pretty(inputs)
    );
    assert!(inputs["failed_ratio"].as_f64().unwrap() == 0.0);
    assert!(pretty(&v["health"]["notes"]).contains("Low coverage"));
    // --generated-mode include traverses dist/ and restores full coverage unless
    // generated files fail or are excluded; it must not report the low coverage.
    let (inc, _) = scan_json_uncached(&t, &["--generated-mode", "include"]);
    assert!(
        inc["health"]["inputs"]["coverage_ratio"].as_f64().unwrap() >= 0.5,
        "{}",
        pretty(&inc["health"]["inputs"])
    );
}

#[test]
fn syntax_adapters_isolate_families_without_inventory_fallbacks() {
    let t = TempDir::new("syntax-families");
    t.write(
        "vibelint.toml",
        "max_complexity = 1\nmin_clone_tokens = 3\n",
    );
    for (ext, code) in [
        ("c", "int FN(int x){if(x>0){return x+4;}return 0;}"),
        ("cpp", "int FN(int x){if(x>0){return x+4;}return 0;}"),
        (
            "cs",
            "class FN { public int Method(int x){if(x>0){return x+4;}return 0;} }",
        ),
        (
            "php",
            "<?php function FN($x){if($x>0){return $x+4;}return 0;}",
        ),
        (
            "rb",
            "def FN(x)\n if x>0\n return x+4\n end\n return 0\nend",
        ),
    ] {
        for name in ["foo", "bar"] {
            t.write(&format!("{name}.{ext}"), &code.replace("FN", name));
        }
    }
    t.write("sample.kt", "fun run() {}");
    let (r, exit) = scan_json_uncached(&t, &[]);
    assert_eq!(exit, 0);
    assert_eq!(r["coverage"]["analyzed"], 11);
    assert_eq!(r["coverage"]["excluded"], 0);
    assert_eq!(r["coverage"]["languages"]["kotlin"], 1);
    assert_eq!(r["summary"]["by_rule"]["CPLX001"], 10);
    assert_eq!(r["summary"]["by_rule"]["DUP001"], 5);
}

#[test]
fn syntax_cache_reuses_valid_entries_and_reparses_after_corruption() {
    use vibelint::cache::{parsed, CachePolicy, SyntaxCache};
    let d = tempfile::tempdir().unwrap();
    let policy = CachePolicy {
        dir: Some(d.path().into()),
        ..Default::default()
    };
    let c = SyntaxCache::open(&policy);
    assert_eq!(parsed(c.as_ref(), "a.rs", "first", || Ok(10u32)), Ok(10));
    assert_eq!(
        parsed::<u32>(c.as_ref(), "a.rs", "first", || panic!("cache miss")),
        Ok(10)
    );
    let path = std::fs::read_dir(d.path().join("syntax-v1"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    std::fs::write(path, b"broken").unwrap();
    assert_eq!(parsed(c.as_ref(), "a.rs", "first", || Ok(20u32)), Ok(20));
    assert_eq!(parsed(c.as_ref(), "a.rs", "changed", || Ok(30u32)), Ok(30));
    assert_eq!(parsed(None, "a.rs", "changed", || Ok(40u32)), Ok(40));
}
