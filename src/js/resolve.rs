//! JavaScript/TypeScript module resolution: relative imports, extension
//! lookup, directory index files, tsconfig `paths` aliases, entry points and
//! package ownership.

use crate::js::adapter::{JsExtras, ParsedJs, RawSpecifier};
use crate::js::package::{
    is_next_convention_file, not_provable_unused, package_name, EntrySpec, JsPackage,
};
use crate::model::{Binding, Diagnostic, ImportEdge, ImportTarget, Language};
use std::collections::{BTreeMap, BTreeSet};

/// Extensions tried for an extensionless relative import, in order.
pub const RESOLVE_EXTENSIONS: &[&str] = &[
    "ts", "tsx", "mts", "cts", "d.ts", "js", "jsx", "mjs", "cjs", "vue", "svelte",
];

/// Which files exist in the analyzed set (owned, deterministic).
#[derive(Debug, Clone, Default)]
pub struct FileIndex {
    pub files: BTreeSet<String>,
}

impl FileIndex {
    pub fn has(&self, path: &str) -> bool {
        self.files.contains(path)
    }
}

pub use crate::paths::normalize_path;

/// Join a directory (relative) with a relative path and normalize.
pub fn join_rel(dir: &str, rel: &str) -> Option<String> {
    let combined = if dir.is_empty() {
        rel.to_string()
    } else {
        format!("{dir}/{rel}")
    };
    normalize_path(&combined)
}

/// Parent directory of a relative path ("" for top-level files).
pub fn parent_dir(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((p, _)) => p.to_string(),
        None => String::new(),
    }
}

/// Resolve a path (no extension lookup) to an analyzed file.
fn exact(index: &FileIndex, candidate: &str) -> Option<String> {
    if let Some(n) = normalize_path(candidate) {
        if index.has(&n) {
            return Some(n);
        }
    }
    None
}

/// Resolve a file with extension lookup and directory index files.
pub fn resolve_file(index: &FileIndex, candidate: &str, _esm: bool) -> Option<String> {
    if let Some(f) = exact(index, candidate) {
        return Some(f);
    }
    // Node-compatible TS commonly writes a .js import for a .ts source.
    let alternatives: &[&str] = match candidate.rsplit_once('.').map(|(_, ext)| ext) {
        Some("js") => &["ts", "tsx", "d.ts"],
        Some("jsx") => &["tsx", "d.ts"],
        Some("mjs") => &["mts", "d.mts"],
        Some("cjs") => &["cts", "d.cts"],
        _ => &[],
    };
    if let Some((stem, _)) = candidate.rsplit_once('.') {
        if let Some(hit) = alternatives
            .iter()
            .find_map(|ext| exact(index, &format!("{stem}.{ext}")))
        {
            return Some(hit);
        }
    }
    [candidate.to_owned(), format!("{candidate}/index")]
        .into_iter()
        .find_map(|stem| {
            RESOLVE_EXTENSIONS
                .iter()
                .find_map(|ext| exact(index, &format!("{stem}.{ext}")))
        })
}

/// Match a single tsconfig `paths` pattern against a specifier.
/// Returns the replacement string when matched.
pub fn match_paths_pattern(pattern: &str, specifier: &str) -> Option<String> {
    if let Some(star) = pattern.find('*') {
        let prefix = &pattern[..star];
        let suffix = &pattern[star + 1..];
        if specifier.len() >= prefix.len() + suffix.len()
            && specifier.starts_with(prefix)
            && specifier.ends_with(suffix)
        {
            let middle = &specifier[prefix.len()..specifier.len() - suffix.len()];
            return Some(middle.to_string());
        }
        None
    } else if pattern == specifier {
        Some(String::new())
    } else {
        None
    }
}

/// Resolve aliases via tsconfig paths. Returns:
/// * Ok(Some(file)) resolved
/// * Ok(None) not handled by any alias (try normal resolution)
/// * Err(reason) matched an alias/uncertain configuration that did not resolve locally
pub fn resolve_alias(
    index: &FileIndex,
    dir: &str,
    paths: &PathsConfig,
    specifier: &str,
) -> Result<Option<String>, String> {
    let mut matched_pattern = false;
    let local = paths.for_dir(dir).unwrap_or_default();
    for (pattern, targets, base) in local.iter().chain(paths.entries.iter()) {
        let Some(matched) = match_paths_pattern(pattern, specifier) else {
            continue;
        };
        matched_pattern = true;
        if matched.contains('*') {
            return Err(format!("alias `{pattern}` resolved by a glob pattern"));
        }
        for target in targets {
            let replaced = target.replacen('*', &matched, 1);
            if let Some(f) = join_rel(base, &replaced)
                .and_then(|candidate| resolve_file(index, &candidate, true))
            {
                return Ok(Some(f));
            }
        }
    }
    if matched_pattern {
        let reason = if paths.has_globs() {
            "tsconfig paths glob did not match a local file".to_string()
        } else {
            "tsconfig path alias did not resolve to a local file".to_string()
        };
        return Err(reason);
    }
    Ok(paths
        .base_dir
        .as_deref()
        .filter(|_| !specifier.starts_with('.'))
        .and_then(|base| join_rel(base, specifier))
        .and_then(|candidate| resolve_file(index, &candidate, true)))
}

/// Project-wide tsconfig paths configuration with per-directory overrides.
#[derive(Debug, Clone, Default)]
pub struct PathsConfig {
    /// Root base directory for global entries (from root tsconfig baseUrl).
    pub base_dir: Option<String>,
    /// Global patterns (merged from all tsconfigs with no baseUrl-sensitive use).
    pub entries: Vec<(String, Vec<String>, String)>,
    /// tsconfig files that could not be parsed or that rely on `extends`.
    pub uncertain: Vec<String>,
    /// Directories with their own tsconfig paths.
    pub per_dir: BTreeMap<String, Vec<(String, Vec<String>, String)>>,
}

impl PathsConfig {
    pub fn global_patterns(&self) -> Option<Vec<(String, Vec<String>)>> {
        if self.entries.is_empty() {
            None
        } else {
            Some(
                self.entries
                    .iter()
                    .map(|(p, t, _)| (p.clone(), t.clone()))
                    .collect(),
            )
        }
    }
    pub fn for_dir(&self, dir: &str) -> Option<Vec<(String, Vec<String>, String)>> {
        // Nearest directory with its own tsconfig.
        let mut d = dir.to_string();
        loop {
            if let Some(v) = self.per_dir.get(&d) {
                return Some(v.clone());
            }
            if d.is_empty() {
                return None;
            }
            d = parent_dir(&d);
        }
    }
    pub fn has_globs(&self) -> bool {
        self.entries.iter().any(|(p, _, _)| p.contains('*'))
            || self
                .per_dir
                .values()
                .any(|v| v.iter().any(|(p, _, _)| p.contains('*')))
    }
}

/// Read every `tsconfig*.json` text from the file set.
pub fn build_paths_config(tsconfigs: &BTreeMap<String, String>) -> (PathsConfig, Vec<Diagnostic>) {
    let mut cfg = PathsConfig::default();
    let mut diags = Vec::new();
    for (path, text) in tsconfigs {
        let dir = parent_dir(path);
        match crate::js::package::parse_tsconfig_paths(text) {
            Ok(ts) => {
                let base = if dir.is_empty() {
                    String::new()
                } else {
                    dir.clone()
                };
                let base = match &ts.base_url {
                    Some(b) => join_rel(&base, b).unwrap_or(base),
                    None => base,
                };
                let entries: Vec<(String, Vec<String>, String)> = ts
                    .paths
                    .iter()
                    .map(|(p, t)| (p.clone(), t.clone(), base.clone()))
                    .collect();
                if ts.extends.is_some() {
                    cfg.uncertain.push(path.clone());
                    diags.push(Diagnostic::warning("tsconfig-extends", format!("tsconfig uses `extends` ({}); inherited path aliases are not followed, so unresolved non-relative imports are treated as uncertain for dead-code claims", ts.extends.clone().unwrap_or_default())).with_path(path.clone()));
                }
                if !entries.is_empty() || ts.base_url.is_some() {
                    if dir.is_empty() {
                        cfg.entries.extend(entries);
                        cfg.base_dir = Some(base.clone());
                    } else {
                        cfg.per_dir.insert(dir, entries);
                    }
                }
            }
            Err(e) => {
                cfg.uncertain.push(path.clone());
                diags.push(Diagnostic::warning("tsconfig-invalid", format!("tsconfig could not be parsed ({e}); non-relative imports are treated as uncertain")).with_path(path.clone()));
            }
        }
    }
    (cfg, diags)
}

/// Glob matcher for workspace members: returns the matched directory for a path.
pub fn glob_match_dir(base: &str, pattern: &str, rel_path: &str) -> Option<String> {
    let pattern = pattern.trim_end_matches('/');
    let dir = parent_dir(rel_path);
    if pattern.contains('*') {
        let dirs: Vec<&str> = if dir.is_empty() {
            vec![]
        } else {
            dir.split('/').collect()
        };
        let pat_parts: Vec<&str> = pattern.split('/').collect();
        let start = if base.is_empty() {
            0
        } else {
            base.split('/').count()
        };
        fn m(pat: &[&str], dirs: &[&str], pi: usize, di: usize) -> bool {
            if pi == pat.len() {
                return di == dirs.len();
            }
            if pat[pi] == "**" || pat[pi] == "*" {
                return m(pat, dirs, pi + 1, di) || (di < dirs.len() && m(pat, dirs, pi, di + 1));
            }
            di < dirs.len() && pat[pi] == dirs[di] && m(pat, dirs, pi + 1, di + 1)
        }
        if m(&pat_parts, &dirs[start..], 0, 0) {
            Some(dir)
        } else {
            None
        }
    } else {
        let full = if base.is_empty() {
            pattern.to_string()
        } else {
            format!("{base}/{pattern}")
        };
        if dir == full {
            Some(dir)
        } else {
            None
        }
    }
}

/// Resolve entry points for every package and attach files to them.
#[derive(Debug, Default)]
pub struct EntryInfo {
    /// Resolved entry files (relative paths).
    pub entries: BTreeSet<String>,
    /// Packages for which no entry could be established.
    pub no_entry: BTreeSet<String>,
    /// Packages with at least one entry.
    pub packages_with_entry: BTreeSet<String>,
}

/// Build the resolution-ready facts and the resolution report.
pub struct JsResolver {
    pub index: FileIndex,
    pub packages: Vec<JsPackage>,
    pub paths: PathsConfig,
    pub entries: EntryInfo,
    pub config_entries: Vec<String>,
}

impl JsResolver {
    /// Package (index) that owns a file.
    pub fn package_of(&self, rel: &str) -> Option<usize> {
        let mut best: Option<(usize, usize)> = None;
        for (i, p) in self.packages.iter().enumerate() {
            let owner = p.dir.is_empty()
                || rel.starts_with(&format!("{}/", p.dir))
                || (rel.starts_with(&p.dir) && rel[p.dir.len()..].starts_with('/'));
            if owner {
                let depth = if p.dir.is_empty() {
                    0
                } else {
                    p.dir.matches('/').count() + 1
                };
                if best.map(|(_, d)| depth > d).unwrap_or(true) {
                    best = Some((i, depth));
                }
            }
        }
        best.map(|(i, _)| i)
    }

    /// Resolve a single specifier from a file.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_specifier(
        &self,
        from: &str,
        spec: &str,
        type_only: bool,
        line: u32,
        column: u32,
        side_effect: bool,
        out_diag: &mut Vec<Diagnostic>,
    ) -> ImportEdge {
        let _ = out_diag;
        ImportEdge {
            specifier: spec.into(),
            type_only,
            line,
            column,
            side_effect,
            target: self.target(from, spec),
        }
    }

    fn target(&self, from: &str, spec: &str) -> ImportTarget {
        let dir = parent_dir(from);
        if spec.starts_with('.') {
            return join_rel(&dir, spec)
                .and_then(|p| resolve_file(&self.index, &p, false))
                .map(ImportTarget::Local)
                .unwrap_or_else(|| {
                    ImportTarget::Unknown(format!(
                        "relative import `{spec}` did not resolve to an analyzed file"
                    ))
                });
        }
        match resolve_alias(&self.index, &dir, &self.paths, spec) {
            Ok(Some(f)) => return ImportTarget::Local(f),
            Err(reason) => return ImportTarget::Unknown(reason),
            Ok(None) => {}
        }
        let Some(pkg) = package_name(spec) else {
            return ImportTarget::Unknown(format!("unrecognized specifier `{spec}`"));
        };
        if is_node_builtin(&pkg) {
            return ImportTarget::Package(pkg);
        }
        if let Some(owner) = self
            .packages
            .iter()
            .find(|p| p.name.as_deref() == Some(&pkg))
        {
            let sub = spec
                .strip_prefix(&pkg)
                .unwrap_or("")
                .trim_start_matches('/');
            return self
                .workspace_target(owner, sub)
                .map(ImportTarget::Local)
                .unwrap_or_else(|| {
                    ImportTarget::Unknown(format!(
                        "workspace import `{spec}` could not be resolved"
                    ))
                });
        }
        self.source_target(from, spec)
            .map(ImportTarget::Local)
            .unwrap_or(ImportTarget::Package(pkg))
    }

    fn workspace_target(&self, owner: &JsPackage, sub: &str) -> Option<String> {
        let lookup = |p: &str| resolve_file(&self.index, &join_rel(&owner.dir, p)?, true);
        if !sub.is_empty() {
            return lookup(sub).or_else(|| lookup(&format!("src/{sub}")));
        }
        owner
            .entries
            .iter()
            .find_map(|entry| match entry {
                EntrySpec::File(path) => lookup(path),
                EntrySpec::Glob(_) => None,
            })
            .or_else(|| lookup("index"))
            .or_else(|| lookup("src/index"))
    }

    fn source_target(&self, from: &str, spec: &str) -> Option<String> {
        let dir = &self.packages[self.package_of(from)?].dir;
        ["src", "app", "lib", ""].into_iter().find_map(|root| {
            let base = join_rel(dir, root)?;
            resolve_file(&self.index, &join_rel(&base, spec)?, true)
        })
    }
}

pub fn is_node_builtin(name: &str) -> bool {
    matches!(
        name,
        "assert"
            | "async_hooks"
            | "buffer"
            | "child_process"
            | "cluster"
            | "console"
            | "constants"
            | "crypto"
            | "dgram"
            | "diagnostics_channel"
            | "dns"
            | "domain"
            | "events"
            | "fs"
            | "http"
            | "http2"
            | "https"
            | "inspector"
            | "module"
            | "net"
            | "os"
            | "path"
            | "perf_hooks"
            | "process"
            | "punycode"
            | "querystring"
            | "readline"
            | "repl"
            | "stream"
            | "string_decoder"
            | "sys"
            | "timers"
            | "tls"
            | "trace_events"
            | "tty"
            | "url"
            | "util"
            | "v8"
            | "vm"
            | "wasi"
            | "worker_threads"
            | "zlib"
            | "test"
            | "sqlite"
    )
}

/// Append resolution results into the parsed module facts. Owned data only.
pub fn apply_resolution(parsed: &mut ParsedJs, resolver: &JsResolver, diags: &mut Vec<Diagnostic>) {
    let mut edges: Vec<ImportEdge> = Vec::new();
    let extras: &JsExtras = &parsed.extras;
    for (i, raw) in extras.specifiers.iter().enumerate() {
        let edge = resolver.resolve_specifier(
            &parsed.facts.path,
            &raw.specifier,
            raw.type_only,
            raw.line,
            raw.column,
            raw.side_effect,
            diags,
        );
        let idx = extras.specifiers[i].clone();
        let _ = idx;
        edges.push(edge);
        let _ = i;
    }
    // Elements of `extras` that could not be resolved are reported per file
    // once (deduplicated by reason).
    let mut unknown_reasons: BTreeMap<String, u32> = BTreeMap::new();
    for e in &edges {
        if let ImportTarget::Unknown(reason) = &e.target {
            *unknown_reasons.entry(reason.clone()).or_insert(0) += 1;
        }
    }
    for (reason, count) in unknown_reasons {
        diags.push(
            Diagnostic::warning(
                "unresolved-import",
                format!("{count} import(s) could not be resolved: {reason}"),
            )
            .with_path(parsed.facts.path.clone()),
        );
    }
    // Dynamic imports.
    for d in &extras.dynamic_imports {
        match &d.specifier {
            Some(spec) => {
                let edge = resolver.resolve_specifier(
                    &parsed.facts.path,
                    spec,
                    d.type_only,
                    d.line,
                    d.column,
                    false,
                    diags,
                );
                if matches!(edge.target, ImportTarget::Unknown(_)) {
                    diags.push(
                        Diagnostic::warning(
                            "unresolved-import",
                            format!(
                                "dynamic {} could not be resolved: {spec}",
                                if d.is_require { "require" } else { "import()" }
                            ),
                        )
                        .with_path(parsed.facts.path.clone()),
                    );
                }
                edges.push(edge);
            }
            None => {
                // Computed dynamic import: cannot be resolved statically.
                edges.push(ImportEdge {
                    specifier: "<computed>".to_string(),
                    target: ImportTarget::Unknown("computed dynamic import".to_string()),
                    type_only: d.type_only,
                    side_effect: false,
                    line: d.line,
                    column: d.column,
                });
            }
        }
    }
    parsed.facts.imports = edges;
    parsed.facts.unknown_refs = std::mem::take(&mut parsed.facts.unknown_refs);
}

/// Re-export bindings and exports for liveness: the union of names visible to
/// importers. Returns the binding map for each edge index.
pub fn edge_bindings(raw: &[RawSpecifier]) -> Vec<Vec<Binding>> {
    raw.iter().map(|r| r.bindings.clone()).collect()
}

fn collect_package_entries(
    pkg: &JsPackage,
    resolver_index: &FileIndex,
    files: &[String],
    found: &mut BTreeSet<String>,
) {
    for e in &pkg.entries {
        match e {
            EntrySpec::File(f) => {
                let cand = join_rel(&pkg.dir, f).unwrap_or_default();
                if let Some(r) = resolve_file(resolver_index, &cand, true) {
                    found.insert(r);
                }
            }
            EntrySpec::Glob(g) => {
                for f in files {
                    let sub = if pkg.dir.is_empty() {
                        f.clone()
                    } else {
                        f.strip_prefix(&format!("{}/", pkg.dir))
                            .unwrap_or(f)
                            .to_string()
                    };
                    if crate::js::package::glob_like_match(g, &sub) {
                        found.insert(f.clone());
                    }
                }
            }
        }
    }
    collect_conventions(pkg, resolver_index, files, found);
}
fn collect_conventions(
    pkg: &JsPackage,
    resolver_index: &FileIndex,
    files: &[String],
    found: &mut BTreeSet<String>,
) {
    // Conventional app entries: src/index* then index*.
    for pattern in [
        "src/index",
        "index",
        "main",
        "src/App",
        "src/main",
        "src/app",
    ] {
        let cand = join_rel(&pkg.dir, pattern).unwrap_or_default();
        if let Some(r) = resolve_file(resolver_index, &cand, true) {
            found.insert(r);
        }
    }
    if pkg.next {
        for f in files {
            let sub = if pkg.dir.is_empty() {
                f.clone()
            } else {
                f.strip_prefix(&format!("{}/", pkg.dir))
                    .unwrap_or(f)
                    .to_string()
            };
            if is_next_convention_file(&sub) {
                found.insert(f.clone());
            }
        }
    }
}
/// Collect entry points (repo entries from config include files not in any
/// package directly).
pub fn compute_entries(
    packages: &[JsPackage],
    resolver_index: &FileIndex,
    config_entries: &[String],
    objects: &BTreeMap<String, ParsedJs>,
) -> (EntryInfo, Vec<Diagnostic>) {
    let mut info = EntryInfo::default();
    // Each file belongs to its nearest (longest directory prefix) package.
    let owner_of = |path: &str| {
        packages
            .iter()
            .enumerate()
            .filter(|(_, pkg)| {
                pkg.dir.is_empty()
                    || path
                        .strip_prefix(&pkg.dir)
                        .is_some_and(|tail| tail.starts_with('/'))
            })
            .max_by_key(|(_, pkg)| pkg.dir.len())
            .map(|(i, _)| i)
    };
    let mut owners: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for p in objects.keys() {
        if let Some(i) = owner_of(p) {
            owners.entry(i).or_default().push(p.clone());
        }
    }
    let mut diags = Vec::new();
    for (i, pkg) in packages.iter().enumerate() {
        let files = owners.get(&i).cloned().unwrap_or_default();
        if files.is_empty() {
            continue;
        }
        let mut found: BTreeSet<String> = BTreeSet::new();
        collect_package_entries(pkg, resolver_index, &files, &mut found);
        found.extend(
            config_entries
                .iter()
                .filter(|path| owner_of(path) == Some(i))
                .cloned(),
        );
        if found.is_empty() {
            info.no_entry.insert(pkg.dir.clone());
            let hint = if pkg.dir.is_empty() {
                "the scanned directory".to_string()
            } else {
                format!("`{}`", pkg.dir)
            };
            diags.push(Diagnostic::warning("no-entry", format!("no entry point could be established for package {hint}; unreachable-file claims (DEAD001) are skipped for it. Add `entries = [\"src/index.ts\"]` to vibelint.toml or an `index.*` / `main` field to package.json")));
        } else {
            info.packages_with_entry.insert(pkg.dir.clone());
            info.entries.extend(found);
        }
    }
    (info, diags)
}

/// Whether a string is "used" by a package only as declaration (types).
pub fn is_type_only_exporter(lang: Option<Language>) -> bool {
    lang.is_some_and(|l| l.is_js_ts())
}

/// Helper used by DEP002 accounting: collect direct runtime packages that are
/// imported (normally, dynamically, requiring, or as side-effect) by files of a package.
pub fn runtime_imported_packages(
    objects: &BTreeMap<String, ParsedJs>,
    pkg_dir: &str,
) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, p) in objects {
        if !(pkg_dir.is_empty() || path.starts_with(&format!("{pkg_dir}/"))) {
            continue;
        }
        for e in &p.facts.imports {
            if e.type_only {
                continue;
            }
            if let ImportTarget::Package(name) = &e.target {
                out.entry(name.clone()).or_default().push(path.clone());
            }
        }
    }
    out
}

/// Exports check for DEP002: packages never provably unused.
pub fn package_status(pkg: &JsPackage, name: &str) -> Option<&'static str> {
    not_provable_unused(name, pkg)
}
