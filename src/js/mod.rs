//! JavaScript, TypeScript, JSX and TSX support based on Oxc.

pub mod adapter;
pub mod package;
pub mod resolve;

use crate::model::Language;

/// Map a file extension to the language variant.
pub fn language_for_extension(ext: &str) -> Option<Language> {
    match ext {
        "js" | "mjs" | "cjs" => Some(Language::JavaScript),
        "jsx" => Some(Language::Jsx),
        "ts" | "mts" | "cts" => Some(Language::TypeScript),
        "tsx" => Some(Language::Tsx),
        _ => None,
    }
}

/// True for TypeScript declaration files (`.d.ts`, `.d.mts`, `.d.cts`).
pub fn is_declaration_file(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".d.ts") || lower.ends_with(".d.mts") || lower.ends_with(".d.cts")
}

/// Language of a JS/TS path by extension.
pub fn language_for_path(path: &str) -> Option<Language> {
    let lower = path.to_ascii_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    language_for_extension(ext)
}

/// Oxc SourceType matching the file extension.
pub fn source_type_for(path: &str) -> oxc_span::SourceType {
    let lower = path.to_ascii_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    match ext {
        "tsx" => oxc_span::SourceType::tsx(),
        "jsx" => oxc_span::SourceType::jsx(),
        "ts" | "mts" | "cts" => oxc_span::SourceType::ts(),
        "mjs" | "cjs" => oxc_span::SourceType::mjs(),
        _ => oxc_span::SourceType::unambiguous(),
    }
}
