//! Dependency rules: DEP001 (local runtime import cycles via strongly
//! connected components) and DEP002 (potentially unused direct runtime
//! packages in package.json).
//!
//! DEP001 coverage: JS/TS family modules only (`.js/.jsx/.mjs/.cjs/.ts/.tsx/
//! .mts/.cts`). Rust `mod` edges are containment (parent → child), never a
//! runtime cycle of separate modules, and are excluded. Edges that are
//! type-only, unresolved or package-internal `mod` containment do not count.

use crate::js::package::not_provable_unused;
use crate::model::*;
use crate::pipeline::{FileFacts, SideAnalysis};
use std::collections::{BTreeMap, BTreeSet};

/// Runtime edges between JS/TS modules (type-only edges excluded).
fn runtime_edges(side: &SideAnalysis) -> BTreeMap<String, Vec<(String, u32, u32)>> {
    let mut adj: BTreeMap<String, Vec<(String, u32, u32)>> = BTreeMap::new();
    for (path, facts) in &side.files {
        let FileFacts::Js(p) = facts else { continue };
        for e in &p.facts.imports {
            if e.type_only {
                continue;
            }
            if let ImportTarget::Local(t) = &e.target {
                if matches!(side.files.get(t), Some(FileFacts::Js(_))) {
                    adj.entry(path.clone())
                        .or_default()
                        .push((t.clone(), e.line, e.column));
                }
            }
        }
    }
    adj
}

/// Tarjan SCC over the module list.
fn strongly_connected(
    nodes: &[String],
    adj: &BTreeMap<String, Vec<(String, u32, u32)>>,
) -> Vec<Vec<String>> {
    struct State<'a> {
        adj: &'a BTreeMap<String, Vec<(String, u32, u32)>>,
        index: usize,
        indices: BTreeMap<String, usize>,
        low: BTreeMap<String, usize>,
        stack: Vec<String>,
        on_stack: BTreeSet<String>,
        out: Vec<Vec<String>>,
    }
    fn strongconnect(s: &mut State, v: &str) {
        let idx = s.index;
        s.indices.insert(v.to_string(), idx);
        s.low.insert(v.to_string(), idx);
        s.index += 1;
        s.stack.push(v.to_string());
        s.on_stack.insert(v.to_string());
        let neighbours: Vec<String> = s
            .adj
            .get(v)
            .map(|l| l.iter().map(|(t, _, _)| t.clone()).collect())
            .unwrap_or_default();
        for w in neighbours {
            if !s.indices.contains_key(&w) {
                strongconnect(s, &w);
                let lw = s.low[&w];
                let lv = s.low[v];
                if lw < lv {
                    s.low.insert(v.to_string(), lw);
                }
            } else if s.on_stack.contains(&w) {
                let iw = s.indices[&w];
                let lv = s.low[v];
                if iw < lv {
                    s.low.insert(v.to_string(), iw);
                }
            }
        }
        if s.low[v] == s.indices[v] {
            let mut comp = Vec::new();
            while let Some(w) = s.stack.pop() {
                s.on_stack.remove(&w);
                comp.push(w.clone());
                if w == v {
                    break;
                }
            }
            comp.sort();
            s.out.push(comp);
        }
    }
    let mut s = State {
        adj,
        index: 0,
        indices: BTreeMap::new(),
        low: BTreeMap::new(),
        stack: Vec::new(),
        on_stack: BTreeSet::new(),
        out: Vec::new(),
    };
    // Deterministic traversal order.
    for n in nodes {
        if !s.indices.contains_key(n) {
            strongconnect(&mut s, n);
        }
    }
    s.out
}

/// Find a real closed edge path inside an SCC: start at the smallest member
/// and follow shortest edges back to the start.
fn closed_path(comp: &[String], adj: &BTreeMap<String, Vec<(String, u32, u32)>>) -> Vec<String> {
    let members: BTreeSet<&str> = comp.iter().map(|s| s.as_str()).collect();
    let start = comp[0].clone();
    // BFS from start to start (through a cycle).
    let mut prev: BTreeMap<String, String> = BTreeMap::new();
    let mut queue: std::collections::VecDeque<String> = std::collections::VecDeque::new();
    queue.push_back(start.clone());
    while let Some(cur) = queue.pop_front() {
        for (t, _, _) in adj.get(&cur).into_iter().flatten() {
            if t == &cur || !members.contains(t.as_str()) {
                continue;
            }
            if t == &start {
                return reconstruct(&start, &cur, &prev);
            }
            if !prev.contains_key(t) {
                prev.insert(t.clone(), cur.clone());
                queue.push_back(t.clone());
            }
        }
    }
    Vec::new()
}

fn reconstruct(start: &str, last: &str, prev: &BTreeMap<String, String>) -> Vec<String> {
    let mut path = vec![start.to_owned(), last.to_owned()];
    let mut node = last;
    while let Some(parent) = prev.get(node) {
        path.push(parent.clone());
        node = parent;
    }
    path.reverse();
    path
}

/// DEP001: one finding per SCC with at least two modules.
pub fn rule_dep001(side: &SideAnalysis) -> Vec<Finding> {
    let adj = runtime_edges(side);
    let nodes: Vec<String> = side
        .files
        .keys()
        .filter(|p| matches!(side.files.get(*p), Some(FileFacts::Js(_))))
        .cloned()
        .collect();
    let comps = strongly_connected(&nodes, &adj);
    let mut findings = Vec::new();
    for mut comp in comps {
        if comp.len() < 2 {
            continue;
        }
        comp.sort();
        let path = closed_path(&comp, &adj);
        // Edge locations for the cycle path.
        let mut edges_ev: Vec<String> = Vec::new();
        for w in path.windows(2) {
            if let Some(list) = adj.get(&w[0]) {
                if let Some((_, line, column)) = list.iter().find(|(t, _, _)| t == &w[1]) {
                    edges_ev.push(format!("{}:{}:{} -> {}", w[0], line, column, w[1]));
                }
            }
        }
        let evidence = vec![
            EvidenceItem::new("cycle-path", path.join(" -> ")),
            EvidenceItem::new("edges", edges_ev.join("; ")),
            EvidenceItem::new("members", format!("strongly connected component with {} module(s): {}", comp.len(), comp.join(", "))),
            EvidenceItem::new("component-key", comp.join(",")),
            EvidenceItem::new("coverage", "runtime import edges between JS/TS modules; type-only imports and Rust `mod` containment excluded".to_string()),
        ];
        let location = Location::file(&comp[0], Side::Current);
        let related: Vec<Location> = comp[1..]
            .iter()
            .map(|p| Location::file(p, Side::Current))
            .collect();
        findings.push(Finding {
            id: String::new(),
            rule_id: RuleIds::DEP001.to_string(),
            category: Category::Deps,
            severity: Level::Medium,
            confidence: Level::High,
            status: Status::Current,
            message: format!("runtime import cycle across {} modules: {}", comp.len(), path.join(" -> ")),
            location,
            related_locations: related,
            evidence,
            suggestion: "break the cycle by moving shared values into a third module that neither side imports back, or invert one dependency via dependency injection; then re-run to confirm the component is gone".to_string(),
        });
    }
    findings.extend(crate::rules::langs_rules::dep001_python(side));
    findings.extend(crate::rules::langs_rules::dep001_go(side));
    findings.extend(crate::rules::langs_rules::dep001_java(side));
    findings
}

/// Coverage of DEP002 for health scoring: (direct runtime dependencies in
/// packages whose import evidence is complete, packages skipped because their
/// evidence is incomplete or a file failed).
pub fn dep002_coverage(side: &SideAnalysis) -> (u64, u64) {
    dep002_coverage_for(side, "*")
}

/// Project-scoped DEP002 coverage. `project_root == "*"` covers every package;
/// otherwise only packages whose manifest belongs to that project root count.
pub fn dep002_coverage_for(side: &SideAnalysis, project_root: &str) -> (u64, u64) {
    let mut measured = 0u64;
    let mut unmeasurable = 0u64;
    for pkg in &side.js_packages {
        if pkg.dependencies.is_empty() || pkg.files.is_empty() {
            continue;
        }
        if project_root != "*" {
            let manifest = if pkg.dir.is_empty() {
                "package.json".to_string()
            } else {
                format!("{}/package.json", pkg.dir)
            };
            if side.project_for(&manifest) != project_root {
                continue;
            }
        }
        if pkg.files.iter().any(|p| side.has_failed_in_group(p)) {
            unmeasurable += 1;
            continue;
        }
        if used_dependencies(side, &pkg.files).is_none() {
            unmeasurable += 1;
            continue;
        }
        measured += pkg.dependencies.len() as u64;
    }
    (measured, unmeasurable)
}

/// DEP002: potentially unused direct runtime dependencies of package.json.
///
/// Conditions for a claim: complete import evidence for every file of the
/// package (no failed files, no unresolved/computed/glob imports, no glob
/// re-exports), the package has at least one analyzed file, and the dependency
/// is not tooling, not an implicit framework dependency and not launched by a
/// package script.
pub fn rule_dep002(side: &SideAnalysis) -> Vec<Finding> {
    let mut findings = Vec::new();
    for pkg in &side.js_packages {
        if pkg.dependencies.is_empty() || pkg.files.is_empty() {
            continue;
        }
        let all_pkg_files = &pkg.files;
        if all_pkg_files.iter().any(|p| side.has_failed_in_group(p)) {
            continue;
        }
        let Some(used_at) = used_dependencies(side, all_pkg_files) else {
            continue;
        };
        // A package.json `scripts` entry that launches an installed binary of
        // a dependency (`pkg ...`, `node_modules/.bin/pkg`) is running the
        // package as a target, not importing it as a library.
        let script_launches: Vec<String> = pkg
            .script_text
            .split(|c: char| {
                c.is_whitespace()
                    || c == '&'
                    || c == '|'
                    || c == ';'
                    || c == '('
                    || c == ')'
                    || c == '"'
                    || c == '\''
            })
            .filter_map(|w| {
                let w = w.trim_start_matches("./");
                let w = w.strip_prefix("node_modules/.bin/").unwrap_or(w);
                if w.is_empty() || w.contains('=') {
                    None
                } else {
                    Some(w.to_string())
                }
            })
            .collect();

        let mut names: Vec<&String> = pkg.dependencies.keys().collect();
        names.sort();
        for name in names {
            if used_at.contains(name) {
                continue;
            }
            if let Some(reason) = not_provable_unused(name, pkg) {
                let _ = reason;
                continue;
            }
            if script_launches.iter().any(|w| {
                w == name
                    || w.starts_with(&format!("{name}/"))
                    || w.rsplit('/').next() == Some(name.as_str())
            }) {
                continue;
            }
            // Also check subpath imports (`pkg/sub`) and scoped names: package_name
            // already normalizes to the package name, so used_at is exact.
            let evidence = vec![
                EvidenceItem::new("dependency", format!("`{name}` is listed under `dependencies` in package.json{}", if pkg.dir.is_empty() { String::new() } else { format!(" of `{}`", pkg.dir) })),
                EvidenceItem::new("imports", format!("no static, dynamic, require or side-effect import of `{name}` or its subpaths was found in the {} analyzed file(s) of the package", all_pkg_files.len())),
                EvidenceItem::new("excluded", "tooling packages, implicit framework dependencies and packages launched by package.json scripts are never reported".to_string()),
                EvidenceItem::new("scope", format!("package files: {}", all_pkg_files.join(", "))),
                EvidenceItem::new("symbol", name.clone()),
            ];

            let manifest_path = if pkg.dir.is_empty() {
                "package.json".to_string()
            } else {
                format!("{}/package.json", pkg.dir)
            };
            findings.push(Finding {
                id: String::new(),
                rule_id: RuleIds::DEP002.to_string(),
                category: Category::Deps,
                severity: Level::Low,
                confidence: Level::Medium,
                status: Status::Current,
                message: format!("runtime dependency `{name}` in `{manifest_path}` is never imported by analyzed files of the package"),
                location: Location::file(&manifest_path, Side::Current),
                related_locations: vec![],
                evidence,
                suggestion: format!("run `npm ls {name}` / search the repository for `{name}` including config files and scripts; if it is truly unused, remove it from `dependencies` and lockfile"),
            });
        }
    }
    findings
}

fn used_dependencies(side: &SideAnalysis, files: &[String]) -> Option<BTreeSet<String>> {
    let mut used = BTreeSet::new();
    for path in files {
        let Some(FileFacts::Js(p)) = side.files.get(path) else {
            continue;
        };
        if p.extras
            .dynamic_imports
            .iter()
            .any(|d| d.specifier.is_none())
        {
            return None;
        }
        for e in &p.facts.imports {
            match &e.target {
                ImportTarget::Unknown(_) => return None,
                ImportTarget::Package(name) => {
                    used.insert(name.clone());
                }
                ImportTarget::Local(_) => {
                    if let Some(name) = crate::js::package::package_name(&e.specifier) {
                        used.insert(name);
                    }
                }
            }
        }
    }
    Some(used)
}
