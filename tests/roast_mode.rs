//! Integration tests for the offline "Roast My Code" mode.

mod common;

use common::*;
use std::collections::BTreeMap;

fn catalog(lang: &str) -> BTreeMap<String, Vec<String>> {
    let raw = if lang == "fa" {
        vibelint::roast::CATALOG_FA_JSON
    } else {
        vibelint::roast::CATALOG_EN_JSON
    };
    serde_json::from_str(raw).unwrap()
}

fn clean_project(t: &TempDir) {
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    write_pkg(t, "roast-fixture");
    let mut imports = String::new();
    let mut calls = Vec::new();
    for i in 0..3 {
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

fn add_orphan(t: &TempDir) {
    t.write(
        "src/orphan.ts",
        "export function orphanValue(a: number, b: number) {\n  const x = a * 41 + b;\n  const y = x - 19;\n  return y * 3 + 7;\n}\n",
    );
}

#[test]
fn roast_is_opt_in_for_json_and_deterministic() {
    let t = TempDir::new("roast-optin");
    clean_project(&t);
    let plain = json(&run_in(&t.path, &["scan", ".", "--format", "json"], &[]));
    assert!(
        plain.get("roast").is_none(),
        "roast must be disabled by default"
    );

    let a = run_in(&t.path, &["scan", ".", "--format", "json", "--roast"], &[]);
    let b = run_in(&t.path, &["scan", ".", "--format", "json", "--roast"], &[]);
    assert_eq!(code(&a), 0, "{}", stderr(&a));
    assert_eq!(
        stdout(&a),
        stdout(&b),
        "default roast output must be deterministic"
    );
    let v = json(&a);
    let roast = &v["roast"];
    assert_eq!(roast["category"], "clean");
    assert_eq!(roast["language"], "en");
    assert_eq!(roast["seed"], 0);
    assert_eq!(roast["catalog_version"], "1.0");
    let message = roast["message"].as_str().unwrap();
    assert!(catalog("en")["clean"].iter().any(|m| m == message));
    assert!(!message.contains('—'));
}

#[test]
fn roast_persian_messages_come_from_the_persian_catalog() {
    let t = TempDir::new("roast-fa");
    clean_project(&t);
    let o = run_in(
        &t.path,
        &["scan", ".", "--format", "json", "--roast", "--lang", "fa"],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let v = json(&o);
    assert_eq!(v["roast"]["language"], "fa");
    let message = v["roast"]["message"].as_str().unwrap();
    assert!(catalog("fa")["clean"].iter().any(|m| m == message));
    assert!(message
        .chars()
        .any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)));

    let text = stdout(&run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "text",
            "--no-color",
            "--roast",
            "--lang",
            "fa",
        ],
        &[],
    ));
    assert!(text.contains("Roast: "));
    assert!(text.contains(message));
    let md = stdout(&run_in(
        &t.path,
        &[
            "scan", ".", "--format", "markdown", "--roast", "--lang", "fa",
        ],
        &[],
    ));
    assert!(md.contains("## Roast My Code"));
    assert!(md.contains(message));
}

#[test]
fn seed_changes_selection_reproducibly() {
    let t = TempDir::new("roast-seed");
    clean_project(&t);
    let mut indices = std::collections::BTreeSet::new();
    let mut messages = std::collections::BTreeSet::new();
    for seed in 0..14u64 {
        let o = run_in(
            &t.path,
            &[
                "scan",
                ".",
                "--format",
                "json",
                "--roast",
                "--roast-seed",
                &seed.to_string(),
            ],
            &[],
        );
        let v = json(&o);
        assert_eq!(v["roast"]["seed"], seed);
        indices.insert(v["roast"]["template_index"].as_u64().unwrap());
        messages.insert(v["roast"]["message"].as_str().unwrap().to_string());
    }
    assert!(
        indices.len() > 1,
        "seeds should rotate through templates: {indices:?}"
    );
    assert!(messages.len() > 1);
    let a = json(&run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "json",
            "--roast",
            "--roast-seed",
            "9",
        ],
        &[],
    ));
    let b = json(&run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "json",
            "--roast",
            "--roast-seed",
            "9",
        ],
        &[],
    ));
    assert_eq!(a["roast"], b["roast"]);
}

#[test]
fn roast_category_matches_the_actual_dominant_finding() {
    let t = TempDir::new("roast-dead");
    clean_project(&t);
    add_orphan(&t);
    let v = json(&run_in(
        &t.path,
        &["scan", ".", "--format", "json", "--roast"],
        &[],
    ));
    assert_eq!(v["roast"]["category"], "dead");
    let message = v["roast"]["message"].as_str().unwrap();
    assert!(
        catalog("en")["dead"].iter().any(|m| m == message),
        "message must come from the dead catalog"
    );
}

#[test]
fn partial_scans_are_never_mocked() {
    let t = TempDir::new("roast-partial");
    clean_project(&t);
    add_orphan(&t);
    t.write_bytes("src/broken.ts", &[0xff, 0xfe, 0x00, 0xd8]);
    let o = run_in(&t.path, &["scan", ".", "--format", "json", "--roast"], &[]);
    assert_eq!(code(&o), 3, "partial analysis keeps exit code 3");
    let v = json(&o);
    assert_eq!(v["health"]["status"], "partial");
    assert_eq!(v["roast"]["category"], "partial");
    let message = v["roast"]["message"].as_str().unwrap();
    assert!(catalog("en")["partial"].iter().any(|m| m == message));
    // The same rule holds for an empty project.
    let empty = TempDir::new("roast-empty");
    empty.write("README.md", "nothing\n");
    let ev = json(&run_in(
        &empty.path,
        &["scan", ".", "--format", "json", "--roast"],
        &[],
    ));
    assert_eq!(ev["health"]["status"], "insufficient");
    assert_eq!(ev["roast"]["category"], "insufficient");
    let em = ev["roast"]["message"].as_str().unwrap();
    assert!(catalog("en")["insufficient"].iter().any(|m| m == em));
}

#[test]
fn html_dashboard_embeds_the_catalog_and_roast_controls() {
    let t = TempDir::new("roast-html");
    clean_project(&t);
    let o = run_in(&t.path, &["scan", ".", "--format", "html", "--roast"], &[]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let html = stdout(&o);
    assert!(html.contains("roast_catalog"));
    assert!(html.contains("Roast My Code"));
    assert!(html.contains("fnv1a32"));
    assert!(html.contains("\"category\":\"clean\""));
    // Quote payload is inert JSON inside the single data script.
    let start = html
        .find("<script id=\"report-data\" type=\"application/json\">")
        .unwrap();
    let body = &html[start..];
    let end = body.find("</script>").unwrap();
    let payload: serde_json::Value =
        serde_json::from_str(&body[body.find('>').unwrap() + 1..end]).unwrap();
    assert_eq!(payload["roast"]["category"], "clean");
    assert!(
        payload["roast_catalog"]["en"]["clean"]
            .as_array()
            .unwrap()
            .len()
            >= 7
    );
    assert!(
        payload["roast_catalog"]["fa"]["clean"]
            .as_array()
            .unwrap()
            .len()
            >= 7
    );
}

#[test]
fn invalid_language_is_a_usage_error() {
    let t = TempDir::new("roast-badlang");
    clean_project(&t);
    let o = run_in(&t.path, &["scan", ".", "--roast", "--lang", "de"], &[]);
    assert_eq!(code(&o), 2);
}

#[test]
fn catalog_messages_have_no_em_dash_and_every_category_has_variety() {
    for lang in ["en", "fa"] {
        let cat = catalog(lang);
        let total: usize = cat.values().map(|v| v.len()).sum();
        assert!(total >= 60, "{lang}: {total}");
        for (key, list) in &cat {
            assert!(list.len() >= 7, "{lang}/{key}");
            for m in list {
                assert!(!m.contains('—'), "em dash in {lang}/{key}: {m}");
                assert!(!m.trim().is_empty());
            }
        }
    }
}

#[test]
fn library_generation_matches_cli_selection() {
    let t = TempDir::new("roast-lib");
    clean_project(&t);
    add_orphan(&t);
    let v = json(&run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "json",
            "--roast",
            "--roast-seed",
            "5",
        ],
        &[],
    ));
    let settings = vibelint::config::Settings::load(&t.path, None).unwrap();
    let plan = vibelint::api::plan_scan(&t.path, &settings);
    let report = vibelint::api::finish_scan(plan, settings, None, Some(1));
    let lib = vibelint::roast::generate(&report, vibelint::roast::RoastLanguage::En, 5);
    assert_eq!(serde_json::to_value(&lib).unwrap(), v["roast"]);
}
