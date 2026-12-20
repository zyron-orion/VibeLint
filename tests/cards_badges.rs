//! Integration tests for share cards (PNG/SVG) and SVG badges.

mod common;

use common::*;

const PNG_SIG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

fn clean_project(t: &TempDir) {
    t.write("vibelint.toml", "entries = [\"src/main.ts\"]\n");
    write_pkg(t, "card-fixture");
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

fn png_dims(bytes: &[u8]) -> (u32, u32) {
    assert!(bytes.len() > 24);
    assert_eq!(&bytes[..8], PNG_SIG, "valid PNG signature");
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    (w, h)
}

#[test]
fn card_png_and_svg_export_with_expected_dimensions() {
    let t = TempDir::new("card-export");
    clean_project(&t);
    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--card",
            "card.png",
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let png = std::fs::read(t.join("card.png")).unwrap();
    assert_eq!(png_dims(&png), (1200, 630));

    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--card",
            "card.svg",
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let svg = t.read("card.svg");
    assert!(svg.starts_with("<?xml version=\"1.0\""));
    assert!(svg.contains("xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg.contains("width=\"1200\" height=\"630\""));
    assert!(svg.contains("viewBox=\"0 0 1200 630\""));
    assert!(svg.contains("<title>VibeLint health card: 100/100 (grade A+)</title>"));
    assert!(svg.contains("VibeLint"));
    assert!(svg.contains("github.com/zyron-orion/VibeLint"));
    assert!(svg.contains("health-v1.0"));
    assert!(svg.contains("data:font/ttf;base64,"));
    assert!(!svg.contains("<script"));
    assert!(!svg.contains("href=\"http"));
    assert!(!svg.contains("https://"));

    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--card-size",
            "square",
            "--card",
            "square.png",
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(
        png_dims(&std::fs::read(t.join("square.png")).unwrap()),
        (1080, 1080)
    );
    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--card-theme",
            "dark",
            "--card",
            "dark.png",
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(std::fs::read(t.join("dark.png")).unwrap().len() > 10_000);
}

#[test]
fn card_contains_counts_roast_and_persian_rtl_when_requested() {
    let t = TempDir::new("card-content");
    clean_project(&t);
    t.write(
        "src/orphan.ts",
        "export function orphanValue(a: number, b: number) {\n  const x = a * 41 + b;\n  const y = x - 19;\n  return y * 3 + 7;\n}\n",
    );
    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--roast",
            "--lang",
            "en",
            "--card",
            "en.svg",
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let svg = t.read("en.svg");
    assert!(svg.contains("Dead code"));
    assert!(svg.contains("Duplicates"));
    assert!(svg.contains("Complexity"));
    assert!(svg.contains("Dependencies"));
    assert!(svg.contains("files analyzed"));
    assert!(svg.contains("score "));
    let ro = run_in(
        &t.path,
        &["scan", ".", "--format", "json", "--roast", "--lang", "en"],
        &[],
    );
    assert_eq!(code(&ro), 0, "{}", stderr(&ro));
    let rv = json(&ro);
    let roast_msg = rv["roast"]["message"].as_str().unwrap();
    let word = roast_msg
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .max_by_key(|w| w.len())
        .unwrap();
    assert!(
        svg.contains(word) || svg.contains(&word.replace('&', "&amp;")),
        "roast text `{roast_msg}` missing from card (looked for `{word}`)"
    );

    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--roast",
            "--lang",
            "fa",
            "--card-theme",
            "dark",
            "--card",
            "fa.svg",
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let fa = t.read("fa.svg");
    assert!(fa.contains("امتیاز سلامت پروژه"));
    assert!(fa.contains("کد مرده"));
    assert!(fa.contains("فایل تحلیل‌شده"));
    assert!(
        fa.contains('\u{202B}'),
        "Persian text must use an RTL embedding"
    );
    assert!(fa.contains("#241B16"));
    // Same content renders to a real PNG with Persian shaping.
    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--roast",
            "--lang",
            "fa",
            "--card-theme",
            "dark",
            "--card",
            "fa.png",
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(
        png_dims(&std::fs::read(t.join("fa.png")).unwrap()),
        (1200, 630)
    );
}

#[test]
fn card_privacy_defaults_and_optional_project_name() {
    let t = TempDir::new("card-privacy");
    clean_project(&t);
    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--card",
            "plain.svg",
        ],
        &[],
    );
    assert_eq!(code(&o), 0);
    let svg = t.read("plain.svg");
    let root = t.path.to_string_lossy().replace('\\', "/");
    assert!(!svg.contains(&root), "absolute host path leaked into card");
    assert!(!svg.to_lowercase().contains("users"));
    assert!(
        !svg.contains("src/main.ts"),
        "file paths must not appear on cards"
    );
    assert!(
        !svg.contains("card-privacy"),
        "project directory name must not appear by default"
    );

    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--project-name",
            "My <Secret> & \"Project\"",
            "--card",
            "named.svg",
        ],
        &[],
    );
    assert_eq!(code(&o), 0);
    let named = t.read("named.svg");
    assert!(named.contains("My &lt;Secret&gt; &amp; &quot;Project&quot;"));
    assert!(!named.contains("<Secret>"));

    // A very long project name is truncated with an ellipsis and does not break the SVG.
    let long = "x".repeat(200);
    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--project-name",
            &long,
            "--card",
            "long.svg",
        ],
        &[],
    );
    assert_eq!(code(&o), 0);
    let lng = t.read("long.svg");
    assert!(lng.contains("…"));
    assert!(!lng.contains(&long));
}

#[test]
fn card_exports_are_deterministic() {
    let t = TempDir::new("card-determinism");
    clean_project(&t);
    for name in ["a.png", "b.png", "a.svg", "b.svg"] {
        let o = run_in(
            &t.path,
            &[
                "scan",
                ".",
                "--format",
                "compact",
                "--no-color",
                "--roast",
                "--card",
                name,
            ],
            &[],
        );
        assert_eq!(code(&o), 0, "{}", stderr(&o));
    }
    assert_eq!(
        std::fs::read(t.join("a.png")).unwrap(),
        std::fs::read(t.join("b.png")).unwrap()
    );
    assert_eq!(t.read("a.svg"), t.read("b.svg"));
}

#[test]
fn card_output_path_safety_matches_report_outputs() {
    let t = TempDir::new("card-safety");
    clean_project(&t);
    t.write("existing.png", "keep");
    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--card",
            "existing.png",
        ],
        &[],
    );
    assert_eq!(code(&o), 2);
    assert_eq!(t.read("existing.png"), "keep");

    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--card",
            "card.jpg",
        ],
        &[],
    );
    assert_eq!(code(&o), 2, "unsupported extension must be refused");
    assert!(!t.exists("card.jpg"));

    let outside =
        std::env::temp_dir().join(format!("vibelint-card-outside-{}.png", std::process::id()));
    let _ = std::fs::remove_file(&outside);
    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--card",
            outside.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code(&o), 2, "outside root must be refused");
    assert!(!outside.exists());

    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--card",
            "src/main.ts",
        ],
        &[],
    );
    assert_eq!(code(&o), 2, "input file must not be overwritten");
    assert!(t.read("src/main.ts").contains("console.log"));
}

#[test]
fn badges_are_valid_svg_with_accessible_titles_and_no_scripts() {
    let t = TempDir::new("badge-clean");
    clean_project(&t);
    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--badge",
            "health.svg",
            "--badge",
            "grade=grade.svg",
            "--badge",
            "dead=dead.svg",
            "--badge",
            "duplicates=dup.svg",
            "--badge",
            "complexity=cplx.svg",
            "--badge",
            "deps=deps.svg",
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let health = t.read("health.svg");
    assert!(health.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(health.contains("role=\"img\""));
    assert!(health.contains("aria-label="));
    assert!(health.contains("<title>VibeLint health: 100/100 (grade A+)</title>"));
    assert!(health.contains(">VibeLint<"));
    assert!(health.contains(">100/100<"));
    assert!(
        health.contains("#15803D"),
        "grade A+ uses the accurate green color"
    );
    let grade = t.read("grade.svg");
    assert!(grade.contains(">A+<"));
    assert!(grade.contains("Code Health"));
    for name in ["dead.svg", "dup.svg", "cplx.svg", "deps.svg"] {
        let svg = t.read(name);
        assert!(svg.starts_with("<svg "), "{name}");
        assert!(svg.contains("<title>"), "{name}");
        assert!(svg.contains(">0<"), "{name}");
        assert!(!svg.contains("<script"), "{name}");
        assert!(!svg.contains("href="), "{name}");
        assert!(!svg.contains("url(http"), "{name}");
        assert!(!svg.contains("onload"), "{name}");
    }
}

#[test]
fn badges_show_insufficient_data_instead_of_perfect_scores() {
    let t = TempDir::new("badge-insufficient");
    t.write("README.md", "nothing\n");
    let o = run_in(
        &t.path,
        &[
            "scan",
            ".",
            "--format",
            "compact",
            "--no-color",
            "--badge",
            "health.svg",
            "--badge",
            "grade=grade.svg",
        ],
        &[],
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let health = t.read("health.svg");
    assert!(health.contains("insufficient data"));
    assert!(!health.contains("100/100"));
    let grade = t.read("grade.svg");
    assert!(grade.contains(">n/a<"));
    assert!(grade.contains("insufficient data"));
}

#[test]
fn badge_output_path_and_kind_validation() {
    let t = TempDir::new("badge-errors");
    clean_project(&t);
    t.write("exists.svg", "keep");
    let o = run_in(&t.path, &["scan", ".", "--badge", "exists.svg"], &[]);
    assert_eq!(code(&o), 2, "existing badge path must be refused");
    assert_eq!(t.read("exists.svg"), "keep");
    let o = run_in(&t.path, &["scan", ".", "--badge", "nope=badge.svg"], &[]);
    assert_eq!(code(&o), 2);
    assert!(!t.exists("badge.svg"));
    let o = run_in(&t.path, &["scan", ".", "--badge", "=badge.svg"], &[]);
    assert_eq!(code(&o), 2);
}

#[test]
fn html_dashboard_payload_exposes_health_and_card_studio() {
    let t = TempDir::new("card-html");
    clean_project(&t);
    let o = run_in(&t.path, &["scan", ".", "--format", "html"], &[]);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let html = stdout(&o);
    assert!(html.contains("Shareable result card"));
    assert!(html.contains("buildCardSvg"));
    assert!(html.contains("drawCard"));
    assert!(html.contains("card-preview"));
    assert!(html.contains("healthSection"));
    assert!(!html.contains("<script src"));
    assert!(!html.contains("href=\"http"));
    assert!(!html.contains("<link"));
}
