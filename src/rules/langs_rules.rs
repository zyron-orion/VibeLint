//! Rules for the v0.2 languages (Python, Go, Java): DEAD001 (unreachable
//! modules/packages), DEAD002 (unreferenced internal functions/methods),
//! DEP001 (runtime dependency cycles) and the partial-coverage taint logic.
//!
//! All functions are conservative: any unresolved construct (dynamic use,
//! missing imports, failed files, build tags, reflection) suppresses claims
//! for the affected scope instead of producing a finding.

use crate::langs::resolve::{
    build_go_graph, build_java_graph, build_py_graph, go_scc_cycles, java_scc_cycles,
    py_package_key, py_scc_cycles, reachable_from, GoGraph, JavaGraph, PyGraph,
};
use crate::langs::ParsedTs;
use crate::model::*;
use crate::pipeline::SideAnalysis;
use std::collections::{BTreeMap, BTreeSet};

fn parsed<'a>(side: &'a SideAnalysis, path: &str) -> Option<&'a ParsedTs> {
    side.files.get(path).and_then(|f| f.lang())
}

// ---------------------------------------------------------------------------
// Graph snapshots (also used by the MCP/HTML/report layers)
// ---------------------------------------------------------------------------

/// Rebuild graphs from the facts stored in a side (used when comparing or
/// inspecting). The side already carries the graphs built during analysis;
/// this helper exists for re-analysis from serialized facts.
pub fn graphs_from_facts(
    files: &BTreeMap<String, ParsedTs>,
    entries: &[String],
    python_markers: &[String],
    go_mods: &BTreeMap<String, String>,
) -> (PyGraph, GoGraph, JavaGraph) {
    let py = build_py_graph(files, entries, python_markers);
    let go = build_go_graph(files, go_mods);
    let java = build_java_graph(files);
    (py, go, java)
}

// ---------------------------------------------------------------------------
// DEAD001: Python
// ---------------------------------------------------------------------------

/// Python reachability: which files are reachable, plus tainting.
fn py_liveness(side: &SideAnalysis) -> (BTreeSet<String>, BTreeSet<String>, BTreeSet<String>) {
    let g = &side.py_graph;
    let reachable = reachable_from(&g.entries, &g.edges);
    // Tainted packages: a package directory with a wildcard import, a file
    // with a computed/dynamic reference (`globals()`, `getattr`, `importlib`,
    // `__import__`, `eval`, `exec`), an unresolved project import or a failed
    // file.
    let mut tainted_pkgs: BTreeSet<String> = BTreeSet::new();
    let mut tainted_files: BTreeSet<String> = BTreeSet::new();
    for f in &g.files {
        let Some(ts) = parsed(side, f) else { continue };
        let mut taint = g.tainted.contains(f);
        if !taint {
            let need = [
                "globals",
                "locals",
                "vars",
                "getattr",
                "setattr",
                "importlib",
                "__import__",
                "eval",
                "exec",
                "dispatch",
                "runpy",
                "pkgutil",
                "entry_points",
            ];
            for r in &ts.extras.refs {
                if need.contains(&r.name.as_str()) {
                    taint = true;
                    break;
                }
            }
        }
        // A file that failed to parse anywhere taints its package.
        if taint {
            tainted_files.insert(f.clone());
            tainted_pkgs.insert(py_package_key(g, f));
        }
    }
    for failed in side.lang_failed.keys() {
        if failed.ends_with(".py") || failed.ends_with(".pyi") {
            tainted_pkgs.insert(py_package_key(g, failed));
        }
    }
    (reachable, tainted_pkgs, tainted_files)
}

pub fn dead001_python(side: &SideAnalysis, diagnostics: &mut Vec<Diagnostic>) -> Vec<Finding> {
    let g = &side.py_graph;
    if g.files.is_empty() {
        return Vec::new();
    }
    let (reachable, tainted_pkgs, _) = py_liveness(side);
    // An unresolved import edge could reach any project module: suppress the
    // whole-project claim and explain why (and how to get it back) instead of
    // guessing.
    let mut taint: BTreeSet<String> = g.reach_taint.clone();
    taint.extend(g.tainted.iter().cloned());
    if !taint.is_empty() {
        diagnostics.push(Diagnostic::warning(
            "unresolved-evidence",
            format!(
                "Python unreachable-file claims are suppressed: {} file(s) have an unresolved or dynamic import edge ({}) that could reach any module; remove the dynamic import or add the module to `entries` to restore DEAD001",
                taint.len(),
                taint.iter().cloned().collect::<Vec<_>>().join(", ")
            ),
        ));
        return Vec::new();
    }
    let mut findings = Vec::new();
    // Packages with at least one entry point or reachable file define the
    // scope of claims: a package with no entry at all is skipped with an
    // explicit diagnostic instead of reporting every file.
    let pkg_of = |f: &str| py_package_key(g, f);
    let mut pkgs_with_entries: BTreeSet<String> = BTreeSet::new();
    for e in &g.entries {
        pkgs_with_entries.insert(pkg_of(e));
    }
    let mut reported_no_entry: BTreeSet<String> = BTreeSet::new();
    let mut roots_by_pkg: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for e in &g.entries {
        roots_by_pkg.entry(pkg_of(e)).or_default().insert(e.clone());
    }
    for f in &g.files {
        if reachable.contains(f) {
            continue;
        }
        let pkg = pkg_of(f);
        if tainted_pkgs.contains(&pkg) {
            continue;
        }
        // Only report when the owning project root has at least one entry.
        if !pkgs_with_entries.contains(&pkg) {
            if reported_no_entry.insert(pkg.clone()) {
                diagnostics.push(
                    Diagnostic::warning(
                        "no-entry",
                        "no entry point (script, __main__.py, test, __init__.py or configured entry) is reachable for this Python package directory; DEAD001 is skipped",
                    )
                    .with_path(pkg.clone()),
                );
            }
            continue;
        }
        let roots = roots_by_pkg.get(&pkg).cloned().unwrap_or_default();
        let evidence = vec![
            EvidenceItem::new(
                "entry-roots",
                format!("{} root(s): {}", roots.len(), roots.iter().cloned().collect::<Vec<_>>().join(", ")),
            ),
            EvidenceItem::new(
                "reachable-path",
                format!("no import chain from the root set reaches `{f}`"),
            ),
            EvidenceItem::new(
                "language",
                "python: imports are module-level `import` / `from ... import` statements and `__init__.py` / `__main__.py` / test discovery roots".to_string(),
            ),
            EvidenceItem::new("symbol", f.clone()),
        ];
        findings.push(Finding {
            id: String::new(),
            rule_id: RuleIds::DEAD001.to_string(),
            category: Category::Dead,
            severity: Level::Medium,
            confidence: Level::Medium,
            status: Status::Current,
            message: format!("Python module `{f}` is not reachable from any entry point of its package"),
            location: Location::file(f, Side::Current),
            related_locations: Vec::new(),
            evidence,
            suggestion: "verify no script, plugin loader or console entry point imports this module, then delete it or import it from a reachable module".to_string(),
        });
    }
    findings
}

// ---------------------------------------------------------------------------
// DEAD001: Go
// ---------------------------------------------------------------------------

struct GoLiveness {
    reachable_pkgs: BTreeSet<String>,
    tainted_pkgs: BTreeSet<String>,
}

fn go_liveness(side: &SideAnalysis) -> GoLiveness {
    let g = &side.go_graph;
    let mut roots: BTreeSet<String> = BTreeSet::new();
    let mut tainted = g.tainted_packages.clone();
    for (pkg, files) in &g.packages {
        for f in files {
            let Some(ts) = parsed(side, f) else { continue };
            let is_test = f.ends_with("_test.go");
            let pkg_name = &ts.facts.module;
            // Entry packages: `package main` with func main, test files, or
            // packages that only exist as tests.
            if pkg_name == "main"
                && ts
                    .extras
                    .callables
                    .iter()
                    .any(|c| c.name == "main" && c.owner.is_none())
            {
                roots.insert(pkg.clone());
            }
            if is_test {
                roots.insert(pkg.clone());
            }
            // `init` does not make a package an entry point by itself, but a
            // package with init is still only reachable through an importer.
        }
    }
    for e in &side.settings.entries {
        if let Some(pkg) = g.file_package.get(e) {
            roots.insert(pkg.clone());
        }
    }
    // A taint in an unreachable package must not suppress a finding about an
    // unrelated reachable package; only tainted packages that are reachable
    // (or could be reached through an unresolved import) matter. Unresolved
    // internal imports taint the source package (it may import any package).
    let reachable_pkgs = crate::langs::resolve::reachable_from_owned(&roots, &g.edges);
    for p in &reachable_pkgs {
        if tainted.contains(p) {
            // keep tainted reachable packages; claims about them are skipped
        }
    }
    // Failed Go files taint their package.
    for failed in side.lang_failed.keys() {
        if failed.ends_with(".go") {
            if let Some(p) = g.file_package.get(failed) {
                tainted.insert(p.clone());
            } else {
                // Failed file not in graph (map built from parsed only): use dir.
                let dir = failed.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
                for (p, d) in &g.package_dir {
                    if d == dir {
                        tainted.insert(p.clone());
                    }
                }
            }
        }
    }
    GoLiveness {
        reachable_pkgs,
        tainted_pkgs: tainted,
    }
}

pub fn dead001_go(side: &SideAnalysis, diagnostics: &mut Vec<Diagnostic>) -> Vec<Finding> {
    let g = &side.go_graph;
    if g.packages.is_empty() {
        return Vec::new();
    }
    let live = go_liveness(side);
    let mut findings = Vec::new();
    // Which packages belong to a module with at least one entry package?
    let mut module_roots: BTreeSet<String> = BTreeSet::new();
    for root in &live.reachable_pkgs {
        if let Some((_, m)) = g
            .modules
            .iter()
            .find(|(_, m)| root == m || root.starts_with(&format!("{m}/")))
        {
            module_roots.insert(m.clone());
        }
    }
    // Also include every module that owns any entry package (even root package
    // itself is not in reachable_pkgs? reachable_from roots include roots).
    for (pkg, files) in &g.packages {
        let has_entry = files.iter().any(|f| {
            parsed(side, f)
                .map(|ts| {
                    f.ends_with("_test.go")
                        || (ts.facts.module == "main"
                            && ts
                                .extras
                                .callables
                                .iter()
                                .any(|c| c.name == "main" && c.owner.is_none()))
                })
                .unwrap_or(false)
        });
        if has_entry {
            if let Some((_, m)) = g
                .modules
                .iter()
                .find(|(_, m)| pkg == m || pkg.starts_with(&format!("{m}/")))
            {
                module_roots.insert(m.clone());
            }
        }
    }
    let mut no_entry_reported: BTreeSet<String> = BTreeSet::new();
    for (pkg, files) in &g.packages {
        if live.reachable_pkgs.contains(pkg) {
            continue;
        }
        if live.tainted_pkgs.contains(pkg) {
            continue;
        }
        let module = g
            .modules
            .iter()
            .find(|(_, m)| pkg == m || pkg.starts_with(&format!("{m}/")));
        let Some((_, m)) = module else {
            // Go files outside any module: cannot resolve imports soundly.
            continue;
        };
        if !module_roots.contains(m) {
            if no_entry_reported.insert(pkg.clone()) {
                diagnostics.push(
                    Diagnostic::warning(
                        "no-entry",
                        format!("module `{m}` has no `package main` with `func main` or test files; Go DEAD001 is skipped for its packages"),
                    )
                    .with_path(pkg.clone()),
                );
            }
            continue;
        }
        let mut sorted_files: Vec<&String> = files.iter().collect();
        sorted_files.sort();
        let first = sorted_files.first().copied().cloned().unwrap_or_default();
        let is_test_only = files.iter().all(|f| f.ends_with("_test.go"));
        let evidence = vec![
            EvidenceItem::new(
                "entry-roots",
                format!("module `{m}`: entry packages are `package main` with `func main` and test files"),
            ),
            EvidenceItem::new(
                "reachable-path",
                format!("no import edge from any entry package reaches `{pkg}`"),
            ),
            EvidenceItem::new(
                "package-files",
                format!("files: {}", sorted_files.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")),
            ),
            EvidenceItem::new(
                "caveat",
                if is_test_only {
                    "test-only package (no non-test files)".to_string()
                } else {
                    "build constraints may exclude files from other platforms; files present on disk were analyzed".to_string()
                },
            ),
            EvidenceItem::new("symbol", pkg.clone()),
        ];
        findings.push(Finding {
            id: String::new(),
            rule_id: RuleIds::DEAD001.to_string(),
            category: Category::Dead,
            severity: Level::Medium,
            confidence: if is_test_only { Level::Low } else { Level::Medium },
            status: Status::Current,
            message: format!("Go package `{pkg}` is not reachable from any entry package of module `{m}`"),
            location: Location::file(&first, Side::Current),
            related_locations: files
                .iter()
                .filter(|f| **f != first)
                .map(|f| Location::file(f, Side::Current))
                .collect(),
            evidence,
            suggestion: "verify no build-tagged file, plugin or generated code imports this package, then delete it or import it from a reachable package".to_string(),
        });
    }
    findings
}

// ---------------------------------------------------------------------------
// DEAD001: Java
// ---------------------------------------------------------------------------

/// Entry packages for Java: packages with a class containing `main` or a
/// JUnit/named entry annotation, or classes referenced from a configured
/// entry. Also, any class in a package that has a `main` is an entry.
fn java_liveness(side: &SideAnalysis) -> (BTreeSet<String>, BTreeSet<String>) {
    let g = &side.java_graph;
    let mut tainted = g.tainted_packages.clone();
    let mut roots: BTreeSet<String> = BTreeSet::new();
    for (pkg, files) in &g.packages {
        for f in files {
            let Some(ts) = parsed(side, f) else { continue };
            // Entry roots: classes with a main method or JUnit tests; the
            // package containing such a class is an entry package.
            let has_main = ts.extras.callables.iter().any(|c| {
                c.name == "main"
                    && c.protected_reason
                        .as_deref()
                        .map(|r| r.contains("main"))
                        .unwrap_or(false)
            });
            let has_test_ann = ts.extras.callables.iter().any(|c| {
                c.protected_reason
                    .as_deref()
                    .map(|r| {
                        r.contains("@Test")
                            || r.contains("@ParameterizedTest")
                            || r.contains("@RepeatedTest")
                    })
                    .unwrap_or(false)
            });
            let test_named = f
                .rsplit('/')
                .next()
                .map(|n| n.ends_with("Test.java") || n.starts_with("Test"))
                .unwrap_or(false);
            if has_main || has_test_ann || test_named {
                roots.insert(pkg.clone());
            }
        }
    }
    for e in &side.settings.entries {
        if let Some(pkg) = g.file_package.get(e) {
            roots.insert(pkg.clone());
        }
    }
    let mut reachable = crate::langs::resolve::reachable_from_owned(&roots, &g.edges);
    // A package is reachable if any of its files' packages is reachable.
    for r in &roots {
        reachable.insert(r.clone());
    }
    // Failed Java files taint their package (derived from the file's path).
    for failed in side.lang_failed.keys() {
        if failed.ends_with(".java") {
            if let Some(p) = g.file_package.get(failed) {
                tainted.insert(p.clone());
            } else {
                // Use a package-name prefix if it matches a known package.
                let dir = failed.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
                for (p, files) in &g.packages {
                    if files
                        .iter()
                        .any(|f| f.rsplit_once('/').map(|(d, _)| d) == Some(dir))
                    {
                        tainted.insert(p.clone());
                    }
                }
            }
        }
    }
    (reachable, tainted)
}

pub fn dead001_java(side: &SideAnalysis, diagnostics: &mut Vec<Diagnostic>) -> Vec<Finding> {
    let g = &side.java_graph;
    if g.packages.is_empty() {
        return Vec::new();
    }
    let (reachable, tainted) = java_liveness(side);
    if reachable.is_empty() {
        if !g.packages.is_empty() {
            diagnostics.push(Diagnostic::warning(
                "no-entry",
                "no Java `main` method, JUnit test or configured entry was found; DEAD001 is skipped for Java packages",
            ));
        }
        return Vec::new();
    }
    let mut findings = Vec::new();
    for (pkg, files) in &g.packages {
        if reachable.contains(pkg) || tainted.contains(pkg) {
            continue;
        }
        // A package outside the reachable set of the project's source root is
        // still a project package: report it with the roots actually present.
        let mut sorted_files: Vec<&String> = files.iter().collect();
        sorted_files.sort();
        let first = sorted_files.first().copied().cloned().unwrap_or_default();
        let evidence = vec![
            EvidenceItem::new(
                "entry-roots",
                format!("{} entry package(s): {}", reachable.len(), reachable.iter().take(8).cloned().collect::<Vec<_>>().join(", ")),
            ),
            EvidenceItem::new(
                "reachable-path",
                format!("no import/reference edge from an entry package reaches `{pkg}`"),
            ),
            EvidenceItem::new(
                "package-files",
                format!("files: {}", sorted_files.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")),
            ),
            EvidenceItem::new(
                "coverage",
                "Java: imports and type references between packages with analyzed sources inside the scan root; reflective loading and annotation processors are not visible".to_string(),
            ),
            EvidenceItem::new("symbol", pkg.clone()),
        ];
        findings.push(Finding {
            id: String::new(),
            rule_id: RuleIds::DEAD001.to_string(),
            category: Category::Dead,
            severity: Level::Medium,
            confidence: Level::Low,
            status: Status::Current,
            message: format!("Java package `{pkg}` is not reachable from any entry point of the analyzed sources"),
            location: Location::file(&first, Side::Current),
            related_locations: files
                .iter()
                .filter(|f| **f != first)
                .map(|f| Location::file(f, Side::Current))
                .collect(),
            evidence,
            suggestion: "verify no framework, service loader or reflective configuration (spring, DI, META-INF/services) loads a class from this package, then delete it or reference it from a reachable package".to_string(),
        });
    }
    findings
}

// ---------------------------------------------------------------------------
// DEAD002: Python
// ---------------------------------------------------------------------------

pub fn dead002_python(side: &SideAnalysis) -> Vec<Finding> {
    let g = &side.py_graph;
    if g.files.is_empty() {
        return Vec::new();
    }
    let (reachable, _tainted_pkgs, tainted_files) = py_liveness(side);
    let mut findings = Vec::new();
    for path in &g.files {
        if !reachable.contains(path) || tainted_files.contains(path) {
            continue;
        }
        let Some(ts) = parsed(side, path) else {
            continue;
        };
        let pkg = py_package_key(g, path);
        for def in &ts.extras.callables {
            if def.protected {
                continue;
            }
            // Candidates: module-level functions with a single leading
            // underscore, or name-mangled private methods (`__name`, not dunder).
            let module_candidate =
                def.owner.is_none() && def.name.starts_with('_') && !def.name.starts_with("__");
            let method_candidate =
                def.owner.is_some() && def.private_owner_scoped && def.name.starts_with("__");
            if !module_candidate && !method_candidate {
                continue;
            }
            // References outside the function's own body in this file.
            let own_refs = ts
                .extras
                .refs
                .iter()
                .filter(|r| {
                    r.name == def.name
                        && r.offset != def.name_offset
                        && !(def.body_start_byte..def.body_end_byte).contains(&r.offset)
                })
                .count() as u32;
            // Separate module/package scope for module-level functions and
            // class-only scope for name-mangled methods: a `_helper` function is
            // not used by an unrelated `_helper` method on another class, while
            // `self.__hidden()` inside the class stays a use of `__hidden`.
            let mut refs = own_refs;
            if module_candidate {
                // `from .mod import _name` in another reachable file counts as a
                // use (the import binds the name to a caller). This matches the
                // reference-count semantics of the rule: an import from a file
                // that merely re-exports into its own namespace is still a
                // reference.
                let target_module = g.file_module.get(path).cloned().unwrap_or_default();

                let imported_from_me = |other: &str, ots: &crate::langs::ParsedTs| {
                    let cur = g.file_module.get(other).cloned().unwrap_or_default();
                    let mut cur_parts: Vec<String> = cur
                        .split('.')
                        .filter(|s| !s.is_empty())
                        .map(|s| s.to_string())
                        .collect();
                    let is_init_or_main = other.ends_with("/__init__.py")
                        || other.ends_with("/__main__.py")
                        || other == "__init__.py"
                        || other == "__main__.py";
                    if !is_init_or_main {
                        cur_parts.pop();
                    }

                    let res = ots.extras.edges.iter().any(|e| {
                        if !e.names.iter().any(|n| n == &def.name) {
                            return false;
                        }
                        if e.relative_level == 0 {
                            // `from pkg.mod import _name` names the target
                            // module directly; `from pkg import _name` names
                            // the package whose `__init__` defines the symbol.
                            return e.specifier == target_module;
                        }
                        let climb = (e.relative_level as usize).saturating_sub(1);
                        let mut base = cur_parts.clone();
                        for _ in 0..climb {
                            if base.pop().is_none() {
                                return false;
                            }
                        }
                        if !e.specifier.is_empty() {
                            base.extend(e.specifier.split('.').map(|s| s.to_string()));
                        }
                        base.join(".") == target_module
                    });

                    res
                };
                for other in &g.files {
                    if other == path || !reachable.contains(other) {
                        continue;
                    }
                    if py_package_key(g, other) != pkg {
                        continue;
                    }
                    let Some(ots) = parsed(side, other) else {
                        continue;
                    };
                    if imported_from_me(other, ots)
                        || ots.extras.refs.iter().any(|r| r.name == def.name)
                    {
                        refs += 1;
                    }
                }
            }
            if refs > 0 {
                continue;
            }
            let scope_desc = if def.owner.is_some() {
                format!(
                    "class `{}` and its module",
                    def.owner.clone().unwrap_or_default()
                )
            } else {
                format!("module `{path}` and package `{pkg}`")
            };
            let evidence = vec![
                EvidenceItem::new(
                    "visibility",
                    if def.owner.is_some() {
                        "name-mangled private method (`__name`, not dunder)".to_string()
                    } else {
                        "module-level function with a leading underscore (internal by convention)".to_string()
                    },
                ),
                EvidenceItem::new(
                    "references",
                    format!("0 resolved references in {scope_desc}"),
                ),
                EvidenceItem::new(
                    "scope",
                    format!("reachable files of package `{pkg}`; dynamic lookups (getattr/globals/importlib) taint the package and suppress claims"),
                ),
                EvidenceItem::new(
                    "excluded-evidence",
                    "direct calls, attribute calls, function values and imports of the name count as uses; decorators that register handlers protect the function; self-recursion does not count",
                ),
                EvidenceItem::new("language", "python".to_string()),
                EvidenceItem::new("symbol", def.qualified.clone()),
            ];
            findings.push(Finding {
                id: String::new(),
                rule_id: RuleIds::DEAD002.to_string(),
                category: Category::Dead,
                severity: Level::Low,
                confidence: Level::Medium,
                status: Status::Current,
                message: format!(
                    "private Python {} `{}` in `{path}` has no references in its package",
                    if def.owner.is_some() { "method" } else { "function" },
                    def.name
                ),
                location: Location {
                    path: path.clone(),
                    side: Side::Current,
                    line: def.line,
                    column: def.column,
                },
                related_locations: Vec::new(),
                evidence,
                suggestion: format!("search for `{}` in strings, decorators and getattr calls across the package; if nothing uses it, delete it", def.name),
            });
        }
    }
    findings
}

// ---------------------------------------------------------------------------
// DEAD002: Go
// ---------------------------------------------------------------------------

pub fn dead002_go(side: &SideAnalysis) -> Vec<Finding> {
    let g = &side.go_graph;
    if g.packages.is_empty() {
        return Vec::new();
    }
    let live = go_liveness(side);
    let mut findings = Vec::new();
    // Interface method names anywhere in the analyzed Go code (interface
    // satisfaction is implicit, so any method with an interface method's name
    // is protected).
    let mut interface_methods: BTreeSet<String> = BTreeSet::new();
    let all_go: Vec<String> = g.file_package.keys().cloned().collect();
    for path in &all_go {
        if let Some(ts) = parsed(side, path) {
            for n in &ts.extras.exported_names {
                if let Some(m) = n.strip_prefix("iface:") {
                    interface_methods.insert(m.to_string());
                }
            }
        }
    }
    // Collect exported method names per package (a method on a type may be
    // called through an interface declared elsewhere).
    for pkg in g.packages.keys() {
        if !live.reachable_pkgs.contains(pkg) || live.tainted_pkgs.contains(pkg) {
            continue;
        }
        // Method names anywhere in the code that appear in an interface:
        // protected (interface satisfaction is implicit). Unexported methods
        // on unexported receiver types are not protected just for being
        // methods.
        let protected_method_names: BTreeSet<String> = interface_methods.clone();
        for f in pkg_files(g, pkg) {
            let Some(ts) = parsed(side, &f) else { continue };
            for def in &ts.extras.callables {
                if def.protected || def.exported {
                    continue;
                }
                if def.owner.is_some() && protected_method_names.contains(&def.name) {
                    continue;
                }
                // Methods on exported receiver types or named in interfaces are
                // part of the public/implicit API surface.
                if def.owner.is_some()
                    && def
                        .name
                        .chars()
                        .next()
                        .map(|c| c.is_uppercase())
                        .unwrap_or(false)
                {
                    continue;
                }
                // References to the symbol's name inside the package. A
                // reference that lies inside this callable's own body (its
                // recursive self-call) does not make the symbol used, so
                // exclude occurrences within `[body_start_byte, body_end_byte]`.
                // A same-named symbol elsewhere (another type's method or
                // function) is a different symbol; keep it conservative by
                // counting references for methods only when the receiver
                // matches the method's owner type when known.
                let count = pkg_files(g, pkg)
                    .iter()
                    .filter_map(|p| parsed(side, p))
                    .flat_map(|t| t.extras.refs.iter())
                    .filter(|r| r.name == def.name)
                    .filter(|r| {
                        let in_own_body =
                            r.offset >= def.body_start_byte && r.offset < def.body_end_byte;
                        if in_own_body {
                            return false;
                        }
                        if def.owner.is_some() && !r.plain {
                            if let Some(recv) = &r.receiver {
                                let base = recv.trim_start_matches(['&', '*']).trim();
                                if base
                                    .chars()
                                    .next()
                                    .map(|c| c.is_lowercase())
                                    .unwrap_or(false)
                                    && base != def.owner.as_deref().unwrap_or("")
                                {
                                    // selector on a local variable with the
                                    // method name: conservatively treat as a
                                    // possible interface/embedding call
                                    return true;
                                }
                            }
                        }
                        true
                    })
                    .count() as u32;
                if count > 0 {
                    continue;
                }
                // `_test.go` files are part of the package and counted above.
                let evidence = vec![
                    EvidenceItem::new(
                        "visibility",
                        if def.owner.is_some() {
                            format!("method `{}` on `{}` is unexported (lowercase) and not part of any interface found in the scan", def.name, def.owner.clone().unwrap_or_default())
                        } else {
                            format!("package-level function `{}` is unexported (lowercase)", def.name)
                        },
                    ),
                    EvidenceItem::new(
                        "references",
                        format!("0 resolved references in package `{pkg}` ({} file(s))", pkg_files(g, pkg).len()),
                    ),
                    EvidenceItem::new(
                        "scope",
                        format!("package `{pkg}` incl. `_test.go` files; interface satisfaction and exported API protect names"),
                    ),
                    EvidenceItem::new(
                        "excluded-evidence",
                        "method values, deferred/go calls and selectors count as uses; self-recursion does not count",
                    ),
                    EvidenceItem::new("language", "go".to_string()),
                    EvidenceItem::new("symbol", def.qualified.clone()),
                ];
                findings.push(Finding {
                    id: String::new(),
                    rule_id: RuleIds::DEAD002.to_string(),
                    category: Category::Dead,
                    severity: Level::Low,
                    confidence: Level::Medium,
                    status: Status::Current,
                    message: format!("unexported Go {} `{}` in `{f}` has no references in package `{pkg}`", if def.owner.is_some() { "method" } else { "function" }, def.name),
                    location: Location {
                        path: f.clone(),
                        side: Side::Current,
                        line: def.line,
                        column: def.column,
                    },
                    related_locations: Vec::new(),
                    evidence,
                    suggestion: format!("search for `{}` across the package including test files and build-tagged files; if nothing calls it, delete it", def.name),
                });
            }
        }
    }
    findings
}

fn pkg_files(g: &GoGraph, pkg: &str) -> Vec<String> {
    g.packages
        .get(pkg)
        .map(|s| s.iter().cloned().collect())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// DEAD002: Java
// ---------------------------------------------------------------------------

pub fn dead002_java(side: &SideAnalysis) -> Vec<Finding> {
    let g = &side.java_graph;
    if g.packages.is_empty() {
        return Vec::new();
    }
    let (reachable, tainted) = java_liveness(side);
    // Type reference counts: how many times a class name is referenced across
    // the project (excluding its own declaration file is not needed: references
    // are collected as method invocations/field accesses/identifiers).
    let mut method_refs: BTreeMap<String, u32> = BTreeMap::new();
    for path in g.file_package.keys() {
        if let Some(ts) = parsed(side, path) {
            for r in &ts.extras.refs {
                if !r.plain {
                    *method_refs.entry(r.name.clone()).or_insert(0) += 1;
                }
            }
        }
    }
    let mut findings = Vec::new();
    for path in g.file_package.keys() {
        let pkg = match g.file_package.get(path) {
            Some(p) => p,
            None => continue,
        };
        if !reachable.contains(pkg) || tainted.contains(pkg) {
            continue;
        }
        let Some(ts) = parsed(side, path) else {
            continue;
        };
        for def in &ts.extras.callables {
            if def.protected || !def.private_owner_scoped {
                continue;
            }
            // Private method: references only count inside the owning class
            // (including nested classes in the same file for simplicity).
            let in_own_body = |off: usize| off >= def.body_start_byte && off < def.body_end_byte;
            let plain_refs = ts
                .extras
                .refs
                .iter()
                .filter(|r| {
                    r.plain
                        && r.name == def.name
                        && r.offset != def.name_offset
                        && !in_own_body(r.offset)
                })
                .count() as u32;
            let sel_refs = method_refs.get(&def.name).copied().unwrap_or(0);
            // Subtract selector references that occur inside this method's own
            // body (e.g. a self-recursive `this.selfRecursive(...)` call).
            let sel_own_body = ts
                .extras
                .refs
                .iter()
                .filter(|r| !r.plain && r.name == def.name && in_own_body(r.offset))
                .count() as u32;
            let sel_refs = sel_refs.saturating_sub(sel_own_body);
            if plain_refs > 0 || sel_refs > 0 {
                continue;
            }
            // A private method whose name matches a public/protected method on
            // a type with the same simple name in the same package: could be a
            // hidden override; be conservative.
            let owner_simple = def.owner.clone().unwrap_or_default();
            let owner_simple = owner_simple
                .rsplit('.')
                .next()
                .unwrap_or(&owner_simple)
                .to_string();
            let mut hidden_override = false;
            for (other_pkg, files) in &g.packages {
                if other_pkg != pkg {
                    continue;
                }
                for of in files {
                    if let Some(ots) = parsed(side, of) {
                        if ots.extras.callables.iter().any(|c| {
                            c.name == def.name
                                && c.owner
                                    .as_deref()
                                    .map(|o| o.rsplit('.').next() == Some(owner_simple.as_str()))
                                    .unwrap_or(false)
                                && !c.private_owner_scoped
                        }) {
                            hidden_override = true;
                        }
                    }
                }
            }
            if hidden_override {
                continue;
            }
            let evidence = vec![
                EvidenceItem::new(
                    "visibility",
                    format!("private method `{}` of `{}`", def.name, owner_simple),
                ),
                EvidenceItem::new(
                    "references",
                    format!("0 resolved references in package `{pkg}` (plain: {plain_refs}, selector/invocation: {sel_refs})"),
                ),
                EvidenceItem::new(
                    "scope",
                    format!("package `{pkg}` and the whole analyzed project (private methods are only callable inside their class)"),
                ),
                EvidenceItem::new(
                    "excluded-evidence",
                    "reflection, annotation processors and generated code are not visible; constructors, main, JUnit and framework-annotated methods are never candidates; overriding guards apply",
                ),
                EvidenceItem::new("language", "java".to_string()),
                EvidenceItem::new("symbol", def.qualified.clone()),
            ];
            findings.push(Finding {
                id: String::new(),
                rule_id: RuleIds::DEAD002.to_string(),
                category: Category::Dead,
                severity: Level::Low,
                confidence: Level::Medium,
                status: Status::Current,
                message: format!("private Java method `{}` in `{path}` has no references", def.name),
                location: Location {
                    path: path.clone(),
                    side: Side::Current,
                    line: def.line,
                    column: def.column,
                },
                related_locations: Vec::new(),
                evidence,
                suggestion: format!("check reflective calls and generated subclasses, then remove the private method `{}` if it is truly unused", def.name),
            });
        }
    }
    findings
}

// ---------------------------------------------------------------------------
// DEP001: Python, Go, Java
// ---------------------------------------------------------------------------

fn closed_cycle(comp: &[String], adj: &BTreeMap<String, Vec<String>>) -> Vec<String> {
    // Find a real closed walk inside the component: start at the smallest
    // member, BFS to find the shortest path from a neighbor back to start.
    let start = &comp[0];
    let in_comp: BTreeSet<&String> = comp.iter().collect();
    for first in adj.get(start).into_iter().flatten() {
        if !in_comp.contains(first) {
            continue;
        }
        if first == start {
            return vec![start.clone(), start.clone()];
        }
        // BFS from `first` back to `start`.
        let mut prev: BTreeMap<String, String> = BTreeMap::new();
        let mut q = std::collections::VecDeque::new();
        q.push_back(first.clone());
        prev.insert(first.clone(), String::new());
        while let Some(cur) = q.pop_front() {
            for n in adj.get(&cur).into_iter().flatten() {
                if n == start {
                    // reconstruct path start -> first -> ... -> cur -> start
                    let mut mid = vec![cur.clone()];
                    let mut c = cur.clone();
                    while let Some(p) = prev.get(&c) {
                        if p.is_empty() {
                            break;
                        }
                        mid.push(p.clone());
                        c = p.clone();
                    }
                    mid.reverse();
                    let mut path = vec![start.clone()];
                    path.extend(mid);
                    path.push(start.clone());
                    return path;
                }
                if in_comp.contains(n) && !prev.contains_key(n) {
                    prev.insert(n.clone(), cur.clone());
                    q.push_back(n.clone());
                }
            }
        }
    }
    comp.to_vec()
}

pub fn dep001_python(side: &SideAnalysis) -> Vec<Finding> {
    let g = &side.py_graph;
    if g.files.is_empty() {
        return Vec::new();
    }
    let mut findings = Vec::new();
    let adj: BTreeMap<String, Vec<String>> = g
        .runtime_edges
        .iter()
        .map(|(a, bs)| (a.clone(), bs.iter().cloned().collect()))
        .collect();
    for comp in py_scc_cycles(g) {
        let path = closed_cycle(&comp, &adj);
        let mut edges_ev = Vec::new();
        for w in path.windows(2) {
            let site = parsed(side, &w[0]).and_then(|ts| {
                ts.extras
                    .edges
                    .iter()
                    .find(|e| {
                        let target = g.file_module.get(&w[1]).cloned().unwrap_or_default();
                        e.specifier == target || target.ends_with(&format!(".{}", e.specifier))
                    })
                    .map(|e| format!("{}:{}:{} -> {}", w[0], e.line, e.column, w[1]))
            });
            edges_ev.push(site.unwrap_or_else(|| format!("{} -> {}", w[0], w[1])));
        }
        let evidence = vec![
            EvidenceItem::new("cycle-path", path.join(" -> ")),
            EvidenceItem::new("edges", edges_ev.join("; ")),
            EvidenceItem::new(
                "members",
                format!("strongly connected component with {} module(s): {}", comp.len(), comp.join(", ")),
            ),
            EvidenceItem::new("component-key", comp.join(",")),
            EvidenceItem::new(
                "coverage",
                "Python: module-level import edges between analyzed modules (function-local imports are lazy and excluded; type-only imports do not exist in Python)",
            ),
        ];
        findings.push(Finding {
            id: String::new(),
            rule_id: RuleIds::DEP001.to_string(),
            category: Category::Deps,
            severity: Level::Medium,
            confidence: Level::High,
            status: Status::Current,
            message: format!("runtime import cycle across {} Python modules: {}", comp.len(), path.join(" -> ")),
            location: Location::file(&comp[0], Side::Current),
            related_locations: comp[1..].iter().map(|p| Location::file(p, Side::Current)).collect(),
            evidence,
            suggestion: "break the cycle by moving shared names into a third module that neither side imports back".to_string(),
        });
    }
    findings
}

pub fn dep001_go(side: &SideAnalysis) -> Vec<Finding> {
    let g = &side.go_graph;
    if g.packages.is_empty() {
        return Vec::new();
    }
    let adj: BTreeMap<String, Vec<String>> = g
        .edges
        .iter()
        .map(|(a, bs)| (a.clone(), bs.iter().cloned().collect()))
        .collect();
    let mut findings = Vec::new();
    for comp in go_scc_cycles(g) {
        let path = closed_cycle(&comp, &adj);
        let mut edges_ev = Vec::new();
        for w in path.windows(2) {
            let site = g
                .edge_sites
                .get(&(w[0].clone(), w[1].clone()))
                .map(|(f, l, c)| format!("{f}:{l}:{c} ({}) -> ({})", w[0], w[1]));
            edges_ev.push(site.unwrap_or_else(|| format!("{} -> {}", w[0], w[1])));
        }
        let evidence = vec![
            EvidenceItem::new("cycle-path", path.join(" -> ")),
            EvidenceItem::new("edges", edges_ev.join("; ")),
            EvidenceItem::new(
                "members",
                format!("strongly connected component with {} package(s): {}", comp.len(), comp.join(", ")),
            ),
            EvidenceItem::new("component-key", comp.join(",")),
            EvidenceItem::new(
                "coverage",
                "Go: import edges between analyzed packages of the same module (go.mod inside the scan root); external modules excluded",
            ),
        ];
        let loc_path = g
            .packages
            .get(&comp[0])
            .and_then(|s| s.iter().next().cloned())
            .unwrap_or_else(|| comp[0].clone());
        findings.push(Finding {
            id: String::new(),
            rule_id: RuleIds::DEP001.to_string(),
            category: Category::Deps,
            severity: Level::Medium,
            confidence: Level::High,
            status: Status::Current,
            message: format!("import cycle across {} Go packages: {}", comp.len(), path.join(" -> ")),
            location: Location::file(&loc_path, Side::Current),
            related_locations: comp[1..]
                .iter()
                .filter_map(|p| g.packages.get(p).and_then(|s| s.iter().next()))
                .map(|p| Location::file(p, Side::Current))
                .collect(),
            evidence,
            suggestion: "Go rejects import cycles: move shared types into a third package that neither side imports".to_string(),
        });
    }
    findings
}

pub fn dep001_java(side: &SideAnalysis) -> Vec<Finding> {
    let g = &side.java_graph;
    if g.packages.is_empty() {
        return Vec::new();
    }
    let adj: BTreeMap<String, Vec<String>> = g
        .edges
        .iter()
        .map(|(a, bs)| (a.clone(), bs.iter().cloned().collect()))
        .collect();
    let mut findings = Vec::new();
    for comp in java_scc_cycles(g) {
        let path = closed_cycle(&comp, &adj);
        let mut edges_ev = Vec::new();
        for w in path.windows(2) {
            let site = g
                .edge_sites
                .get(&(w[0].clone(), w[1].clone()))
                .map(|(f, l, c)| format!("{f}:{l}:{c} ({}) -> ({})", w[0], w[1]));
            edges_ev.push(site.unwrap_or_else(|| format!("{} -> {}", w[0], w[1])));
        }
        let evidence = vec![
            EvidenceItem::new("cycle-path", path.join(" -> ")),
            EvidenceItem::new("edges", edges_ev.join("; ")),
            EvidenceItem::new(
                "members",
                format!("strongly connected component with {} package(s): {}", comp.len(), comp.join(", ")),
            ),
            EvidenceItem::new("component-key", comp.join(",")),
            EvidenceItem::new(
                "coverage",
                "Java: local package edges require a reference to an imported symbol. Unused imports are excluded.",
            ),
        ];
        let loc_path = g
            .packages
            .get(&comp[0])
            .and_then(|s| s.iter().next().cloned())
            .unwrap_or_else(|| comp[0].clone());
        findings.push(Finding {
            id: String::new(),
            rule_id: RuleIds::DEP001.to_string(),
            category: Category::Deps,
            severity: Level::Medium,
            confidence: Level::Medium,
            status: Status::Current,
            message: format!("package dependency cycle across {} Java packages: {}", comp.len(), path.join(" -> ")),
            location: Location::file(&loc_path, Side::Current),
            related_locations: comp[1..]
                .iter()
                .filter_map(|p| g.packages.get(p).and_then(|s| s.iter().next()))
                .map(|p| Location::file(p, Side::Current))
                .collect(),
            evidence,
            suggestion: "break the package cycle by moving the shared types into a third package or inverting one dependency".to_string(),
        });
    }
    findings
}

// ---------------------------------------------------------------------------
// Language families filter for DEAD002 candidates: CPLX001 symbol identity
// uses `scope`; DUP001 groups by language family automatically via
// `Language::family`. No extra glue needed for those rules.
// ---------------------------------------------------------------------------
