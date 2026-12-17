//! Local Cargo manifest parsing (data only; `cargo` is never executed).

use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, serde::Deserialize, Default)]
pub struct RawManifest {
    pub package: Option<RawPackage>,
    #[serde(default)]
    pub workspace: Option<RawWorkspace>,
    #[serde(default)]
    pub lib: Option<RawLib>,
    #[serde(default)]
    pub bin: Vec<RawBin>,
    #[serde(default)]
    pub example: Vec<RawBin>,
    #[serde(default)]
    pub test: Vec<RawBin>,
    #[serde(default)]
    pub bench: Vec<RawBin>,
    #[serde(default)]
    pub dependencies: BTreeMap<String, toml::Value>,
    #[serde(default, rename = "dev-dependencies", alias = "dev_dependencies")]
    pub dev_dependencies: BTreeMap<String, toml::Value>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct RawPackage {
    pub name: Option<String>,
    #[serde(default)]
    pub autobins: Option<bool>,
    #[serde(default)]
    pub autotests: Option<bool>,
    #[serde(default)]
    pub autoexamples: Option<bool>,
    #[serde(default)]
    pub autobenches: Option<bool>,
    #[serde(default)]
    pub default_run: Option<String>,
    #[serde(default)]
    pub edition: Option<String>,
    #[serde(default)]
    pub workspace: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct RawWorkspace {
    #[serde(default)]
    pub members: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct RawLib {
    pub name: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct RawBin {
    pub name: Option<String>,
    pub path: Option<String>,
    #[serde(default)]
    pub required_features: Vec<String>,
}

/// A resolved Cargo target root inside the scanned directory.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TargetRoot {
    /// Root-relative path of the entry source file.
    pub path: String,
    /// Target kind: lib, bin, example, test, bench, build.
    pub kind: String,
    /// Crate name used to normalize `use crate_name::...` paths.
    pub crate_name: String,
}

/// A parsed package (manifest + targets).
#[derive(Debug, Clone)]
pub struct CargoPackage {
    /// Directory of Cargo.toml relative to scan root ("" for the root).
    pub dir: String,
    pub name: String,
    pub targets: Vec<TargetRoot>,
    /// Runtime dependency package names â†’ normalized crate identifiers.
    pub dependency_names: BTreeMap<String, String>,
    pub dev_dependency_names: BTreeMap<String, String>,
    /// True when the manifest lists at least one `[[bin]]` or has a src/main.rs.
    pub is_binary: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CargoWorkspace {
    pub packages: Vec<CargoPackage>,
    /// Paths of manifests that failed to parse.
    pub diagnostics: Vec<(String, String)>,
}

impl CargoWorkspace {
    pub fn is_inside_package(&self, path: &str) -> bool {
        self.packages.iter().any(|p| {
            if p.dir.is_empty() {
                true
            } else {
                path.starts_with(&format!("{}/", p.dir))
            }
        })
    }
}

fn join_rel(dir: &str, rel: &str) -> String {
    let rel = rel.replace('\\', "/");
    let rel = rel.trim_start_matches("./");
    if dir.is_empty() {
        rel.to_string()
    } else {
        format!("{}/{}", dir.trim_end_matches('/'), rel)
    }
}

fn normalize_ident(name: &str) -> String {
    name.replace('-', "_")
}

fn parse_dep(dep_name: &str, value: &toml::Value) -> String {
    if let Some(t) = value.as_table() {
        if let Some(pkg) = t.get("package").and_then(|v| v.as_str()) {
            return normalize_ident(pkg);
        }
    }
    normalize_ident(dep_name)
}

/// Parse every Cargo.toml that exists in the analyzed file set (relative
/// paths, slash separated) and derive target roots.
pub fn discover_manifests(
    rel_paths: &[String],
    texts: &std::collections::BTreeMap<String, String>,
) -> CargoWorkspace {
    let mut ws = CargoWorkspace::default();
    let mut manifests: Vec<String> = rel_paths
        .iter()
        .filter(|p| p.as_str() == "Cargo.toml" || p.ends_with("/Cargo.toml"))
        .cloned()
        .collect();
    manifests.sort();
    manifests.dedup();
    // Workspace membership knowledge (to decide whether a member dir is a package).
    let mut member_dirs: Vec<String> = Vec::new();
    let mut parsed: Vec<(String, RawManifest)> = Vec::new();
    for m in &manifests {
        let text = texts.get(m).map(|s| s.as_str()).unwrap_or("");
        match parse_manifest_text(m, text) {
            Ok(raw) => {
                if let Some(w) = &raw.workspace {
                    let base = dir_of_manifest(m).unwrap_or_default();
                    member_dirs.extend(w.members.iter().flat_map(|pat| {
                        rel_paths
                            .iter()
                            .filter_map(|p| crate::js::resolve::glob_match_dir(&base, pat, p))
                            .collect::<Vec<_>>()
                    }));
                }
                parsed.push((m.clone(), raw));
            }
            Err(e) => ws.diagnostics.push((m.clone(), e)),
        }
    }
    check_members(&mut ws, &member_dirs, &manifests, rel_paths);
    for (m, raw) in parsed {
        if raw.package.is_none() {
            // Virtual manifest; only contributes workspace members.
            continue;
        }
        let dir = dir_of_manifest(&m).unwrap_or_default();
        let pkg = build_package(&dir, &raw, rel_paths);
        ws.packages.push(pkg);
    }
    ws.packages.sort_by(|a, b| a.dir.cmp(&b.dir));
    ws
}

fn check_members(
    ws: &mut CargoWorkspace,
    member_dirs: &[String],
    manifests: &[String],
    rel_paths: &[String],
) {
    // Workspace member directories that have no Cargo.toml inside the scanned set.
    for dir in member_dirs {
        let present = manifests
            .iter()
            .any(|m| dir_of_manifest(m).as_deref() == Some(dir.as_str()));
        if !present
            && !dir.is_empty()
            && rel_paths.iter().any(|p| p.starts_with(&format!("{dir}/")))
        {
            ws.diagnostics.push((
                format!("{dir}/Cargo.toml"),
                "workspace member manifest is missing or outside the scanned directory".to_string(),
            ));
        }
    }
}
fn dir_of_manifest(m: &str) -> Option<String> {
    if m == "Cargo.toml" {
        Some(String::new())
    } else {
        m.strip_suffix("/Cargo.toml").map(|s| s.to_string())
    }
}

fn parse_manifest_text(_path: &str, text: &str) -> Result<RawManifest, String> {
    toml::from_str::<RawManifest>(text).map_err(|e| format!("manifest could not be parsed: {e}"))
}

fn has_rel(rel_paths: &[String], path: &str) -> bool {
    rel_paths.binary_search_by(|p| p.as_str().cmp(path)).is_ok()
        || rel_paths.iter().any(|p| p == path)
}

fn target_paths(
    dir: &str,
    sub: &str,
    declared: &[RawBin],
    files: &[String],
    auto: bool,
) -> std::collections::BTreeSet<String> {
    let prefix = format!("{}/", join_rel(dir, sub));
    let mut paths = std::collections::BTreeSet::new();
    for item in declared {
        let path = match (&item.path, &item.name) {
            (Some(path), _) => join_rel(dir, path),
            (_, Some(name)) => format!("{prefix}{name}.rs"),
            _ => continue,
        };
        if has_rel(files, &path) {
            paths.insert(path);
        }
    }
    if auto {
        paths.extend(
            files
                .iter()
                .filter(|file| file.strip_prefix(&prefix).is_some_and(is_target))
                .cloned(),
        );
    }
    paths
}

fn is_target(rest: &str) -> bool {
    rest.strip_suffix("/main.rs")
        .or_else(|| rest.strip_suffix(".rs"))
        .is_some_and(|stem| !stem.is_empty() && !stem.contains('/'))
}

fn library_target(
    dir: &str,
    raw: &RawManifest,
    rel_paths: &[String],
    lib_name: &str,
    targets: &mut Vec<TargetRoot>,
) {
    // Library target.
    let lib_path = if let Some(lib) = &raw.lib {
        lib.path
            .as_ref()
            .map(|p| join_rel(dir, p))
            .or_else(|| Some(join_rel(dir, "src/lib.rs")))
    } else if has_rel(rel_paths, &join_rel(dir, "src/lib.rs")) {
        Some(join_rel(dir, "src/lib.rs"))
    } else {
        None
    };
    if let Some(lp) = lib_path {
        if has_rel(rel_paths, &lp) {
            let crate_name = raw
                .lib
                .as_ref()
                .and_then(|l| l.name.clone())
                .map(|n| normalize_ident(&n))
                .unwrap_or_else(|| lib_name.to_owned());
            targets.push(TargetRoot {
                path: lp,
                kind: "lib".into(),
                crate_name,
            });
        }
    }
}
fn build_package(dir: &str, raw: &RawManifest, rel_paths: &[String]) -> CargoPackage {
    let pkg = raw.package.clone().unwrap_or_default();
    let name = pkg
        .name
        .clone()
        .unwrap_or_else(|| dir.rsplit('/').next().unwrap_or("package").to_string());
    let lib_name = normalize_ident(name.as_str());
    let mut targets: Vec<TargetRoot> = Vec::new();

    library_target(dir, raw, rel_paths, &lib_name, &mut targets);
    for (declared, kind, auto, sub) in [
        (&raw.bin, "bin", pkg.autobins, "src/bin"),
        (&raw.example, "example", pkg.autoexamples, "examples"),
        (&raw.test, "test", pkg.autotests, "tests"),
        (&raw.bench, "bench", pkg.autobenches, "benches"),
    ] {
        let mut paths = target_paths(dir, sub, declared, rel_paths, auto.unwrap_or(true));
        if kind == "bin" && pkg.autobins.unwrap_or(true) {
            let main = join_rel(dir, "src/main.rs");
            if has_rel(rel_paths, &main) {
                paths.insert(main);
            }
        }
        targets.extend(paths.into_iter().map(|path| TargetRoot {
            path,
            kind: kind.into(),
            crate_name: lib_name.clone(),
        }));
    }

    // Build script.
    let build = join_rel(dir, "build.rs");
    if has_rel(rel_paths, &build) {
        targets.push(TargetRoot {
            path: build,
            kind: "build".into(),
            crate_name: lib_name.clone(),
        });
    }

    let mut dependency_names = BTreeMap::new();
    for (k, v) in &raw.dependencies {
        dependency_names.insert(k.clone(), parse_dep(k, v));
    }
    let mut dev_dependency_names = BTreeMap::new();
    for (k, v) in &raw.dev_dependencies {
        dev_dependency_names.insert(k.clone(), parse_dep(k, v));
    }
    let is_binary = targets.iter().any(|t| t.kind == "bin");
    CargoPackage {
        dir: dir.to_string(),
        name,
        targets,
        dependency_names,
        dev_dependency_names,
        is_binary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_basic_manifest() {
        let raw: RawManifest = toml::from_str(
            r#"
[package]
name = "my-app"
version = "0.1.0"
[dependencies]
serde = "1"
my-crate = { package = "other-name", version = "1" }
"#,
        )
        .unwrap();
        assert_eq!(raw.package.unwrap().name.as_deref(), Some("my-app"));
        assert_eq!(
            parse_dep("my-crate", raw.dependencies.get("my-crate").unwrap()),
            "other_name"
        );
    }
}
