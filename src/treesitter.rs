//! Shared tree-sitter plumbing for the Python, Go and Java adapters.
//!
//! The adapters parse one file with the compiled-in grammar, then walk the
//! syntax tree directly. Only owned facts survive (`ModuleFacts`, clone
//! entries, reference information); trees and source text are released when
//! the parse returns.
//!
//! Positions: tree-sitter reports byte offsets. Columns are 1-based Unicode
//! scalar (character) columns like the other adapters, so every location is
//! converted through [`LineIndex`] (the same mapping Rust and JS/TS use).

use crate::model::{CloneEntry, FunctionFact};
use crate::text::LineIndex;
use tree_sitter::Node;

/// Text of a node as a string slice.
pub fn node_text<'a>(node: Node, src: &'a str) -> &'a str {
    let range = node.byte_range();
    src.get(range).unwrap_or("")
}

/// 1-based (line, column) of the node start.
pub fn start_pos(idx: &LineIndex, src: &str, node: Node) -> (u32, u32) {
    let pos = idx.position(src, node.start_byte() as u32);
    (pos.line, pos.column)
}

/// Find the first child with the given field name.
pub fn field<'t>(node: Node<'t>, name: &str) -> Option<Node<'t>> {
    node.child_by_field_name(name)
}

/// Collect direct children of a node with a given kind.
pub fn children_of_kind<'t>(node: Node<'t>, kind: &str) -> Vec<Node<'t>> {
    let mut out = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == kind {
            out.push(child);
        }
    }
    out
}

/// All direct named children.
pub fn named_children<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut out = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        out.push(child);
    }
    out
}

/// Build a `FunctionFact` with a 1-based location from a byte offset.
pub fn function_fact(
    name: impl Into<String>,
    scope: impl Into<String>,
    idx: &LineIndex,
    src: &str,
    start_byte: usize,
    cyclomatic: u32,
    clone: Option<CloneEntry>,
) -> FunctionFact {
    let pos = idx.position(src, start_byte as u32);
    FunctionFact {
        name: name.into(),
        scope: scope.into(),
        line: pos.line,
        column: pos.column,
        cyclomatic,
        clone,
    }
}

/// Identifier-like leaf kinds used by reference collectors.
pub fn is_ident_kind(kind: &str) -> bool {
    matches!(
        kind,
        "identifier"
            | "type_identifier"
            | "field_identifier"
            | "property_identifier"
            | "package_identifier"
            | "shorthand_property_identifier"
            | "shorthand_property_identifier_pattern"
            | "statement_identifier"
    )
}
