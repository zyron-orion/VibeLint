//! Rust acceptance case from the prompt (section 09) plus Rust-specific
//! positive/negative coverage: duplicate functions with renamed parameters,
//! cfg-gated and macro-referenced functions, a public library API and a
//! workspace member.

mod common;
use common::*;

#[test]
fn rust_acceptance_reports_dead002_on_spare_only() {
    let t = TempDir::new("rust-acc");
    copy_dir(&rust_acceptance_fixture(), &t.path);

    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(
        code(&o),
        0,
        "a completed scan with --fail-on off exits 0: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    let b = brief(&v);
    assert_eq!(b.len(), 1, "only spare should be reported: {}", pretty(&v));
    assert_eq!(
        b[0],
        ("DEAD002".into(), "current".into(), "src/main.rs".into(), 2)
    );
    let f = &findings(&v)[0];
    assert_eq!(f["severity"], "low");
    assert_eq!(f["category"], "dead");
    assert_eq!(f["location"]["column"], 1);
    assert!(
        f["message"].as_str().unwrap().contains("spare"),
        "{}",
        pretty(f)
    );
    assert!(
        brief(&v).iter().all(|(_, _, p, _)| p != "src/calc.rs"),
        "calc must be clean: {}",
        pretty(&v)
    );
    for (rule, _, path, _) in &b {
        assert!(
            !(rule == "DEAD002" && (path == "src/calc.rs")),
            "no finding on calc or twice"
        );
    }
    assert_eq!(v["coverage"]["failed"], 0);
    assert_eq!(v["coverage"]["analyzed"], 2);
    // --fail-on low gates on the low-severity DEAD002.
    let o = run_in(&t.path, &["scan", ".", "--fail-on", "low"], &[]);
    assert_eq!(code(&o), 1, "{}", stderr(&o));
}

#[test]
fn rust_acceptance_real_call_clears_spare() {
    let t = TempDir::new("rust-acc2");
    copy_dir(&rust_acceptance_fixture(), &t.path);
    let main = t.read("src/main.rs");
    // Add a real call to spare (from a reachable function).
    let updated = main.replace(
        "println!(\"{}\", callback(3));",
        "println!(\"{}\", callback(3));\n    let _ = spare();",
    );
    assert_ne!(updated, main);
    t.write("src/main.rs", &updated);
    let o = run_in(
        &t.path,
        &["scan", ".", "--format", "json", "--fail-on", "low"],
        &[],
    );
    assert_eq!(
        code(&o),
        0,
        "the warning on spare must clear: {}\n{}",
        stdout(&o),
        stderr(&o)
    );
    let v = json(&o);
    assert!(findings(&v).is_empty(), "{}", pretty(&v));
}

#[test]
fn rust_duplicate_functions_with_renamed_parameters() {
    let t = TempDir::new("rust-dup");
    t.write(
        "Cargo.toml",
        "[package]\nname = \"rust-dup\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    t.write("src/main.rs", "mod util;\n\nfn computed(seed: i32) -> i32 {\n    let first = seed * 100;\n    let second = first + 7;\n    let third = second * 3;\n    let fourth = third - 11;\n    let fifth = fourth + 13;\n    let sixth = fifth * 5;\n    let seventh = sixth - 17;\n    let eighth = seventh + 19;\n    eighth\n}\n\nfn other(seed: i32) -> i32 {\n    let alpha = seed * 100;\n    let beta = alpha + 7;\n    let gamma = beta * 3;\n    let delta = gamma - 11;\n    let epsilon = delta + 13;\n    let zeta = epsilon * 5;\n    let eta = zeta - 17;\n    let theta = eta + 19;\n    theta\n}\n\nfn main() {\n    println!(\"{} {}\", computed(1), other(2));\n    println!(\"{}\", util::twice(3));\n}\n");
    t.write("src/util.rs", "pub fn twice(x: i32) -> i32 { x * 2 }\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let dup: Vec<_> = findings(&v)
        .into_iter()
        .filter(|f| f["rule_id"] == "DUP001")
        .collect();
    assert_eq!(dup.len(), 1, "{}", pretty(&v));
    let mut paths: Vec<_> = std::iter::once(&dup[0]["location"])
        .chain(dup[0]["related_locations"].as_array().unwrap())
        .map(|l| {
            (
                l["path"].as_str().unwrap().to_string(),
                l["line"].as_u64().unwrap(),
            )
        })
        .collect();
    paths.sort();
    assert_eq!(
        paths,
        vec![
            ("src/main.rs".to_string(), 3),
            ("src/main.rs".to_string(), 15)
        ]
    );
    for d in &dup {
        assert_eq!(d["severity"], "medium");
        let ev = pretty(&d["evidence"]);
        assert!(ev.contains("structural match"), "{ev}");
        assert!(ev.contains("language-family"), "{ev}");
        assert!(ev.contains("rust"), "{ev}");
    }
}

#[test]
fn rust_cfg_gated_and_macro_referenced_functions_are_not_reported() {
    let t = TempDir::new("rust-cfg");
    t.write(
        "Cargo.toml",
        "[package]\nname = \"rust-cfg\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    t.write("src/main.rs", "#[cfg(test)]\nfn cfg_test_only() -> i32 { 3 }\n\n#[cfg(feature = \"x\")]\nfn cfg_feature() -> i32 { 4 }\n\nmacro_rules! call_macro { () => { macro_fn() } }\n\nfn macro_fn() -> i32 { 1 }\n\nfn main() {\n    println!(\"{}\", call_macro!());\n}\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    assert!(
        findings(&v).is_empty(),
        "cfg-gated and macro-referenced functions must not be reported: {}",
        pretty(&v)
    );
}

#[test]
fn rust_public_library_api_is_guarded() {
    let t = TempDir::new("rust-lib");
    t.write(
        "Cargo.toml",
        "[package]\nname = \"rust-lib\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    t.write("src/lib.rs", "pub fn api_entry() -> i32 { internal() }\nfn internal() -> i32 { 1 }\npub(crate) fn crate_only() -> i32 { 2 }\nfn unused_private() -> i32 { 3 }\n");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    // The public API is never reported; `internal` is called; `crate_only` is
    // visible beyond the file (not private); only the unused private function is reported.
    let b = brief(&v);
    assert!(
        b.iter()
            .any(|(r, _, p, l)| r == "DEAD002" && p == "src/lib.rs" && *l == 4),
        "{}",
        pretty(&v)
    );
    assert_eq!(
        b.iter().filter(|(r, _, _, _)| r == "DEAD002").count(),
        1,
        "{}",
        pretty(&v)
    );
    assert!(
        findings(&v)
            .iter()
            .all(|f| !f["message"].as_str().unwrap().contains("api_entry")),
        "{}",
        pretty(&v)
    );
    assert!(
        findings(&v)
            .iter()
            .all(|f| !f["message"].as_str().unwrap().contains("crate_only")),
        "{}",
        pretty(&v)
    );
}

#[test]
fn rust_workspace_member_is_analyzed() {
    let t = TempDir::new("rust-ws");
    t.write(
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/app\", \"crates/util\"]\nresolver = \"2\"\n",
    );
    t.write(
        "crates/app/Cargo.toml",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    t.write(
        "crates/app/src/main.rs",
        "fn unused_in_app() -> i32 { 1 }\n\nfn main() {\n    println!(\"{}\", util::used());\n}\n",
    );
    t.write(
        "crates/util/Cargo.toml",
        "[package]\nname = \"util\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    t.write(
        "crates/util/src/lib.rs",
        "pub fn used() -> i32 { 2 }\npub fn api_kept() -> i32 { 3 }\n",
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let b = brief(&v);
    assert!(
        b.iter()
            .any(|(r, _, p, l)| r == "DEAD002" && p == "crates/app/src/main.rs" && *l == 1),
        "workspace member main.rs must be analyzed: {}",
        pretty(&v)
    );
    assert!(
        b.iter().all(|(_, _, p, _)| !p.contains("crates/util")),
        "public lib API in workspace member must be guarded: {}",
        pretty(&v)
    );
    assert_eq!(v["coverage"]["languages"]["rust"], 2, "{}", pretty(&v));
}

#[test]
fn rust_module_tree_and_pub_reexport_guards() {
    let t = TempDir::new("rust-modtree");
    t.write(
        "Cargo.toml",
        "[package]\nname = \"rust-modtree\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    t.write("src/lib.rs", "mod helpers;\npub use helpers::exported_fn;\nmod inline_mod {\n    pub fn in_inline() -> i32 { 1 }\n    fn hidden_in_inline() -> i32 { 2 }\n}\n");
    t.write(
        "src/helpers.rs",
        "pub fn exported_fn() -> i32 { 1 }\nfn private_helper() -> i32 { 2 }\n",
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    // private_helper and hidden_in_inline are private and unreferenced.
    let dead = |name: &str| {
        findings(&v).iter().any(|f| {
            f["rule_id"] == "DEAD002"
                && f["message"]
                    .as_str()
                    .unwrap()
                    .contains(&format!("`{name}`"))
        })
    };
    assert!(dead("private_helper"), "{}", pretty(&v));
    assert!(dead("hidden_in_inline"), "{}", pretty(&v));
    assert!(
        !dead("exported_fn"),
        "a pub-re-exported function is externally visible: {}",
        pretty(&v)
    );
    assert!(
        !dead("in_inline"),
        "a pub fn in an inline module is externally visible: {}",
        pretty(&v)
    );
    assert!(
        findings(&v).iter().all(|f| f["rule_id"] != "DEAD001"),
        "the reachable module graph has no unreachable files: {}",
        pretty(&v)
    );
}

#[test]
fn rust_impl_associated_functions_and_comment_context_are_guarded() {
    // Regression from the self-scan:
    // 1. A private associated function (no `self`) declared in an `impl` block
    //    is not a `DEAD002` candidate: only private free functions are.
    // 2. A call on the line after a comment that ends with `.` or `::` must
    //    still count as a plain identifier use (comment text must not mark the
    //    following identifier as a member/path access).
    let t = TempDir::new("rust-impl-guard");
    t.write(
        "Cargo.toml",
        "[package]\nname = \"rust-impl-guard\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    let lib = concat!(
        "pub struct Thing;\n",
        "\n",
        "impl Thing {\n",
        "    fn helper(v: i32) -> i32 {\n",
        "        match v { 1 => 10, _ => 20 }\n",
        "    }\n",
        "\n",
        "    pub fn run(&self) -> i32 {\n",
        "        Self::helper(1)\n",
        "    }\n",
        "}\n",
        "\n",
        "// see the note about this helper.\n",
        "fn called_after_dot_comment(x: i32) -> i32 {\n",
        "    inner_after_colons(x) + 1\n",
        "}\n",
        "\n",
        "/* path:: */\n",
        "fn inner_after_colons(x: i32) -> i32 {\n",
        "    x * 2\n",
        "}\n",
        "\n",
        "fn really_unused() -> i32 {\n",
        "    3\n",
        "}\n",
        "\n",
        "pub fn entry() -> i32 {\n",
        "    let thing = Thing;\n",
        "    called_after_dot_comment(1) + thing.run() + really_unused() * 0\n",
        "}\n",
    );
    t.write("src/lib.rs", lib);
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0, "{}\n{}", stdout(&o), stderr(&o));
    let v = json(&o);
    let dead = |name: &str| {
        findings(&v).iter().any(|f| {
            f["rule_id"] == "DEAD002"
                && f["message"]
                    .as_str()
                    .unwrap()
                    .contains(&format!("`{name}`"))
        })
    };
    assert!(
        !dead("helper"),
        "an associated function in an impl block must never be reported: {}",
        pretty(&v)
    );
    assert!(
        !dead("called_after_dot_comment"),
        "a comment ending with a dot must not hide the call on the following line: {}",
        pretty(&v)
    );
    assert!(
        !dead("inner_after_colons"),
        "a comment ending with colons must not hide the call on the following line: {}",
        pretty(&v)
    );
    assert!(
        !dead("entry"),
        "a pub function is not a DEAD002 candidate: {}",
        pretty(&v)
    );
    // A private free function with no references at all is still reported.
    t.write(
        "src/lib.rs",
        &format!("{lib}\nfn truly_spare() -> i32 {{\n    7\n}}\n"),
    );
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    let v = json(&o);
    let dead = |name: &str| {
        findings(&v).iter().any(|f| {
            f["rule_id"] == "DEAD002"
                && f["message"]
                    .as_str()
                    .unwrap()
                    .contains(&format!("`{name}`"))
        })
    };
    assert!(
        dead("truly_spare"),
        "the guard must not hide real dead code: {}",
        pretty(&v)
    );
    assert!(!dead("helper"), "{}", pretty(&v));
}

#[test]
fn bench_and_parent_callback_are_live_but_an_unused_peer_is_not() {
    let t = TempDir::new("rust-parent");
    t.write("Cargo.toml", "[package]\nname='app'\nversion='0.1.0'\n");
    t.write("src/main.rs","mod child;\nfn callback() {}\n#[bench]\nfn measure() {}\nfn unused() {}\nfn main(){child::run()}");
    t.write("src/child.rs", "pub fn run(){super::callback()}");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    assert_eq!(code(&o), 0);
    let v = json(&o);
    assert_eq!(rule_count(&v, "DEAD002"), 1, "{}", pretty(&v));
    assert!(has_rule_at(&v, "DEAD002", "src/main.rs", 5, None));
}

#[test]
fn configured_custom_root_participates_in_rust_reachability() {
    let t = TempDir::new("custom-root");
    t.write("vibelint.toml", "entries=['src/custom.rs']");
    t.write("src/custom.rs", "mod linked; fn main(){linked::run()}");
    t.write("src/linked.rs", "pub fn run() {}");
    t.write("src/orphan.rs", "pub fn orphan() {}");
    let o = run_in(&t.path, &["scan", ".", "--format", "json"], &[]);
    let v = json(&o);
    assert_eq!(rule_count(&v, "DEAD001"), 1, "{}", pretty(&v));
    assert!(has_rule_at(&v, "DEAD001", "src/orphan.rs", 1, None));
}
