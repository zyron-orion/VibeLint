//! Syntax-level complexity and duplicate facts for languages without a full
//! liveness/dependency adapter. No reachability claims are made from here.
use super::ParsedTs;
use crate::{
    clone_hash::hasher::CanonHasher,
    text::LineIndex,
    treesitter::{function_fact, node_text},
};
use tree_sitter::Node;

fn callable(n: Node) -> bool {
    matches!(
        n.kind(),
        "function_definition"
            | "method_declaration"
            | "constructor_declaration"
            | "local_function_statement"
            | "local_function_declaration"
            | "method"
            | "singleton_method"
            | "function_declaration"
            | "init_declaration"
            | "deinit_declaration"
            | "function_statement"
            | "class_method_definition"
            | "secondary_constructor"
    )
}

fn find_child<'a>(n: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cursor = n.walk();
    let found = n.named_children(&mut cursor).find(|c| c.kind() == kind);
    found
}

fn first_identifier<'a>(n: Node<'a>) -> Option<Node<'a>> {
    let mut stack = vec![n];
    while let Some(x) = stack.pop() {
        if matches!(
            x.kind(),
            "identifier" | "simple_identifier" | "type_identifier" | "field_identifier"
        ) {
            return Some(x);
        }
        for i in (0..x.named_child_count()).rev() {
            if let Some(c) = x.named_child(i as u32) {
                stack.push(c);
            }
        }
    }
    None
}

fn name<'a>(mut n: Node<'a>) -> Option<Node<'a>> {
    loop {
        if let Some(id) = n.child_by_field_name("name") {
            return Some(id);
        }
        if matches!(
            n.kind(),
            "identifier"
                | "simple_identifier"
                | "field_identifier"
                | "operator_name"
                | "destructor_name"
                | "word"
        ) {
            return Some(n);
        }
        if let Some(sig) = n.child_by_field_name("signature") {
            if let Some(id) = sig.child_by_field_name("name") {
                return Some(id);
            }
            if let Some(id) = first_identifier(sig) {
                return Some(id);
            }
        }
        if let Some(fname) = find_child(n, "function_name") {
            if let Some(id) = first_identifier(fname).or(Some(fname)) {
                return Some(id);
            }
        }
        if let Some(id) = find_child(n, "identifier") {
            return Some(id);
        }
        n = n.child_by_field_name("declarator")?;
    }
}

fn body<'a>(n: Node<'a>) -> Option<Node<'a>> {
    if let Some(b) = n.child_by_field_name("body") {
        return Some(b);
    }
    for kind in [
        "function_body",
        "compound_statement",
        "block",
        "statement_block",
    ] {
        if let Some(b) = find_child(n, kind) {
            return Some(b);
        }
    }
    // Kotlin and PowerShell place the body as the last named child.
    if matches!(
        n.kind(),
        "function_declaration" | "function_statement" | "class_method_definition"
    ) {
        let last = n.named_child(n.named_child_count().checked_sub(1)? as u32);
        if let Some(b) = last {
            if b.kind() != "identifier" && b.kind() != "function_name" && b.kind() != "parameters" {
                return Some(b);
            }
        }
    }
    None
}

fn branch_kind(kind: &str, named: bool) -> bool {
    if matches!(
        kind,
        "if_statement"
            | "else_if_clause"
            | "for_statement"
            | "for_range_loop"
            | "for_in_statement"
            | "foreach_statement"
            | "for_each_statement"
            | "for_expression"
            | "while_statement"
            | "while_expression"
            | "do_statement"
            | "conditional_expression"
            | "catch_clause"
            | "case_statement"
            | "switch_expression_arm"
            | "if"
            | "unless"
            | "elsif"
            | "while"
            | "until"
            | "when"
            | "when_entry"
            | "when_condition"
            | "if_expression"
            | "match_expression"
            | "match_arm"
            | "guard_statement"
            | "rescue"
            | "rescue_modifier"
            | "except_clause"
            | "if_modifier"
            | "unless_modifier"
            | "for"
            | "elsif_clause"
            | "catch_block"
            | "binary_conditional_expression"
            | "conditional_loop"
            | "elif_clause"
    ) {
        return named;
    }
    if !named && matches!(kind, "&&" | "||" | "and" | "or") {
        return true;
    }
    false
}

fn children<'a>(stack: &mut Vec<Node<'a>>, n: Node<'a>) {
    for i in (0..n.child_count()).rev() {
        if let Some(c) = n.child(i) {
            stack.push(c)
        }
    }
}

pub fn extract(src: &str, root: Node, out: &mut ParsedTs) {
    let idx = LineIndex::new(src);
    let mut nodes = vec![root];
    while let Some(n) = nodes.pop() {
        if !n.is_named() {
            continue;
        }
        children(&mut nodes, n);
        if !callable(n) {
            continue;
        }
        let (Some(id), Some(body)) = (name(n), body(n)) else {
            continue;
        };
        let raw_label = node_text(id, src).trim();
        if raw_label.is_empty() {
            continue;
        }
        let label = raw_label.to_string();
        let mut canon = CanonHasher::new();
        let mut score = 1;
        let mut stack = vec![body];
        while let Some(t) = stack.pop() {
            if t.is_extra() {
                continue;
            }
            if callable(t)
                || matches!(
                    t.kind(),
                    "lambda_expression"
                        | "anonymous_function"
                        | "anonymous_method_expression"
                        | "arrow_function"
                        | "lambda"
                        | "lambda_literal"
                )
            {
                canon.skip("nested function");
                continue;
            }
            let k = t.kind();
            if branch_kind(k, t.is_named())
                && (!t.is_named() || !node_text(t, src).starts_with("default"))
            {
                score += 1;
            }
            if t.child_count() == 0 {
                let value = node_text(t, src);
                if matches!(value, "{" | "}" | "(" | ")" | ";" | ",") {
                    canon.tok_punct(value)
                } else {
                    canon.tok_free(value)
                }
            } else {
                children(&mut stack, t)
            }
        }
        let scope = &out.facts.path;
        out.facts.functions.push(function_fact(
            label,
            scope,
            &idx,
            src,
            id.start_byte(),
            score,
            canon.finish(node_text(id, src), scope),
        ));
    }
}
