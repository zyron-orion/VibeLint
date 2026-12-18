//! Cross-file resolution for Python, Go and Java: module graph, DEAD001
//! reachability, call resolution for DEAD002, and runtime dependency edges for
//! DEP001.
//!
//! All decisions use only parsed facts, manifests and file paths (no project
//! commands, no compilers). Uncertain constructs taint the owning
//! package/crate so no unjustified finding is produced.

use crate::langs::ParsedTs;
use crate::model::Language;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Python dotted module path from a root-relative file path.
pub fn python_module_path_from_path(path: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut dirs: Vec<&str> = path.split('/').collect();
    let file = dirs.pop().unwrap_or("");
    let stem = file
        .strip_suffix(".py")
        .or_else(|| file.strip_suffix(".pyi"))
        .unwrap_or(file);
    for d in dirs {
        if d.is_empty() {
            continue;
        }
        if matches!(d, "src" | "lib" | "app") && parts.is_empty() {
            // Common source-layout directories are not Python packages unless
            // they contain an __init__.py; the caller corrects this by using
            // real package directories. As a path-derived default, skip them.
            continue;
        }
        parts.push(d.to_string());
    }
    if stem != "__init__" && stem != "__main__" {
        parts.push(stem.to_string());
    } else if stem == "__main__" {
        // `__main__.py` belongs to its package directory.
    }
    parts
}

pub struct LangGraph {
    pub language: Language,
    /// All parsed files of this language.
    pub files: BTreeSet<String>,
    /// Module/package identity → files that expose it (Python module path,
    /// Go package import path, Java package name).
    pub module_files: BTreeMap<String, BTreeSet<String>>,
    /// File → module/package identity.
    pub file_module: BTreeMap<String, String>,
    /// Root-relative directory of the Go module/go.mod, or Python package root.
    pub roots: Vec<String>,
    /// Files that failed to parse (already reported) grouped by language.
    pub failed: BTreeSet<String>,
    pub diagnostics: Vec<crate::model::Diagnostic>,
}

impl LangGraph {
    pub fn empty(language: Language) -> Self {
        LangGraph {
            language,
            files: BTreeSet::new(),
            module_files: BTreeMap::new(),
            file_module: BTreeMap::new(),
            roots: Vec::new(),
            failed: BTreeSet::new(),
            diagnostics: Vec::new(),
        }
    }
}

fn parent_dir(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some((d, _)) => d,
        None => "",
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

// ---------------------------------------------------------------------------
// Python graph
// ---------------------------------------------------------------------------

pub struct PyGraph {
    pub files: BTreeSet<String>,
    /// Dotted module name → files (module path derived from the package root).
    pub modules: BTreeMap<String, String>,
    pub file_module: BTreeMap<String, String>,
    /// Package dotted name → directory (with `__init__.py` or namespace).
    pub packages: BTreeMap<String, String>,
    /// Entry files (roots of reachability).
    pub entries: BTreeSet<String>,
    /// Resolved import edges: file → target files (true when the edge is a
    /// wildcard/unknown usage that may reference any name).
    pub edges: BTreeMap<String, Vec<(String, bool)>>,
    /// Runtime-only edges (type-only imports under if TYPE_CHECKING: excluded).
    pub runtime_edges: BTreeMap<String, BTreeSet<String>>,
    /// Files with unresolved imports or dynamic use.
    pub tainted: BTreeSet<String>,
    /// Python source roots (directories whose children are top-level modules).
    pub source_roots: Vec<String>,
    /// Files of a package directory (for DEAD002 local scope).
    pub package_dir: BTreeMap<String, String>,
    /// Files with an import that could not be resolved soundly; an unresolved
    /// edge could reach any project module, so unreachable-file claims are
    /// suppressed for the whole Python project.
    pub reach_taint: BTreeSet<String>,
}

impl PyGraph {
    pub fn empty() -> Self {
        PyGraph {
            files: BTreeSet::new(),
            modules: BTreeMap::new(),
            file_module: BTreeMap::new(),
            packages: BTreeMap::new(),
            entries: BTreeSet::new(),
            edges: BTreeMap::new(),
            runtime_edges: BTreeMap::new(),
            tainted: BTreeSet::new(),
            source_roots: Vec::new(),
            package_dir: BTreeMap::new(),
            reach_taint: BTreeSet::new(),
        }
    }
}

impl GoGraph {
    pub fn empty() -> Self {
        GoGraph {
            modules: Vec::new(),
            packages: BTreeMap::new(),
            file_package: BTreeMap::new(),
            package_dir: BTreeMap::new(),
            edges: BTreeMap::new(),
            edge_sites: BTreeMap::new(),
            tainted_packages: BTreeSet::new(),
            diagnostics: Vec::new(),
        }
    }
}

impl JavaGraph {
    pub fn empty() -> Self {
        JavaGraph {
            packages: BTreeMap::new(),
            file_package: BTreeMap::new(),
            source_roots: BTreeSet::new(),
            edges: BTreeMap::new(),
            edge_sites: BTreeMap::new(),
            tainted_packages: BTreeSet::new(),
            diagnostics: Vec::new(),
        }
    }
}

fn python_roots(files: &BTreeSet<String>, entries: &[String], markers: &[String]) -> Vec<String> {
    let mut roots: BTreeSet<String> = BTreeSet::new();
    // Project roots: directories that directly contain a top-level package
    // marker (`pyproject.toml`, `setup.py`, `setup.cfg`) or are explicit scan roots.
    for m in markers {
        let d = parent_dir(m);
        roots.insert(d.to_string());
        // `src` layout: a `src` directory under the project root.
        let src = if d.is_empty() {
            "src".to_string()
        } else {
            format!("{d}/src")
        };
        if files.iter().any(|f| f.starts_with(&format!("{src}/"))) {
            roots.insert(src);
        }
    }
    // Directories holding `__init__.py` at the top level are packages under
    // their parent directory.
    let mut has_init_dirs: BTreeSet<String> = BTreeSet::new();
    for f in files {
        if file_name(f) == "__init__.py" {
            has_init_dirs.insert(parent_dir(f).to_string());
        }
    }
    for d in &has_init_dirs {
        // A package directory whose parent is not itself a package is a root.
        let parent = parent_dir(d).to_string();
        if !has_init_dirs.contains(&parent) {
            roots.insert(parent);
        }
    }
    // Parent of explicit entries when no markers exist.
    for e in entries {
        let d = parent_dir(e).to_string();
        let parent = parent_dir(&d).to_string();
        if has_init_dirs.contains(&d) {
            roots.insert(parent);
        } else {
            roots.insert(d);
        }
    }
    // Any remaining files not covered by a root: use their directory.
    if roots.is_empty() {
        roots.insert(String::new());
    }
    let mut out: Vec<String> = roots.into_iter().collect();
    out.sort_by_key(|r| r.len());
    out
}

/// Module dotted name for a file given source roots (longest matching root).
pub fn python_module_name(path: &str, roots: &[String]) -> (String, String) {
    // Returns (dotted module name, root dir). For `__init__.py` the module is
    // the package itself; for `__main__.py` it is the package (script).
    let best = roots
        .iter()
        .filter(|r| r.is_empty() || path.starts_with(&format!("{r}/")))
        .max_by_key(|r| r.len())
        .cloned()
        .unwrap_or_default();
    let rel = if best.is_empty() {
        path.to_string()
    } else {
        path[best.len() + 1..].to_string()
    };
    let mut parts: Vec<String> = Vec::new();
    let mut segs: Vec<&str> = rel.split('/').collect();
    let file = segs.pop().unwrap_or("");
    for d in segs {
        if !d.is_empty() {
            parts.push(d.to_string());
        }
    }
    let stem = file
        .strip_suffix(".py")
        .or_else(|| file.strip_suffix(".pyi"))
        .unwrap_or(file);
    if stem != "__init__" && stem != "__main__" {
        parts.push(stem.to_string());
    }
    (parts.join("."), best)
}

fn is_python_test_path(path: &str) -> bool {
    let name = file_name(path);
    let lower = name.to_ascii_lowercase();
    lower.starts_with("test_") && lower.ends_with(".py")
        || lower.ends_with("_test.py")
        || path.split('/').any(|s| s == "tests" || s == "test")
}

pub fn build_py_graph(
    parsed: &BTreeMap<String, ParsedTs>,
    settings_entries: &[String],
    markers: &[String],
) -> PyGraph {
    let mut files: BTreeSet<String> = BTreeSet::new();
    for (p, ts) in parsed {
        if ts.language == Language::Python {
            files.insert(p.clone());
        }
    }
    let roots = python_roots(&files, settings_entries, markers);
    let mut g = PyGraph {
        files: files.clone(),
        modules: BTreeMap::new(),
        file_module: BTreeMap::new(),
        packages: BTreeMap::new(),
        entries: BTreeSet::new(),
        edges: BTreeMap::new(),
        runtime_edges: BTreeMap::new(),
        tainted: BTreeSet::new(),
        source_roots: roots.clone(),
        package_dir: BTreeMap::new(),
        reach_taint: BTreeSet::new(),
    };
    for f in &files {
        let (module, root) = python_module_name(f, &roots);
        g.modules.insert(module.clone(), f.clone());
        g.file_module.insert(f.clone(), module.clone());
        g.package_dir.insert(f.clone(), parent_dir(f).to_string());
        if file_name(f) == "__init__.py" {
            g.packages.insert(module.clone(), parent_dir(f).to_string());
        }
        let _ = root;
    }
    // Entry points: `__main__.py`, test files, files with `if __name__ == "__main__"`,
    // explicit config entries, package `__init__.py`, and scripts whose package
    // has no other entry (still each reachable file requires a root).
    for f in &files {
        let name = file_name(f);
        let ts = &parsed[f];
        let is_entry = name == "__main__.py"
            || (name == "__init__.py" && ts.extras.entries.iter().any(|e| e == "__all__"))
            || is_python_test_path(f)
            || ts.extras.entries.iter().any(|e| e == "__main__")
            || settings_entries.iter().any(|e| e == f);
        if is_entry {
            g.entries.insert(f.clone());
        }
    }
    // Resolve imports. `edges` drives liveness (type-only imports still reach
    // a module referenced in annotations); `runtime_edges` drives DEP001.
    for f in &files {
        let ts = &parsed[f];
        let cur_module = g.file_module.get(f).cloned().unwrap_or_default();
        let mut outs: Vec<(String, bool)> = Vec::new();
        let mut runtime_outs: BTreeSet<String> = BTreeSet::new();
        for e in &ts.extras.edges {
            // The dotted module name an import refers to.
            //
            // Absolute: the specifier as written (`import a.b` -> `a.b`).
            // Relative: resolved against the package that contains this file.
            // The module name of `pkg/mod.py` is `pkg.mod`, of `pkg/__init__.py`
            // and `pkg/__main__.py` it is `pkg`; in every case the package is
            // the module name without its final segment. `level` then climbs
            // `level - 1` further packages and appends the specifier.
            let mut parts: Vec<String> = Vec::new();
            if e.relative_level == 0 {
                parts.extend(split_dotted(&e.specifier));
            } else {
                // A relative import is written against the package that
                // contains this file. For modules (`pkg.mod`) the file name is
                // the last segment; for `pkg/__init__.py` and
                // `pkg/__main__.py` the module name is the package itself.
                // Remove the file name only for non-package files.
                let mut pkg = split_dotted(&cur_module);
                let file_is_pkg_or_main =
                    file_name(f) == "__init__.py" || file_name(f) == "__main__.py";
                if !file_is_pkg_or_main {
                    pkg.pop();
                }
                let climb = (e.relative_level as usize).saturating_sub(1);
                if climb > pkg.len() {
                    // Beyond the top-level package: the target is unknown.
                    g.tainted.insert(f.clone());
                    g.reach_taint.insert(f.clone());
                    continue;
                }
                pkg.truncate(pkg.len() - climb);
                pkg.extend(split_dotted(&e.specifier));
                parts = pkg;
            }
            if parts.is_empty() {
                // `from . import x` in a file that has no package.
                if e.relative_level > 0 {
                    g.tainted.insert(f.clone());
                    g.reach_taint.insert(f.clone());
                }
                continue;
            }
            let base = parts.join(".");
            let is_dotted_import = e.relative_level == 0
                && e.names.len() == 1
                && e.specifier.contains('.')
                && e.names[0] == parts.last().cloned().unwrap_or_default();
            // Candidates: the module/package itself, each named submodule,
            // and for `import a.b` the parent package `a`.
            let mut candidates: Vec<String> = vec![base.clone()];
            for n in &e.names {
                candidates.push(format!("{base}.{n}"));
            }
            if is_dotted_import {
                if let Some((parent, _)) = base.rsplit_once('.') {
                    candidates.push(parent.to_string());
                }
            }
            let mut found = false;
            for c in &candidates {
                if let Some(t) = g.modules.get(c) {
                    if !outs.iter().any(|(o, _)| o == t) {
                        outs.push((t.clone(), e.glob));
                    }
                    if e.runtime {
                        runtime_outs.insert(t.clone());
                    }
                    found = true;
                }
            }
            if !found {
                // Not an analyzed module: external/standard-library import, or
                // an unresolved project import that must taint reachability.
                let first = parts.first().map(|x| x.as_str()).unwrap_or("");
                let project_top = !first.is_empty()
                    && (g.modules.keys().any(|m| m.split('.').next() == Some(first))
                        || g.packages
                            .keys()
                            .any(|m| m.split('.').next() == Some(first)));
                if e.relative_level > 0 || e.glob || project_top {
                    g.tainted.insert(f.clone());
                    g.reach_taint.insert(f.clone());
                }
            }
        }
        outs.sort();
        outs.dedup();
        g.edges.insert(f.clone(), outs);
        g.runtime_edges.insert(f.clone(), runtime_outs);
    }
    g
}

/// Split a dotted Python name into non-empty segments.
fn split_dotted(s: &str) -> Vec<String> {
    s.split('.')
        .filter(|x| !x.is_empty())
        .map(|x| x.to_string())
        .collect()
}

/// Reachable files from roots through import edges.
pub fn reachable_from_owned(
    roots: &BTreeSet<String>,
    edges: &BTreeMap<String, BTreeSet<String>>,
) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut q: VecDeque<String> = VecDeque::new();
    for r in roots {
        if seen.insert(r.clone()) {
            q.push_back(r.clone());
        }
    }
    while let Some(f) = q.pop_front() {
        for t in edges.get(&f).into_iter().flatten() {
            if seen.insert(t.clone()) {
                q.push_back(t.clone());
            }
        }
    }
    seen
}

pub fn reachable_from(
    roots: &BTreeSet<String>,
    edges: &BTreeMap<String, Vec<(String, bool)>>,
) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut q: VecDeque<String> = VecDeque::new();
    for r in roots {
        if seen.insert(r.clone()) {
            q.push_back(r.clone());
        }
    }
    while let Some(f) = q.pop_front() {
        for (t, _) in edges.get(&f).into_iter().flatten() {
            if seen.insert(t.clone()) {
                q.push_back(t.clone());
            }
        }
    }
    seen
}

/// Package directory key for Python tainting: nearest directory with __init__.py
/// (or the file's directory).
pub fn py_package_key(g: &PyGraph, file: &str) -> String {
    let mut dir = parent_dir(file).to_string();
    loop {
        if g.packages.values().any(|d| d == &dir) {
            return dir;
        }
        if dir.is_empty() {
            return parent_dir(file).to_string();
        }
        dir = parent_dir(&dir).to_string();
    }
}

// ---------------------------------------------------------------------------
// Go graph
// ---------------------------------------------------------------------------

pub struct GoGraph {
    /// go.mod directory → module path.
    pub modules: Vec<(String, String)>,
    /// Package import path → files.
    pub packages: BTreeMap<String, BTreeSet<String>>,
    /// File → package import path.
    pub file_package: BTreeMap<String, String>,
    /// Package import path → directory.
    pub package_dir: BTreeMap<String, String>,
    /// Edges between package import paths (including side-effect imports).
    pub edges: BTreeMap<String, BTreeSet<String>>,
    /// Edge locations: (from pkg, to pkg) → (file, line, column).
    pub edge_sites: BTreeMap<(String, String), (String, u32, u32)>,
    /// Packages whose imports are not fully known (imports outside the module
    /// or ignored files).
    pub tainted_packages: BTreeSet<String>,
    pub diagnostics: Vec<crate::model::Diagnostic>,
}

pub fn parse_go_mod(text: &str) -> Option<String> {
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("module ") {
            let m = rest.trim().trim_matches('"').to_string();
            if !m.is_empty() {
                return Some(m);
            }
        }
    }
    None
}

pub fn build_go_graph(
    parsed: &BTreeMap<String, ParsedTs>,
    go_mods: &BTreeMap<String, String>,
) -> GoGraph {
    let mut modules: Vec<(String, String)> = Vec::new();
    for (path, text) in go_mods {
        if let Some(m) = parse_go_mod(text) {
            modules.push((parent_dir(path).to_string(), m));
        }
    }
    modules.sort_by_key(|(d, _)| std::cmp::Reverse(d.len()));
    let mut g = GoGraph {
        modules,
        packages: BTreeMap::new(),
        file_package: BTreeMap::new(),
        package_dir: BTreeMap::new(),
        edges: BTreeMap::new(),
        edge_sites: BTreeMap::new(),
        tainted_packages: BTreeSet::new(),
        diagnostics: Vec::new(),
    };
    let mut go_files: Vec<String> = parsed
        .iter()
        .filter(|(_, ts)| ts.language == Language::Go)
        .map(|(p, _)| p.clone())
        .collect();
    go_files.sort();
    for f in &go_files {
        let dir = parent_dir(f).to_string();
        let pkg_path = g.package_path_for_dir(&dir, f);
        g.packages
            .entry(pkg_path.clone())
            .or_default()
            .insert(f.clone());
        g.file_package.insert(f.clone(), pkg_path.clone());
        g.package_dir.entry(pkg_path).or_insert(dir);
    }
    // Resolve import edges.
    let all_pkgs: BTreeSet<String> = g.packages.keys().cloned().collect();
    for f in &go_files {
        let ts = &parsed[f];
        let from = g.file_package.get(f).cloned().unwrap_or_default();
        for e in &ts.extras.edges {
            let spec = &e.specifier;
            let target = if all_pkgs.contains(spec) {
                Some(spec.clone())
            } else {
                // Import inside the same module that is not analyzed (ignored,
                // build-tagged or failed): taint the source package.
                let in_module = g
                    .modules
                    .iter()
                    .find(|(dir, m)| {
                        (dir.is_empty() || f.starts_with(&format!("{dir}/")))
                            && (spec == m || spec.starts_with(&format!("{m}/")))
                    })
                    .map(|(_, m)| m.clone());
                if let Some(m) = in_module {
                    let rel = spec.strip_prefix(&m).unwrap_or("").trim_start_matches('/');
                    let dir = g
                        .modules
                        .iter()
                        .find(|(_, mm)| mm == &m)
                        .map(|(d, _)| d.clone())
                        .unwrap_or_default();
                    let candidate_dir = if dir.is_empty() {
                        rel.to_string()
                    } else if rel.is_empty() {
                        dir.clone()
                    } else {
                        format!("{dir}/{rel}")
                    };
                    // Unresolved internal package: could be in an ignored or
                    // tagged-out directory.
                    let _ = candidate_dir;
                    None
                } else {
                    // External module (stdlib or downloaded): not project code.
                    continue;
                }
            };
            match target {
                Some(t) => {
                    g.edges.entry(from.clone()).or_default().insert(t.clone());
                    g.edge_sites
                        .entry((from.clone(), t.clone()))
                        .or_insert_with(|| (f.clone(), e.line, e.column));
                }
                None => {
                    g.tainted_packages.insert(from.clone());
                }
            }
        }
    }
    g
}

impl GoGraph {
    fn package_path_for_dir(&self, dir: &str, file: &str) -> String {
        // Longest module directory prefix.
        let module = self
            .modules
            .iter()
            .find(|(d, _)| d.is_empty() || dir == d.as_str() || dir.starts_with(&format!("{d}/")));
        let name = self
            .modules
            .iter()
            .find(|(d, _)| dir == d.as_str())
            .map(|(_, m)| m.clone());
        let _ = name;
        // Package clause name might differ from directory (e.g. `package main`
        // in cmd/foo); use the directory path for identity and the package
        // name from the module + relative dir.
        let _ = file;
        match module {
            Some((d, m)) => {
                let rel = if d.is_empty() {
                    dir.to_string()
                } else if dir == d.as_str() {
                    String::new()
                } else {
                    dir[d.len() + 1..].to_string()
                };
                if rel.is_empty() {
                    m.clone()
                } else {
                    format!("{m}/{rel}")
                }
            }
            None => {
                // No go.mod: the directory is the package identity.
                format!("./{dir}")
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Java graph
// ---------------------------------------------------------------------------

pub struct JavaGraph {
    /// Package name → files.
    pub packages: BTreeMap<String, BTreeSet<String>>,
    pub file_package: BTreeMap<String, String>,
    /// Directory that directly holds a package (the source root parent).
    pub source_roots: BTreeSet<String>,
    /// Runtime edges package → packages (imports plus same-package usage).
    pub edges: BTreeMap<String, BTreeSet<String>>,
    /// Sites of edges between packages (file, line, column) for the cycle path.
    pub edge_sites: BTreeMap<(String, String), (String, u32, u32)>,
    /// Packages with unresolved/tainted imports or external references that
    /// could point into the project.
    pub tainted_packages: BTreeSet<String>,
    pub diagnostics: Vec<crate::model::Diagnostic>,
}

/// Derive package → source root from package declarations and paths.
pub fn java_package_for_path(path: &str, declared_package: &str) -> (String, bool) {
    // The source root is the longest prefix of the path that matches the
    // declared package directory suffix. When the package declaration is
    // empty, the file is in the default package.
    if declared_package.is_empty() {
        return (String::new(), true);
    }
    let pkg_dir = declared_package.replace('.', "/");
    let path_dir = parent_dir(path);
    let matches = path_dir == pkg_dir || path_dir.ends_with(&format!("/{pkg_dir}"));
    (declared_package.to_string(), matches)
}

pub fn build_java_graph(parsed: &BTreeMap<String, ParsedTs>) -> JavaGraph {
    let mut g = JavaGraph {
        packages: BTreeMap::new(),
        file_package: BTreeMap::new(),
        source_roots: BTreeSet::new(),
        edges: BTreeMap::new(),
        edge_sites: BTreeMap::new(),
        tainted_packages: BTreeSet::new(),
        diagnostics: Vec::new(),
    };
    let mut files: Vec<String> = parsed
        .iter()
        .filter(|(_, ts)| ts.language == Language::Java)
        .map(|(p, _)| p.clone())
        .collect();
    files.sort();
    for f in &files {
        let ts = &parsed[f];
        let pkg = ts.extras.module_identity.clone();
        g.packages.entry(pkg.clone()).or_default().insert(f.clone());
        g.file_package.insert(f.clone(), pkg.clone());
        let (_, matches) = java_package_for_path(f, &pkg);
        if matches {
            let pkg_dir = pkg.replace('.', "/");
            let dir = parent_dir(f);
            let root = if pkg_dir.is_empty() {
                dir.to_string()
            } else if dir == pkg_dir {
                String::new()
            } else {
                dir.trim_end_matches(&pkg_dir)
                    .trim_end_matches('/')
                    .to_string()
            };
            g.source_roots.insert(root);
        }
    }
    // Resolve imports only when the imported symbol is referenced outside the import.
    let project_pkgs: BTreeSet<String> = g.packages.keys().cloned().collect();
    for f in &files {
        let ts = &parsed[f];
        let from = g.file_package.get(f).cloned().unwrap_or_default();
        for e in &ts.extras.edges {
            let target_pkg = if e.glob {
                e.specifier.clone()
            } else {
                // `import pkg.sub.Type;` → package `pkg.sub`.
                let candidate = e.specifier.clone();
                if project_pkgs.contains(&candidate) {
                    candidate
                } else if let Some((parent, _)) = e.specifier.rsplit_once('.') {
                    parent.to_string()
                } else {
                    String::new()
                }
            };
            if target_pkg.is_empty() || target_pkg == from {
                continue;
            }
            let used = ts.extras.refs.iter().any(|r| {
                if e.glob {
                    return g.packages.get(&target_pkg).is_some_and(|paths| {
                        paths.iter().any(|path| {
                            std::path::Path::new(path)
                                .file_stem()
                                .is_some_and(|stem| stem == r.name.as_str())
                        })
                    });
                }
                e.names.contains(&r.name)
            });
            if !used {
                continue;
            }
            if project_pkgs.contains(&target_pkg) {
                g.edges
                    .entry(from.clone())
                    .or_default()
                    .insert(target_pkg.clone());
                g.edge_sites
                    .entry((from.clone(), target_pkg.clone()))
                    .or_insert_with(|| (f.clone(), e.line, e.column));
            } else {
                // Not a project package: could be a nested package inside the
                // same directory tree (analyzed packages map by name; unknown
                // packages are external).
                let same_tree = project_pkgs
                    .iter()
                    .any(|p| !p.is_empty() && target_pkg.starts_with(&format!("{p}.")));
                if same_tree {
                    g.tainted_packages.insert(from.clone());
                }
            }
        }
    }
    g
}

pub fn java_scc_cycles(g: &JavaGraph) -> Vec<Vec<String>> {
    package_cycles(g.packages.keys().cloned().collect(), &g.edges)
}

pub fn go_scc_cycles(g: &GoGraph) -> Vec<Vec<String>> {
    package_cycles(g.packages.keys().cloned().collect(), &g.edges)
}

fn package_cycles(
    nodes: Vec<String>,
    edges: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<Vec<String>> {
    let adj: BTreeMap<String, Vec<String>> = edges
        .iter()
        .map(|(a, bs)| (a.clone(), bs.iter().cloned().collect()))
        .collect();
    tarjan(&nodes, &adj)
        .into_iter()
        .filter(|c| c.len() >= 2)
        .collect()
}

pub fn py_scc_cycles(g: &PyGraph) -> Vec<Vec<String>> {
    let nodes: Vec<String> = g.files.iter().cloned().collect();
    let adj: BTreeMap<String, Vec<String>> = g
        .runtime_edges
        .iter()
        .map(|(a, bs)| (a.clone(), bs.iter().cloned().collect()))
        .collect();
    tarjan(&nodes, &adj)
        .into_iter()
        .filter(|c| c.len() >= 2)
        .collect()
}

/// Tarjan strongly connected components over `nodes` with adjacency `adj`.
pub fn tarjan(nodes: &[String], adj: &BTreeMap<String, Vec<String>>) -> Vec<Vec<String>> {
    struct State<'a> {
        adj: &'a BTreeMap<String, Vec<String>>,
        index: usize,
        indices: BTreeMap<String, usize>,
        low: BTreeMap<String, usize>,
        stack: Vec<String>,
        on_stack: BTreeSet<String>,
        out: Vec<Vec<String>>,
    }
    fn strong(s: &mut State, v: &str) {
        let idx = s.index;
        s.indices.insert(v.to_string(), idx);
        s.low.insert(v.to_string(), idx);
        s.index += 1;
        s.stack.push(v.to_string());
        s.on_stack.insert(v.to_string());
        let nbrs: Vec<String> = s.adj.get(v).cloned().unwrap_or_default();
        for w in nbrs {
            if !s.indices.contains_key(&w) {
                strong(s, &w);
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
    for n in nodes {
        if !s.indices.contains_key(n) {
            strong(&mut s, n);
        }
    }
    s.out
}
