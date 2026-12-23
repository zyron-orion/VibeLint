//! v0.2.0 language adapters: Python, Go and Java (tree-sitter based), plus the
//! shared cross-file resolution for them (module graph, call resolution, dead
//! code evidence and cycle candidates).
//!
//! Every adapter returns a `ParsedTs` value shaped like the Rust/JS adapters:
//! `facts` (functions, clone entries, complexity, module metadata) and
//! `extras` (callables, reference offsets, imports, exports, taint flags and
//! protected entry roots).

use crate::model::*;
use tree_sitter::{Node, Parser, Tree};

/// One name reference found inside a function body or at module level.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct RefOcc {
    pub name: String,
    pub line: u32,
    pub column: u32,
    pub offset: usize,
    /// Receiver expression text for `x.name` style accesses (`obj`, `Type`,
    /// `self`), when the occurrence is the member of an attribute/selector.
    pub receiver: Option<String>,
    /// True when the occurrence is a bare identifier (not a member access).
    pub plain: bool,
}

/// A function/method call candidate resolved after all files are parsed.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct CallSite {
    pub name: String,
    pub receiver: Option<String>,
    pub scopes: Vec<String>,
    pub line: u32,
    pub column: u32,
    pub in_file: String,
    /// Qualified path of the call written as `a.b.c(...)` (full segments).
    pub qualified_path: Vec<String>,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct ParsedTs {
    pub facts: ModuleFacts,
    pub extras: TsExtras,
    pub language: Language,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Default)]
pub struct TsExtras {
    pub callables: Vec<CallableDef>,
    pub refs: Vec<RefOcc>,
    pub calls: Vec<CallSite>,
    pub edges: Vec<ModuleEdge>,
    pub exported_names: Vec<String>,
    /// Files/specifiers that make reachability/claim evidence incomplete.
    pub taint: Vec<String>,
    /// Entry-point names defined here (used only as evidence).
    pub entries: Vec<String>,
    /// Root-qualified module name for symbol identity (Python: dotted module
    /// path; Go: `package name`; Java: `package.Class`).
    pub module_identity: String,
}

// ---------------------------------------------------------------------------
// Shared utility: parse
// ---------------------------------------------------------------------------

fn parse_with(language: tree_sitter::Language, src: &str) -> Result<Tree, String> {
    let mut parser = Parser::new();
    parser
        .set_language(&language)
        .map_err(|e| format!("grammar could not be loaded: {e}"))?;
    parser
        .parse(src, None)
        .ok_or_else(|| "parser returned no syntax tree".to_string())
}

fn root_is_clean(root: Node) -> bool {
    !root.has_error()
}

// ---------------------------------------------------------------------------
// Shared clone hashing over an AST subtree
// ---------------------------------------------------------------------------

pub struct HasherCtx<'a> {
    pub src: &'a str,
    pub chars: Vec<char>,
}

impl<'a> HasherCtx<'a> {
    pub fn new(src: &'a str) -> Self {
        HasherCtx {
            src,
            chars: src.chars().collect(),
        }
    }
    pub fn text(&self, node: Node) -> &'a str {
        &self.src[node.byte_range()]
    }
}

// ---------------------------------------------------------------------------
// Language dispatch
// ---------------------------------------------------------------------------

mod extended;
pub mod go;
pub mod java;
pub mod python;
pub mod resolve;

pub fn parse_file(path: &str, src: &str, lang: Language) -> Result<ParsedTs, String> {
    let language = match lang {
        Language::Python => tree_sitter_python::LANGUAGE.into(),
        Language::Go => tree_sitter_go::LANGUAGE.into(),
        Language::Java => tree_sitter_java::LANGUAGE.into(),
        Language::C => tree_sitter_c::LANGUAGE.into(),
        Language::Cpp => tree_sitter_cpp::LANGUAGE.into(),
        Language::Csharp => tree_sitter_c_sharp::LANGUAGE.into(),
        Language::Php => tree_sitter_php::LANGUAGE_PHP.into(),
        Language::Ruby => tree_sitter_ruby::LANGUAGE.into(),
        Language::Kotlin => tree_sitter_kotlin_ng::LANGUAGE.into(),
        Language::Swift => tree_sitter_swift::LANGUAGE.into(),
        Language::Dart => tree_sitter_dart::LANGUAGE.into(),
        Language::Lua => tree_sitter_lua::LANGUAGE.into(),
        Language::Scala => tree_sitter_scala::LANGUAGE.into(),
        Language::Shell => tree_sitter_bash::LANGUAGE.into(),
        Language::PowerShell => tree_sitter_powershell::LANGUAGE.into(),
        _ => return Err("not a v0.2 language".to_string()),
    };
    let tree = parse_with(language, src)?;
    let root = tree.root_node();
    if !root_is_clean(root) {
        if let Some(err) = first_error(root) {
            let idx = crate::text::LineIndex::new(src);
            let pos = idx.position(src, err.start_byte() as u32);
            return Err(format!(
                "syntax error at line {}, column {} ({}); tree-sitter recovered a partial tree but the file is not fully understood",
                pos.line, pos.column, err.kind()
            ));
        }
        return Err("syntax error: tree-sitter reported an incomplete tree".to_string());
    }
    let mut out = ParsedTs {
        facts: ModuleFacts {
            path: path.to_string(),
            language: Some(lang),
            ..Default::default()
        },
        extras: TsExtras::default(),
        language: lang,
    };
    match lang {
        Language::Python => python::extract(path, src, root, &mut out)?,
        Language::Go => go::extract(path, src, root, &mut out)?,
        Language::Java => java::extract(path, src, root, &mut out)?,
        _ => extended::extract(src, root, &mut out),
    }
    Ok(out)
}

fn first_error(mut node: Node) -> Option<Node> {
    loop {
        if node.is_error() || node.is_missing() {
            return Some(node);
        }
        let mut cursor = node.walk();
        let next = node
            .children(&mut cursor)
            .find(|n| n.has_error() || n.is_missing())?;
        node = next;
    }
}

/// Language detection for the new extensions.
pub fn language_for_extra_path(path: &str) -> Option<Language> {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".py") || lower.ends_with(".pyi") {
        Some(Language::Python)
    } else if lower.ends_with(".go") {
        Some(Language::Go)
    } else if lower.ends_with(".java") {
        Some(Language::Java)
    } else {
        match crate::structural::detect(path)?.0 {
            "c" => Some(Language::C),
            "cpp" => Some(Language::Cpp),
            "csharp" => Some(Language::Csharp),
            "php" => Some(Language::Php),
            "ruby" => Some(Language::Ruby),
            "kotlin" => Some(Language::Kotlin),
            "swift" => Some(Language::Swift),
            "dart" => Some(Language::Dart),
            "lua" => Some(Language::Lua),
            "scala" => Some(Language::Scala),
            "shell" => Some(Language::Shell),
            "powershell" => Some(Language::PowerShell),
            _ => None,
        }
    }
}

/// Apply the shared DEAD002 eligibility rules that all three adapters use:
/// instantiate a `CallableDef` and compute a protected flag from generic facts.
pub fn first_named_text(node: Node, src: &str) -> String {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        let t = &src[child.byte_range()];
        if !t.is_empty() {
            return t.to_string();
        }
    }
    String::new()
}
