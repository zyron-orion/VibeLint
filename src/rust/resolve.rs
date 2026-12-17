//! Rust module graph resolution.
//!
//! Works purely on parsed facts and file paths: no Cargo invocation, no
//! compiler, no filesystem access. Crate roots come from Cargo targets (lib,
//! binaries, examples, tests, benches, build scripts), explicit config entries
//! and conventional `main.rs` / `lib.rs` files outside Cargo packages.
//! Outlined `mod` declarations resolve to `name.rs` or `name/mod.rs` under the
//! directory Rust would look in; `#[path = "..."]` overrides and
//! `include!("...")` edges are followed when they point at analyzed files.

use crate::model::{Diagnostic, Language};
use crate::rust::adapter::{ModKind, ParsedRust};
use crate::rust::cargo::CargoWorkspace;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// One file inside a crate's module tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RustNode {
    pub file: String,
    pub crate_root: String,
    pub crate_name: String,
    pub module_path: String,
    /// Target kind of the crate root (`lib`, `bin`, `entry`, `conventional`, ...).
    pub kind: String,
}

#[derive(Debug, Clone, Default)]
pub struct RustGraph {
    /// Primary crate context for every file that is part of at least one tree.
    pub nodes: BTreeMap<String, RustNode>,
    /// Crate root file → files belonging to that crate (including the root).
    pub crate_members: BTreeMap<String, BTreeSet<String>>,
    /// Module containment / include edges (parent file → child file).
    pub edges: BTreeSet<(String, String)>,
    /// Crate root files (target roots) that seed reachability.
    pub entries: BTreeSet<String>,
    /// Package directories ("" for the unpackaged group) that have Rust files
    /// but no established entry root.
    pub no_entry_groups: BTreeSet<String>,
    /// Declared module files that could not be found (file, module name).
    pub unresolved: Vec<(String, String)>,
    pub diagnostics: Vec<Diagnostic>,
}

fn parent_dir(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some((p, _)) => p,
        None => "",
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn stem(path: &str) -> &str {
    let name = file_name(path);
    name.strip_suffix(".rs").unwrap_or(name)
}

fn join(base: &str, rel: &str) -> Option<String> {
    let rel = rel.replace('\\', "/");
    if rel.is_empty() {
        return None;
    }
    if rel.starts_with('/') || has_drive_prefix(&rel) {
        return None;
    }
    let combined = if base.is_empty() {
        rel
    } else {
        format!("{base}/{rel}")
    };
    normalize(&combined)
}

use crate::paths::{has_drive_prefix, normalize_path as normalize};

fn child_base_dir(file: &str, crate_root: bool) -> String {
    let parent = parent_dir(file).to_string();
    if crate_root || file_name(file) == "mod.rs" {
        parent
    } else {
        let s = stem(file);
        if parent.is_empty() {
            s.to_string()
        } else {
            format!("{parent}/{s}")
        }
    }
}

struct Resolver<'a> {
    rust: &'a BTreeMap<String, ParsedRust>,
    graph: RustGraph,
    visited: BTreeMap<(String, String), String>,
    queue: VecDeque<Visit>,
}

struct Visit {
    file: String,
    crate_root: String,
    crate_name: String,
    module_path: String,
    kind: String,
    is_crate_root: bool,
}

impl<'a> Resolver<'a> {
    fn enqueue(&mut self, v: Visit) {
        let key = (v.crate_root.clone(), v.file.clone());
        if self.visited.contains_key(&key) {
            return;
        }
        self.visited.insert(key, v.module_path.clone());
        self.graph
            .crate_members
            .entry(v.crate_root.clone())
            .or_default()
            .insert(v.file.clone());
        self.graph.entries.insert(v.crate_root.clone());
        self.graph
            .nodes
            .entry(v.file.clone())
            .or_insert_with(|| RustNode {
                file: v.file.clone(),
                crate_root: v.crate_root.clone(),
                crate_name: v.crate_name.clone(),
                module_path: v.module_path.clone(),
                kind: v.kind.clone(),
            });
        self.queue.push_back(v);
    }

    fn run(&mut self) {
        while let Some(v) = self.queue.pop_front() {
            let Some(parsed) = self.rust.get(&v.file) else {
                continue;
            };
            let base_dir = child_base_dir(&v.file, v.is_crate_root);
            let mods = parsed.mods.clone();
            for m in mods {
                match m.kind {
                    ModKind::Inline => {}
                    ModKind::Outlined => self.outline(&v, &m, &base_dir),
                    ModKind::Include => self.include_file(&v, &m),
                }
            }
        }
    }

    fn outline(&mut self, v: &Visit, m: &crate::rust::adapter::ModRef, base_dir: &str) {
        let mut dir = base_dir.to_owned();
        for seg in &m.enclosing {
            dir = if dir.is_empty() {
                seg.clone()
            } else {
                format!("{dir}/{seg}")
            };
        }
        let found = self.module_files(v, m, &dir);
        let mut enclosing_path = v.module_path.clone();
        for seg in &m.enclosing {
            enclosing_path.push_str("::");
            enclosing_path.push_str(seg);
        }
        let child_module = format!("{enclosing_path}::{}", m.name);
        for target in found {
            self.graph.edges.insert((v.file.clone(), target.clone()));
            self.enqueue(Visit {
                file: target,
                crate_root: v.crate_root.clone(),
                crate_name: v.crate_name.clone(),
                module_path: child_module.clone(),
                kind: v.kind.clone(),
                is_crate_root: false,
            });
        }
    }

    fn include_file(&mut self, v: &Visit, m: &crate::rust::adapter::ModRef) {
        let Some(p) = &m.path_attr else { return };
        let mut resolved = None;
        if let Some(cand) = join(parent_dir(&v.file), p) {
            if self.rust.contains_key(&cand) {
                resolved = Some(cand);
            }
        }
        match resolved {
            Some(target) => {
                self.graph.edges.insert((v.file.clone(), target.clone()));
                self.enqueue(Visit {
                    file: target,
                    crate_root: v.crate_root.clone(),
                    crate_name: v.crate_name.clone(),
                    module_path: v.module_path.clone(),
                    kind: v.kind.clone(),
                    is_crate_root: false,
                });
            }
            None => {
                if let Some(cand) = join(parent_dir(&v.file), p) {
                    self.graph
                        .unresolved
                        .push((v.file.clone(), format!("include!(\"{p}\")")));
                    if !self.rust.contains_key(&cand) {
                        self.graph.diagnostics.push(
                                            Diagnostic::warning(
                                                "rust-unresolved-include",
                                                format!("include!(\"{p}\") does not point at an analyzed Rust file; code included from outside the scan is not analyzed"),
                                            )
                                            .with_path(v.file.clone()),
                                        );
                    }
                }
            }
        }
    }
    fn module_files(
        &mut self,
        v: &Visit,
        m: &crate::rust::adapter::ModRef,
        dir: &str,
    ) -> Vec<String> {
        let mut found = Vec::new();
        if let Some(p) = &m.path_attr {
            if let Some(path) = [dir, parent_dir(&v.file)]
                .iter()
                .filter_map(|d| join(d, p))
                .find(|p| self.rust.contains_key(p))
            {
                found.push(path);
            } else {
                self.graph
                    .unresolved
                    .push((v.file.clone(), format!("{} (path = `{p}`)", m.name)));
                self.graph.diagnostics.push(
                    Diagnostic::warning(
                        "rust-unresolved-mod",
                        format!("module `{}` at `{p}` was not resolved", m.name),
                    )
                    .with_path(v.file.clone()),
                );
            }
        } else {
            for cand in [
                format!("{}/{}.rs", dir, m.name)
                    .trim_start_matches('/')
                    .to_string(),
                format!("{}/{}/mod.rs", dir, m.name)
                    .trim_start_matches('/')
                    .to_string(),
            ] {
                if self.rust.contains_key(&cand) {
                    found.push(cand);
                }
            }
            if found.is_empty() {
                self.graph.unresolved.push((v.file.clone(), m.name.clone()));
            } else if found.len() > 1 {
                self.graph.diagnostics.push(
                                    Diagnostic::warning(
                                        "rust-ambiguous-mod",
                                        format!("module `{}` declared in `{}` matches both `{}.rs` and `{}/mod.rs`; both files are treated as reachable", m.name, v.file, m.name, m.name),
                                    )
                                    .with_path(v.file.clone()),
                                );
            }
        }
        found
    }
}

fn owner_package<'a>(
    path: &str,
    cargo: &'a CargoWorkspace,
) -> Option<&'a crate::rust::cargo::CargoPackage> {
    let mut best: Option<&crate::rust::cargo::CargoPackage> = None;
    for p in &cargo.packages {
        let inside = p.dir.is_empty() || path.starts_with(&format!("{}/", p.dir));
        if inside && best.map(|b| p.dir.len() > b.dir.len()).unwrap_or(true) {
            best = Some(p);
        }
    }
    best
}

fn package_of_owned<'a>(
    path: &str,
    cargo: &'a CargoWorkspace,
) -> Option<&'a crate::rust::cargo::CargoPackage> {
    match owner_package(path, cargo) {
        Some(p) if p.dir.is_empty() && !cargo.packages.iter().any(|q| q.dir.is_empty()) => None,
        Some(p) => Some(p),
        None => None,
    }
}

/// Build the Rust module graph from parsed files, Cargo manifests and config
/// entries (root-relative paths, already restricted to existing files or not).
pub fn build_rust_graph(
    rust: &BTreeMap<String, ParsedRust>,
    cargo: &CargoWorkspace,
    config_entries: &[String],
) -> RustGraph {
    let mut resolver = Resolver {
        rust,
        graph: RustGraph::default(),
        visited: BTreeMap::new(),
        queue: VecDeque::new(),
    };

    let mut roots = target_roots(rust, cargo, config_entries);
    add_conventional(rust, cargo, &mut roots);
    roots.sort();
    roots.dedup_by(|a, b| a.0 == b.0);
    for (path, kind, crate_name) in roots {
        resolver.enqueue(Visit {
            file: path.clone(),
            crate_root: path,
            crate_name,
            module_path: "crate".to_string(),
            kind,
            is_crate_root: true,
        });
    }
    resolver.run();
    let mut graph = resolver.graph;

    diagnose_roots(&mut graph, rust, cargo);
    graph
}

type Root = (String, String, String);
fn target_roots(
    rust: &BTreeMap<String, ParsedRust>,
    cargo: &CargoWorkspace,
    config_entries: &[String],
) -> Vec<Root> {
    // 1. Cargo targets.
    let mut roots: Vec<(String, String, String)> = Vec::new(); // (path, kind, crate_name)
    for pkg in &cargo.packages {
        for t in &pkg.targets {
            if rust.contains_key(&t.path) {
                roots.push((t.path.clone(), t.kind.clone(), t.crate_name.clone()));
            }
        }
    }
    // 2. Config entries pointing at Rust files.
    for e in config_entries {
        let norm = normalize(e).unwrap_or_else(|| e.clone());
        if rust.contains_key(&norm) && !roots.iter().any(|(p, _, _)| p == &norm) {
            let crate_name = owner_package(&norm, cargo)
                .map(|p| p.name.replace('-', "_"))
                .unwrap_or_else(|| "crate".to_string());
            roots.push((norm, "entry".to_string(), crate_name));
        }
    }
    roots
}
fn add_conventional(
    rust: &BTreeMap<String, ParsedRust>,
    cargo: &CargoWorkspace,
    roots: &mut Vec<Root>,
) {
    // 3. Conventional main.rs / lib.rs outside Cargo packages.
    for path in rust.keys() {
        let name = file_name(path);
        if name != "main.rs" && name != "lib.rs" {
            continue;
        }
        if owner_package(path, cargo).is_some() || roots.iter().any(|(p, _, _)| p == path) {
            continue;
        }
        let crate_name = parent_dir(path)
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("crate")
            .to_string();
        roots.push((path.clone(), "conventional".to_string(), crate_name));
    }
}
fn diagnose_roots(
    graph: &mut RustGraph,
    rust: &BTreeMap<String, ParsedRust>,
    cargo: &CargoWorkspace,
) {
    // Groups (package dirs, "" = unpackaged) with Rust files but no entry root.
    let mut group_files: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for path in rust.keys() {
        let dir = match package_of_owned(path, cargo) {
            Some(p) => p.dir.clone(),
            None => String::new(),
        };
        group_files.entry(dir).or_default().push(path.clone());
    }
    let entry_roots: Vec<String> = graph.entries.iter().cloned().collect();
    for (dir, files) in group_files {
        let has_root = entry_roots.iter().any(|r| {
            let owner = package_of_owned(r, cargo)
                .map(|p| p.dir.clone())
                .unwrap_or_default();
            owner == dir
        });
        if !has_root && !files.is_empty() {
            graph.no_entry_groups.insert(dir.clone());
            let label = if dir.is_empty() {
                "the Rust files outside Cargo packages".to_string()
            } else {
                format!("Cargo package `{dir}`")
            };
            graph.diagnostics.push(Diagnostic::warning(
                "no-rust-entry",
                format!("no Rust crate root could be established for {label}; unreachable-file claims (DEAD001) are skipped for it. Add a Cargo target (src/main.rs, src/lib.rs, src/bin/*) or list a root in `entries` in vibelint.toml"),
            ));
        }
    }
    graph.entries.retain(|e| rust.contains_key(e));
    graph.unresolved.sort();
    graph.unresolved.dedup();
}

impl RustGraph {
    /// Files reachable from any established root (module containment edges).
    pub fn reachable(&self) -> BTreeSet<String> {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut q: VecDeque<String> = VecDeque::new();
        for e in &self.entries {
            if seen.insert(e.clone()) {
                q.push_back(e.clone());
            }
        }
        let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (a, b) in &self.edges {
            adj.entry(a.as_str()).or_default().push(b.as_str());
        }
        while let Some(f) = q.pop_front() {
            if let Some(next) = adj.get(f.as_str()) {
                for n in next {
                    if seen.insert(n.to_string()) {
                        q.push_back(n.to_string());
                    }
                }
            }
        }
        seen
    }

    pub fn children(&self, file: &str) -> Vec<String> {
        self.edges
            .iter()
            .filter(|(a, _)| a == file)
            .map(|(_, b)| b.clone())
            .collect()
    }

    pub fn has_unresolved_from(&self, file: &str) -> bool {
        self.unresolved.iter().any(|(f, _)| f == file)
    }

    /// Files of every crate that contains `file` (used as the reference scope
    /// for private function analysis). Falls back to `file` itself.
    pub fn crate_scope_files(&self, file: &str) -> BTreeSet<String> {
        let mut out: BTreeSet<String> = BTreeSet::new();
        for (root, members) in &self.crate_members {
            if members.contains(file) {
                out.extend(members.iter().cloned());
                let _ = root;
            }
        }
        if out.is_empty() {
            out.insert(file.to_string());
        }
        out
    }

    pub fn crate_roots_for(&self, file: &str) -> Vec<String> {
        let mut out: Vec<String> = self
            .crate_members
            .iter()
            .filter(|(_, members)| members.contains(file))
            .map(|(root, _)| root.clone())
            .collect();
        out.sort();
        out
    }

    pub fn crate_name_of(&self, file: &str) -> String {
        self.nodes
            .get(file)
            .map(|n| n.crate_name.clone())
            .unwrap_or_else(|| "crate".to_string())
    }
}

/// Language guard: this module only deals with Rust files.
pub fn is_rust_language(lang: Option<Language>) -> bool {
    lang == Some(Language::Rust)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rust::adapter::parse_rust;
    use crate::rust::cargo::discover_manifests;

    fn graph_for(
        files: &[(&str, &str)],
        manifests: &[(&str, &str)],
        entries: &[&str],
    ) -> RustGraph {
        let mut rust = BTreeMap::new();
        for (path, src) in files {
            rust.insert(path.to_string(), parse_rust(path, src).unwrap());
        }
        let mut texts = BTreeMap::new();
        let mut paths = Vec::new();
        for (p, t) in manifests {
            texts.insert(p.to_string(), t.to_string());
            paths.push(p.to_string());
        }
        let rel: Vec<String> = files
            .iter()
            .map(|(p, _)| p.to_string())
            .chain(paths.iter().cloned())
            .collect();
        let cargo = discover_manifests(&rel, &texts);
        let entries: Vec<String> = entries.iter().map(|s| s.to_string()).collect();
        build_rust_graph(&rust, &cargo, &entries)
    }

    #[test]
    fn resolves_mod_rs_and_foo_rs_and_inline_submodules() {
        let g = graph_for(
            &[
                (
                    "src/main.rs",
                    "mod alpha; mod beta; mod inner { mod sub; } fn main() {}",
                ),
                ("src/alpha.rs", "mod child; pub fn a() {}"),
                ("src/alpha/child.rs", "pub fn c() {}"),
                ("src/beta/mod.rs", "pub fn b() {}"),
                ("src/inner/sub.rs", "pub fn s() {}"),
                ("src/orphan.rs", "pub fn o() {}"),
            ],
            &[(
                "Cargo.toml",
                "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
            )],
            &[],
        );
        let reach = g.reachable();
        assert!(reach.contains("src/main.rs"));
        assert!(reach.contains("src/alpha.rs"));
        assert!(reach.contains("src/alpha/child.rs"));
        assert!(reach.contains("src/beta/mod.rs"));
        assert!(reach.contains("src/inner/sub.rs"));
        assert!(!reach.contains("src/orphan.rs"));
        assert!(g
            .edges
            .contains(&("src/alpha.rs".to_string(), "src/alpha/child.rs".to_string())));
    }

    #[test]
    fn path_attribute_and_include_edges() {
        let g = graph_for(
            &[
                (
                    "src/main.rs",
                    "#[path = \"custom_name.rs\"] mod custom; include!(\"extra.rs\"); fn main() {}",
                ),
                ("src/custom_name.rs", "pub fn c() {}"),
                ("src/extra.rs", "pub fn e() {}"),
            ],
            &[(
                "Cargo.toml",
                "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
            )],
            &[],
        );
        let reach = g.reachable();
        assert!(reach.contains("src/custom_name.rs"));
        assert!(reach.contains("src/extra.rs"));
    }
}
