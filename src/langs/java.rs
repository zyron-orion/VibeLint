//! Java adapter (tree-sitter-java): classes, records, enums, interfaces,
//! nested types, methods, constructors, lambdas, method references,
//! annotations, complexity, canonical clone hashing and references.

use super::{parse_file, ParsedTs, RefOcc};
use crate::clone_hash::hasher::CanonHasher;
use crate::langs::ModuleEdge;
use crate::model::*;
use crate::text::LineIndex;
use crate::treesitter::{children_of_kind, field, function_fact, named_children, node_text};
use tree_sitter::Node;

pub fn extract(path: &str, src: &str, root: Node, out: &mut ParsedTs) -> Result<(), String> {
    let idx = LineIndex::new(src);
    let package = package_name(root, src);
    out.extras.module_identity = package.clone();
    let mut ctx = Ctx {
        path,
        src,
        idx: &idx,
        out,
        package,
    };
    let mut entries = Vec::new();
    collect_toplevel(root, &mut ctx, &mut entries);
    Ok(())
}

struct Ctx<'a> {
    #[allow(dead_code)]
    path: &'a str,
    src: &'a str,
    idx: &'a LineIndex,
    out: &'a mut ParsedTs,
    package: String,
}

fn package_name(root: Node, src: &str) -> String {
    for c in named_children(root) {
        if c.kind() == "package_declaration" {
            for cc in named_children(c) {
                if cc.kind() == "scoped_identifier" || cc.kind() == "identifier" {
                    return node_text(cc, src).to_string();
                }
            }
        }
    }
    String::new()
}

fn collect_toplevel(root: Node, ctx: &mut Ctx, _entries: &mut Vec<String>) {
    for c in named_children(root) {
        match c.kind() {
            "import_declaration" => {
                handle_import(ctx, c);
            }
            "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "annotation_type_declaration" => {
                handle_type(ctx, c, &[]);
            }
            _ => {
                collect_refs_node(ctx, c);
            }
        }
    }
}

fn handle_import(ctx: &mut Ctx, node: Node) {
    // Named children: one `scoped_identifier`/`identifier` for single-type and
    // wildcard imports; for `import static pkg.Cls.member;` the type is the
    // first named child and the member is the second.
    let named: Vec<Node> = named_children(node)
        .into_iter()
        .filter(|c| matches!(c.kind(), "scoped_identifier" | "identifier"))
        .collect();
    let mut wildcard = false;
    let mut cursor = node.walk();
    for c in node.named_children(&mut cursor) {
        if c.kind() == "asterisk" {
            wildcard = true;
        }
    }
    if named.is_empty() {
        return;
    }
    let text = node_text(named[0], ctx.src).to_string();
    if text.is_empty() {
        return;
    }
    let pos = ctx.idx.position(ctx.src, node.start_byte() as u32);
    let (spec, names) = if wildcard {
        // `import pkg.*;` or `import static pkg.Cls.*;`: the type/package path.
        (text.clone(), Vec::new())
    } else if named.len() >= 2 {
        // `import static pkg.Cls.member;`: depends on the type (or enclosing
        // type) that owns `member`.
        let member = node_text(named[1], ctx.src).to_string();
        let owner = text
            .rsplit_once('.')
            .map(|(p, _)| p.to_string())
            .unwrap_or_else(|| text.clone());
        (owner, vec![member])
    } else if let Some((pkg, class)) = text.rsplit_once('.') {
        (pkg.to_string(), vec![class.to_string()])
    } else {
        (String::new(), vec![text.clone()])
    };
    ctx.out.extras.edges.push(ModuleEdge {
        specifier: spec,
        runtime: true,
        glob: wildcard,
        line: pos.line,
        column: pos.column,
        names,
        is_package: true,
        relative_level: 0,
    });
}

/// Walk a type declaration and its nested members.
fn handle_type(ctx: &mut Ctx, node: Node, outer: &[String]) {
    let name = field(node, "name")
        .map(|n| node_text(n, ctx.src).to_string())
        .unwrap_or_default();
    let is_interface = matches!(
        node.kind(),
        "interface_declaration" | "annotation_type_declaration"
    );
    let owner_path = if outer.is_empty() {
        name.clone()
    } else {
        format!("{}.{}", outer.join("."), name)
    };
    // Type-level annotations, modifier and supertypes are references.
    if let Some(m) = field(node, "modifiers") {
        let _ = m;
    }
    for fld in [
        "superclass",
        "interfaces",
        "type_parameters",
        "permits",
        "parameters",
    ] {
        if let Some(x) = field(node, fld) {
            collect_refs_node(ctx, x);
        }
    }
    let exported_type = node
        .child_by_field_name("modifiers")
        .map(|m| has_modifier(m, ctx.src, "public"))
        .unwrap_or(false);
    // Enum constants and record components are public API names.
    let mut exported_names = Vec::new();
    if node.kind() == "enum_declaration" {
        if let Some(body) = field(node, "body") {
            for ec in named_children(body) {
                if ec.kind() == "enum_constant" {
                    if let Some(n) = field(ec, "name") {
                        exported_names.push(format!("{}::{}", owner_path, node_text(n, ctx.src)));
                    }
                }
            }
        }
    }
    if node.kind() == "record_declaration" {
        if let Some(p) = field(node, "parameters") {
            for fp in named_children(p) {
                if fp.kind() == "formal_parameter" {
                    if let Some(n) = field(fp, "name") {
                        let t = node_text(n, ctx.src).to_string();
                        exported_names.push(t.clone());
                        let _ = t;
                    }
                }
            }
        }
    }
    for n in exported_names {
        let _ = n;
    }
    let body = field(node, "body");
    if let Some(body) = body {
        let mut members: Vec<Node> = named_children(body);
        // Java allows body-less member declarations only in interfaces; still
        // inspect enum bodies which contain enum_constant children.
        for m in members.drain(..) {
            match m.kind() {
                "method_declaration"
                | "constructor_declaration"
                | "compact_constructor_declaration"
                | "annotation_type_element_declaration" => {
                    handle_method(ctx, m, &owner_path, is_interface, exported_type);
                }
                "field_declaration" | "constant_declaration" => {
                    collect_refs_node(ctx, m);
                }
                "enum_constant" | "enum_body_declarations" => {
                    if m.kind() == "enum_body_declarations" {
                        for cc in named_children(m) {
                            match cc.kind() {
                                "method_declaration" | "constructor_declaration" => {
                                    handle_method(ctx, cc, &owner_path, false, true);
                                }
                                _ => collect_refs_node(ctx, cc),
                            }
                        }
                    } else {
                        collect_refs_node(ctx, m);
                    }
                }
                "class_declaration"
                | "interface_declaration"
                | "enum_declaration"
                | "record_declaration" => {
                    let mut nested = outer.to_vec();
                    nested.push(name.clone());
                    handle_type(ctx, m, &nested);
                }
                "static_initializer" | "block" => {
                    collect_refs_node(ctx, m);
                }
                _ => collect_refs_node(ctx, m),
            }
        }
    }
}

fn modifiers_node(node: Node) -> Option<Node> {
    // Modifiers are usually the first child (named `modifiers`).
    let mut cursor = node.walk();
    let result = node.children(&mut cursor).find(|c| c.kind() == "modifiers");
    result
}

fn has_modifier(modifiers: Node, src: &str, want: &str) -> bool {
    let mut cursor = modifiers.walk();
    for c in modifiers.children(&mut cursor) {
        if !c.is_named() && node_text(c, src) == want {
            return true;
        }
    }
    false
}

fn annotation_names(modifiers: Node, src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for a in named_children(modifiers) {
        if a.kind() == "annotation" || a.kind() == "marker_annotation" {
            if let Some(n) = field(a, "name") {
                out.push(node_text(n, src).to_string());
            }
        }
    }
    out
}

fn handle_method(ctx: &mut Ctx, node: Node, owner: &str, is_interface: bool, _type_exported: bool) {
    let name = field(node, "name")
        .map(|n| node_text(n, ctx.src).to_string())
        .unwrap_or_default();
    let body = field(node, "body");
    let modifiers = modifiers_node(node);
    let annotations = modifiers
        .map(|m| annotation_names(m, ctx.src))
        .unwrap_or_default();
    let is_public = modifiers
        .map(|m| has_modifier(m, ctx.src, "public"))
        .unwrap_or(false);
    let is_private = modifiers
        .map(|m| has_modifier(m, ctx.src, "private"))
        .unwrap_or(false)
        || (node.kind() == "compact_constructor_declaration" && !is_public);
    let is_static = modifiers
        .map(|m| has_modifier(m, ctx.src, "static"))
        .unwrap_or(false);
    let is_ctor = matches!(
        node.kind(),
        "constructor_declaration" | "compact_constructor_declaration"
    );
    let is_annotation_element = node.kind() == "annotation_type_element_declaration";
    let (line, column) = {
        let pos = ctx.idx.position(ctx.src, node.start_byte() as u32);
        (pos.line, pos.column)
    };
    let name_node = field(node, "name");
    let name_offset = name_node
        .map(|n| n.start_byte())
        .unwrap_or(node.start_byte());
    let (body_start, body_end) = match body {
        Some(b) => (b.start_byte(), b.end_byte()),
        None => (node.start_byte(), node.end_byte()),
    };
    let qualified = if is_ctor {
        format!("{owner}#<init>")
    } else {
        format!("{owner}#{name}")
    };
    let pkg = &ctx.package;
    let scope = if pkg.is_empty() {
        qualified.clone()
    } else {
        format!("{pkg}.{qualified}")
    };
    let display_name = if is_ctor {
        name.clone()
    } else if is_annotation_element {
        format!("{name}()")
    } else {
        name.clone()
    };
    let (cyclomatic, clone) = match body {
        Some(b) => {
            let cyc = 1 + count_complexity(b, ctx.src);
            (cyc, tokenize_function(ctx, node, b, &display_name, &scope))
        }
        None => (1, None),
    };
    let fact = function_fact(
        display_name.clone(),
        scope.clone(),
        ctx.idx,
        ctx.src,
        node.start_byte(),
        cyclomatic,
        clone,
    );
    ctx.out.facts.functions.push(fact);
    let mut protected = is_ctor || is_annotation_element;
    let mut reason = if is_ctor {
        Some("constructor".to_string())
    } else if is_annotation_element {
        Some("annotation element".to_string())
    } else {
        None
    };
    // Modifiers / annotations.
    let mod_text = modifiers.map(|m| node_text(m, ctx.src)).unwrap_or("");
    if mod_text.contains("abstract") && body.is_none() {
        protected = true;
        reason.get_or_insert_with(|| "abstract method (overridden by subclasses)".to_string());
    }
    if mod_text.contains("native") {
        protected = true;
        reason.get_or_insert_with(|| "native method".to_string());
    }
    if is_static && name == "main" && is_public {
        protected = true;
        reason = Some("public static void main entry point".to_string());
    }
    for a in &annotations {
        let short = a.rsplit('.').next().unwrap_or(a);
        if matches!(
            short,
            "Test"
                | "ParameterizedTest"
                | "RepeatedTest"
                | "TestFactory"
                | "TestTemplate"
                | "BeforeEach"
                | "AfterEach"
                | "BeforeAll"
                | "AfterAll"
                | "Before"
                | "After"
                | "BeforeClass"
                | "AfterClass"
                | "Override"
                | "Bean"
                | "Component"
                | "Service"
                | "Repository"
                | "Controller"
                | "RestController"
                | "Configuration"
                | "Scheduled"
                | "EventListener"
                | "PostConstruct"
                | "PreDestroy"
                | "Autowired"
                | "Inject"
                | "Provides"
                | "OnMessage"
                | "OnOpen"
                | "OnClose"
                | "OnError"
        ) {
            protected = true;
            reason = Some(format!("annotated with `@{short}`"));
            break;
        }
    }
    // Interface methods (default/static/abstract) are part of a contract.
    if is_interface && !is_static && !is_private {
        protected = true;
        reason.get_or_insert_with(|| "interface method (contract)".to_string());
    }
    // Methods that override an Object method are called through the object.
    if matches!(
        name.as_str(),
        "toString"
            | "equals"
            | "hashCode"
            | "compareTo"
            | "compare"
            | "clone"
            | "finalize"
            | "close"
            | "run"
            | "call"
    ) {
        // Only guard conventional override names when the method actually
        // takes the canonical signature; conservatively guard them all.
        protected = true;
        reason.get_or_insert_with(|| "conventional override/contract method name".to_string());
    }
    if annotations.iter().any(|a| a == "Override") {
        protected = true;
        reason = Some("annotated with `@Override`".to_string());
    }
    // Package-private / protected methods on public types could be overridden
    // or called from other classes in the package: only private methods are
    // dead-code candidates.
    let candidate_visibility = is_private && !is_interface && !is_ctor;
    if !is_private && !is_interface {
        protected = true;
        reason.get_or_insert_with(|| {
            "non-private method (may be called or overridden from other classes)".to_string()
        });
    }
    let _ = (_type_exported, is_static);
    let def = CallableDef {
        name: display_name.clone(),
        qualified: qualified.clone(),
        owner: Some(owner.to_string()),
        exported: is_public || !is_private,
        private_owner_scoped: candidate_visibility,
        is_static,
        line,
        column,
        body_start_byte: body_start,
        body_end_byte: body_end,
        name_offset,
        refs_in_file: Vec::new(),
        qualified_refs: 0,
        protected,
        protected_reason: reason,
    };
    ctx.out.extras.callables.push(def);
    if let Some(b) = body {
        collect_refs_node(ctx, b);
    }
}

fn collect_refs_node(ctx: &mut Ctx, root: Node) {
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        match n.kind() {
            "method_invocation" => {
                let obj = field(n, "object").map(|o| node_text(o, ctx.src).trim().to_string());
                if let Some(name) = field(n, "name") {
                    let pos = ctx.idx.position(ctx.src, name.start_byte() as u32);
                    ctx.out.extras.refs.push(RefOcc {
                        name: node_text(name, ctx.src).to_string(),
                        line: pos.line,
                        column: pos.column,
                        offset: name.start_byte(),
                        receiver: obj.clone(),
                        plain: false,
                    });
                }
                if let Some(o) = field(n, "object") {
                    stack.push(o);
                }
                if let Some(a) = field(n, "arguments") {
                    stack.push(a);
                }
                for ta in children_of_kind(n, "type_arguments") {
                    stack.push(ta);
                }
                continue;
            }
            "field_access" => {
                let obj = field(n, "object").map(|o| node_text(o, ctx.src).trim().to_string());
                if let Some(f) = field(n, "field") {
                    let pos = ctx.idx.position(ctx.src, f.start_byte() as u32);
                    ctx.out.extras.refs.push(RefOcc {
                        name: node_text(f, ctx.src).to_string(),
                        line: pos.line,
                        column: pos.column,
                        offset: f.start_byte(),
                        receiver: obj.clone(),
                        plain: false,
                    });
                }
                if let Some(o) = field(n, "object") {
                    stack.push(o);
                }
                continue;
            }
            "method_reference" => {
                // `Type::method` / `obj::method`
                let mut parts: Vec<Node> = Vec::new();
                let mut cursor = n.walk();
                for c in n.children(&mut cursor) {
                    if c.is_named() {
                        parts.push(c);
                    }
                }
                // The last named child is the method name (if identifier).
                if let Some(last) = parts.last() {
                    let pos = ctx.idx.position(ctx.src, last.start_byte() as u32);
                    let recv = parts
                        .first()
                        .filter(|_| parts.len() >= 2)
                        .map(|p| node_text(*p, ctx.src).trim().to_string());
                    ctx.out.extras.refs.push(RefOcc {
                        name: node_text(*last, ctx.src).to_string(),
                        line: pos.line,
                        column: pos.column,
                        offset: last.start_byte(),
                        receiver: recv,
                        plain: parts.len() < 2,
                    });
                }
                for p in parts.iter().take(parts.len().saturating_sub(1)) {
                    stack.push(*p);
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
            "type_identifier" => {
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
            "line_comment" | "block_comment" | "string_literal" | "character_literal" => continue,
            "method_declaration"
            | "constructor_declaration"
            | "compact_constructor_declaration" => {
                // Names are declarations; the body holds references.
                if let Some(b) = field(n, "body") {
                    stack.push(b);
                }
                if let Some(p) = field(n, "parameters") {
                    stack.push(p);
                }
                continue;
            }
            "import_declaration" | "package_declaration" => continue,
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
        let mut cursor = n.walk();
        let children: Vec<Node> = n.named_children(&mut cursor).collect();
        match kind {
            "lambda_expression" => {
                // lambdas have their own body; the enclosing method does not
                // count their branches (they are not separate CPLX findings
                // either; Java lambdas are not functions in the model).
                continue;
            }
            "object_creation_expression" => {
                // Anonymous class bodies are separate types: their methods'
                // branches are not attributed to the enclosing method. The
                // constructor arguments are still evaluated in this method.
                for c in children {
                    if c.kind() != "class_body" {
                        stack.push(c);
                    }
                }
                continue;
            }
            "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "annotation_type_declaration" => {
                // Local types nested inside a method body own their branches.
                continue;
            }
            "if_statement"
            | "for_statement"
            | "enhanced_for_statement"
            | "while_statement"
            | "do_statement"
            | "catch_clause"
            | "ternary_expression" => {
                count += 1;
            }
            "switch_expression" => {
                // condition expression still contains branches
                if let Some(cond) = field(n, "condition") {
                    stack.push(cond);
                }
                let block = field(n, "body").or_else(|| {
                    named_children(n)
                        .into_iter()
                        .find(|c| c.kind() == "switch_block")
                });
                if let Some(body) = block {
                    count += count_switch_groups(body, src);
                    push_switch_branches(body, &mut stack);
                }
                continue;
            }
            "binary_expression" => {
                if let Some(op) = field(n, "operator").map(|o| node_text(o, src)) {
                    if op == "&&" || op == "||" {
                        count += 1;
                    }
                }
            }
            _ => {}
        }
        for c in children {
            stack.push(c);
        }
    }
    count
}

fn count_switch_groups(block: Node, src: &str) -> u32 {
    let mut count = 0u32;
    for c in named_children(block) {
        match c.kind() {
            "switch_block_statement_group" | "switch_rule" => {
                // Each group has switch_label children; `default` does not count.
                let mut non_default = 0u32;
                for label in children_of_kind(c, "switch_label") {
                    let t = node_text(label, src).trim();
                    if t != "default" && !t.starts_with("default ") {
                        non_default += 1;
                    }
                }
                count += non_default.max(1) - if non_default == 0 { 1 } else { 0 };
                // nested switch inside the group's statements is counted by
                // the outer traversal (it pushes named children of the block).
            }
            _ => {}
        }
    }
    count
}

/// Push the statement/expression bodies of every switch group/rule onto the
/// traversal stack so branches nested inside a case are counted. Labels are
/// skipped here because `count_switch_groups` has already counted them.
fn push_switch_branches<'a>(block: Node<'a>, stack: &mut Vec<Node<'a>>) {
    for group in named_children(block) {
        if !matches!(group.kind(), "switch_block_statement_group" | "switch_rule") {
            continue;
        }
        for c in named_children(group) {
            if c.kind() != "switch_label" {
                stack.push(c);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Canonical tokens (DUP001)
// ---------------------------------------------------------------------------

fn tokenize_function(
    ctx: &Ctx,
    node: Node,
    body: Node,
    name: &str,
    scope: &str,
) -> Option<CloneEntry> {
    let mut h = CanonHasher::new();
    if let Some(p) = field(node, "parameters") {
        bind_params(p, ctx.src, &mut h);
    }
    bind_locals(body, ctx.src, &mut h);
    tokenize_node(body, ctx, &mut h);
    h.finish(name, scope)
}

fn bind_params(params: Node, src: &str, h: &mut CanonHasher) {
    let mut stack = vec![params];
    while let Some(n) = stack.pop() {
        match n.kind() {
            "formal_parameter" | "spread_parameter" => {
                if let Some(name) = field(n, "name") {
                    h.bind(node_text(name, src));
                }
            }
            "formal_parameters" => {
                for c in named_children(n) {
                    stack.push(c);
                }
            }
            _ => {}
        }
    }
}

fn bind_locals(body: Node, src: &str, h: &mut CanonHasher) {
    let mut stack = vec![body];
    while let Some(n) = stack.pop() {
        match n.kind() {
            "lambda_expression" => {
                if let Some(p) = field(n, "parameters") {
                    bind_params(p, src, h);
                }
            }
            "local_variable_declaration" => {
                for c in named_children(n) {
                    if c.kind() == "variable_declarator" {
                        if let Some(name) = field(c, "name") {
                            h.bind(node_text(name, src));
                        }
                        if let Some(v) = field(c, "value") {
                            stack.push(v);
                        }
                    }
                }
            }
            "for_statement" => {
                for c in named_children(n) {
                    if c.kind() == "variable_declarator" {
                        if let Some(name) = field(c, "name") {
                            h.bind(node_text(name, src));
                        }
                    }
                    stack.push(c);
                }
            }
            "enhanced_for_statement" => {
                if let Some(name) = field(n, "name") {
                    h.bind(node_text(name, src));
                }
                if let Some(v) = field(n, "value") {
                    stack.push(v);
                }
                if let Some(b) = field(n, "body") {
                    stack.push(b);
                }
            }
            "catch_clause" => {
                for c in named_children(n) {
                    if c.kind() == "catch_formal_parameter" {
                        if let Some(name) = field(c, "name") {
                            h.bind(node_text(name, src));
                        }
                    } else {
                        stack.push(c);
                    }
                }
            }
            "resource" => {
                if let Some(name) = field(n, "name") {
                    h.bind(node_text(name, src));
                }
                for c in named_children(n) {
                    if field(n, "name").map(|x| x.id()) != Some(c.id()) {
                        stack.push(c);
                    }
                }
            }
            "try_with_resources_statement" => {
                for c in named_children(n) {
                    if c.kind() == "resource_specification" {
                        for r in named_children(c) {
                            stack.push(r);
                        }
                    } else {
                        stack.push(c);
                    }
                }
            }
            "instanceof_expression" => {
                // pattern variable `x` in `a instanceof Foo x`
                if let Some(name) = field(n, "name") {
                    h.bind(node_text(name, src));
                }
                for c in named_children(n) {
                    if field(n, "name").map(|x| x.id()) != Some(c.id()) {
                        stack.push(c);
                    }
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
    match node.kind() {
        "line_comment" | "block_comment" => return,
        "identifier" => {
            let text = node_text(node, ctx.src);
            let parent = node.parent();
            let is_decl_name = parent
                .map(|p| {
                    matches!(
                        p.kind(),
                        "method_declaration"
                            | "constructor_declaration"
                            | "compact_constructor_declaration"
                            | "class_declaration"
                    ) && p.child_by_field_name("name").map(|n| n.id()) == Some(node.id())
                })
                .unwrap_or(false);
            if is_decl_name {
                h.tok_member(text);
            } else {
                h.tok_ident(text);
            }
            return;
        }
        "type_identifier" => {
            h.tok_free(node_text(node, ctx.src));
            return;
        }
        "method_invocation" => {
            if let Some(o) = field(node, "object") {
                tokenize_node(o, ctx, h);
                h.tok_punct(".");
            }
            if let Some(n) = field(node, "name") {
                h.tok_member(node_text(n, ctx.src));
            }
            h.tok_punct("(");
            if let Some(a) = field(node, "arguments") {
                tokenize_children(a, ctx, h);
            }
            h.tok_punct(")");
            return;
        }
        "field_access" => {
            if let Some(o) = field(node, "object") {
                tokenize_node(o, ctx, h);
            }
            h.tok_punct(".");
            if let Some(f) = field(node, "field") {
                h.tok_member(node_text(f, ctx.src));
            }
            return;
        }
        "method_reference" => {
            let mut parts: Vec<Node> = Vec::new();
            let mut cursor = node.walk();
            for c in node.children(&mut cursor) {
                if c.is_named() {
                    parts.push(c);
                }
            }
            if parts.len() >= 2 {
                tokenize_node(parts[0], ctx, h);
                h.tok_operator("::");
                let last = parts[parts.len() - 1];
                h.tok_member(node_text(last, ctx.src));
            } else if let Some(p) = parts.first() {
                tokenize_node(*p, ctx, h);
            }
            return;
        }
        "string_literal" | "character_literal" => {
            h.tok_literal(node_text(node, ctx.src));
            return;
        }
        "decimal_integer_literal"
        | "hex_integer_literal"
        | "octal_integer_literal"
        | "binary_integer_literal"
        | "decimal_floating_point_literal"
        | "hex_floating_point_literal" => {
            let raw = node_text(node, ctx.src).trim_end_matches(['L', 'l', 'F', 'f', 'D', 'd']);
            h.tok_literal(&normalize_java_number(raw));
            return;
        }
        "true" | "false" | "null_literal" => {
            h.tok_literal(node.kind());
            return;
        }
        "lambda_expression" => {
            let mut inner = CanonHasher::new();
            if let Some(p) = field(node, "parameters") {
                bind_params(p, ctx.src, &mut inner);
            }
            if let Some(b) = field(node, "body") {
                tokenize_node(b, ctx, &mut inner);
            }
            h.tok_keyword("lambda");
            if let Some(entry) = inner.finish("lambda", "lambda") {
                if entry.skip_reason.is_some() {
                    h.skip("lambda could not be normalized");
                }
                h.tok_keyword(&format!("lambda:{}:{}", entry.tokens, entry.hash));
            }
            return;
        }
        "modifiers" | "annotation" | "marker_annotation" => {
            // Annotations are not part of behavior; skip them.
            return;
        }
        "block" | "class_body" | "constructor_body" | "enum_body" | "interface_body"
        | "switch_block" => {
            h.tok_punct("{");
            tokenize_children(node, ctx, h);
            h.tok_punct("}");
            return;
        }
        "formal_parameters"
        | "argument_list"
        | "type_arguments"
        | "array_initializer"
        | "parenthesized_expression"
        | "resource_specification" => {
            h.tok_punct("(");
            tokenize_children(node, ctx, h);
            h.tok_punct(")");
            return;
        }
        "dimensions" | "array_access" => {
            h.tok_punct("[");
            tokenize_children(node, ctx, h);
            h.tok_punct("]");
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
        if matches!(kind, "line_comment" | "block_comment") {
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
                    if is_java_keyword(t) {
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

fn normalize_java_number(raw: &str) -> String {
    let s = raw.replace('_', "");
    let lower = s.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("0x") {
        if let Ok(v) = u128::from_str_radix(rest, 16) {
            return v.to_string();
        }
    }
    if let Some(rest) = lower.strip_prefix("0b") {
        if let Ok(v) = u128::from_str_radix(rest, 2) {
            return v.to_string();
        }
    }
    if lower.len() > 1 && lower.starts_with('0') && lower.chars().all(|c| c.is_ascii_digit()) {
        if let Ok(v) = u128::from_str_radix(&lower[1..], 8) {
            return v.to_string();
        }
    }
    crate::clone_hash::normalize_number(&lower)
}

fn is_java_keyword(t: &str) -> bool {
    matches!(
        t,
        "if" | "else"
            | "for"
            | "while"
            | "do"
            | "switch"
            | "case"
            | "default"
            | "try"
            | "catch"
            | "finally"
            | "throw"
            | "throws"
            | "return"
            | "break"
            | "continue"
            | "new"
            | "instanceof"
            | "class"
            | "interface"
            | "enum"
            | "record"
            | "extends"
            | "implements"
            | "super"
            | "this"
            | "package"
            | "import"
            | "static"
            | "final"
            | "synchronized"
            | "assert"
            | "yield"
    )
}

/// Parse a Java file.
pub fn parse_java(path: &str, src: &str) -> Result<ParsedTs, String> {
    parse_file(path, src, Language::Java)
}
