//! Structural and inventory-only support for non-AST formats and additional
//! requested languages.
//!
//! This module is deliberately honest about capability: JSON/TOML are
//! validated with real parsers, CSS/XML use bounded structural checks, and
//! other formats or languages receive syntax-safe inventory (language name,
//! line counts, diagnostics) without claiming six-rule analysis. None of these
//! files contribute functions, clones, cycles or dead-code claims.

use crate::model::Diagnostic;
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct StructuralFact {
    /// Language label used in coverage.languages and reports.
    pub language: String,
    /// Format/analyzer family: structural, inventory, xml, json, css, ...
    pub family: String,
    /// Non-blank line count (inventory, not health-score logical lines).
    pub lines: u64,
    /// What was actually checked and what is intentionally not supported.
    pub note: String,
    /// Bounded warning diagnostics (never fatal by themselves).
    pub diagnostics: Vec<Diagnostic>,
    /// Short deterministic metrics (for example headings, instructions).
    pub metrics: BTreeMap<String, u64>,
}

impl StructuralFact {
    pub fn coverage_reason(&self) -> String {
        format!("{}: {}", self.family, self.note)
    }
}

fn ext_of(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    name.rsplit('.').next().unwrap_or("").to_string()
}

fn name_lower(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase()
}

fn non_blank_lines(text: &str) -> u64 {
    text.lines().filter(|l| !l.trim().is_empty()).count() as u64
}

fn diag(path: &str, message: impl Into<String>) -> Diagnostic {
    Diagnostic::warning("structural", message).with_path(path.to_string())
}

/// Language label and analyzer family for structural/inventory formats.
pub fn detect(path: &str) -> Option<(&'static str, &'static str)> {
    let name = name_lower(path);
    if name == "dockerfile" || name.starts_with("dockerfile.") {
        return Some(("dockerfile", "structural"));
    }
    if name == "makefile" || name == "gnumakefile" {
        return Some(("makefile", "inventory"));
    }
    if name == "cmakelists.txt" {
        return Some(("cmake", "inventory"));
    }
    if name == "gemfile" {
        return Some(("ruby", "inventory"));
    }
    let ext = ext_of(path);
    const EXTENSIONS: &[(&str, (&str, &str))] = &[
        ("bash", ("shell", "inventory")),
        ("c", ("c", "inventory")),
        ("cc", ("cpp", "inventory")),
        ("cpp", ("cpp", "inventory")),
        ("cs", ("csharp", "inventory")),
        ("csproj", ("dotnet", "structural")),
        ("css", ("css", "structural")),
        ("cxx", ("cpp", "inventory")),
        ("dart", ("dart", "inventory")),
        ("fsproj", ("dotnet", "structural")),
        ("gemspec", ("ruby", "inventory")),
        ("h", ("c", "inventory")),
        ("hh", ("cpp", "inventory")),
        ("hpp", ("cpp", "inventory")),
        ("htm", ("html", "structural")),
        ("html", ("html", "structural")),
        ("hxx", ("cpp", "inventory")),
        ("json", ("json", "structural")),
        ("jsonc", ("jsonc", "structural")),
        ("ksh", ("shell", "inventory")),
        ("kt", ("kotlin", "inventory")),
        ("kts", ("kotlin", "inventory")),
        ("less", ("css", "structural")),
        ("lua", ("lua", "inventory")),
        ("markdown", ("markdown", "structural")),
        ("md", ("markdown", "structural")),
        ("php", ("php", "inventory")),
        ("phtml", ("php", "inventory")),
        ("plist", ("xml", "structural")),
        ("ps1", ("powershell", "inventory")),
        ("psd1", ("powershell", "inventory")),
        ("psm1", ("powershell", "inventory")),
        ("rb", ("ruby", "inventory")),
        ("sass", ("css", "structural")),
        ("sc", ("scala", "inventory")),
        ("scala", ("scala", "inventory")),
        ("scss", ("css", "structural")),
        ("sh", ("shell", "inventory")),
        ("sln", ("dotnet", "structural")),
        ("sql", ("sql", "structural")),
        ("svelte", ("svelte", "structural")),
        ("swift", ("swift", "inventory")),
        ("toml", ("toml", "structural")),
        ("vbproj", ("dotnet", "structural")),
        ("vue", ("vue", "structural")),
        ("xml", ("xml", "structural")),
        ("xsd", ("xml", "structural")),
        ("xsl", ("xml", "structural")),
        ("xslt", ("xml", "structural")),
        ("yaml", ("yaml", "structural")),
        ("yml", ("yaml", "structural")),
        ("zsh", ("shell", "inventory")),
    ];
    EXTENSIONS
        .binary_search_by_key(&ext.as_str(), |&(key, _)| key)
        .ok()
        .map(|i| EXTENSIONS[i].1)
}

fn balanced_delimiters(text: &str, line_comments: &[&str], block_comment: (bool, bool)) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut stack: Vec<u8> = Vec::new();
    let mut in_quote: Option<u8> = None;
    let mut line_comment = false;
    let allow_block = block_comment.0;
    let mut in_block = false;
    while i < bytes.len() {
        let b = bytes[i];
        if line_comment {
            if b == b'\n' {
                line_comment = false;
            }
            i += 1;
            continue;
        }
        if in_block {
            if allow_block && b == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                in_block = false;
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        if let Some(q) = in_quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q || (b == b'\n' && q != b'`') {
                in_quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' || b == b'`' {
            in_quote = Some(b);
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            line_comment = true;
            i += 2;
            continue;
        }
        if allow_block && b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            in_block = true;
            i += 2;
            continue;
        }
        if line_comments.contains(&"#") && b == b'#' {
            line_comment = true;
            i += 1;
            continue;
        }
        match b {
            b'{' | b'[' | b'(' => stack.push(b),
            b'}' | b']' | b')' => {
                let want = match b {
                    b'}' => b'{',
                    b']' => b'[',
                    _ => b'(',
                };
                if stack.pop() != Some(want) {
                    return false;
                }
            }
            _ => {}
        }
        i += 1;
    }
    stack.is_empty() && in_quote.is_none()
}

fn xml_tags_balanced(text: &str) -> bool {
    // Bounded well-formedness check: strips comments/CDATA/declarations and
    // verifies matching open/close tags. Not a validating XML parser.
    let mut rest = text;
    let mut stack: Vec<String> = Vec::new();
    while let Some(lt) = rest.find('<') {
        rest = &rest[lt + 1..];
        if let Some(after) = rest.strip_prefix("!--") {
            match after.find("-->") {
                Some(end) => rest = &after[end + 3..],
                None => return false,
            }
            continue;
        }
        if let Some(after) = rest.strip_prefix("![CDATA[") {
            match after.find("]]>") {
                Some(end) => rest = &after[end + 3..],
                None => return false,
            }
            continue;
        }
        if rest.starts_with('!') || rest.starts_with('?') {
            match rest.find('>') {
                Some(end) => rest = &rest[end + 1..],
                None => return false,
            }
            continue;
        }
        let Some(gt) = rest.find('>') else {
            return false;
        };
        let inside = rest[..gt].trim();
        rest = &rest[gt + 1..];
        if inside.is_empty() {
            return false;
        }
        if let Some(close) = inside.strip_prefix('/') {
            let name = close.split_whitespace().next().unwrap_or("");
            match stack.pop() {
                Some(open) if open == name => {}
                _ => return false,
            }
            continue;
        }
        if inside.ends_with('/') {
            continue;
        }
        let name: String = inside
            .chars()
            .take_while(|c| !c.is_whitespace() && *c != '/')
            .collect();
        if name.is_empty() {
            return false;
        }
        // HTML void elements never have closing tags.
        let void = matches!(
            name.to_ascii_lowercase().as_str(),
            "area"
                | "base"
                | "br"
                | "col"
                | "embed"
                | "hr"
                | "img"
                | "input"
                | "link"
                | "meta"
                | "param"
                | "source"
                | "track"
                | "wbr"
        );
        if !void {
            stack.push(name);
        }
    }
    stack.is_empty()
}

/// Analyze a non-AST file using bounded, non-executing structural checks.
pub fn analyze(path: &str, text: &str) -> Option<StructuralFact> {
    let (language, _family) = detect(path)?;
    let lines = non_blank_lines(text);
    let mut diagnostics = Vec::new();
    let mut metrics = BTreeMap::new();
    let note: String;
    let family_out: String;
    match language {
        "json" | "jsonc" => {
            family_out = "structural-json".to_string();
            if language == "json" {
                match serde_json::from_str::<serde_json::Value>(text) {
                    Ok(_) => {
                        note =
                            "JSON syntax validated; object model is not analyzed by the six rules"
                                .to_string()
                    }
                    Err(e) => {
                        diagnostics.push(diag(path, format!("JSON syntax check failed: {e}")));
                        note = "JSON syntax check failed (warning only); object model is not analyzed by the six rules".to_string();
                    }
                }
            } else {
                note = "JSONC inventory only (comments are allowed; no object-model rules)"
                    .to_string();
            }
        }
        "toml" => {
            family_out = "structural-toml".to_string();
            match toml::from_str::<toml::Value>(text) {
                Ok(_) => {
                    note = "TOML syntax validated; contents are not analyzed by the six rules"
                        .to_string()
                }
                Err(e) => {
                    diagnostics.push(diag(path, format!("TOML syntax check failed: {e}")));
                    note = "TOML syntax check failed (warning only); contents are not analyzed by the six rules".to_string();
                }
            }
        }
        "xml" => {
            family_out = "structural-xml".to_string();
            if xml_tags_balanced(text) {
                note =
                    "XML tag structure checked; schema validation and the six rules do not apply"
                        .to_string();
            } else {
                diagnostics.push(diag(path, "XML tag structure check failed (warning only)"));
                note = "XML tag structure check failed (warning only); the six rules do not apply"
                    .to_string();
            }
        }
        "css" => {
            family_out = "structural-css".to_string();
            if balanced_delimiters(text, &[], (true, true)) {
                note = "CSS/SCSS delimiter structure checked; selectors and the six rules are not analyzed".to_string();
            } else {
                diagnostics.push(diag(path, "CSS/SCSS delimiter check failed (warning only)"));
                note = "CSS/SCSS delimiter check failed (warning only); the six rules are not analyzed".to_string();
            }
            metrics.insert("rules".into(), text.matches('{').count() as u64);
        }
        "markdown" => {
            family_out = "structural-markdown".to_string();
            let headings = text
                .lines()
                .filter(|l| l.trim_start().starts_with('#'))
                .count() as u64;
            metrics.insert("headings".into(), headings);
            note = "Markdown inventory only (headings/lines); documentation is not checked by the six rules".to_string();
        }
        "yaml" => {
            family_out = "structural-yaml".to_string();
            let tab_indent = text
                .lines()
                .any(|l| l.starts_with('\t') || l.starts_with(" \t"));
            if tab_indent {
                diagnostics.push(diag(
                    path,
                    "YAML uses tab indentation, which common YAML parsers reject (warning only)",
                ));
            }
            note =
                "YAML inventory only (no full YAML parser; the six rules do not apply)".to_string();
        }
        "sql" => {
            family_out = "structural-sql".to_string();
            let statements = text.matches(';').count() as u64;
            metrics.insert("statements".into(), statements);
            note = "SQL inventory only (statement count); no SQL parser or six-rule analysis"
                .to_string();
        }
        "dockerfile" => {
            family_out = "structural-dockerfile".to_string();
            let instructions = text
                .lines()
                .filter(|l| {
                    let t = l.trim();
                    !t.is_empty() && !t.starts_with('#')
                })
                .count() as u64;
            metrics.insert("instructions".into(), instructions);
            note = "Dockerfile inventory only (instruction count); no build or six-rule analysis"
                .to_string();
        }
        "vue" | "svelte" | "html" => {
            family_out = "structural-template".to_string();
            note = "Template markup only (no inline script detected); templates and styles are not analyzed by the six rules".to_string();
        }
        "makefile" | "cmake" | "dotnet" => {
            family_out = "structural-build".to_string();
            note = "Build metadata inventory only; project boundaries are detected, rules do not apply".to_string();
        }
        other => {
            family_out = "inventory-only".to_string();
            let brace_like = matches!(
                other,
                "c" | "cpp"
                    | "csharp"
                    | "php"
                    | "kotlin"
                    | "swift"
                    | "ruby"
                    | "dart"
                    | "lua"
                    | "scala"
            );
            if brace_like && !balanced_delimiters(text, &["#"], (true, true)) {
                diagnostics.push(diag(path, "Delimiter check failed (warning only); parser-level language support is not implemented"));
            }
            note = format!(
                "language detected and inventoried only ({} non-blank line(s)); no function, duplicate, complexity, dead-code or dependency rules run for {other}",
                lines
            );
        }
    }
    Some(StructuralFact {
        language: language.to_string(),
        family: family_out,
        lines,
        note,
        diagnostics,
        metrics,
    })
}

/// Public capability matrix rows mirrored in docs/LANGUAGE_SUPPORT.md.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct CapabilityRow {
    pub language: &'static str,
    pub syntax: &'static str,
    pub dead: &'static str,
    pub duplicates: &'static str,
    pub complexity: &'static str,
    pub deps: &'static str,
    pub notes: &'static str,
}

pub fn capability_matrix() -> Vec<CapabilityRow> {
    let full = "full";
    let none = "none";
    let partial = "partial";
    vec![
        CapabilityRow { language: "Rust", syntax: "syn AST", dead: full, duplicates: full, complexity: full, deps: partial, notes: "Cargo targets and mod graph; DEP002 applies to npm packages" },
        CapabilityRow { language: "JavaScript/TypeScript/JSX/TSX", syntax: "Oxc AST", dead: full, duplicates: full, complexity: full, deps: full, notes: "Package graph, tsconfig paths, npm dependency checks" },
        CapabilityRow { language: "Python", syntax: "tree-sitter", dead: full, duplicates: full, complexity: full, deps: full, notes: "Import graph cycles and unused-function checks" },
        CapabilityRow { language: "Go", syntax: "tree-sitter", dead: full, duplicates: full, complexity: full, deps: full, notes: "Go module/package graph" },
        CapabilityRow { language: "Java", syntax: "tree-sitter", dead: full, duplicates: full, complexity: full, deps: full, notes: "Package import graph" },
        CapabilityRow { language: "Vue/Svelte/HTML inline script", syntax: "Oxc on masked inline script", dead: partial, duplicates: partial, complexity: partial, deps: partial, notes: "Script blocks only; templates and styles are not analyzed and script imports may need explicit entries" },
        CapabilityRow { language: "JSON/TOML", syntax: "serde_json/toml validation", dead: none, duplicates: none, complexity: none, deps: none, notes: "Structural syntax check and inventory; TOML/JSON rules do not apply" },
        CapabilityRow { language: "XML/CSS/SCSS/YAML/SQL/Markdown/Dockerfile", syntax: "bounded structural checks", dead: none, duplicates: none, complexity: none, deps: none, notes: "Inventory and bounded delimiter/tag/indentation checks; no full parser claims" },
        CapabilityRow { language: "C/C++/C#/PHP/Ruby", syntax: "tree-sitter", duplicates: "exact body", complexity: "branch count", dead: none, deps: none, notes: "Named definitions with bodies; no dead-code or dependency inference for these adapters" },
        CapabilityRow { language: "Kotlin/Swift/Dart/Lua/Scala/Shell/PowerShell", syntax: "tree-sitter", duplicates: "exact body", complexity: "branch count", dead: none, deps: none, notes: "Named definitions with bodies; no dead-code or dependency inference for these adapters" },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_toml_validation_and_structural_inventory() {
        let ok = analyze("data/config.json", "{\"a\": [1, 2]}").unwrap();
        assert_eq!(ok.language, "json");
        assert!(ok.diagnostics.is_empty());
        let bad = analyze("data/bad.json", "{\"a\": }").unwrap();
        assert!(!bad.diagnostics.is_empty());
        let toml_ok = analyze("data.toml", "a = 1\n").unwrap();
        assert!(toml_ok.diagnostics.is_empty());
        let md = analyze("README.md", "# Title\n\nText\n").unwrap();
        assert_eq!(md.metrics.get("headings"), Some(&1));
        let css = analyze("app.css", ".a { color: red; }").unwrap();
        assert!(css.diagnostics.is_empty());
        let broken = analyze("app.css", ".a { color: red;").unwrap();
        assert!(!broken.diagnostics.is_empty());
        let c = analyze("main.c", "int main() { return 0; }").unwrap();
        assert_eq!(c.family, "inventory-only");
        assert_eq!(c.language, "c");
        let vue = analyze("App.vue", "<template><p>x</p></template>").unwrap();
        assert_eq!(vue.family, "structural-template");
    }

    #[test]
    fn xml_check_handles_html_void_elements_and_comments() {
        assert!(xml_tags_balanced(
            "<?xml version=\"1.0\"?><a><b/><!-- x --></a>"
        ));
        assert!(xml_tags_balanced("<div><br><img src=x></div>"));
        assert!(!xml_tags_balanced("<a><b></a>"));
    }
}
