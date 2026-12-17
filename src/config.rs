//! Project configuration (`vibelint.toml`) and runtime settings.

use crate::model::Level;
use globset::{Glob, GlobSet, GlobSetBuilder};
use serde::Deserialize;
use std::path::{Component, Path, PathBuf};

pub const CONFIG_FILE_NAME: &str = "vibelint.toml";
pub const DEFAULT_MIN_CLONE_TOKENS: u32 = 20;
pub const DEFAULT_MAX_COMPLEXITY: u32 = 10;
pub const DEFAULT_MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;

/// The on-disk configuration contract for v0.1.0. Unknown keys are rejected.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    exclude: Option<Vec<String>>,
    entries: Option<Vec<String>>,
    min_clone_tokens: Option<i64>,
    max_complexity: Option<i64>,
    max_file_bytes: Option<i64>,
}

/// Validated project settings.
#[derive(Debug, Clone)]
pub struct Settings {
    pub exclude: Vec<String>,
    pub entries: Vec<String>,
    pub min_clone_tokens: u32,
    pub max_complexity: u32,
    pub max_file_bytes: u64,
    exclude_set: GlobSet,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            exclude: Vec::new(),
            entries: Vec::new(),
            min_clone_tokens: DEFAULT_MIN_CLONE_TOKENS,
            max_complexity: DEFAULT_MAX_COMPLEXITY,
            max_file_bytes: DEFAULT_MAX_FILE_BYTES,
            exclude_set: GlobSet::empty(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError(pub String);

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

/// Entries must name an existing regular file inside the scan root. A missing
/// entry is an invalid configuration (exit 2), not an analysis limitation.
fn check_entries_exist(
    scan_root: &Path,
    settings: &Settings,
    origin: &str,
) -> Result<(), ConfigError> {
    for e in &settings.entries {
        let candidate = scan_root.join(e.replace('\\', "/"));
        let meta = std::fs::symlink_metadata(&candidate).map_err(|_| {
            ConfigError(format!(
                "{origin}: entry `{e}` does not exist under the scan root; create the file or fix the `entries` list (paths are relative to the scan root, slash-separated)"
            ))
        })?;
        if meta.file_type().is_symlink() {
            return Err(ConfigError(format!("{origin}: entry `{e}` is a symbolic link; entries must be regular files inside the scan root")));
        }
        if !meta.file_type().is_file() {
            return Err(ConfigError(format!("{origin}: entry `{e}` is not a regular file; `entries` must list files relative to the scan root")));
        }
    }
    Ok(())
}

impl Settings {
    /// Parse configuration text. `origin` is used only in error messages.
    pub fn from_toml(text: &str, origin: &str) -> Result<Self, ConfigError> {
        let raw: RawConfig = toml::from_str(text)
            .map_err(|e| ConfigError(format!("{origin}: invalid configuration: {e}")))?;
        let mut s = Settings::default();
        s.apply_raw(raw, origin)?;
        Ok(s)
    }

    fn apply_raw(&mut self, raw: RawConfig, origin: &str) -> Result<(), ConfigError> {
        if let Some(exclude) = raw.exclude {
            let mut builder = GlobSetBuilder::new();
            let mut list = Vec::new();
            for pat in exclude {
                validate_pattern(&pat)
                    .map_err(|e| ConfigError(format!("{origin}: exclude pattern `{pat}`: {e}")))?;
                let glob = Glob::new(&pat).map_err(|e| {
                    ConfigError(format!(
                        "{origin}: exclude pattern `{pat}` is malformed: {e}"
                    ))
                })?;
                builder.add(glob);
                list.push(pat);
            }
            self.exclude_set = builder.build().map_err(|e| {
                ConfigError(format!(
                    "{origin}: exclude patterns could not be compiled: {e}"
                ))
            })?;
            self.exclude = list;
        }
        if let Some(entries) = raw.entries {
            for e in &entries {
                validate_relative_path(e)
                    .map_err(|why| ConfigError(format!("{origin}: entry `{e}`: {why}")))?;
            }
            self.entries = entries;
        }
        if let Some(v) = raw.min_clone_tokens {
            self.min_clone_tokens = check_range(v, "min_clone_tokens", 1, 100_000)
                .map_err(|e| ConfigError(format!("{origin}: {e}")))?
                as u32;
        }
        if let Some(v) = raw.max_complexity {
            self.max_complexity = check_range(v, "max_complexity", 1, 100_000)
                .map_err(|e| ConfigError(format!("{origin}: {e}")))?
                as u32;
        }
        if let Some(v) = raw.max_file_bytes {
            self.max_file_bytes = check_range(v, "max_file_bytes", 1, 1 << 40)
                .map_err(|e| ConfigError(format!("{origin}: {e}")))?
                as u64;
        }
        Ok(())
    }

    /// Load the explicit `--config` file if given, otherwise the root
    /// `vibelint.toml` when it exists.
    pub fn load(scan_root: &Path, explicit: Option<&Path>) -> Result<Self, ConfigError> {
        match explicit {
            Some(path) => {
                let meta = std::fs::symlink_metadata(path).map_err(|e| match e.kind() {
                    std::io::ErrorKind::NotFound => ConfigError(format!(
                        "config file `{}` does not exist; check the --config path",
                        path.display()
                    )),
                    _ => ConfigError(format!(
                        "config file `{}` could not be read: {e}",
                        path.display()
                    )),
                })?;
                if meta.is_dir() {
                    return Err(ConfigError(format!(
                        "config path `{}` is a directory; pass a TOML file",
                        path.display()
                    )));
                }
                let text = std::fs::read_to_string(path).map_err(|e| {
                    ConfigError(format!(
                        "config file `{}` could not be read as UTF-8: {e}",
                        path.display()
                    ))
                })?;
                let s = Settings::from_toml(&text, &format!("config `{}`", path.display()))?;
                check_entries_exist(scan_root, &s, &format!("config `{}`", path.display()))?;
                Ok(s)
            }
            None => {
                let path = scan_root.join(CONFIG_FILE_NAME);
                match std::fs::symlink_metadata(&path) {
                    Ok(meta) if meta.file_type().is_symlink() => Err(ConfigError(format!(
                        "{CONFIG_FILE_NAME} must be a regular file, not a symbolic link"
                    ))),
                    Ok(meta) if meta.is_file() => {
                        let text = std::fs::read_to_string(&path).map_err(|e| {
                            ConfigError(format!(
                                "{CONFIG_FILE_NAME} could not be read as UTF-8: {e}"
                            ))
                        })?;
                        let s = Settings::from_toml(&text, CONFIG_FILE_NAME)?;
                        check_entries_exist(scan_root, &s, CONFIG_FILE_NAME)?;
                        Ok(s)
                    }
                    Ok(_) => Ok(Settings::default()),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
                    Err(e) => Err(ConfigError(format!(
                        "{CONFIG_FILE_NAME} could not be inspected: {e}"
                    ))),
                }
            }
        }
    }

    /// True when a root-relative slash path matches an `exclude` pattern.
    pub fn is_excluded(&self, rel_path: &str) -> bool {
        if self.exclude_set.is_empty() {
            return false;
        }
        self.exclude_set.is_match(rel_path)
    }

    /// A glob that matches an exclude pattern against a path (in addition to
    /// the direct match on the full path, the pattern is also tested against
    /// the path with a leading slash so `src/**` and `**/src/**` behave alike).
    pub fn normalize_entry(&self, entry: &str) -> String {
        entry.trim_start_matches("./").replace('\\', "/")
    }
}

fn check_range(v: i64, name: &str, min: i64, max: i64) -> Result<i64, String> {
    if v < min || v > max {
        Err(format!("{name} must be between {min} and {max} (got {v})"))
    } else {
        Ok(v)
    }
}

fn validate_pattern(p: &str) -> Result<(), String> {
    if p.is_empty() {
        return Err("must not be empty".into());
    }
    if p.starts_with('/') || p.starts_with('\\') || has_drive_prefix(p) {
        return Err("must be relative to the scan root".into());
    }
    Ok(())
}

use crate::paths::has_drive_prefix;

/// Validate a project path (entries and output destinations): it must be a
/// relative path inside the scan root with no parent traversal.
pub fn validate_relative_path(p: &str) -> Result<(), String> {
    if p.trim().is_empty() {
        return Err("must not be empty".into());
    }
    if p.contains('\0') {
        return Err("must not contain NUL bytes".into());
    }
    if has_drive_prefix(p) {
        return Err("must be relative to the scan root, not on a drive".into());
    }
    let path = Path::new(p);
    if path.is_absolute() {
        return Err("must be relative to the scan root".into());
    }
    for comp in path.components() {
        match comp {
            Component::ParentDir => return Err("must not escape the scan root with `..`".into()),
            Component::RootDir | Component::Prefix(_) => {
                return Err("must be relative to the scan root".into())
            }
            _ => {}
        }
    }
    Ok(())
}

/// Runtime options that are shared by scan and diff.
#[derive(Debug, Clone)]
pub struct RunOptions {
    pub settings: Settings,
    pub threads: Option<usize>,
    pub only: Option<Vec<crate::model::Category>>,
    pub fail_on: Level,
}

impl Default for RunOptions {
    fn default() -> Self {
        RunOptions {
            settings: Settings::default(),
            threads: None,
            only: None,
            fail_on: Level::Low,
        }
    }
}

/// Compatibility alias used by the CLI.
pub type Threads = usize;

/// Resolve a project-relative path under the root, refusing traversal.
pub fn resolve_inside(root: &Path, rel: &str) -> Result<PathBuf, String> {
    validate_relative_path(rel)?;
    Ok(root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_valid_values() {
        let s = Settings::from_toml(
            r#"
exclude = ["**/generated/**", "fixtures/vendor/**"]
entries = ["src/main.tsx", "crates/app/src/main.rs"]
min_clone_tokens = 20
max_complexity = 10
max_file_bytes = 2097152
"#,
            "test",
        )
        .unwrap();
        assert_eq!(s.min_clone_tokens, 20);
        assert_eq!(s.max_complexity, 10);
        assert_eq!(s.max_file_bytes, 2097152);
        assert!(s.is_excluded("src/generated/x.ts"));
        assert!(s.is_excluded("fixtures/vendor/a.rs"));
        assert!(!s.is_excluded("src/main.ts"));
    }

    #[test]
    fn rejects_unknown_keys_patterns_and_ranges() {
        assert!(Settings::from_toml("nope = 1", "t").is_err());
        assert!(Settings::from_toml("exclude = [\"/abs/**\"]", "t").is_err());
        assert!(Settings::from_toml("exclude = [\"a[\"]", "t").is_err());
        assert!(Settings::from_toml("entries = [\"../escape.ts\"]", "t").is_err());
        assert!(Settings::from_toml("entries = [\"C:/x.ts\"]", "t").is_err());
        assert!(Settings::from_toml("exclude = [\"/abs/**\"]", "t").is_err());
        assert!(Settings::from_toml("min_clone_tokens = 0", "t").is_err());
        assert!(Settings::from_toml("max_complexity = -1", "t").is_err());
        assert!(Settings::from_toml("max_file_bytes = 0", "t").is_err());
    }
}
