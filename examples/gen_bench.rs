//! Deterministically generate a larger mixed Rust + TypeScript input for
//! smoke-testing and timing VibeLint. It writes only files under the target
//! directory, uses no randomness or clock, and never runs project code.
//!
//! Usage:
//!   cargo run --release --locked --example gen_bench -- <out_dir> [modules]
//!
//! `modules` defaults to 200 per language. The generated project contains:
//! * a Rust package whose `main.rs` declares `mod` trees with reachable
//!   modules, periodic dead private functions, duplicate functions and a
//!   highly branched function;
//! * a TypeScript project (`package.json`, `tsconfig.json`) with a reachable
//!   import chain, unreachable orphan modules, a duplicate pair, an unused
//!   private function, a runtime import cycle and used/unused dependencies.

use std::fs;
use std::path::{Path, PathBuf};

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create output directory");
    }
    fs::write(&path, content).expect("write generated file");
}

fn ts_duplicate_body(fn_name: &str, a: &str, b: &str) -> String {
    format!(
        "export function {fn_name}({a}: number, {b}: number) {{\n  const fee = {a} * {b} / 100;\n  const subtotal = {a} + fee;\n  return Math.round(subtotal * 100) / 100;\n}}\n"
    )
}

fn generate_ts(root: &Path, modules: usize) {
    write(
        root,
        "ts/package.json",
        "{\n  \"name\": \"vibelint-bench-ts\",\n  \"version\": \"0.0.0\",\n  \"private\": true,\n  \"dependencies\": {\n    \"bench-used-pkg\": \"^1.0.0\",\n    \"bench-unused-pkg\": \"^1.0.0\"\n  },\n  \"devDependencies\": {\n    \"typescript\": \"^5.0.0\"\n  }\n}\n",
    );
    write(
        root,
        "ts/tsconfig.json",
        "{\n  \"compilerOptions\": {\n    \"target\": \"ES2022\",\n    \"module\": \"ESNext\",\n    \"strict\": true,\n    \"baseUrl\": \".\",\n    \"paths\": { \"@bench/*\": [\"src/*\"] }\n  }\n}\n",
    );
    write(
        root,
        "ts/src/index.ts",
        "import { run0 } from \"./mod000\";\nimport { cycleEntry } from \"./cyc_a\";\nimport { dupA } from \"./dup_a\";\nimport { dupB } from \"./dup_b\";\nimport { makeLabel } from \"bench-used-pkg\";\n\nexport function entry(n: number): number {\n  return run0(n) + dupA(n) + dupB(n) + cycleEntry(n);\n}\nconsole.log(entry(1), makeLabel(\"x\"));\n",
    );
    for i in 0..modules {
        let next = if i + 1 < modules {
            format!("import {{ run{} }} from \"./mod{:03}\";\n", i + 1, i + 1)
        } else {
            String::new()
        };
        let body_call = if i + 1 < modules {
            format!("run{}(x) + {}", i + 1, i + 1)
        } else {
            "x + 0".to_string()
        };
        let extra = if i % 10 == 0 {
            format!("function unusedHelper{i:03}(x: number): number {{\n  return x + {i};\n}}\n")
        } else {
            String::new()
        };
        let complex = if i % 25 == 0 {
            let mut branches = String::new();
            for j in 1..=12 {
                branches.push_str(&format!("  if (x > {j}) {{\n    acc += {j};\n  }}\n"));
            }
            format!(
                "export function branchy{i:03}(x: number): number {{\n  let acc = 0;\n{branches}  return acc;\n}}\n"
            )
        } else {
            String::new()
        };
        write(
            root,
            &format!("ts/src/mod{i:03}.ts"),
            &format!(
                "{next}{extra}{complex}export function run{i}(x: number): number {{\n  return {body_call};\n}}\n"
            ),
        );
    }
    for i in 0..modules.min(20) {
        write(
            root,
            &format!("ts/src/orphan{i:03}.ts"),
            &format!(
                "export function orphan{i}(seed: number): number {{\n  const a = seed * 3 + {i};\n  const b = a - 1;\n  return a + b;\n}}\n"
            ),
        );
    }
    write(
        root,
        "ts/src/dup_a.ts",
        &ts_duplicate_body("dupA", "price", "rate"),
    );
    write(
        root,
        "ts/src/dup_b.ts",
        &ts_duplicate_body("dupB", "amount", "percent"),
    );
    write(
        root,
        "ts/src/cyc_a.ts",
        "import { cycleB } from \"./cyc_b\";\n\nexport function cycleEntry(n: number): number {\n  return n <= 0 ? 0 : cycleB(n - 1);\n}\nexport function cycleA(n: number): number {\n  return n <= 0 ? 1 : cycleB(n - 1);\n}\n",
    );
    write(
        root,
        "ts/src/cyc_b.ts",
        "import { cycleA } from \"./cyc_a\";\n\nexport function cycleB(n: number): number {\n  return n <= 0 ? 2 : cycleA(n - 1);\n}\n",
    );
}

fn generate_rust(root: &Path, modules: usize) {
    write(
        root,
        "rs/Cargo.toml",
        "[package]\nname = \"vibelint-bench-rs\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[dependencies]\n",
    );
    let mut main = String::new();
    for i in 0..modules {
        main.push_str(&format!("mod m{i:03};\n"));
    }
    main.push_str("fn main() {\n    let first = m000::run(1);\n    println!(\"{}\", first);\n}\n");
    write(root, "rs/src/main.rs", &main);
    for i in 0..modules {
        let next = if i + 1 < modules {
            format!("m{:03}::run(x)", i + 1)
        } else {
            "x + 0".to_string()
        };
        let extra = if i % 10 == 0 {
            format!("fn spare_helper_{i:03}(x: i32) -> i32 {{\n    x + {i}\n}}\n")
        } else {
            String::new()
        };
        let complex = if i % 25 == 0 {
            let mut branches = String::new();
            for j in 1..=12 {
                branches.push_str(&format!("    if x > {j} {{\n        acc += {j};\n    }}\n"));
            }
            format!("pub fn branchy_{i:03}(x: i32) -> i32 {{\n    let mut acc = 0;\n{branches}    acc\n}}\n")
        } else {
            String::new()
        };
        write(
            root,
            &format!("rs/src/m{i:03}.rs"),
            &format!("{extra}{complex}pub fn run(x: i32) -> i32 {{\n    {next}\n}}\n"),
        );
    }
    // Two duplicate functions in the same Rust language family.
    let dup = "pub fn scaled(price: i32, rate: i32) -> i32 {\n    let fee = price * rate / 100;\n    let subtotal = price + fee;\n    subtotal * 2\n}\n";
    write(root, "rs/src/dup_a.rs", &dup.replace("scaled", "scaledA"));
    write(root, "rs/src/dup_b.rs", &dup.replace("scaled", "scaledB"));
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| {
        eprintln!("usage: gen_bench <out_dir> [modules]");
        std::process::exit(2);
    });
    let modules: usize = args
        .next()
        .map(|s| {
            s.parse()
                .expect("module count must be a non-negative integer")
        })
        .unwrap_or(200);
    let root = PathBuf::from(out);
    if root.exists() {
        eprintln!("refusing to write into existing path {}", root.display());
        std::process::exit(2);
    }
    fs::create_dir_all(&root).expect("create output root");
    generate_ts(&root, modules);
    generate_rust(&root, modules);
    write(
        &root,
        "vibelint.toml",
        "entries = [\"ts/src/index.ts\", \"rs/src/main.rs\"]\n",
    );
    let files = fs::read_dir(root.join("ts/src"))
        .map(|d| d.count())
        .unwrap_or(0)
        + fs::read_dir(root.join("rs/src"))
            .map(|d| d.count())
            .unwrap_or(0)
        + 5;
    println!(
        "generated {} module(s) per language under {} ({} files, deterministic)",
        modules,
        root.display(),
        files
    );
}
