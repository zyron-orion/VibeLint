//! The six v0.1.0 rules. Each rule consumes resolved facts and emits findings
//! with observable evidence, stated uncertainty and a small verification step.
//! Rules are pure functions of the analysis state so unit tests can call them
//! directly.

pub mod complex;
pub mod dead;
pub mod deps;
pub mod dup;
pub mod langs_rules;

pub use complex::rule_cplx001;
pub use dead::{rule_dead001, rule_dead002, unreachable_modules};
pub use deps::{rule_dep001, rule_dep002};
pub use dup::rule_dup001;

/// Stable symbol identity used for diff matching: the symbol name plus its
/// containing scope relative to its own file, so renaming a file does not
/// change the identity.
///
/// * JS/TS: scope is `path` or `path#Class` / `path#Class.static`; the suffix
///   is the part after `path`.
/// * Rust: scope is `<file module>::<inline mods>::<Impl>`; the suffix is the
///   part after the adapter's file module name (`main`, `lib`, `mod` use the
///   parent directory name, other files use their stem).
pub fn symbol_id(path: &str, name: &str, scope: &str) -> String {
    let suffix = scope_suffix(path, scope);
    format!("{name}{suffix}")
}

fn scope_suffix(path: &str, scope: &str) -> String {
    if let Some(rest) = scope.strip_prefix(path) {
        return rest.to_string();
    }
    let file = path.rsplit('/').next().unwrap_or(path);
    if path.ends_with(".rs") {
        let stem = file.trim_end_matches(".rs");
        let file_module = if matches!(stem, "main" | "lib" | "mod") {
            match path.rsplit('/').nth(1) {
                Some(dir) => dir.to_string(),
                None if path.contains('/') => String::new(),
                None => "crate".to_string(),
            }
        } else {
            stem.to_string()
        };
        if let Some(rest) = scope.strip_prefix(&file_module) {
            if rest.is_empty() || rest.starts_with("::") {
                return rest.to_string();
            }
        }
    }
    // Fallback: never include the raw file path in the identity.
    format!("@{scope}")
}
