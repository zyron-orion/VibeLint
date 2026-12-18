//! Go adapter (tree-sitter-go): package clause, imports, functions, methods,
//! receivers, interfaces, complexity, canonical clone hashing and references.
//!
//! Complexity counts:
//! * `if` (including `else if`, which is an `if_statement` inside `else`)
//! * `for` (including range loops), `select` (receive cases count per `case`,
//!   `default` does not) and every non-`default` `case` / `comm_case`
//! * every `&&` / `||` binary operator
//! * `go` statements and `defer` statements are not branches
//!
//! Function literal bodies are excluded from the enclosing function.

use super::{parse_file, ParsedTs, RefOcc};
use crate::clone_hash::hasher::CanonHasher;
use crate::langs::ModuleEdge;
use crate::model::*;
use crate::text::LineIndex;
use crate::treesitter::{field, function_fact, named_children, node_text};
use tree_sitter::Node;

pub fn extract(path: &str, src: &str, root: Node, out: &mut ParsedTs) -> Result<(), String> {
    let idx = LineIndex::new(src);
    let mut package_name = String::new();
    for c in named_children(root) {
        if c.kind() == "package_clause" {
            if let Some(id) = field(c, "name").or_else(|| c.named_child(0)) {
                package_name = node_text(id, src).to_string();
            }
        }
    }
    out.facts.module = package_name.clone();
    out.extras.module_identity = package_name.clone();
    let mut ctx = Ctx {
        path,
        src,
        idx: &idx,
        out,
        package_name: package_name.clone(),
    };
    for c in named_children(root) {
        match c.kind() {
            "import_declaration" => {
                handle_import(&mut ctx, c);
                collect_refs_node(&mut ctx, c);
            }
            "function_declaration" | "method_declaration" => {
                handle_func(&mut ctx, c);
            }
            "type_declaration" => {
                handle_type_decl(&mut ctx, c);
                collect_refs_node(&mut ctx, c);
            }
            "var_declaration"
            | "const_declaration"
            | "init"
            | "block"
            | "expression_statement"
            | "short_var_declaration"
            | "assignment_statement"
            | "comment" => {
                collect_refs_node(&mut ctx, c);
            }
            _ => collect_refs_node(&mut ctx, c),
        }
    }
    // Interface method names and embedded types collected in handle_type_decl.
    Ok(())
}

struct Ctx<'a> {
    path: &'a str,
    src: &'a str,
    idx: &'a LineIndex,
    out: &'a mut ParsedTs,
    package_name: String,
}

fn handle_import(ctx: &mut Ctx, node: Node) {
    let mut specs = Vec::new();
    for c in named_children(node) {
        if c.kind() == "import_spec" {
            specs.push(c);
        } else if c.kind() == "import_spec_list" {
            for cc in named_children(c) {
                if cc.kind() == "import_spec" {
                    specs.push(cc);
                }
            }
        }
    }
    for spec in specs {
        let raw = field(spec, "path")
            .map(|p| node_text(p, ctx.src).to_string())
            .unwrap_or_default();
        let path_val = raw.trim_matches(|c| c == '"' || c == '`').to_string();
        let alias_kind = spec.named_child(0).map(|n| n.kind()).unwrap_or("");
        let alias = field(spec, "name").map(|n| node_text(n, ctx.src).to_string());
        let (is_blank, is_dot) = (alias_kind == "blank_identifier", alias_kind == "dot");
        let _ = alias;
        let pos = ctx.idx.position(ctx.src, spec.start_byte() as u32);
        ctx.out.extras.edges.push(ModuleEdge {
            specifier: path_val.clone(),
            runtime: true,
            glob: is_dot,
            line: pos.line,
            column: pos.column,
            names: Vec::new(),
            is_package: true,
            relative_level: 0,
        });
        let _ = is_blank;
    }
}

fn handle_func(ctx: &mut Ctx, node: Node) {
    let name_node = field(node, "name");
    let name = name_node
        .map(|n| node_text(n, ctx.src).to_string())
        .unwrap_or_default();
    let body = field(node, "body");
    let (body_start, body_end) = match body {
        Some(b) => (b.start_byte(), b.end_byte()),
        None => (node.start_byte(), node.end_byte()),
    };
    let name_offset = name_node
        .map(|n| n.start_byte())
        .unwrap_or(node.start_byte());
    let receiver = field(node, "receiver").map(|r| receiver_type(r, ctx.src));
    let (mut cyclomatic, clone) = match body {
        Some(b) => {
            let cyc = 1 + count_complexity(b, ctx.src);
            (cyc, tokenize_function(ctx, node, b, &name))
        }
        None => (1, None),
    };
    if cyclomatic == 0 {
        cyclomatic = 1;
    }
    let exported = name
        .chars()
        .next()
        .map(|c| c.is_uppercase())
        .unwrap_or(false);
    let qualified = match &receiver {
        Some(recv) => format!("({recv}).{name}"),
        None => format!("{}.{}", ctx.package_name, name),
    };
    let scope = format!("{}.{}", ctx.package_name, qualified);
    let fact = function_fact(
        name.clone(),
        scope,
        ctx.idx,
        ctx.src,
        node.start_byte(),
        cyclomatic,
        clone,
    );
    ctx.out.facts.functions.push(fact);
    let pos = ctx.idx.position(ctx.src, node.start_byte() as u32);
    let mut protected = false;
    let mut reason = None;
    if receiver.is_none() && name == "init" {
        protected = true;
        reason = Some("Go `init` function runs automatically".to_string());
    }
    if receiver.is_none() && name == "main" && ctx.package_name == "main" {
        protected = true;
        reason = Some("Go `main` entry point".to_string());
    }
    if receiver.is_none()
        && (name.starts_with("Test")
            || name.starts_with("Benchmark")
            || name.starts_with("Fuzz")
            || name.starts_with("Example"))
        && ctx.path.ends_with("_test.go")
    {
        protected = true;
        reason = Some("Go test/benchmark entry point".to_string());
    }
    if name == "_" {
        protected = true;
        reason = Some("blank identifier".to_string());
    }
    let def = CallableDef {
        name: name.clone(),
        qualified: qualified.clone(),
        owner: receiver.clone(),
        exported,
        private_owner_scoped: false,
        is_static: receiver.is_none(),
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
    ctx.out.extras.callables.push(def);
    let _ = body_start;
    if let Some(b) = body {
        // Collect references in the body (for all callables' names).
        collect_refs_node(ctx, b);
        // Nested function literals: collect their own references too (already
        // covered by the recursive walk); no named callable is created.
    }
}

fn receiver_type(receiver: Node, src: &str) -> String {
    let mut text = node_text(receiver, src).trim().to_string();
    // Strip the parameter name: `(s *Server)` → `*Server`; `(Server)` → `Server`.
    if let (Some(l), Some(r)) = (text.find('('), text.rfind(')')) {
        let inner = text[l + 1..r].trim().to_string();
        let parts: Vec<&str> = inner.split_whitespace().collect();
        text = if parts.len() >= 2 {
            parts[1..].join(" ")
        } else {
            inner
        };
    }
    text = text
        .trim_start_matches('*')
        .trim_start_matches('(')
        .trim_end_matches(')')
        .to_string();
    // Generic receiver `Box[T]` → `Box`.
    if let Some(i) = text.find('[') {
        text.truncate(i);
    }
    text
}

fn handle_type_decl(ctx: &mut Ctx, node: Node) {
    // type Foo struct {...} / type Bar interface { M() } — methods declared in
    // interfaces are protected: an interface method name can be satisfied by
    // any implementing type.
    for c in named_children(node) {
        if c.kind() != "type_spec" {
            continue;
        }
        let type_name = field(c, "name")
            .map(|n| node_text(n, ctx.src).to_string())
            .unwrap_or_default();
        let ty = field(c, "type");
        let Some(ty) = ty else { continue };
        match ty.kind() {
            "interface_type" => {
                // Interface methods: record as protected callables named so that
                // any same-named method on a type is protected too.
                let mut methods = Vec::new();
                collect_interface_methods(ty, ctx.src, &mut methods);
                for n in &methods {
                    ctx.out.extras.exported_names.push(format!("iface:{n}"));
                }
                // Embedded interface names are references.
                let _ = &type_name;
            }
            "struct_type" => {
                // Embedded fields (anonymous fields) are declarations.
            }
            _ => {}
        }
    }
}

fn collect_interface_methods(node: Node, src: &str, out: &mut Vec<String>) {
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        if n.kind() == "method_elem" || n.kind() == "method_spec" {
            if let Some(name) = field(n, "name") {
                out.push(node_text(name, src).to_string());
            }
            continue;
        }
        for c in named_children(n) {
            stack.push(c);
        }
    }
}

fn collect_refs_node(ctx: &mut Ctx, root: Node) {
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        match n.kind() {
            "selector_expression" => {
                let obj = field(n, "operand").map(|o| node_text(o, ctx.src).trim().to_string());
                if let Some(f) = field(n, "field") {
                    let text = node_text(f, ctx.src);
                    let pos = ctx.idx.position(ctx.src, f.start_byte() as u32);
                    ctx.out.extras.refs.push(RefOcc {
                        name: text.to_string(),
                        line: pos.line,
                        column: pos.column,
                        offset: f.start_byte(),
                        receiver: obj.clone(),
                        plain: false,
                    });
                }
                if let Some(o) = field(n, "operand") {
                    stack.push(o);
                }
                continue;
            }
            "field_identifier" | "package_identifier" | "type_identifier" => {
                // Only reached outside selector/declaration contexts (e.g. in
                // composite literals as type names); treat as plain.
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
            "comment" | "interpreted_string_literal" | "raw_string_literal" => continue,
            "import_spec" => {
                if let Some(path) = field(n, "path") {
                    let _ = path;
                }
                continue;
            }
            "function_declaration" | "method_declaration" => {
                // The name is a declaration, not a reference; visit signature
                // types (references) and the body.
                for fld in ["receiver", "parameters", "result"] {
                    if let Some(x) = field(n, fld) {
                        stack.push(x);
                    }
                }
                if let Some(b) = field(n, "body") {
                    stack.push(b);
                }
                continue;
            }
            "type_spec" => {
                // Type names are declarations; the underlying type is visited
                // by the type_declaration walker separately.
                continue;
            }
            _ => {}
        }
        for c in named_children(n) {
            stack.push(c);
        }
    }
}

// ---------------------------------------------------------------------------
// Complexity
// ---------------------------------------------------------------------------

pub fn count_complexity(root: Node, src: &str) -> u32 {
    let mut count = 0u32;
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        let kind = n.kind();
        if kind == "func_literal" && n.id() != root.id() {
            continue;
        }
        match kind {
            "if_statement" | "for_statement" | "expression_case" | "type_case"
            | "communication_case" => {
                count += 1;
            }
            "binary_expression" => {
                let ops = crate::treesitter::children_of_kind(n, "&&")
                    .into_iter()
                    .chain(crate::treesitter::children_of_kind(n, "||"))
                    .count();
                count += ops as u32;
            }
            _ => {}
        }
        let _ = src;
        let mut cursor = n.walk();
        for c in n.named_children(&mut cursor) {
            stack.push(c);
        }
    }
    count
}

// ---------------------------------------------------------------------------
// Canonical tokens (DUP001)
// ---------------------------------------------------------------------------

fn tokenize_function(ctx: &Ctx, node: Node, body: Node, _name: &str) -> Option<CloneEntry> {
    let scope = ctx.out.facts.path.clone();
    let mut h = CanonHasher::new();
    if let Some(p) = field(node, "receiver") {
        bind_params(p, ctx.src, &mut h);
    }
    if let Some(p) = field(node, "parameters") {
        bind_params(p, ctx.src, &mut h);
    }
    bind_locals(body, ctx.src, &mut h);
    tokenize_node(body, ctx, &mut h);
    h.finish(_name, &scope)
}

fn bind_params(params: Node, src: &str, h: &mut CanonHasher) {
    // parameter_declaration: name(s) type; variadic_parameter_declaration.
    for c in named_children(params) {
        if c.kind() == "parameter_declaration" {
            let mut found = false;
            for cc in named_children(c) {
                if cc.kind() == "identifier" {
                    h.bind(node_text(cc, src));
                    found = true;
                } else if found {
                    break;
                }
            }
        }
    }
}

fn bind_locals(body: Node, src: &str, h: &mut CanonHasher) {
    let mut stack = vec![body];
    while let Some(n) = stack.pop() {
        if n.kind() == "func_literal" {
            continue;
        }
        match n.kind() {
            "short_var_declaration" => {
                if let Some(left) = field(n, "left") {
                    bind_expr_names(left, src, h);
                }
                if let Some(right) = field(n, "right") {
                    stack.push(right);
                }
            }
            "var_declaration" | "const_declaration" => {
                for c in named_children(n) {
                    if c.kind() == "var_spec" || c.kind() == "const_spec" {
                        if let Some(name) = field(c, "name") {
                            h.bind(node_text(name, src));
                        }
                        if let Some(v) = field(c, "value") {
                            stack.push(v);
                        }
                    } else {
                        stack.push(c);
                    }
                }
            }
            "range_clause" => {
                if let Some(left) = field(n, "left") {
                    bind_expr_names(left, src, h);
                }
                if let Some(right) = field(n, "right") {
                    stack.push(right);
                }
            }
            "for_statement" => {
                for c in named_children(n) {
                    stack.push(c);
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

fn bind_expr_names(node: Node, src: &str, h: &mut CanonHasher) {
    match node.kind() {
        "identifier" => h.bind(node_text(node, src)),
        _ => {
            for c in named_children(node) {
                bind_expr_names(c, src, h);
            }
        }
    }
}

fn tokenize_node(node: Node, ctx: &Ctx, h: &mut CanonHasher) {
    if h.is_skipped() {
        return;
    }
    match node.kind() {
        "comment" => return,
        "identifier" => {
            h.tok_ident(node_text(node, ctx.src));
            return;
        }
        "selector_expression" => {
            if let Some(o) = field(node, "operand") {
                tokenize_node(o, ctx, h);
            }
            h.tok_punct(".");
            if let Some(f) = field(node, "field") {
                h.tok_member(node_text(f, ctx.src));
            }
            return;
        }
        "interpreted_string_literal" | "raw_string_literal" => {
            let t = node_text(node, ctx.src);
            h.tok_literal(t.trim_matches(|c| c == '"' || c == '`'));
            return;
        }
        "rune_literal" => {
            h.tok_literal(node_text(node, ctx.src));
            return;
        }
        "int_literal" | "float_literal" | "imaginary_literal" => {
            h.tok_literal(&normalize_go_number(node_text(node, ctx.src)));
            return;
        }
        "true" | "false" | "nil" | "iota" => {
            h.tok_literal(node.kind());
            return;
        }
        "field_identifier" | "type_identifier" | "package_identifier" => {
            h.tok_free(node_text(node, ctx.src));
            return;
        }
        "func_literal" => {
            let mut inner = CanonHasher::new();
            if let Some(p) = field(node, "parameters") {
                bind_params(p, ctx.src, &mut inner);
            }
            if let Some(b) = field(node, "body") {
                bind_locals(b, ctx.src, &mut inner);
                tokenize_node(b, ctx, &mut inner);
            }
            h.tok_keyword("func");
            if let Some(entry) = inner.finish("literal", "literal") {
                if entry.skip_reason.is_some() {
                    h.skip("function literal could not be normalized");
                }
                h.tok_keyword(&format!("func:{}:{}", entry.tokens, entry.hash));
            }
            return;
        }
        "parameter_list" | "argument_list" | "expression_list" | "type_parameter_list" => {
            h.tok_punct("(");
            tokenize_children(node, ctx, h);
            h.tok_punct(")");
            return;
        }
        "block" => {
            h.tok_punct("{");
            tokenize_children(node, ctx, h);
            h.tok_punct("}");
            return;
        }
        "composite_literal" => {
            tokenize_children(node, ctx, h);
            return;
        }
        _ => {}
    }
    tokenize_children(node, ctx, h);
}

fn tokenize_children(node: Node, ctx: &Ctx, h: &mut CanonHasher) {
    let mut cursor = node.walk();
    for c in node.children(&mut cursor) {
        let kind = c.kind();
        if matches!(kind, "comment") {
            continue;
        }
        if c.is_named() {
            tokenize_node(c, ctx, h);
        } else {
            let t = node_text(c, ctx.src);
            if t.is_empty() {
                continue;
            }
            match t {
                "(" | ")" | "{" | "}" | "[" | "]" | "," | ";" | ":" | "." => h.tok_punct(t),
                _ => {
                    if is_go_keyword(t) {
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

fn normalize_go_number(raw: &str) -> String {
    let s = raw.replace('_', "");
    if let Some(rest) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        if let Ok(v) = u128::from_str_radix(rest, 16) {
            return v.to_string();
        }
    }
    crate::clone_hash::normalize_number(&s)
}

fn is_go_keyword(t: &str) -> bool {
    matches!(
        t,
        "break"
            | "case"
            | "chan"
            | "const"
            | "continue"
            | "default"
            | "defer"
            | "else"
            | "fallthrough"
            | "for"
            | "func"
            | "go"
            | "goto"
            | "if"
            | "import"
            | "interface"
            | "map"
            | "package"
            | "range"
            | "return"
            | "select"
            | "struct"
            | "switch"
            | "type"
            | "var"
    )
}

/// Parse a Go file .
pub fn parse_go(path: &str, src: &str) -> Result<ParsedTs, String> {
    parse_file(path, src, Language::Go)
}
