//! Dead-code rules: DEAD001 (unreachable module) and DEAD002 (unreferenced
//! private function).

use crate::js::adapter::ParsedJs;
use crate::model::*;
use crate::pipeline::{FileFacts, SideAnalysis};
use crate::rust::adapter::FnDef;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

fn import_map(side: &SideAnalysis) -> BTreeMap<String, Vec<(String, bool)>> {
    let mut map: BTreeMap<String, Vec<(String, bool)>> = BTreeMap::new();
    for (path, facts) in &side.files {
        if let FileFacts::Js(p) = facts {
            for e in &p.facts.imports {
                if let ImportTarget::Local(target) = &e.target {
                    map.entry(path.clone())
                        .or_default()
                        .push((target.clone(), e.type_only));
                }
            }
        }
    }
    map
}

/// Resolve local imports including type-only edges for liveness.
fn live_modules(side: &SideAnalysis) -> BTreeSet<String> {
    let adj = import_map(side);
    let mut live = side.js_entries.clone();
    let mut queue = VecDeque::from_iter(live.iter().cloned());
    while let Some(path) = queue.pop_front() {
        for (target, _) in adj.get(&path).into_iter().flatten() {
            if live.insert(target.clone()) {
                queue.push_back(target.clone());
            }
        }
    }
    live
}

fn uncertain_packages(
    side: &SideAnalysis,
    live: &BTreeSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeSet<usize> {
    let mut skip = BTreeSet::new();
    for path in live {
        let Some(FileFacts::Js(js)) = side.files.get(path) else {
            continue;
        };
        let Some(owner) = side.js_package_for(path) else {
            continue;
        };
        if let Some(reason) = pkg_taint_reason(js) {
            if skip.insert(owner) {
                diagnostics.push(
                    Diagnostic::warning(
                        "unresolved-evidence",
                        format!("{reason} (`{path}`). Skipping DEAD001 for this package."),
                    )
                    .with_path(path.clone()),
                );
            }
        }
    }
    skip
}

pub fn rule_dead001(side: &SideAnalysis) -> Vec<Finding> {
    unreachable_modules(side, &mut Vec::new())
}

pub fn unreachable_modules(side: &SideAnalysis, diagnostics: &mut Vec<Diagnostic>) -> Vec<Finding> {
    let mut findings = Vec::new();
    let reachable = live_modules(side);
    let uncertain = uncertain_packages(side, &reachable, diagnostics);
    let owners: BTreeSet<_> = side
        .js_entries
        .iter()
        .filter_map(|p| side.js_package_for(p))
        .collect();
    let js_paths: BTreeSet<_> = side
        .files
        .iter()
        .filter(|(_, f)| matches!(f, FileFacts::Js(_)))
        .map(|(p, _)| p.clone())
        .collect();
    for path in js_paths.difference(&reachable) {
        let Some(owner) = side.js_package_for(path) else {
            continue;
        };
        if !owners.contains(&owner) || uncertain.contains(&owner) {
            continue;
        }
        let (path_to, chain) = chain_to_module(side, path, &reachable, &js_paths);
        let mut evidence = vec![
            EvidenceItem::new(
                "entry-roots",
                format!(
                    "{} root(s): {}",
                    side.js_entries.len(),
                    sorted_join(&side.js_entries)
                ),
            ),
            EvidenceItem::new(
                "reachable-path",
                format!(
                    "no import path from the root set reaches `{path}`: {}",
                    path_to
                ),
            ),
        ];
        if let Some(p) = &chain {
            evidence.push(EvidenceItem::new("disconnected-chain", format!("parent module `{p}` is itself unreachable, so the whole chain including children imported only by it is reported")));
        }
        let msg = match &chain {
                Some(p) => format!("module `{path}` is not reachable from any entry point (its parent `{p}` is unreachable too); its imported children are unreachable as well and are reported as one disconnected chain"),
                None => format!("module `{path}` is not reachable from any entry point of its package"),
            };
        findings.push(make_dead001(
                path,
                &chain.iter().cloned().collect::<Vec<_>>(),
                &[],
                &msg,
                &evidence,
                "verify no external entry loads this module (dynamic imports, framework conventions, config files), then delete it or import it from a reachable module",
            ));
    }
    rust_unreachable(side, &mut findings);
    findings.extend(crate::rules::langs_rules::dead001_python(side, diagnostics));
    findings.extend(crate::rules::langs_rules::dead001_go(side, diagnostics));
    findings.extend(crate::rules::langs_rules::dead001_java(side, diagnostics));
    findings
}

fn rust_unreachable(side: &SideAnalysis, findings: &mut Vec<Finding>) {
    let rust_paths: BTreeSet<String> = side
        .files
        .keys()
        .filter(|p| matches!(side.files.get(*p), Some(FileFacts::Rust(_))))
        .cloned()
        .collect();
    if !rust_paths.is_empty() {
        let rust_reach = side.rust_graph.reachable();
        let rust_roots: BTreeSet<_> = side
            .rust_graph
            .entries
            .iter()
            .filter(|p| rust_paths.contains(*p))
            .cloned()
            .collect();
        // Groups with no root at all are skipped entirely.
        let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for path in &rust_paths {
            let dir = rust_group_of(side, path);
            groups.entry(dir).or_default().push(path.clone());
        }
        for (dir, members) in &groups {
            if !rust_roots.iter().any(|r| rust_group_of(side, r) == *dir)
                || members
                    .iter()
                    .any(|p| side.rust_graph.has_unresolved_from(p))
            {
                continue;
            }
            for member in members {
                if rust_reach.contains(member) {
                    continue;
                }
                let children = side.rust_graph.children(member);
                if children.iter().any(|c| rust_reach.contains(c)) {
                    continue;
                }
                findings.push(rust_module_finding(side, member, &rust_roots));
            }
        }
    }
}

fn rust_module_finding(
    side: &SideAnalysis,
    member: &str,
    rust_roots: &BTreeSet<String>,
) -> Finding {
    let children = side.rust_graph.children(member);
    let chain_parent = side
        .rust_graph
        .edges
        .iter()
        .filter(|(_, b)| b == member)
        .map(|(a, _)| a)
        .min();
    let mut evidence = vec![
        EvidenceItem::new(
            "entry-roots",
            format!("{} root(s): {}", rust_roots.len(), sorted_join(rust_roots)),
        ),
        EvidenceItem::new(
            "reachable-path",
            format!("no `mod` declaration chain from any crate root reaches `{member}`"),
        ),
    ];
    if !children.is_empty() {
        evidence.push(EvidenceItem::new(
            "disconnected-chain",
            format!(
                "module(s) reachable only through this file: {}",
                children.join(", ")
            ),
        ));
    }
    let msg = match &chain_parent {
                    Some(p) => format!("module `{member}` is not reachable from any Rust crate root; its parent module `{p}` is itself unreachable, so the chain is reported as a unit"),
                    None => format!("module `{member}` is not reachable from any Rust crate root"),
                };
    let mut related = Vec::new();
    if let Some(p) = &chain_parent {
        related.push(Location::file(p, Side::Current));
    }
    for c in &children {
        related.push(Location::file(c, Side::Current));
    }
    related.sort();
    related.dedup();
    let mut f = make_dead001(member, &[], &[], &msg, &evidence, "verify the module is not included with #[path], include! or a build script, then remove the file or declare it from a reachable module");
    f.related_locations = related;
    f
}

fn rust_group_of(side: &SideAnalysis, path: &str) -> String {
    let mut best: Option<&str> = None;
    for p in &side.cargo.packages {
        let inside = p.dir.is_empty() || path.starts_with(&format!("{}/", p.dir));
        if inside && best.map(|b| p.dir.len() > b.len()).unwrap_or(true) {
            best = Some(p.dir.as_str());
        }
    }
    best.unwrap_or("").to_string()
}

fn sorted_join(set: &BTreeSet<String>) -> String {
    set.iter().cloned().collect::<Vec<_>>().join(", ")
}

/// For a JS module, return a description of the reachable frontier and the
/// nearest unreachable parent (if any).
fn chain_to_module(
    side: &SideAnalysis,
    path: &str,
    reachable: &BTreeSet<String>,
    js_paths: &BTreeSet<String>,
) -> (String, Option<String>) {
    let _ = js_paths;
    let mut parents: Vec<String> = Vec::new();
    for (p, facts) in &side.files {
        if let FileFacts::Js(m) = facts {
            if m.facts
                .imports
                .iter()
                .any(|e| matches!(&e.target, ImportTarget::Local(t) if t == path))
            {
                parents.push(p.clone());
            }
        }
    }
    parents.sort();
    let reachable_parent = parents.iter().any(|p| reachable.contains(p));
    if reachable_parent {
        // Imported by a reachable module but not marked reachable: only
        // possible for a failed/unresolved edge target that is not in the
        // graph; treat as no parent.
        return (
            "imported by a reachable module (this should not happen)".to_string(),
            None,
        );
    }
    let parent = parents.first().cloned();
    let frontier: Vec<String> = reachable.iter().take(3).cloned().collect();
    (frontier.join(", "), parent)
}

#[allow(clippy::too_many_arguments)]
fn make_dead001(
    path: &str,
    related_paths: &[String],
    _extra: &[String],
    message: &str,
    evidence: &[EvidenceItem],
    suggestion: &str,
) -> Finding {
    let mut related: Vec<Location> = related_paths
        .iter()
        .map(|p| Location::file(p, Side::Current))
        .collect();
    related.sort();
    related.dedup();
    Finding {
        id: String::new(),
        rule_id: RuleIds::DEAD001.to_string(),
        category: Category::Dead,
        severity: Level::Medium,
        confidence: Level::Medium,
        status: Status::Current,
        message: message.to_string(),
        location: Location {
            path: path.to_string(),
            side: Side::Current,
            line: 1,
            column: 1,
        },
        related_locations: related,
        evidence: evidence.to_vec(),
        suggestion: suggestion.to_string(),
    }
}

// ---------------------------------------------------------------------------
// DEAD002
// ---------------------------------------------------------------------------

/// DEAD002: private Rust free function or non-exported JS/TS function without
/// any resolved reference in its supported scope.
pub fn rule_dead002(side: &SideAnalysis) -> Vec<Finding> {
    let mut findings = Vec::new();
    dead002_rust(side, &mut findings);
    dead002_js(side, &mut findings);
    findings.extend(crate::rules::langs_rules::dead002_python(side));
    findings.extend(crate::rules::langs_rules::dead002_go(side));
    findings.extend(crate::rules::langs_rules::dead002_java(side));
    findings
}

fn report_private(
    path: &str,
    side: &SideAnalysis,
    f: &FnDef,
    scope_files: &BTreeSet<String>,
    findings: &mut Vec<Finding>,
) {
    let name = &f.name;
    // 3. Confirmed reports.
    let mut evidence = vec![
                EvidenceItem::new("visibility", "private free function (no `pub`, not in an impl or trait)".to_string()),
                EvidenceItem::new("references", format!("0 resolved references in the crate scope ({} file(s))", scope_files.len())),
                EvidenceItem::new("scope", format!("crate roots: {}", sorted_vec(&side.rust_graph.crate_roots_for(path)))),
                EvidenceItem::new("excluded-evidence", "references inside macros, attributes and include!d files and pub re-exports were checked lexically; self-calls are not counted".to_string()),
                EvidenceItem::new("symbol", format!("{}@{}", f.name, f.module)),
            ];
    if !side.failed.is_empty() {
        evidence.push(EvidenceItem::new(
            "reduced-coverage",
            format!(
                "{} file(s) failed to parse; references in them cannot be confirmed",
                side.failed.len()
            ),
        ));
        // A failed file in the same crate scope reduces certainty.
        let failed_in_scope = side.failed.keys().any(|fp| {
            scope_files.contains(fp) || rust_group_of(side, fp) == rust_group_of(side, path)
        });
        if failed_in_scope {
            evidence.push(EvidenceItem::new("uncertain", "a file that failed to parse belongs to this crate; the function may be referenced there".to_string()));
        }
    }
    let module = if f.module.is_empty() {
        "<crate root>".to_string()
    } else {
        f.module.clone()
    };
    let confidence = if side
        .failed
        .keys()
        .any(|fp| rust_group_of(side, fp) == rust_group_of(side, path))
    {
        Level::Low
    } else {
        Level::Medium
    };
    findings.push(Finding {
                id: String::new(),
                rule_id: RuleIds::DEAD002.to_string(),
                category: Category::Dead,
                severity: Level::Low,
                confidence,
                status: Status::Current,
                message: format!("private function `{name}` in module `{module}` has no references in its crate"),
                location: Location { path:path.to_owned(), side: Side::Current, line: f.line, column: f.column },
                related_locations: vec![],
                evidence,
                suggestion: format!("search for `{name}` across the workspace (including generated code and macros); if nothing calls it, delete the function"),
            });
}
fn dead002_rust(side: &SideAnalysis, findings: &mut Vec<Finding>) {
    let rust_reach = side.rust_graph.reachable();
    let references = rust_references(side);
    for path in side.files.keys() {
        let Some(FileFacts::Rust(parsed)) = side.files.get(path) else {
            continue;
        };
        if !rust_reach.contains(path) {
            continue;
        }
        if side.rust_graph.has_unresolved_from(path) {
            continue;
        }
        let scope_files = side.rust_graph.crate_scope_files(path);
        // Any unresolved include/mod in the crate scope keeps the crate's
        // function liveness uncertain: skip all claims for it.
        if scope_files
            .iter()
            .any(|f| side.rust_graph.has_unresolved_from(f))
        {
            continue;
        }
        for f in &parsed.fn_defs {
            if protected(f)
                || scope_files
                    .iter()
                    .any(|file| referenced(side, &references, file, path, f))
            {
                continue;
            }
            // 2b. Exported from the crate's public Rust API as a function
            //     value (`pub use m::f;` / `pub use crate::m::f;` / glob
            //     re-exports of a pub module): an external consumer may take a
            //     function pointer to it.
            if is_reexported_publicly(side, path, f, &scope_files) {
                continue;
            }

            report_private(path, side, f, &scope_files, findings);
        }
    }
}

fn is_trait_method_name(name: &str) -> bool {
    matches!(
        name,
        "fmt"
            | "clone"
            | "eq"
            | "ne"
            | "cmp"
            | "partial_cmp"
            | "hash"
            | "from"
            | "into"
            | "try_from"
            | "try_into"
            | "default"
            | "drop"
            | "deref"
            | "deref_mut"
            | "display"
            | "as_ref"
            | "as_mut"
            | "next"
            | "poll"
            | "read"
            | "write"
            | "flush"
            | "serialize"
            | "deserialize"
    )
}

/// Is the private function re-exported from a `pub use` in its crate scope?
fn is_reexported_publicly(
    side: &SideAnalysis,
    path: &str,
    f: &crate::rust::adapter::FnDef,
    scope_files: &BTreeSet<String>,
) -> bool {
    // Build a conservative matcher: a `pub use` path that ends with the
    // function name and whose leading module segment refers to the function's
    // module or file stem.
    let file_stem = path
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .trim_end_matches(".rs")
        .to_string();
    let mut module_segments: Vec<String> = Vec::new();
    if !f.module.is_empty() {
        module_segments.push(f.module.rsplit('.').next().unwrap_or(&f.module).to_string());
        module_segments.push(f.module.clone());
    }
    if !matches!(file_stem.as_str(), "main" | "lib" | "mod") {
        module_segments.push(file_stem.clone());
    }
    scope_files.iter().any(|sf| {
        let Some(FileFacts::Rust(p)) = side.files.get(sf) else {
            return false;
        };
        let Some(src) = side.rust_src.get(sf) else {
            return false;
        };
        p.reexports
            .iter()
            .any(|re| matches_reexport(re, f, &file_stem, &module_segments))
            && reexport_is_pub(src, &f.name)
    })
}

fn matches_reexport(
    re: &crate::rust::adapter::Reexport,
    f: &FnDef,
    file_stem: &str,
    segments: &[String],
) -> bool {
    if re.kind != crate::rust::adapter::ReexportKind::Single || !re.names.contains(&f.name) {
        return false;
    }
    let Some(last) = re.path.last() else {
        return false;
    };
    segments.contains(last)
        || f.module.is_empty() && (last == file_stem || matches!(last.as_str(), "self" | "crate"))
}
fn reexport_is_pub(src: &str, name: &str) -> bool {
    src.lines().map(str::trim).any(|line| {
        let public = line.starts_with("pub use ")
            || line.starts_with("pub(crate) use ")
            || line.starts_with("pub(in ") && line.contains(" use ");
        public && (line.contains(name) || line.contains('*'))
    })
}

fn sorted_vec(v: &[String]) -> String {
    let mut v = v.to_vec();
    v.sort();
    v.dedup();
    v.join(", ")
}

fn special_item(f: &FnDef) -> bool {
    f.is_pub
        || f.test_attr
        || f.export_or_no_mangle
        || f.cfg_gate
        || f.under_cfg_test
        || f.has_self_param
        || f.in_impl
}
fn protected(f: &FnDef) -> bool {
    if f.macro_generated.is_some() || special_item(f) {
        return true;
    }
    if f.name == "main" {
        return true;
    }
    let name = &f.name;
    // Heuristic: conventional trait-method names are very likely called
    // through a trait object even when no reference is visible in the
    // analyzed set.
    is_trait_method_name(name) || name.starts_with("__")
}

type RustReferences = BTreeMap<String, BTreeMap<String, Vec<u32>>>;

fn rust_references(side: &SideAnalysis) -> RustReferences {
    let mut index = RustReferences::new();
    for (file, src) in &side.rust_src {
        let names = index.entry(file.clone()).or_default();
        for occ in crate::rust::lexer::lex_idents(src) {
            if !occ.after_path && !occ.macro_bang {
                names.entry(occ.name).or_default().push(occ.offset);
            }
        }
    }
    index
}

fn referenced(
    side: &SideAnalysis,
    index: &RustReferences,
    file: &str,
    path: &str,
    f: &FnDef,
) -> bool {
    if let Some(FileFacts::Rust(m)) = side.files.get(file) {
        if m.protected_names.contains(&f.name) {
            return true;
        }
    }
    index
        .get(file)
        .and_then(|n| n.get(&f.name))
        .is_some_and(|offsets| {
            file != path
                || offsets
                    .iter()
                    .any(|i| !(f.name_offset..f.body_end).contains(i))
        })
}

fn dead002_js(side: &SideAnalysis, findings: &mut Vec<Finding>) {
    // Liveness of JS/TS functions: only files that are reachable from an entry
    // point are considered (avoid symbol noise inside unreachable modules).
    let js_paths: BTreeSet<String> = side
        .files
        .keys()
        .filter(|p| matches!(side.files.get(*p), Some(FileFacts::Js(_))))
        .cloned()
        .collect();
    if js_paths.is_empty() {
        return;
    }
    let reachable = live_modules(side);
    // Tainted packages: unresolved or computed imports may reference any
    // function in files they could reach; to stay conservative, skip claims
    // for every file in a package with unresolved edges.
    let mut package_taint: BTreeMap<String, String> = BTreeMap::new();
    for path in &js_paths {
        let Some(FileFacts::Js(p)) = side.files.get(path) else {
            continue;
        };
        let dir = side
            .js_package_for(path)
            .map(|i| side.js_packages[i].dir.clone())
            .unwrap_or_default();
        if let Some(reason) = pkg_taint_reason(p) {
            package_taint.entry(dir).or_insert(reason);
        }
    }
    for path in &js_paths {
        if !reachable.contains(path) {
            continue;
        }
        let Some(FileFacts::Js(parsed)) = side.files.get(path) else {
            continue;
        };
        let pkg_dir = side
            .js_package_for(path)
            .map(|i| side.js_packages[i].dir.clone())
            .unwrap_or_default();
        if package_taint.contains_key(&pkg_dir) {
            continue;
        }
        if parsed.extras.is_declaration_file {
            continue;
        }
        // Exported functions are public API in their own right.
        js_function_candidates(path, parsed, findings);
    }
}
fn js_function_candidates(path: &str, parsed: &ParsedJs, findings: &mut Vec<Finding>) {
    let exports: BTreeSet<String> = parsed.extras.exported_locals.iter().cloned().collect();
    for b in &parsed.extras.bindings {
        if !b.top_level {
            continue;
        }
        let is_function = matches!(
            b.decl,
            crate::js::adapter::BindingDecl::Function | crate::js::adapter::BindingDecl::ConstFn
        );
        if !is_function {
            continue;
        }
        if exports.contains(&b.name) {
            continue;
        }
        // An `import` binding that is only aliased is not a function
        // declaration; Import decls are not Function/ConstFn.
        if b.refs > b.self_refs {
            continue;
        }
        let fn_fact = parsed.facts.functions.iter().find(|f| f.name == b.name);
        let (line, column) = match fn_fact {
            Some(f) => (f.line, f.column),
            None if b.line > 0 => (b.line, b.column),
            None => (1, 1),
        };
        let mut evidence = vec![
                EvidenceItem::new("visibility", format!("top-level function `{}` is not exported (no export declaration, no export list entry)", b.name)),
                EvidenceItem::new("references", format!("{} resolved reference(s) in its module, {} of them inside its own body", b.refs, b.self_refs)),
                EvidenceItem::new("scope", "whole module (reachable from the package entry set)".to_string()),
                EvidenceItem::new("symbol", crate::rules::symbol_id(path, &b.name, fn_fact.map(|f| f.scope.as_str()).unwrap_or(path))),
            ];
        if b.self_refs > 0 {
            evidence.push(EvidenceItem::new("self-reference", "only self-references (recursion) were found; a self-call does not prove external use".to_string()));
        }
        // A non-exported top-level function cannot be imported elsewhere,
        // but it could be captured by a global or evaluated by configuration.
        findings.push(Finding {
                id: String::new(),
                rule_id: RuleIds::DEAD002.to_string(),
                category: Category::Dead,
                severity: Level::Low,
                confidence: Level::Medium,
                status: Status::Current,
                message: format!("function `{}` in `{path}` is not exported and has no references in its module", b.name),
                location: Location { path:path.to_owned(), side: Side::Current, line, column },
                related_locations: vec![],
                evidence,
                suggestion: format!("check global references and string-based lookups for `{}`; if nothing uses it, delete it", b.name),
            });
    }
}

fn pkg_taint_reason(p: &ParsedJs) -> Option<String> {
    if p.extras
        .dynamic_imports
        .iter()
        .any(|d| d.specifier.is_none())
    {
        return Some("a computed dynamic import() cannot be resolved statically".to_string());
    }
    if p.facts
        .imports
        .iter()
        .any(|e| matches!(e.target, ImportTarget::Unknown(_)))
    {
        return Some("an import could not be resolved to an analyzed file".to_string());
    }
    if p.extras
        .specifiers
        .iter()
        .any(|s| s.specifier.contains('*') && s.reexports.iter().any(|(l, _)| l == "*"))
    {
        return Some("a glob re-export may forward unknown exports".to_string());
    }
    None
}

/// Resolve helper for callers that need a local JS file target.
pub fn resolve_local_js(side: &SideAnalysis, target: &str) -> bool {
    side.files.contains_key(target) && matches!(side.files.get(target), Some(FileFacts::Js(_)))
}
