//! Python adapter (tree-sitter-python): functions, methods, lambdas,
//! complexity, canonical clone hashing, imports and reference collection.
//!
//! Complexity counts (see docs/rules-coverage.md):
//! * `if` statement or ternary expression
//! * each `elif` clause
//! * `for` and `while` loops (including comprehension clauses)
//! * `except` / `except*` handlers
//! * non-wildcard `match` case patterns
//! * every `and` / `or` boolean operator
//!
//! Nested function/class/lambda bodies are attributed to the inner function.

use super::{parse_file, ParsedTs, RefOcc};
use crate::clone_hash::hasher::CanonHasher;
use crate::langs::ModuleEdge;
use crate::model::*;
use crate::text::LineIndex;
use crate::treesitter::{children_of_kind, function_fact, named_children, node_text};
use tree_sitter::Node;

pub fn extract(path: &str, src: &str, root: Node, out: &mut ParsedTs) -> Result<(), String> {
    let idx = LineIndex::new(src);
    let module_parts = crate::langs::resolve::python_module_path_from_path(path);
    out.extras.module_identity = module_parts.join(".");
    // The CLI entry point is a file that contains an `if __name__ == "__main__":` guard.
    let mut ctx = Ctx {
        path,
        src,
        idx: &idx,
        out,
        module_parts,
        class_stack: Vec::new(),
        type_checking_depth: 0,
    };
    walk_items(&mut ctx, root, &[]);
    // `__all__ = [...]` at module level marks the package/module as an entry
    // with an explicit public surface (exported names).
    let mut has_all = false;
    let mut cursor = root.walk();
    for child in root.children(&mut cursor) {
        if child.kind() != "expression_statement" {
            continue;
        }
        let mut c2 = child.walk();
        for stmt in child.children(&mut c2) {
            if stmt.kind() != "assignment" {
                continue;
            }
            let Some(left) = stmt.child_by_field_name("left") else {
                continue;
            };
            if node_text(left, src).trim() != "__all__" {
                continue;
            }
            has_all = true;
            let Some(right) = stmt.child_by_field_name("right") else {
                continue;
            };
            collect_string_literals(right, src, &mut out.extras.exported_names);
        }
    }
    if has_all {
        out.extras.entries.push("__all__".to_string());
    }
    Ok(())
}

/// Collect immediate string literals of an `__all__` value (list, tuple or set).
fn collect_string_literals(node: Node, src: &str, out_names: &mut Vec<String>) {
    if node.kind() == "string" {
        let t = node_text(node, src).trim();
        let t = t.trim_start_matches(['b', 'r', 'u', 'B', 'R', 'U']);
        let t = t.trim_matches(|c| c == '"' || c == '\'');
        if !t.is_empty() {
            out_names.push(t.to_string());
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "string" {
            collect_string_literals(child, src, out_names);
        }
    }
}

struct Ctx<'a> {
    #[allow(dead_code)]
    path: &'a str,
    src: &'a str,
    idx: &'a LineIndex,
    out: &'a mut ParsedTs,
    module_parts: Vec<String>,
    class_stack: Vec<String>,
    /// > 0 while walking the body of `if TYPE_CHECKING:` (imports are type-only).
    type_checking_depth: u32,
}

impl<'a> Ctx<'a> {
    fn scope_name(&self) -> String {
        if self.class_stack.is_empty() {
            "module".to_string()
        } else {
            self.class_stack.join(".")
        }
    }

    fn record_edge(
        &mut self,
        specifier: String,
        level: u32,
        names: Vec<String>,
        glob: bool,
        node: Node,
    ) {
        let pos = self.idx.position(self.src, node.start_byte() as u32);
        self.out.extras.edges.push(ModuleEdge {
            specifier,
            runtime: self.type_checking_depth == 0,
            glob,
            line: pos.line,
            column: pos.column,
            names,
            is_package: false,
            relative_level: level,
        });
    }
}

/// Walk the definitions and statements of a module/class body.
fn walk_items(ctx: &mut Ctx, body: Node, prefix: &[String]) {
    for child in named_children(body) {
        walk_item(ctx, child, prefix);
        let _ = ctx.class_stack.is_empty();
    }
}

fn walk_item(ctx: &mut Ctx, node: Node, prefix: &[String]) {
    match node.kind() {
        "decorated_definition" => {
            let mut decorators: Vec<String> = Vec::new();
            for d in children_of_kind(node, "decorator") {
                let text = node_text(d, ctx.src)
                    .trim()
                    .trim_start_matches('@')
                    .to_string();
                collect_refs_node(ctx, d);
                decorators.push(text);
            }
            if let Some(def) = node.child_by_field_name("definition") {
                walk_definition(ctx, def, prefix, &decorators);
            }
        }
        "function_definition" | "class_definition" => {
            walk_definition(ctx, node, prefix, &[]);
        }
        "import_statement" | "import_from_statement" => {
            handle_import(ctx, node);
            collect_refs_node(ctx, node);
        }
        "if_statement" => {
            if is_main_guard(node, ctx.src) {
                ctx.out.extras.entries.push("__main__".to_string());
            }
            let type_checking = node
                .child_by_field_name("condition")
                .map(|c| is_type_checking_guard(c, ctx.src))
                .unwrap_or(false);
            collect_refs_node(ctx, node);
            if let Some(body) = node.child_by_field_name("consequence") {
                if type_checking {
                    ctx.type_checking_depth += 1;
                }
                walk_items(ctx, body, prefix);
                if type_checking {
                    ctx.type_checking_depth -= 1;
                }
            }
            let mut alt = node.child_by_field_name("alternative");
            while let Some(a) = alt {
                match a.kind() {
                    "elif_clause" => {
                        collect_refs_node(ctx, a);
                        if let Some(body) = a.child_by_field_name("consequence") {
                            walk_items(ctx, body, prefix);
                        }
                        alt = a.child_by_field_name("alternative");
                    }
                    _ => {
                        collect_refs_node(ctx, a);
                        if let Some(body) = a.child_by_field_name("body") {
                            walk_items(ctx, body, prefix);
                        }
                        alt = None;
                    }
                }
            }
        }
        "for_statement" | "while_statement" | "with_statement" | "try_statement"
        | "match_statement" => {
            collect_refs_node(ctx, node);
            for c in named_children(node) {
                if is_block_like(c.kind()) {
                    walk_items(ctx, c, prefix);
                }
            }
        }
        _ => {
            collect_refs_node(ctx, node);
        }
    }
}

/// True for `if TYPE_CHECKING:` / `if typing.TYPE_CHECKING:` guards: imports
/// inside them are type-only and never run at runtime.
fn is_type_checking_guard(cond: Node, src: &str) -> bool {
    let t = node_text(cond, src).replace(' ', "");
    t == "TYPE_CHECKING" || t == "typing.TYPE_CHECKING" || t == "t.TYPE_CHECKING"
}

/// True for `if __name__ == "__main__":` (comments are not part of the node text).
fn is_main_guard(node: Node, src: &str) -> bool {
    let Some(cond) = node.child_by_field_name("condition") else {
        return false;
    };
    let t: String = node_text(cond, src)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    // The condition has the textual form `X==Y`.
    let mut parts = t.splitn(2, "==");
    let (Some(lhs), Some(rhs)) = (parts.next(), parts.next()) else {
        return false;
    };
    let is_name = |s: &str| s == "__name__";
    let is_main = |s: &str| s == "\"__main__\"" || s == "'__main__'";
    (is_name(lhs) && is_main(rhs)) || (is_main(lhs) && is_name(rhs))
}

fn is_block_like(kind: &str) -> bool {
    matches!(
        kind,
        "block"
            | "elif_clause"
            | "else_clause"
            | "except_clause"
            | "except_group_clause"
            | "finally_clause"
            | "case_clause"
            | "with_clause"
    )
}

fn walk_definition(ctx: &mut Ctx, def: Node, prefix: &[String], decorators: &[String]) {
    match def.kind() {
        "class_definition" => {
            let name = def
                .child_by_field_name("name")
                .map(|n| node_text(n, ctx.src).to_string())
                .unwrap_or_default();
            collect_refs_node(ctx, def);
            let mut nested_prefix = prefix.to_vec();
            nested_prefix.push(name.clone());
            ctx.class_stack.push(name);
            if let Some(body) = def.child_by_field_name("body") {
                walk_items(ctx, body, &nested_prefix);
            }
            ctx.class_stack.pop();
        }
        "function_definition" => {
            let name = def
                .child_by_field_name("name")
                .map(|n| node_text(n, ctx.src).to_string())
                .unwrap_or_default();
            let is_async = node_text(def, ctx.src).trim_start().starts_with("async");
            let body = def.child_by_field_name("body");
            let (body_start, body_end) = match body {
                Some(b) => (b.start_byte(), b.end_byte()),
                None => (def.start_byte(), def.end_byte()),
            };
            let name_offset = def
                .child_by_field_name("name")
                .map(|n| n.start_byte())
                .unwrap_or(def.start_byte());
            let (cyclomatic, clone) = match body {
                Some(b) => {
                    let cyc = 1 + count_complexity(b, ctx.src);
                    let clone = tokenize_function(ctx, def, b);
                    (cyc, clone)
                }
                None => (1, None),
            };
            let full_scope = qualified_scope(&ctx.module_parts, prefix, &name, is_async);
            let fact = function_fact(
                name.clone(),
                full_scope.clone(),
                ctx.idx,
                ctx.src,
                def.start_byte(),
                cyclomatic,
                clone,
            );
            ctx.out.facts.functions.push(fact);
            let pos = ctx.idx.position(ctx.src, def.start_byte() as u32);
            let dunder = name.starts_with("__") && name.ends_with("__");
            let name_mangled = name.starts_with("__") && !name.ends_with("__");
            let mut protected = dunder;
            let mut reason = if dunder {
                Some("dunder/special method".to_string())
            } else {
                None
            };
            let owner = prefix.last().cloned();
            let mut exported = false;
            if !(name.starts_with('_') && !name.ends_with("__")) {
                // Methods on a class are reachable through the class; module
                // functions without a single leading underscore are public API
                // (dunder methods, e.g. `__init__`, are never private).
                if owner.is_some() || !(name == "main" || name.starts_with("test_")) {
                    exported = true;
                }
            }
            if owner.is_none()
                && (name == "main" || name.starts_with("test_") || name.starts_with("Test"))
            {
                protected = true;
                reason = Some("entry point name (`main`/pytest)".to_string());
            }
            if owner.is_none() && name == "setup" {
                // setup.py entry (console_scripts) is conservatively protected.
                protected = true;
                reason = Some("setup.py entry point".to_string());
            }
            for d in decorators {
                if is_protected_decorator(d) {
                    protected = true;
                    reason = Some(format!("protected decorator `@{d}`"));
                    break;
                }
            }
            // Parameters: collect references in annotations/defaults (outside the body).
            if let Some(p) = def.child_by_field_name("parameters") {
                collect_refs_node(ctx, p);
            }
            // References inside the body (function values, calls, attribute
            // receivers), collected once; the resolver knows which ones are
            // inside each callable's range.
            let def_fact = CallableDef {
                name: name.clone(),
                qualified: full_scope.clone(),
                owner: prefix.join(".").into_if_nonempty(),
                exported,
                private_owner_scoped: owner.is_some() && name_mangled,
                is_static: true,
                line: pos.line,
                column: pos.column,
                body_start_byte: body_start,
                body_end_byte: body_end,
                name_offset,
                refs_in_file: Vec::new(),
                qualified_refs: 0,
                protected,
                protected_reason: reason,
            };
            ctx.out.extras.callables.push(def_fact);
            // References inside the body (calls, function values, attribute
            // receivers). Byte offsets are compared against each callable's
            // body range when deciding whether a reference lies outside it.
            if let Some(b) = body {
                collect_refs_node(ctx, b);
            }
            // Nested definitions become their own functions. Their bodies are
            // part of this function's complexity/clone tokens above but their
            // callables are recorded separately.
            if let Some(b) = body {
                walk_nested(ctx, b, prefix, &name);
            }
        }
        _ => {}
    }
}

fn walk_nested(ctx: &mut Ctx, body: Node, prefix: &[String], fn_name: &str) {
    let mut nested_prefix = prefix.to_vec();
    nested_prefix.push(fn_name.to_string());
    // Nested class stack: an inner function inside a method is qualified by
    // the method name (not by the class).
    for child in named_children(body) {
        if matches!(
            child.kind(),
            "function_definition" | "class_definition" | "decorated_definition"
        ) {
            walk_item(ctx, child, &nested_prefix);
        }
    }
}

/// Stream references from a node subtree.
fn collect_refs_node(ctx: &mut Ctx, root: Node) {
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        match n.kind() {
            "attribute" => {
                let obj = n
                    .child_by_field_name("object")
                    .map(|o| node_text(o, ctx.src).trim().to_string());
                if let Some(attr) = n.child_by_field_name("attribute") {
                    let text = node_text(attr, ctx.src);
                    let pos = ctx.idx.position(ctx.src, attr.start_byte() as u32);
                    ctx.out.extras.refs.push(RefOcc {
                        name: text.to_string(),
                        line: pos.line,
                        column: pos.column,
                        offset: attr.start_byte(),
                        receiver: obj.clone(),
                        plain: false,
                    });
                }
                if let Some(o) = n.child_by_field_name("object") {
                    stack.push(o);
                }
                continue;
            }
            "keyword_argument" => {
                if let Some(v) = n.child_by_field_name("value") {
                    stack.push(v);
                }
                // Keyword names are not variable references.
                continue;
            }
            "function_definition" | "class_definition" => {
                // Names are declarations, not references; but nested bodies
                // still contain references in the enclosing range and are
                // visited for their own refs (they have separate callables).
                if let Some(body) = n.child_by_field_name("body") {
                    stack.push(body);
                }
                if let Some(p) = n.child_by_field_name("parameters") {
                    stack.push(p);
                }
                continue;
            }
            "string" => {
                // f-string interpolations are references.
                let mut cursor = n.walk();
                for c in n.named_children(&mut cursor) {
                    if c.kind() == "interpolation" {
                        stack.push(c);
                    }
                }
                continue;
            }
            "identifier" => {
                let text = node_text(n, ctx.src);
                if !text.is_empty() {
                    let pos = ctx.idx.position(ctx.src, n.start_byte() as u32);
                    ctx.out.extras.refs.push(RefOcc {
                        name: text.to_string(),
                        line: pos.line,
                        column: pos.column,
                        offset: n.start_byte(),
                        receiver: None,
                        plain: true,
                    });
                }
                continue;
            }
            // `__all__ = [...]`: a string literal listing names that are
            // exported on purpose (`from pkg import *`), so each listed name
            // is treated as a reference.
            "assignment" => {
                let is_all = n
                    .child_by_field_name("left")
                    .map(|l| node_text(l, ctx.src).trim() == "__all__")
                    .unwrap_or(false);
                if is_all {
                    if let Some(r) = n.child_by_field_name("right") {
                        let mut names = Vec::new();
                        collect_string_literals(r, ctx.src, &mut names);
                        for name in names {
                            let pos = ctx.idx.position(ctx.src, r.start_byte() as u32);
                            ctx.out.extras.refs.push(RefOcc {
                                name,
                                line: pos.line,
                                column: pos.column,
                                offset: r.start_byte(),
                                receiver: None,
                                plain: true,
                            });
                        }
                    }
                    if let Some(l) = n.child_by_field_name("left") {
                        stack.push(l);
                    }
                    continue;
                }
            }
            "comment" | "string_content" => continue,
            _ => {}
        }
        for c in named_children(n) {
            stack.push(c);
        }
    }
}

fn handle_import(ctx: &mut Ctx, node: Node) {
    match node.kind() {
        "import_statement" => {
            for name_node in named_children(node) {
                match name_node.kind() {
                    "dotted_name" => {
                        let spec = node_text(name_node, ctx.src).replace(' ', "");
                        let names = vec![spec.rsplit('.').next().unwrap_or(&spec).to_string()];
                        ctx.record_edge(spec, 0, names, false, name_node);
                    }
                    "aliased_import" => {
                        if let Some(n) = name_node.child_by_field_name("name") {
                            let spec = node_text(n, ctx.src).replace(' ', "");
                            let alias = name_node
                                .child_by_field_name("alias")
                                .map(|a| node_text(a, ctx.src).to_string())
                                .unwrap_or_else(|| spec.clone());
                            ctx.record_edge(spec, 0, vec![alias], false, name_node);
                        }
                    }
                    _ => {}
                }
            }
        }
        "import_from_statement" => {
            let module_node = node.child_by_field_name("module_name");
            let (spec, level) = match module_node {
                Some(m) if m.kind() == "relative_import" => {
                    let t = node_text(m, ctx.src).replace(' ', "");
                    let dots = t.chars().take_while(|c| *c == '.').count() as u32;
                    let rest = t.trim_start_matches('.').to_string();
                    (rest, dots)
                }
                Some(m) => (node_text(m, ctx.src).replace(' ', ""), 0),
                None => (String::new(), 0),
            };
            let mut names = Vec::new();
            let mut glob = false;
            let mut cursor = node.walk();
            for c in node.named_children(&mut cursor) {
                match c.kind() {
                    "dotted_name" => {
                        if Some(c.id()) == module_node.map(|m| m.id()) {
                            continue;
                        }
                        names.push(node_text(c, ctx.src).to_string());
                    }
                    "aliased_import" => {
                        let n = c
                            .child_by_field_name("name")
                            .map(|x| node_text(x, ctx.src).to_string())
                            .unwrap_or_default();
                        names.push(n);
                    }
                    "wildcard_import" => glob = true,
                    _ => {}
                }
            }
            ctx.record_edge(spec, level, names, glob, node);
            if glob {
                ctx.out.extras.taint.push(
                    "a wildcard import (`from x import *`) may use unknown names".to_string(),
                );
            }
        }
        _ => {}
    }
}

fn is_protected_decorator(expr: &str) -> bool {
    let head = expr
        .trim()
        .trim_start_matches('@')
        .split('(')
        .next()
        .unwrap_or("")
        .trim();
    let last = head.rsplit('.').next().unwrap_or(head);
    matches!(
        last,
        "fixture"
            | "setter"
            | "deleter"
            | "getter"
            | "register"
            | "tool"
            | "command"
            | "hookimpl"
            | "hookspec"
            | "app"
            | "route"
            | "get"
            | "post"
            | "put"
            | "delete"
            | "patch"
            | "websocket"
            | "validator"
            | "root_validator"
            | "model_validator"
            | "field_validator"
            | "contextmanager"
            | "asynccontextmanager"
            | "lru_cache"
            | "cache"
            | "task"
            | "receives"
            | "receiver"
            | "abstractmethod"
            | "singledispatch"
            | "overload"
            | "property"
    )
}

fn qualified_scope(module: &[String], prefix: &[String], name: &str, is_async: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !module.is_empty() {
        parts.push(module.join("."));
    }
    if !prefix.is_empty() {
        parts.push(prefix.join("."));
    }
    parts.push(if is_async {
        format!("async {name}")
    } else {
        name.to_string()
    });
    parts.join(".")
}

// ---------------------------------------------------------------------------
// Complexity
// ---------------------------------------------------------------------------

/// Count branch points under `root`. Nested function/lambda bodies are
/// excluded: their complexity belongs to the nested function.
pub fn count_complexity(root: Node, src: &str) -> u32 {
    let mut count = 0u32;
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        let kind = n.kind();
        if matches!(kind, "function_definition" | "lambda") && n.id() != root.id() {
            continue;
        }
        match kind {
            "if_statement"
            | "elif_clause"
            | "conditional_expression"
            | "for_statement"
            | "while_statement"
            | "for_in_clause"
            | "except_clause"
            | "except_group_clause" => {
                count += 1;
            }
            "case_clause" => {
                if case_is_not_wildcard(n, src) {
                    count += 1;
                }
            }
            "boolean_operator" => {
                let ops = children_of_kind(n, "and")
                    .into_iter()
                    .chain(children_of_kind(n, "or"))
                    .count();
                count += ops.max(1) as u32;
            }
            _ => {}
        }
        let mut cursor = n.walk();
        for c in n.named_children(&mut cursor) {
            stack.push(c);
        }
    }
    count
}

fn case_is_not_wildcard(case: Node, src: &str) -> bool {
    let mut cursor = case.walk();
    for c in case.named_children(&mut cursor) {
        if c.kind() == "case_pattern" {
            let t = node_text(c, src).trim();
            if t == "_" || t == "case _" {
                return false;
            }
            return true;
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Canonical tokens (DUP001)
// ---------------------------------------------------------------------------

fn tokenize_function(ctx: &Ctx, def: Node, body: Node) -> Option<CloneEntry> {
    let name = def
        .child_by_field_name("name")
        .map(|n| node_text(n, ctx.src).to_string())
        .unwrap_or_default();
    let scope = ctx.scope_name();
    let mut h = CanonHasher::new();
    if let Some(params) = def.child_by_field_name("parameters") {
        bind_parameters(params, ctx.src, &mut h);
    }
    bind_locals(body, ctx.src, &mut h);
    tokenize_node(body, ctx, &mut h);
    h.finish(&name, &scope)
}

fn bind_parameters(params: Node, src: &str, h: &mut CanonHasher) {
    let mut cursor = params.walk();
    for c in params.named_children(&mut cursor) {
        match c.kind() {
            "identifier" => h.bind(node_text(c, src)),
            "typed_parameter" | "default_parameter" | "typed_default_parameter" => {
                if let Some(name) = c.child_by_field_name("name") {
                    bind_pattern_node(name, src, h);
                } else {
                    for cc in named_children(c) {
                        if cc.kind() == "identifier" {
                            h.bind(node_text(cc, src));
                            break;
                        }
                    }
                }
            }
            "list_splat_pattern" | "dictionary_splat_pattern" => {
                for cc in named_children(c) {
                    if cc.kind() == "identifier" {
                        h.bind(node_text(cc, src));
                    }
                }
            }
            "tuple_pattern" | "list_pattern" => bind_pattern_node(c, src, h),
            _ => {}
        }
    }
}

fn bind_new(h: &mut CanonHasher, name: &str) {
    // Re-assignment of an existing local in the same Python scope is not
    // shadowing; keep the existing canonical slot instead of skipping the
    // whole function.
    if !h.is_bound(name) {
        h.bind(name);
    }
}

fn bind_pattern_node(node: Node, src: &str, h: &mut CanonHasher) {
    match node.kind() {
        "identifier" => bind_new(h, node_text(node, src)),
        "attribute" | "subscript" => {}
        _ => {
            for c in named_children(node) {
                bind_pattern_node(c, src, h);
            }
        }
    }
}

fn bind_ident_pattern(node: Node, src: &str, h: &mut CanonHasher) {
    match node.kind() {
        "identifier" => bind_new(h, node_text(node, src)),
        "attribute" | "subscript" => {}
        _ => {
            for c in named_children(node) {
                bind_ident_pattern(c, src, h);
            }
        }
    }
}

fn bind_locals(body: Node, src: &str, h: &mut CanonHasher) {
    let mut stack = vec![body];
    while let Some(n) = stack.pop() {
        match n.kind() {
            "function_definition" | "class_definition" | "lambda" => continue,
            "assignment" => {
                if let Some(left) = n.child_by_field_name("left") {
                    bind_ident_pattern(left, src, h);
                }
                if let Some(right) = n.child_by_field_name("right") {
                    stack.push(right);
                }
            }
            "for_statement" | "for_in_clause" => {
                if let Some(left) = n.child_by_field_name("left") {
                    bind_ident_pattern(left, src, h);
                }
                if let Some(right) = n.child_by_field_name("right") {
                    stack.push(right);
                }
                if let Some(b) = n.child_by_field_name("body") {
                    stack.push(b);
                }
            }
            "as_pattern" => {
                if let Some(alias) = n.child_by_field_name("alias") {
                    bind_ident_pattern(alias, src, h);
                }
                for c in named_children(n) {
                    stack.push(c);
                }
            }
            "except_clause" => {
                if let Some(a) = n.child_by_field_name("alias") {
                    bind_ident_pattern(a, src, h);
                }
                for c in named_children(n) {
                    stack.push(c);
                }
            }
            "import_statement" | "import_from_statement" => {
                for c in named_children(n) {
                    match c.kind() {
                        "aliased_import" => {
                            if let Some(a) = c.child_by_field_name("alias") {
                                bind_new(h, node_text(a, src));
                            }
                        }
                        "dotted_name" => {
                            let t = node_text(c, src);
                            let first = t.split('.').next().unwrap_or(t);
                            bind_new(h, first);
                        }
                        _ => {}
                    }
                }
            }
            "named_expression" => {
                if let Some(name) = n.child_by_field_name("name") {
                    bind_new(h, node_text(name, src));
                }
                if let Some(v) = n.child_by_field_name("value") {
                    stack.push(v);
                }
            }
            _ => {
                for c in named_children(n) {
                    stack.push(c);
                }
            }
        }
    }
}

fn tokenize_node(node: Node, ctx: &Ctx, h: &mut CanonHasher) {
    if h.is_skipped() {
        return;
    }
    let kind = node.kind();
    match kind {
        "comment" | "newline" | "indent" | "dedent" | "string_content" | "string_start"
        | "string_end" | "escape_sequence" => return,
        "identifier" => {
            h.tok_ident(node_text(node, ctx.src));
            return;
        }
        "attribute" => {
            if let Some(obj) = node.child_by_field_name("object") {
                tokenize_node(obj, ctx, h);
            }
            h.tok_punct(".");
            if let Some(attr) = node.child_by_field_name("attribute") {
                h.tok_member(node_text(attr, ctx.src));
            }
            return;
        }
        "call" => {
            if let Some(f) = node.child_by_field_name("function") {
                tokenize_node(f, ctx, h);
            }
            h.tok_punct("(");
            if let Some(args) = node.child_by_field_name("arguments") {
                tokenize_children(args, ctx, h);
            }
            h.tok_punct(")");
            return;
        }
        "string" => {
            let t = node_text(node, ctx.src);
            let inner = strip_string_prefix(t);
            h.tok_literal(inner);
            return;
        }
        "concatenated_string" => {
            let t = node_text(node, ctx.src);
            h.tok_literal(t.trim());
            return;
        }
        "integer" | "float" => {
            h.tok_literal(&crate::clone_hash::normalize_number(node_text(
                node, ctx.src,
            )));
            return;
        }
        "true" | "false" | "none" => {
            h.tok_literal(kind);
            return;
        }
        "keyword_argument" => {
            if let Some(n) = node.child_by_field_name("name") {
                h.tok_member(node_text(n, ctx.src));
            }
            h.tok_operator("=");
            if let Some(v) = node.child_by_field_name("value") {
                tokenize_node(v, ctx, h);
            }
            return;
        }
        "typed_parameter" | "typed_default_parameter" | "default_parameter" => {
            for cc in named_children(node) {
                if cc.kind() == "identifier" {
                    h.tok_bound(node_text(cc, ctx.src));
                    return;
                }
            }
            return;
        }
        "function_definition" => {
            let mut inner = CanonHasher::new();
            if let Some(p) = node.child_by_field_name("parameters") {
                bind_parameters(p, ctx.src, &mut inner);
            }
            if let Some(b) = node.child_by_field_name("body") {
                bind_locals(b, ctx.src, &mut inner);
                tokenize_node(b, ctx, &mut inner);
            }
            h.tok_keyword("def");
            emit_nested(h, &inner);
            return;
        }
        "lambda" => {
            let mut inner = CanonHasher::new();
            if let Some(p) = node.child_by_field_name("parameters") {
                bind_parameters(p, ctx.src, &mut inner);
            }
            if let Some(b) = node.child_by_field_name("body") {
                tokenize_node(b, ctx, &mut inner);
            }
            h.tok_keyword("lambda");
            emit_nested(h, &inner);
            return;
        }
        "list" | "list_comprehension" | "list_pattern" => {
            h.tok_punct("[");
            tokenize_children(node, ctx, h);
            h.tok_punct("]");
            return;
        }
        "dictionary" | "dictionary_comprehension" | "set" | "set_comprehension" => {
            h.tok_punct("{");
            tokenize_children(node, ctx, h);
            h.tok_punct("}");
            return;
        }
        "tuple"
        | "tuple_pattern"
        | "parenthesized_expression"
        | "parameters"
        | "argument_list"
        | "pattern_list"
        | "expression_list"
        | "generator_expression"
        | "lambda_parameters" => {
            h.tok_punct("(");
            tokenize_children(node, ctx, h);
            h.tok_punct(")");
            return;
        }
        "dotted_name" => {
            // Preserved as a free name (e.g. module path in an import).
            h.tok_free(&node_text(node, ctx.src).replace(' ', ""));
            return;
        }
        "block" | "module" => {
            tokenize_children(node, ctx, h);
            return;
        }
        _ => {}
    }
    tokenize_children(node, ctx, h);
}

fn emit_nested(h: &mut CanonHasher, inner: &CanonHasher) {
    if let Some(entry) = inner.finish("nested", "nested") {
        if entry.skip_reason.is_some() {
            h.skip("nested scope could not be normalized");
        }
        h.tok_keyword(&format!("scope:{}:{}", entry.tokens, entry.hash));
    }
}

fn tokenize_children(node: Node, ctx: &Ctx, h: &mut CanonHasher) {
    let mut cursor = node.walk();
    for c in node.children(&mut cursor) {
        let kind = c.kind();
        if matches!(
            kind,
            "comment"
                | "newline"
                | "indent"
                | "dedent"
                | "string_content"
                | "string_start"
                | "string_end"
                | "escape_sequence"
        ) {
            continue;
        }
        if c.is_named() {
            tokenize_node(c, ctx, h);
        } else {
            let t = node_text(c, ctx.src);
            if t.is_empty() || t == "_" {
                continue;
            }
            match t {
                "(" | ")" | "{" | "}" | "[" | "]" | "," | ";" | ":" | "." => h.tok_punct(t),
                _ => {
                    if is_python_keyword(t) {
                        h.tok_keyword(t);
                    } else {
                        h.tok_operator(t);
                    }
                }
            }
        }
        if h.is_skipped() {
            return;
        }
    }
}

fn strip_string_prefix(t: &str) -> &str {
    let idx = t.find(['\'', '"']).unwrap_or(0);
    &t[idx..]
}

fn is_python_keyword(t: &str) -> bool {
    matches!(
        t,
        "if" | "elif"
            | "else"
            | "for"
            | "while"
            | "try"
            | "except"
            | "finally"
            | "with"
            | "as"
            | "def"
            | "class"
            | "return"
            | "yield"
            | "raise"
            | "assert"
            | "pass"
            | "break"
            | "continue"
            | "import"
            | "from"
            | "in"
            | "is"
            | "not"
            | "and"
            | "or"
            | "lambda"
            | "await"
            | "async"
            | "global"
            | "nonlocal"
            | "del"
    )
}

trait IntoIfNonEmpty {
    fn into_if_nonempty(self) -> Option<String>;
}
impl IntoIfNonEmpty for String {
    fn into_if_nonempty(self) -> Option<String> {
        if self.is_empty() {
            None
        } else {
            Some(self)
        }
    }
}

/// Parse a Python snippet in path `snippet.py` (test helper) or a real file.
pub fn parse_python(path: &str, src: &str) -> Result<ParsedTs, String> {
    parse_file(path, src, Language::Python)
}
