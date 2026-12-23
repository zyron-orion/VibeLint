//! JavaScript/TypeScript adapter: parses one file with Oxc and emits owned
//! facts (imports, exports, functions, complexity, clone fingerprints, JSX
//! component usage and symbol reference counts for DEAD002).
//!
//! The AST is traversed twice: first a module-level declaration pass gives
//! every top-level name an id, then a lexical walk resolves references and
//! counts complexity / canonical tokens. The arena and AST are released when
//! this function returns; only owned facts survive.

use crate::clone_hash::{normalize_number, CloneBuilder};
use crate::js::{is_declaration_file, language_for_path, source_type_for};
use crate::model::{
    Binding, CloneEntry, ExportEntry, ExportKind, FunctionFact, ImportEdge, ImportTarget,
    ModuleFacts,
};
use crate::text::LineIndex;
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_parser::Parser;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::LogicalOperator;
use std::collections::HashMap;

/// How a module-level binding is declared in its module.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum BindingDecl {
    Function,
    ConstFn,
    Class,
    Variable,
    TypeAlias,
    Interface,
    Enum,
    Import {
        specifier_index: usize,
        imported: String,
    },
    Reexport {
        specifier_index: usize,
        imported: String,
    },
    Namespace,
    Other,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct JsBinding {
    pub name: String,
    pub decl: BindingDecl,
    /// Number of resolved non-declaration references in this file.
    pub refs: u32,
    /// First non-declaration reference (line, column), if any.
    pub first_ref: Option<(u32, u32)>,
    pub top_level: bool,
    /// Declaration position (1-based line and column); 0 when unset.
    pub line: u32,
    pub column: u32,
    /// Byte range of the function value bound to this name, when it is one.
    pub fn_span: Option<(u32, u32)>,
    /// References that occur inside the bound function's own body (recursion).
    pub self_refs: u32,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct DynamicImport {
    pub specifier: Option<String>,
    pub line: u32,
    pub column: u32,
    pub is_require: bool,
    pub type_only: bool,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct RawSpecifier {
    pub specifier: String,
    pub type_only: bool,
    pub side_effect: bool,
    pub line: u32,
    pub column: u32,
    pub bindings: Vec<Binding>,
    pub reexports: Vec<(String, String)>,
    pub is_reexport: bool,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Default)]
pub struct JsExtras {
    pub bindings: Vec<JsBinding>,
    pub dynamic_imports: Vec<DynamicImport>,
    pub specifiers: Vec<RawSpecifier>,
    pub is_declaration_file: bool,
    /// Identifiers used in the file that resolved to no local binding and are
    /// not known JS/TS globals.
    pub free_identifiers: Vec<String>,
    /// Component-like names (uppercase) used as JSX tags that could not be
    /// resolved locally (e.g. globals or names declared later).
    pub jsx_component_refs: Vec<String>,
    /// Names of top-level bindings that are exported (directly or via a local
    /// `export { local as alias }` list).
    pub exported_locals: Vec<String>,
}

impl JsExtras {
    /// Resolved references to a top-level binding by name.
    pub fn refs_of(&self, name: &str) -> u32 {
        self.bindings
            .iter()
            .filter(|b| b.top_level && b.name == name)
            .map(|b| b.refs)
            .sum()
    }
    pub fn binding(&self, name: &str) -> Option<&JsBinding> {
        self.bindings.iter().find(|b| b.top_level && b.name == name)
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct ParsedJs {
    pub facts: ModuleFacts,
    pub extras: JsExtras,
}

struct Ctx {
    line_index: LineIndex,
    src: String,
    module_path: String,
    scopes: Vec<HashMap<String, u32>>,
    bindings: Vec<JsBinding>,
    functions: Vec<FunctionFact>,
    free_identifiers: Vec<String>,
    jsx_component_refs: Vec<String>,
    dynamic_imports: Vec<DynamicImport>,
    exported_locals: Vec<String>,
}

impl Ctx {
    fn new(src: &str, module_path: &str) -> Self {
        Ctx {
            line_index: LineIndex::new(src),
            src: src.to_string(),
            module_path: module_path.to_string(),
            scopes: vec![HashMap::new()],
            bindings: Vec::new(),
            functions: Vec::new(),
            free_identifiers: Vec::new(),
            jsx_component_refs: Vec::new(),
            dynamic_imports: Vec::new(),
            exported_locals: Vec::new(),
        }
    }

    fn pos(&self, offset: u32) -> (u32, u32) {
        let p = self.line_index.position(&self.src, offset);
        (p.line, p.column)
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare_in(&mut self, name: &str, decl: BindingDecl, scope_depth: usize) -> u32 {
        if let Some(&existing) = self.scopes[scope_depth].get(name) {
            return existing;
        }
        let id = self.bindings.len() as u32;
        self.bindings.push(JsBinding {
            name: name.to_string(),
            decl,
            refs: 0,
            first_ref: None,
            top_level: scope_depth == 0,
            line: 0,
            column: 0,
            fn_span: None,
            self_refs: 0,
        });
        self.scopes[scope_depth].insert(name.to_string(), id);
        id
    }

    /// Declare a top-level binding with its declaration position and, for
    /// function values, the byte range of the function itself.
    fn declare_top_at(
        &mut self,
        name: &str,
        decl: BindingDecl,
        decl_pos: u32,
        fn_span: Option<Span>,
    ) -> u32 {
        let id = self.declare_in(name, decl, 0);
        let (line, column) = self.pos(decl_pos);
        let b = &mut self.bindings[id as usize];
        if b.line == 0 {
            b.line = line;
            b.column = column;
            b.fn_span = fn_span.map(|s| (s.start, s.end));
        }
        id
    }

    fn declare_local(&mut self, name: &str, decl: BindingDecl) {
        let depth = self.scopes.len() - 1;
        self.declare_in(name, decl, depth);
    }

    fn reference(&mut self, name: &str, span: Span) {
        if let Some(id) = self.resolve(name) {
            let pos = self.pos(span.start);
            let b = &mut self.bindings[id as usize];
            b.refs += 1;
            if b.first_ref.is_none() {
                b.first_ref = Some(pos);
            }
            if b.top_level {
                if let Some((start, end)) = b.fn_span {
                    if span.start >= start && span.start < end {
                        b.self_refs += 1;
                    }
                }
            }
            return;
        }
        if !is_known_global(name) {
            self.free_identifiers.push(name.to_string());
        }
    }

    fn resolve(&self, name: &str) -> Option<u32> {
        for depth in (0..self.scopes.len()).rev() {
            if let Some(&id) = self.scopes[depth].get(name) {
                return Some(id);
            }
        }
        None
    }

    /// Resolve a JSX tag name to a local binding; returns false when none.
    fn reference_jsx(&mut self, name: &str, span: Span) -> bool {
        if let Some(id) = self.resolve(name) {
            let pos = self.pos(span.start);
            let b = &mut self.bindings[id as usize];
            b.refs += 1;
            if b.first_ref.is_none() {
                b.first_ref = Some(pos);
            }
            true
        } else {
            false
        }
    }
}

fn is_known_global(name: &str) -> bool {
    matches!(
        name,
        "globalThis"
            | "window"
            | "document"
            | "console"
            | "Math"
            | "JSON"
            | "Object"
            | "Array"
            | "String"
            | "Number"
            | "Boolean"
            | "Symbol"
            | "BigInt"
            | "Date"
            | "RegExp"
            | "Error"
            | "TypeError"
            | "RangeError"
            | "SyntaxError"
            | "Promise"
            | "Map"
            | "Set"
            | "WeakMap"
            | "WeakSet"
            | "Proxy"
            | "Reflect"
            | "Intl"
            | "URL"
            | "URLSearchParams"
            | "setTimeout"
            | "setInterval"
            | "clearTimeout"
            | "clearInterval"
            | "queueMicrotask"
            | "requestAnimationFrame"
            | "cancelAnimationFrame"
            | "fetch"
            | "process"
            | "Buffer"
            | "module"
            | "exports"
            | "__dirname"
            | "__filename"
            | "structuredClone"
            | "atob"
            | "btoa"
            | "performance"
            | "crypto"
            | "parseInt"
            | "parseFloat"
            | "isNaN"
            | "isFinite"
            | "encodeURIComponent"
            | "decodeURIComponent"
            | "encodeURI"
            | "decodeURI"
            | "undefined"
            | "NaN"
            | "Infinity"
            | "arguments"
            | "self"
            | "navigator"
            | "location"
            | "history"
            | "localStorage"
            | "sessionStorage"
            | "alert"
            | "confirm"
            | "prompt"
            | "Event"
            | "EventTarget"
            | "AbortController"
            | "TextEncoder"
            | "TextDecoder"
            | "Uint8Array"
            | "Int8Array"
            | "Uint16Array"
            | "Int32Array"
            | "Uint32Array"
            | "Float32Array"
            | "Float64Array"
            | "ArrayBuffer"
            | "DataView"
            | "FormData"
            | "Headers"
            | "Request"
            | "Response"
            | "Blob"
            | "File"
            | "FileReader"
            | "WebSocket"
            | "Worker"
            | "MutationObserver"
            | "IntersectionObserver"
            | "ResizeObserver"
            | "Node"
            | "Element"
            | "HTMLElement"
            | "Image"
            | "Audio"
            | "getComputedStyle"
            | "customElements"
            | "HTMLElementTagNameMap"
            | "React"
            | "JSX"
    )
}

fn module_export_name(n: &ModuleExportName<'_>) -> String {
    match n {
        ModuleExportName::IdentifierName(id) => id.name.to_string(),
        ModuleExportName::IdentifierReference(id) => id.name.to_string(),
        ModuleExportName::StringLiteral(s) => s.value.as_str().unwrap_or("").to_string(),
    }
}

fn is_ident_ref_name(n: &ModuleExportName<'_>) -> bool {
    matches!(n, ModuleExportName::IdentifierReference(_))
}

fn prop_key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(id) => Some(id.name.to_string()),
        PropertyKey::PrivateIdentifier(id) => Some(format!("#{}", id.name)),
        PropertyKey::StringLiteral(s) => Some(s.value.as_str().unwrap_or("").to_string()),
        PropertyKey::NumericLiteral(n) => Some(match &n.raw {
            Some(r) => r.as_str().to_string(),
            None => n.value.to_string(),
        }),
        _ => None,
    }
}

fn expr_is_function_value(init: &Expression<'_>) -> bool {
    match init {
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => true,
        Expression::ParenthesizedExpression(p) => expr_is_function_value(&p.expression),
        Expression::TSAsExpression(t) => expr_is_function_value(&t.expression),
        Expression::TSSatisfiesExpression(t) => expr_is_function_value(&t.expression),
        Expression::TSNonNullExpression(t) => expr_is_function_value(&t.expression),
        _ => false,
    }
}

fn parse_export_specifiers(
    specs: &[ExportSpecifier<'_>],
    source_idx: usize,
    raw: &mut Vec<RawSpecifier>,
    exports: &mut Vec<ExportEntry>,
) -> Vec<(String, String)> {
    let _ = (source_idx, raw);
    let mut out = Vec::new();
    for spec in specs {
        let local = module_export_name(&spec.local);
        let exported = module_export_name(&spec.exported);
        let t = spec.export_kind.is_type();
        exports.push(ExportEntry {
            name: exported.clone(),
            kind: ExportKind::Named,
            type_only: t,
        });
        out.push((local, exported));
    }
    out
}

/// Pass 1 declaration of one top-level statement.
fn declare_default(
    ctx: &mut Ctx,
    decl: &ExportDefaultDeclaration<'_>,
    exports: &mut Vec<ExportEntry>,
) {
    let default_name = match &decl.declaration {
        ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
            f.id.as_ref().map(|i| i.name.to_string())
        }
        ExportDefaultDeclarationKind::ClassDeclaration(c) => {
            c.id.as_ref().map(|i| i.name.to_string())
        }
        _ => None,
    };
    if let Some(n) = default_name {
        let span = match &decl.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(f) => Some(f.span),
            ExportDefaultDeclarationKind::ClassDeclaration(c) => Some(c.span),
            _ => None,
        };
        let (line, column) = ctx.pos(span.map(|s| s.start).unwrap_or(decl.span.start));
        let id = ctx.declare_in(&n, BindingDecl::Function, 0);
        let b = &mut ctx.bindings[id as usize];
        if b.line == 0 {
            b.line = line;
            b.column = column;
            b.fn_span = span.map(|s| (s.start, s.end));
        }
        ctx.exported_locals.push(n);
    }
    exports.push(ExportEntry {
        name: "default".to_string(),
        kind: ExportKind::Default,
        type_only: false,
    });
}
fn declare_import(ctx: &mut Ctx, imp: &ImportDeclaration<'_>, raw: &mut Vec<RawSpecifier>) {
    let (line, column) = ctx.pos(imp.source.span.start);
    let type_only = imp.import_kind.is_type();
    let mut bindings = Vec::new();
    let mut side_effect = true;
    if let Some(specs) = &imp.specifiers {
        if !specs.is_empty() {
            side_effect = false;
        }
        let idx = raw.len();
        for s in specs {
            match s {
                ImportDeclarationSpecifier::ImportSpecifier(s) => {
                    let imported = module_export_name(&s.imported);
                    let local = s.local.name.to_string();
                    let t = type_only || s.import_kind.is_type();
                    bindings.push(Binding {
                        imported: imported.clone(),
                        local: local.clone(),
                        type_only: t,
                    });
                    ctx.declare_in(
                        &local,
                        BindingDecl::Import {
                            specifier_index: idx,
                            imported,
                        },
                        0,
                    );
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                    let local = s.local.name.to_string();
                    bindings.push(Binding {
                        imported: "default".to_string(),
                        local: local.clone(),
                        type_only,
                    });
                    ctx.declare_in(
                        &local,
                        BindingDecl::Import {
                            specifier_index: idx,
                            imported: "default".to_string(),
                        },
                        0,
                    );
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                    let local = s.local.name.to_string();
                    bindings.push(Binding {
                        imported: "*".to_string(),
                        local: local.clone(),
                        type_only,
                    });
                    ctx.declare_in(
                        &local,
                        BindingDecl::Import {
                            specifier_index: idx,
                            imported: "*".to_string(),
                        },
                        0,
                    );
                }
            }
        }
    }
    raw.push(RawSpecifier {
        specifier: imp.source.value.as_str().unwrap_or("").to_string(),
        type_only,
        side_effect,
        line,
        column,
        bindings,
        reexports: Vec::new(),
        is_reexport: false,
    });
}
fn declare_top(
    ctx: &mut Ctx,
    stmt: &Statement<'_>,
    raw: &mut Vec<RawSpecifier>,
    exports: &mut Vec<ExportEntry>,
) {
    match stmt {
        Statement::FunctionDeclaration(f) => {
            if let Some(id) = &f.id {
                ctx.declare_top_at(&id.name, BindingDecl::Function, f.span.start, Some(f.span));
            }
        }
        Statement::ClassDeclaration(c) => {
            if let Some(id) = &c.id {
                ctx.declare_top_at(&id.name, BindingDecl::Class, c.span.start, Some(c.span));
            }
        }
        Statement::VariableDeclaration(v) => {
            declare_top_var(ctx, v);
        }
        Statement::ImportDeclaration(imp) => {
            declare_import(ctx, imp, raw);
        }
        _ => declare_export(ctx, stmt, raw, exports),
    }
}
fn declare_export(
    ctx: &mut Ctx,
    stmt: &Statement<'_>,
    raw: &mut Vec<RawSpecifier>,
    exports: &mut Vec<ExportEntry>,
) {
    match stmt {
        Statement::ExportDeclaration(d) => declare_exported_decl(ctx, &d.declaration, exports),
        Statement::ExportNamedDeclaration(d) => {
            let decl_type_only = d.export_kind.is_type();
            for spec in &d.specifiers {
                let exported = module_export_name(&spec.exported);
                let local = module_export_name(&spec.local);
                let t = decl_type_only || spec.export_kind.is_type();
                exports.push(ExportEntry {
                    name: exported,
                    kind: ExportKind::Named,
                    type_only: t,
                });
                if is_ident_ref_name(&spec.local) {
                    ctx.exported_locals.push(local);
                }
            }
        }
        Statement::ExportDefaultDeclaration(decl) => {
            declare_default(ctx, decl, exports);
        }
        Statement::ExportAllDeclaration(d) => {
            let (line, column) = ctx.pos(d.source.span.start);
            raw.push(RawSpecifier {
                specifier: d.source.value.as_str().unwrap_or("").to_string(),
                type_only: d.export_kind.is_type(),
                side_effect: false,
                line,
                column,
                bindings: Vec::new(),
                reexports: vec![("*".to_string(), "*".to_string())],
                is_reexport: true,
            });
        }
        Statement::ExportFromDeclaration(d) => {
            let (line, column) = ctx.pos(d.source.span.start);
            let idx = raw.len();
            let type_only = d.export_kind.is_type();
            let reexports = parse_export_specifiers(&d.specifiers, idx, raw, exports);
            raw.push(RawSpecifier {
                specifier: d.source.value.as_str().unwrap_or("").to_string(),
                type_only,
                side_effect: false,
                line,
                column,
                bindings: Vec::new(),
                reexports,
                is_reexport: true,
            });
        }
        _ => {}
    }
}

/// Top-level variable declarations: names are declared with their position and,
/// when initialized with a function value, the range of that function.
fn declare_top_var(ctx: &mut Ctx, v: &VariableDeclaration<'_>) {
    for d in &v.declarations {
        let init_fn = d
            .init
            .as_ref()
            .filter(|i| expr_is_function_value(i))
            .map(|i| i.span());
        let base = if init_fn.is_some() {
            BindingDecl::ConstFn
        } else {
            BindingDecl::Variable
        };
        let single_ident = match &d.id {
            BindingPattern::BindingIdentifier(id) => Some(id.name.to_string()),
            _ => None,
        };
        if let Some(name) = single_ident {
            ctx.declare_top_at(
                &name,
                base,
                init_fn.map(|s| s.start).unwrap_or(d.id.span().start),
                init_fn,
            );
        } else {
            let mut names = Vec::new();
            collect_pattern_names(&d.id, &mut names);
            for n in names {
                ctx.declare_top_at(&n, base.clone(), d.id.span().start, None);
            }
        }
    }
}

fn export_variables(ctx: &mut Ctx, v: &VariableDeclaration<'_>, exports: &mut Vec<ExportEntry>) {
    let mut names = Vec::new();
    declare_top_var(ctx, v);
    for dcl in &v.declarations {
        collect_pattern_names(&dcl.id, &mut names);
        for n in &names {
            ctx.exported_locals.push(n.clone());
            exports.push(ExportEntry {
                name: n.clone(),
                kind: ExportKind::Named,
                type_only: false,
            });
        }
        names.clear();
    }
}
fn declare_exported_decl(ctx: &mut Ctx, decl: &Declaration<'_>, exports: &mut Vec<ExportEntry>) {
    match decl {
        Declaration::FunctionDeclaration(f) => {
            if let Some(id) = &f.id {
                let name = id.name.to_string();
                ctx.declare_top_at(&name, BindingDecl::Function, f.span.start, Some(f.span));
                ctx.exported_locals.push(name.clone());
                exports.push(ExportEntry {
                    name,
                    kind: ExportKind::Named,
                    type_only: false,
                });
            }
        }
        Declaration::ClassDeclaration(c) => {
            if let Some(id) = &c.id {
                let name = id.name.to_string();
                ctx.declare_top_at(&name, BindingDecl::Class, c.span.start, Some(c.span));
                ctx.exported_locals.push(name.clone());
                exports.push(ExportEntry {
                    name,
                    kind: ExportKind::Named,
                    type_only: false,
                });
            }
        }
        Declaration::VariableDeclaration(v) => {
            export_variables(ctx, v, exports);
        }
        _ => declare_type_export(ctx, decl, exports),
    }
}
fn declare_type_export(ctx: &mut Ctx, decl: &Declaration<'_>, exports: &mut Vec<ExportEntry>) {
    match decl {
        Declaration::TSTypeAliasDeclaration(t) => {
            let name = t.id.name.to_string();
            ctx.declare_in(&name, BindingDecl::TypeAlias, 0);
            exports.push(ExportEntry {
                name,
                kind: ExportKind::Named,
                type_only: true,
            });
        }
        Declaration::TSInterfaceDeclaration(t) => {
            let name = t.id.name.to_string();
            ctx.declare_in(&name, BindingDecl::Interface, 0);
            exports.push(ExportEntry {
                name,
                kind: ExportKind::Named,
                type_only: true,
            });
        }
        Declaration::TSEnumDeclaration(t) => {
            let name = t.id.name.to_string();
            ctx.declare_in(&name, BindingDecl::Enum, 0);
            exports.push(ExportEntry {
                name,
                kind: ExportKind::Named,
                type_only: false,
            });
        }
        Declaration::TSNamespaceDeclaration(t) => {
            let name = t.id.name.to_string();
            ctx.declare_in(&name, BindingDecl::Namespace, 0);
            exports.push(ExportEntry {
                name,
                kind: ExportKind::Named,
                type_only: false,
            });
        }
        Declaration::TSImportEqualsDeclaration(t) => {
            ctx.declare_in(&t.id.name, BindingDecl::Other, 0);
        }
        _ => {}
    }
}

fn collect_pattern_names(pat: &BindingPattern<'_>, out: &mut Vec<String>) {
    match pat {
        BindingPattern::BindingIdentifier(id) => out.push(id.name.to_string()),
        BindingPattern::ObjectPattern(o) => {
            for prop in &o.properties {
                collect_pattern_names(&prop.value, out);
            }
            if let Some(rest) = &o.rest {
                collect_pattern_names(&rest.argument, out);
            }
        }
        BindingPattern::ArrayPattern(a) => {
            for el in a.elements.iter().flatten() {
                collect_pattern_names(el, out);
            }
            if let Some(rest) = &a.rest {
                collect_pattern_names(&rest.argument, out);
            }
        }
        BindingPattern::AssignmentPattern(a) => collect_pattern_names(&a.left, out),
    }
}

fn declare_pattern_local(ctx: &mut Ctx, pat: &BindingPattern<'_>, decl: BindingDecl) {
    let mut names = Vec::new();
    collect_pattern_names(pat, &mut names);
    for n in names {
        ctx.declare_local(&n, decl.clone());
    }
}

fn declare_params(ctx: &mut Ctx, params: &FormalParameters<'_>) {
    for item in &params.items {
        declare_pattern_local(ctx, &item.pattern, BindingDecl::Variable);
    }
    if let Some(rest) = &params.rest {
        declare_pattern_local(ctx, &rest.rest.argument, BindingDecl::Variable);
    }
}

struct Walker<'c> {
    ctx: &'c mut Ctx,
}

impl<'c> Walker<'c> {
    fn walk_statement(&mut self, s: &Statement<'_>) {
        match s {
            Statement::BlockStatement(b) => {
                self.ctx.push_scope();
                for s in &b.body {
                    self.declare_stmt_local(s);
                }
                for s in &b.body {
                    self.walk_statement(s);
                }
                self.ctx.pop_scope();
            }
            Statement::IfStatement(i) => {
                self.walk_expr(&i.test);
                self.walk_statement(&i.consequent);
                if let Some(a) = &i.alternate {
                    self.walk_statement(a);
                }
            }
            _ => self.walk_statement_for(s),
        }
    }

    fn walk_statement_for(&mut self, s: &Statement<'_>) {
        match s {
            Statement::ForStatement(f) => {
                self.ctx.push_scope();
                if let Some(init) = &f.init {
                    match init {
                        ForStatementInit::VariableDeclaration(v) => self.walk_var_decl(v),
                        other => {
                            if let Some(e) = other.as_expression() {
                                self.walk_expr(e);
                            }
                        }
                    }
                }
                if let Some(t) = &f.test {
                    self.walk_expr(t);
                }
                if let Some(u) = &f.update {
                    self.walk_expr(u);
                }
                self.walk_statement(&f.body);
                self.ctx.pop_scope();
            }
            _ => self.walk_statement_loops(s),
        }
    }

    fn walk_statement_loops(&mut self, s: &Statement<'_>) {
        match s {
            Statement::ForInStatement(f) => {
                self.ctx.push_scope();
                self.walk_for_left(&f.left);
                self.walk_expr(&f.right);
                self.walk_statement(&f.body);
                self.ctx.pop_scope();
            }
            Statement::ForOfStatement(f) => {
                self.ctx.push_scope();
                self.walk_for_left(&f.left);
                self.walk_expr(&f.right);
                self.walk_statement(&f.body);
                self.ctx.pop_scope();
            }
            Statement::WhileStatement(w) => {
                self.walk_expr(&w.test);
                self.walk_statement(&w.body);
            }
            Statement::DoWhileStatement(d) => {
                self.walk_statement(&d.body);
                self.walk_expr(&d.test);
            }
            _ => self.walk_statement_exits(s),
        }
    }

    fn walk_try(&mut self, t: &TryStatement<'_>) {
        for s in &t.block.body {
            self.walk_statement(s);
        }
        if let Some(h) = &t.handler {
            self.ctx.push_scope();
            if let Some(p) = &h.param {
                declare_pattern_local(self.ctx, &p.pattern, BindingDecl::Variable);
            }
            for s in &h.body.body {
                self.declare_stmt_local(s);
            }
            for s in &h.body.body {
                self.walk_statement(s);
            }
            self.ctx.pop_scope();
        }
        if let Some(f) = &t.finalizer {
            for s in &f.body {
                self.walk_statement(s);
            }
        }
    }
    fn walk_statement_exits(&mut self, s: &Statement<'_>) {
        match s {
            Statement::ReturnStatement(r) => {
                if let Some(a) = &r.argument {
                    self.walk_expr(a);
                }
            }
            Statement::ThrowStatement(t) => self.walk_expr(&t.argument),
            Statement::TryStatement(t) => {
                self.walk_try(t);
            }
            _ => self.walk_statement_switch(s),
        }
    }

    fn walk_statement_switch(&mut self, s: &Statement<'_>) {
        match s {
            Statement::SwitchStatement(sw) => {
                self.walk_expr(&sw.discriminant);
                self.ctx.push_scope();
                for c in &sw.cases {
                    for s in &c.consequent {
                        self.declare_stmt_local(s);
                    }
                }
                for c in &sw.cases {
                    if let Some(t) = &c.test {
                        self.walk_expr(t);
                    }
                    for s in &c.consequent {
                        self.walk_statement(s);
                    }
                }
                self.ctx.pop_scope();
            }
            _ => self.walk_statement_declarations(s),
        }
    }

    fn walk_statement_declarations(&mut self, s: &Statement<'_>) {
        match s {
            Statement::LabeledStatement(l) => self.walk_statement(&l.body),
            Statement::WithStatement(w) => {
                self.walk_expr(&w.object);
                self.walk_statement(&w.body);
            }
            Statement::ExpressionStatement(e) => self.walk_expr(&e.expression),
            Statement::VariableDeclaration(v) => self.walk_var_decl(v),
            Statement::FunctionDeclaration(f) => self.walk_function(f, None),
            Statement::ClassDeclaration(c) => self.walk_class(c),
            Statement::ImportDeclaration(_) => {}
            _ => self.walk_statement_exports(s),
        }
    }

    fn walk_statement_exports(&mut self, s: &Statement<'_>) {
        match s {
            Statement::ExportDeclaration(d) => match &d.declaration {
                Declaration::FunctionDeclaration(f) => self.walk_function(f, None),
                Declaration::ClassDeclaration(c) => self.walk_class(c),
                Declaration::VariableDeclaration(v) => self.walk_var_decl(v),
                _ => {}
            },
            Statement::ExportDefaultDeclaration(d) => match &d.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                    let name =
                        f.id.as_ref()
                            .map(|i| i.name.to_string())
                            .unwrap_or_else(|| "default".into());
                    self.walk_function(f, Some(&name));
                }
                ExportDefaultDeclarationKind::ClassDeclaration(c) => self.walk_class(c),
                other => {
                    if let Some(e) = other.as_expression() {
                        self.walk_expr(e);
                    }
                }
            },
            Statement::ExportNamedDeclaration(_)
            | Statement::ExportFromDeclaration(_)
            | Statement::ExportAllDeclaration(_) => {}
            _ => {}
        }
    }

    /// Hoist block-scoped declarations before walking.
    fn declare_stmt_local(&mut self, s: &Statement<'_>) {
        match s {
            Statement::FunctionDeclaration(f) => {
                if let Some(id) = &f.id {
                    self.ctx.declare_local(&id.name, BindingDecl::Function);
                }
            }
            Statement::ClassDeclaration(c) => {
                if let Some(id) = &c.id {
                    self.ctx.declare_local(&id.name, BindingDecl::Class);
                }
            }
            Statement::VariableDeclaration(v) => {
                if matches!(v.kind, VariableDeclarationKind::Var) {
                    return;
                }
                for d in &v.declarations {
                    let decl = if d.init.as_ref().map(expr_is_function_value).unwrap_or(false) {
                        BindingDecl::ConstFn
                    } else {
                        BindingDecl::Variable
                    };
                    declare_pattern_local(self.ctx, &d.id, decl);
                }
            }
            _ => {}
        }
    }

    fn walk_for_left(&mut self, t: &ForStatementLeft<'_>) {
        match t {
            ForStatementLeft::VariableDeclaration(v) => {
                for d in &v.declarations {
                    declare_pattern_local(self.ctx, &d.id, BindingDecl::Variable);
                    if let Some(init) = &d.init {
                        self.walk_expr(init);
                    }
                }
            }
            other => {
                if let Some(a) = other.as_assignment_target() {
                    self.walk_assignment_target(a);
                }
            }
        }
    }

    fn walk_var_decl(&mut self, v: &VariableDeclaration<'_>) {
        for d in &v.declarations {
            let bound = match &d.id {
                BindingPattern::BindingIdentifier(id) => Some(id.name.to_string()),
                _ => None,
            };
            if let Some(init) = &d.init {
                match init {
                    Expression::ArrowFunctionExpression(a) => self.walk_arrow(a, bound.as_deref()),
                    Expression::FunctionExpression(f) => {
                        let name = f.id.as_ref().map(|i| i.name.to_string());
                        self.walk_function(f, name.as_deref().or(bound.as_deref()));
                    }
                    Expression::ParenthesizedExpression(_) => self.walk_expr(init),
                    other => self.walk_expr(other),
                }
            }
            let decl = if d.init.as_ref().map(expr_is_function_value).unwrap_or(false) {
                BindingDecl::ConstFn
            } else {
                BindingDecl::Variable
            };
            declare_pattern_local(self.ctx, &d.id, decl);
        }
    }

    fn walk_function(&mut self, f: &Function<'_>, name_override: Option<&str>) {
        let name = name_override
            .map(|s| s.to_string())
            .or_else(|| f.id.as_ref().map(|i| i.name.to_string()))
            .unwrap_or_else(|| "<anonymous>".to_string());
        let scope = self.ctx.module_path.clone();
        let params = f.params.as_ref();
        let (cyc, clone) = compute_function(
            &self.ctx.src,
            &name,
            &scope,
            params,
            f.body.as_ref().map(|b| b.as_ref()),
            None,
            f.span,
            f.r#async,
            f.generator,
        );
        let (line, column) = self.ctx.pos(f.span.start);
        self.ctx.functions.push(FunctionFact {
            name,
            scope,
            line,
            column,
            cyclomatic: cyc,
            clone,
        });
        self.ctx.push_scope();
        declare_params(self.ctx, params);
        if let Some(b) = &f.body {
            for s in &b.statements {
                self.declare_stmt_local(s);
            }
            for s in &b.statements {
                self.walk_statement(s);
            }
        }
        self.ctx.pop_scope();
    }

    fn walk_method(&mut self, m: &MethodDefinition<'_>, scope: &str) {
        let name = prop_key_name(&m.key).unwrap_or_else(|| "<method>".into());
        let fnscope = if m.r#static {
            format!("{scope}.static")
        } else {
            scope.to_owned()
        };
        let (cyc, clone) = compute_function(
            &self.ctx.src,
            &name,
            &fnscope,
            m.value.params.as_ref(),
            m.value.body.as_ref().map(|b| b.as_ref()),
            None,
            m.value.span,
            m.value.r#async,
            m.value.generator,
        );
        let (line, column) = self.ctx.pos(m.value.span.start);
        self.ctx.functions.push(FunctionFact {
            name,
            scope: fnscope,
            line,
            column,
            cyclomatic: cyc,
            clone,
        });
        self.ctx.push_scope();
        declare_params(self.ctx, m.value.params.as_ref());
        if let Some(b) = &m.value.body {
            for s in &b.statements {
                self.declare_stmt_local(s);
            }
            for s in &b.statements {
                self.walk_statement(s);
            }
        }
        self.ctx.pop_scope();
    }
    fn walk_static_block(&mut self, b: &StaticBlock<'_>) {
        self.ctx.push_scope();
        for stmt in &b.body {
            self.declare_stmt_local(stmt);
        }
        for stmt in &b.body {
            self.walk_statement(stmt);
        }
        self.ctx.pop_scope();
    }
    fn walk_class(&mut self, c: &Class<'_>) {
        if let Some(h) = &c.heritage {
            self.walk_expr(&h.expression);
        }
        let cls =
            c.id.as_ref()
                .map(|i| i.name.to_string())
                .unwrap_or_else(|| "<class>".into());
        let scope = format!("{}#{}", self.ctx.module_path, cls);
        for el in &c.body.body {
            match el {
                ClassElement::MethodDefinition(m) => {
                    self.walk_method(m, &scope);
                }
                ClassElement::PropertyDefinition(p) => {
                    if let Some(v) = &p.value {
                        if let Expression::ArrowFunctionExpression(a) = v {
                            self.walk_arrow(a, None);
                        } else {
                            self.walk_expr(v);
                        }
                    }
                }
                ClassElement::AccessorProperty(a) => {
                    if let Some(v) = &a.value {
                        self.walk_expr(v);
                    }
                }
                ClassElement::StaticBlock(b) => self.walk_static_block(b),
                _ => {}
            }
        }
    }

    fn walk_arrow(&mut self, a: &ArrowFunctionExpression<'_>, name: Option<&str>) {
        let name = name.unwrap_or("<arrow>").to_string();
        let scope = self.ctx.module_path.clone();
        let body_expr = a.body.as_expression();
        let body_fn = match &a.body {
            ArrowFunctionBody::FunctionBody(b) => Some(b.as_ref()),
            _ => None,
        };
        let (cyc, clone) = compute_function(
            &self.ctx.src,
            &name,
            &scope,
            a.params.as_ref(),
            body_fn,
            body_expr,
            a.span,
            a.r#async,
            false,
        );
        let (line, column) = self.ctx.pos(a.span.start);
        self.ctx.functions.push(FunctionFact {
            name,
            scope,
            line,
            column,
            cyclomatic: cyc,
            clone,
        });
        self.ctx.push_scope();
        declare_params(self.ctx, a.params.as_ref());
        match &a.body {
            ArrowFunctionBody::FunctionBody(b) => {
                for s in &b.statements {
                    self.declare_stmt_local(s);
                }
                for s in &b.statements {
                    self.walk_statement(s);
                }
            }
            other => {
                if let Some(e) = other.as_expression() {
                    self.walk_expr(e);
                }
            }
        }
        self.ctx.pop_scope();
    }

    fn walk_expr(&mut self, e: &Expression<'_>) {
        match e {
            Expression::Identifier(id) => {
                self.ctx.reference(&id.name, id.span);
            }
            Expression::ArrowFunctionExpression(a) => self.walk_arrow(a, None),
            Expression::FunctionExpression(f) => self.walk_function(f, None),
            Expression::ClassExpression(c) => self.walk_class(c),
            _ => self.walk_expr_calls(e),
        }
    }

    fn walk_expr_calls(&mut self, e: &Expression<'_>) {
        match e {
            Expression::CallExpression(c) => {
                self.walk_call(c);
            }
            Expression::NewExpression(n) => {
                self.walk_expr(&n.callee);
                for a in &n.arguments {
                    if let Some(e) = a.as_expression() {
                        self.walk_expr(e);
                    }
                }
            }
            Expression::ImportExpression(i) => {
                self.record_dynamic(&i.source, false);
                self.walk_expr(&i.source);
                if let Some(o) = &i.options {
                    self.walk_expr(o);
                }
            }
            _ => self.walk_expr_operators(e),
        }
    }

    fn walk_expr_operators(&mut self, e: &Expression<'_>) {
        match e {
            Expression::BinaryExpression(b) => {
                self.walk_expr(&b.left);
                self.walk_expr(&b.right);
            }
            Expression::LogicalExpression(l) => {
                self.walk_expr(&l.left);
                self.walk_expr(&l.right);
            }
            Expression::UnaryExpression(u) => self.walk_expr(&u.argument),
            Expression::UpdateExpression(u) => self.walk_simple_target(&u.argument),
            Expression::ConditionalExpression(c) => {
                self.walk_expr(&c.test);
                self.walk_expr(&c.consequent);
                self.walk_expr(&c.alternate);
            }
            Expression::AssignmentExpression(a) => {
                self.walk_assignment_target(&a.left);
                self.walk_expr(&a.right);
            }
            _ => self.walk_expr_collections(e),
        }
    }

    fn walk_expr_collections(&mut self, e: &Expression<'_>) {
        match e {
            Expression::SequenceExpression(s) => {
                for e in &s.expressions {
                    self.walk_expr(e);
                }
            }
            Expression::ArrayExpression(a) => {
                for e in a.elements.iter().filter_map(|el| el.as_expression()) {
                    self.walk_expr(e);
                }
            }
            Expression::ObjectExpression(o) => self.walk_object(o),
            Expression::TemplateLiteral(t) => {
                for e in &t.expressions {
                    self.walk_expr(e);
                }
            }
            Expression::TaggedTemplateExpression(t) => {
                self.walk_expr(&t.tag);
                for e in &t.quasi.expressions {
                    self.walk_expr(e);
                }
            }
            _ => self.walk_expr_chain(e),
        }
    }

    fn walk_expr_chain(&mut self, e: &Expression<'_>) {
        match e {
            Expression::ChainExpression(c) => match &c.expression {
                ChainElement::CallExpression(call) => self.walk_call(call),
                ChainElement::TSNonNullExpression(t) => self.walk_expr(&t.expression),
                other => {
                    if let Some(m) = other.as_member_expression() {
                        self.walk_member(m);
                    }
                }
            },
            Expression::ParenthesizedExpression(p) => self.walk_expr(&p.expression),
            Expression::AwaitExpression(a) => self.walk_expr(&a.argument),
            _ => self.walk_expr_jsx(e),
        }
    }

    fn walk_expr_jsx(&mut self, e: &Expression<'_>) {
        match e {
            Expression::YieldExpression(y) => {
                if let Some(a) = &y.argument {
                    self.walk_expr(a);
                }
            }
            Expression::JSXElement(el) => self.walk_jsx_element(el),
            Expression::JSXFragment(f) => {
                for c in &f.children {
                    self.walk_jsx_child(c);
                }
            }
            _ => self.walk_expr_typescript(e),
        }
    }

    fn walk_expr_typescript(&mut self, e: &Expression<'_>) {
        match e {
            Expression::TSAsExpression(t) => self.walk_expr(&t.expression),
            Expression::TSSatisfiesExpression(t) => self.walk_expr(&t.expression),
            Expression::TSNonNullExpression(t) => self.walk_expr(&t.expression),
            Expression::TSTypeAssertion(t) => self.walk_expr(&t.expression),
            Expression::TSInstantiationExpression(t) => self.walk_expr(&t.expression),
            other => {
                if let Some(m) = other.as_member_expression() {
                    self.walk_member(m);
                }
            }
        }
    }

    fn record_dynamic(&mut self, source: &Expression<'_>, is_require: bool) {
        let (line, column) = self.ctx.pos(source.span().start);
        let specifier = match source {
            Expression::StringLiteral(s) => Some(s.value.as_str().unwrap_or("").to_string()),
            Expression::TemplateLiteral(t) if t.expressions.is_empty() => {
                t.quasis.first().map(|q| q.value.raw.to_string())
            }
            _ => None,
        };
        self.ctx.dynamic_imports.push(DynamicImport {
            specifier,
            line,
            column,
            is_require,
            type_only: false,
        });
    }

    fn walk_call(&mut self, c: &CallExpression<'_>) {
        if let Expression::Identifier(callee) = &c.callee {
            if callee.name == "require" && c.arguments.len() == 1 {
                if let Some(arg) = c.arguments[0].as_expression() {
                    self.record_dynamic(arg, true);
                }
            }
        }
        self.walk_expr(&c.callee);
        for a in &c.arguments {
            if let Some(e) = a.as_expression() {
                self.walk_expr(e);
            }
        }
    }

    fn walk_member(&mut self, m: &MemberExpression<'_>) {
        match m {
            MemberExpression::StaticMemberExpression(m) => self.walk_expr(&m.object),
            MemberExpression::ComputedMemberExpression(m) => {
                self.walk_expr(&m.object);
                self.walk_expr(&m.expression);
            }
            MemberExpression::PrivateFieldExpression(m) => self.walk_expr(&m.object),
        }
    }

    fn walk_simple_target(&mut self, t: &SimpleAssignmentTarget<'_>) {
        match t {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.ctx.reference(&id.name, id.span)
            }
            SimpleAssignmentTarget::TSAsExpression(x) => self.walk_expr(&x.expression),
            SimpleAssignmentTarget::TSSatisfiesExpression(x) => self.walk_expr(&x.expression),
            SimpleAssignmentTarget::TSNonNullExpression(x) => self.walk_expr(&x.expression),
            SimpleAssignmentTarget::TSTypeAssertion(x) => self.walk_expr(&x.expression),
            other => {
                if let Some(m) = other.as_member_expression() {
                    self.walk_member(m);
                }
            }
        }
    }

    fn walk_object_assignment(&mut self, o: &ObjectAssignmentTarget<'_>) {
        for p in &o.properties {
            match p {
                AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(p) => {
                    self.ctx.reference(&p.binding.name, p.binding.span);
                    if let Some(init) = &p.init {
                        self.walk_expr(init);
                    }
                }
                AssignmentTargetProperty::AssignmentTargetPropertyProperty(p) => {
                    self.walk_maybe_target(&p.binding)
                }
            }
        }
        if let Some(r) = &o.rest {
            self.walk_assignment_target(&r.target);
        }
    }
    fn walk_assignment_target(&mut self, t: &AssignmentTarget<'_>) {
        if let Some(s) = t.as_simple_assignment_target() {
            self.walk_simple_target(s);
            return;
        }
        if let Some(p) = t.as_assignment_target_pattern() {
            match p {
                AssignmentTargetPattern::ArrayAssignmentTarget(a) => {
                    for el in a.elements.iter().flatten() {
                        self.walk_maybe_target(el);
                    }
                    if let Some(r) = &a.rest {
                        self.walk_assignment_target(&r.target);
                    }
                }
                AssignmentTargetPattern::ObjectAssignmentTarget(o) => {
                    self.walk_object_assignment(o);
                }
            }
        }
    }

    fn walk_maybe_target(&mut self, m: &AssignmentTargetMaybeDefault<'_>) {
        match m {
            AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(d) => {
                self.walk_assignment_target(&d.binding);
                self.walk_expr(&d.init);
            }
            _ => {
                if let Some(t) = m.as_assignment_target() {
                    self.walk_assignment_target(t);
                }
            }
        }
    }

    fn walk_property_key(&mut self, p: &ObjectProperty<'_>) {
        if p.computed {
            if let Some(e) = p.key.as_expression() {
                self.walk_expr(e);
            }
        }
        if p.shorthand {
            if let PropertyKey::StaticIdentifier(id) = &p.key {
                self.ctx.reference(&id.name, id.span);
            }
        }
    }
    fn walk_object(&mut self, o: &ObjectExpression<'_>) {
        for prop in &o.properties {
            match prop {
                ObjectPropertyKind::ObjectProperty(p) => {
                    self.walk_property_key(p);
                    match &p.value {
                        Expression::FunctionExpression(f) => {
                            self.walk_function(f, prop_key_name(&p.key).as_deref())
                        }
                        Expression::ArrowFunctionExpression(a) => {
                            self.walk_arrow(a, prop_key_name(&p.key).as_deref())
                        }
                        other => {
                            if !p.shorthand {
                                self.walk_expr(other);
                            }
                        }
                    }
                }
                ObjectPropertyKind::SpreadProperty(s) => self.walk_expr(&s.argument),
            }
        }
    }

    fn walk_attributes(&mut self, el: &JSXElement<'_>) {
        for attr in &el.opening_element.attributes {
            match attr {
                JSXAttributeItem::SpreadAttribute(spread) => self.walk_expr(&spread.argument),
                JSXAttributeItem::Attribute(a) => match &a.value {
                    Some(JSXAttributeValue::ExpressionContainer(c)) => {
                        if let Some(e) = c.expression.as_expression() {
                            self.walk_expr(e);
                        }
                    }
                    Some(JSXAttributeValue::Element(child)) => self.walk_jsx_element(child),
                    _ => {}
                },
            }
        }
    }
    fn walk_jsx_element(&mut self, el: &JSXElement<'_>) {
        match &el.opening_element.name {
            JSXElementName::IdentifierReference(id) => {
                self.ctx.reference(&id.name, id.span);
            }
            JSXElementName::MemberExpression(m) => {
                if let Some(id) = jsx_member_root(m) {
                    self.ctx.reference(&id.name, id.span);
                }
            }
            JSXElementName::Identifier(id) => {
                let name = id.name.to_string();
                if name
                    .chars()
                    .next()
                    .map(|c| c.is_uppercase())
                    .unwrap_or(false)
                    && !self.ctx.reference_jsx(&name, id.span)
                {
                    self.ctx.jsx_component_refs.push(name);
                }
            }
            _ => {}
        }
        self.walk_attributes(el);
        for c in &el.children {
            self.walk_jsx_child(c);
        }
    }

    fn walk_jsx_child(&mut self, c: &JSXChild<'_>) {
        match c {
            JSXChild::Element(e) => self.walk_jsx_element(e),
            JSXChild::Fragment(f) => {
                for c in &f.children {
                    self.walk_jsx_child(c);
                }
            }
            JSXChild::ExpressionContainer(c) => {
                if let Some(e) = c.expression.as_expression() {
                    self.walk_expr(e);
                }
            }
            JSXChild::Spread(s) => self.walk_expr(&s.expression),
            _ => {}
        }
    }
}

fn jsx_member_root<'x, 'a>(m: &'x JSXMemberExpression<'a>) -> Option<&'x IdentifierReference<'a>> {
    match &m.object {
        JSXMemberExpressionObject::IdentifierReference(id) => Some(id),
        JSXMemberExpressionObject::MemberExpression(inner) => jsx_member_root(inner),
        JSXMemberExpressionObject::ThisExpression(_) => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_function(
    src: &str,
    name: &str,
    scope: &str,
    params: &FormalParameters<'_>,
    body: Option<&FunctionBody<'_>>,
    arrow_expr: Option<&Expression<'_>>,
    _span: Span,
    is_async: bool,
    is_generator: bool,
) -> (u32, Option<CloneEntry>) {
    let mut fc = FnCounter { cyclomatic: 1 };
    let mut cb = FnCanon::new(src.to_string(), is_async, is_generator);
    cb.declare_params(params);
    if let Some(b) = body {
        for s in &b.statements {
            fc.count_stmt(s);
        }
        cb.predeclare_block(&b.statements);
        for s in &b.statements {
            cb.canon_stmt(s);
        }
    } else if let Some(e) = arrow_expr {
        fc.count_expr(e);
        cb.canon_expr(e);
    }
    let clone = if cb.builder.is_skipped() {
        None
    } else {
        let (hash, tokens, canonical) = cb.builder.fingerprint();
        Some(CloneEntry {
            hash,
            tokens,
            canonical,
            name: name.to_string(),
            scope: scope.to_string(),
            skip_reason: None,
        })
    };
    (fc.cyclomatic, clone)
}

struct FnCounter {
    cyclomatic: u32,
}

impl FnCounter {
    fn count_vardecl(&mut self, v: &VariableDeclaration<'_>) {
        for d in &v.declarations {
            if let Some(i) = &d.init {
                self.count_expr(i);
            }
        }
    }

    fn count_stmt(&mut self, s: &Statement<'_>) {
        match s {
            Statement::IfStatement(i) => {
                self.cyclomatic += 1;
                self.count_expr(&i.test);
                self.count_stmt(&i.consequent);
                if let Some(a) = &i.alternate {
                    self.count_stmt(a);
                }
            }
            _ => self.count_stmt_for(s),
        }
    }

    fn count_stmt_for(&mut self, s: &Statement<'_>) {
        match s {
            Statement::ForStatement(f) => {
                self.cyclomatic += 1;
                if let Some(init) = &f.init {
                    match init {
                        ForStatementInit::VariableDeclaration(v) => self.count_vardecl(v),
                        other => {
                            if let Some(e) = other.as_expression() {
                                self.count_expr(e);
                            }
                        }
                    }
                }
                if let Some(t) = &f.test {
                    self.count_expr(t);
                }
                if let Some(u) = &f.update {
                    self.count_expr(u);
                }
                self.count_stmt(&f.body);
            }
            _ => self.count_stmt_loops(s),
        }
    }

    fn count_stmt_loops(&mut self, s: &Statement<'_>) {
        match s {
            Statement::ForInStatement(f) => {
                self.cyclomatic += 1;
                self.count_expr(&f.right);
                self.count_stmt(&f.body);
            }
            Statement::ForOfStatement(f) => {
                self.cyclomatic += 1;
                self.count_expr(&f.right);
                self.count_stmt(&f.body);
            }
            Statement::WhileStatement(w) => {
                self.cyclomatic += 1;
                self.count_expr(&w.test);
                self.count_stmt(&w.body);
            }
            Statement::DoWhileStatement(d) => {
                self.cyclomatic += 1;
                self.count_stmt(&d.body);
                self.count_expr(&d.test);
            }
            _ => self.count_stmt_switch(s),
        }
    }

    fn count_stmt_switch(&mut self, s: &Statement<'_>) {
        match s {
            Statement::SwitchStatement(sw) => {
                self.count_expr(&sw.discriminant);
                for c in &sw.cases {
                    if c.test.is_some() {
                        self.cyclomatic += 1;
                    }
                    if let Some(t) = &c.test {
                        self.count_expr(t);
                    }
                    for s in &c.consequent {
                        self.count_stmt(s);
                    }
                }
            }
            _ => self.count_stmt_try(s),
        }
    }

    fn count_stmt_try(&mut self, s: &Statement<'_>) {
        match s {
            Statement::TryStatement(t) => {
                if t.handler.is_some() {
                    self.cyclomatic += 1;
                }
                for s in &t.block.body {
                    self.count_stmt(s);
                }
                if let Some(h) = &t.handler {
                    for s in &h.body.body {
                        self.count_stmt(s);
                    }
                }
                if let Some(f) = &t.finalizer {
                    for s in &f.body {
                        self.count_stmt(s);
                    }
                }
            }
            _ => self.count_stmt_blocks(s),
        }
    }

    fn count_stmt_blocks(&mut self, s: &Statement<'_>) {
        match s {
            Statement::BlockStatement(b) => {
                for s in &b.body {
                    self.count_stmt(s);
                }
            }
            Statement::LabeledStatement(l) => self.count_stmt(&l.body),
            Statement::ExpressionStatement(e) => self.count_expr(&e.expression),
            Statement::ReturnStatement(r) => {
                if let Some(a) = &r.argument {
                    self.count_expr(a);
                }
            }
            Statement::ThrowStatement(t) => self.count_expr(&t.argument),
            Statement::VariableDeclaration(v) => self.count_vardecl(v),
            _ => self.count_stmt_exports(s),
        }
    }

    fn count_stmt_exports(&mut self, s: &Statement<'_>) {
        match s {
            Statement::ExportDeclaration(d) => {
                if let Declaration::VariableDeclaration(v) = &d.declaration {
                    self.count_vardecl(v);
                }
            }
            Statement::ExportDefaultDeclaration(d) => {
                if let Some(e) = d.declaration.as_expression() {
                    self.count_expr(e);
                }
            }
            Statement::WithStatement(w) => {
                self.count_expr(&w.object);
                self.count_stmt(&w.body);
            }
            _ => {}
        }
    }

    fn count_member(&mut self, m: &MemberExpression<'_>) {
        match m {
            MemberExpression::ComputedMemberExpression(m) => {
                self.count_expr(&m.object);
                self.count_expr(&m.expression);
            }
            MemberExpression::StaticMemberExpression(m) => self.count_expr(&m.object),
            MemberExpression::PrivateFieldExpression(m) => self.count_expr(&m.object),
        }
    }

    fn count_expr(&mut self, e: &Expression<'_>) {
        match e {
            Expression::BinaryExpression(b) => {
                self.count_expr(&b.left);
                self.count_expr(&b.right);
            }
            Expression::LogicalExpression(l) => {
                if matches!(l.operator, LogicalOperator::And | LogicalOperator::Or) {
                    self.cyclomatic += 1;
                }
                self.count_expr(&l.left);
                self.count_expr(&l.right);
            }
            Expression::ConditionalExpression(c) => {
                self.cyclomatic += 1;
                self.count_expr(&c.test);
                self.count_expr(&c.consequent);
                self.count_expr(&c.alternate);
            }
            _ => self.count_expr_calls(e),
        }
    }

    fn count_expr_calls(&mut self, e: &Expression<'_>) {
        match e {
            Expression::CallExpression(c) => {
                self.count_expr(&c.callee);
                for a in &c.arguments {
                    if let Some(e) = a.as_expression() {
                        self.count_expr(e);
                    }
                }
            }
            Expression::NewExpression(n) => {
                self.count_expr(&n.callee);
                for a in &n.arguments {
                    if let Some(e) = a.as_expression() {
                        self.count_expr(e);
                    }
                }
            }
            _ => self.count_expr_sequence(e),
        }
    }

    fn count_expr_sequence(&mut self, e: &Expression<'_>) {
        match e {
            Expression::ArrowFunctionExpression(_)
            | Expression::FunctionExpression(_)
            | Expression::ClassExpression(_) => {}
            Expression::ImportExpression(i) => self.count_expr(&i.source),
            Expression::AssignmentExpression(a) => self.count_expr(&a.right),
            Expression::SequenceExpression(s) => {
                for e in &s.expressions {
                    self.count_expr(e);
                }
            }
            Expression::ArrayExpression(a) => {
                for el in &a.elements {
                    if let Some(e) = el.as_expression() {
                        self.count_expr(e);
                    }
                }
            }
            _ => self.count_expr_object(e),
        }
    }

    fn count_expr_object(&mut self, e: &Expression<'_>) {
        match e {
            Expression::ObjectExpression(o) => {
                for p in &o.properties {
                    match p {
                        ObjectPropertyKind::ObjectProperty(p) => {
                            if p.computed {
                                if let Some(e) = p.key.as_expression() {
                                    self.count_expr(e);
                                }
                            }
                            if !matches!(
                                p.value,
                                Expression::FunctionExpression(_)
                                    | Expression::ArrowFunctionExpression(_)
                            ) {
                                self.count_expr(&p.value);
                            }
                        }
                        ObjectPropertyKind::SpreadProperty(s) => self.count_expr(&s.argument),
                    }
                }
            }
            _ => self.count_expr_templates(e),
        }
    }

    fn count_expr_templates(&mut self, e: &Expression<'_>) {
        match e {
            Expression::TemplateLiteral(t) => {
                for e in &t.expressions {
                    self.count_expr(e);
                }
            }
            Expression::TaggedTemplateExpression(t) => {
                self.count_expr(&t.tag);
                for e in &t.quasi.expressions {
                    self.count_expr(e);
                }
            }
            Expression::AwaitExpression(a) => self.count_expr(&a.argument),
            Expression::UnaryExpression(u) => self.count_expr(&u.argument),
            Expression::ParenthesizedExpression(p) => self.count_expr(&p.expression),
            _ => self.count_expr_chain(e),
        }
    }

    fn count_expr_chain(&mut self, e: &Expression<'_>) {
        match e {
            Expression::ChainExpression(c) => match &c.expression {
                ChainElement::CallExpression(call) => {
                    self.count_expr(&call.callee);
                    for a in &call.arguments {
                        if let Some(e) = a.as_expression() {
                            self.count_expr(e);
                        }
                    }
                }
                ChainElement::TSNonNullExpression(t) => self.count_expr(&t.expression),
                other => {
                    if let Some(m) = other.as_member_expression() {
                        self.count_member(m);
                    }
                }
            },
            _ => self.count_expr_jsx(e),
        }
    }

    fn count_expr_jsx(&mut self, e: &Expression<'_>) {
        match e {
            Expression::JSXElement(el) => self.count_jsx_element(el),
            Expression::JSXFragment(f) => self.count_jsx_children(&f.children),
            Expression::TSAsExpression(t) => self.count_expr(&t.expression),
            Expression::TSSatisfiesExpression(t) => self.count_expr(&t.expression),
            Expression::TSNonNullExpression(t) => self.count_expr(&t.expression),
            Expression::TSTypeAssertion(t) => self.count_expr(&t.expression),
            Expression::TSInstantiationExpression(t) => self.count_expr(&t.expression),
            _ => self.count_expr_yield(e),
        }
    }

    fn count_expr_yield(&mut self, e: &Expression<'_>) {
        match e {
            Expression::YieldExpression(y) => {
                if let Some(a) = &y.argument {
                    self.count_expr(a);
                }
            }
            other => {
                if let Some(m) = other.as_member_expression() {
                    self.count_member(m);
                }
            }
        }
    }

    fn count_jsx_element(&mut self, el: &JSXElement<'_>) {
        for attr in &el.opening_element.attributes {
            if let JSXAttributeItem::Attribute(a) = attr {
                if let Some(JSXAttributeValue::ExpressionContainer(c)) = &a.value {
                    if let Some(e) = c.expression.as_expression() {
                        self.count_expr(e);
                    }
                }
            }
        }
        self.count_jsx_children(&el.children);
    }

    fn count_jsx_children(&mut self, children: &[JSXChild<'_>]) {
        for c in children {
            match c {
                JSXChild::Element(e) => self.count_jsx_element(e),
                JSXChild::Fragment(f) => self.count_jsx_children(&f.children),
                JSXChild::ExpressionContainer(c) => {
                    if let Some(e) = c.expression.as_expression() {
                        self.count_expr(e);
                    }
                }
                JSXChild::Spread(s) => self.count_expr(&s.expression),
                _ => {}
            }
        }
    }
}

struct FnCanon {
    builder: CloneBuilder,
    src: String,
    is_async: bool,
    is_generator: bool,
}

impl FnCanon {
    fn new(src: String, is_async: bool, is_generator: bool) -> Self {
        FnCanon {
            builder: CloneBuilder::new(),
            src,
            is_async,
            is_generator,
        }
    }

    fn declare_params(&mut self, params: &FormalParameters<'_>) {
        if self.is_async {
            self.builder.tok_keyword("async");
        }
        if self.is_generator {
            self.builder.tok_keyword("function*");
        }
        let mut names = Vec::new();
        for item in &params.items {
            collect_pattern_names(&item.pattern, &mut names);
        }
        if let Some(rest) = &params.rest {
            collect_pattern_names(&rest.rest.argument, &mut names);
        }
        // Parameter shape (arity, destructuring keys, defaults) is part of the
        // body fingerprint so unused parameters still distinguish two
        // functions. Names are bound in first-appearance order while the
        // parameter list is walked, so renamed parameters get the same slots.
        // Only the number of parameters is emitted as a token; the parameter
        // kinds themselves are walked by `pshape` tokens so the arity counts
        // as one significant token.
        self.builder.tok_keyword("pshape");
        self.builder.tok_literal(&names.len().to_string());
        for item in &params.items {
            self.bind_pattern_then_canon(&item.pattern);
        }
        if let Some(rest) = &params.rest {
            self.builder.tok_operator("...");
            self.bind_pattern_then_canon(&rest.rest.argument);
        }
        self.builder.tok_keyword("body");
    }

    fn pattern_value(&mut self, pat: &BindingPattern<'_>, bind: bool) {
        if bind {
            self.bind_pattern_then_canon(pat);
        } else {
            self.canon_pattern(pat);
        }
    }
    fn object_pattern(&mut self, o: &ObjectPattern<'_>, bind: bool) {
        self.builder.tok_punct("{");
        for (i, prop) in o.properties.iter().enumerate() {
            if i > 0 {
                self.builder.tok_punct(",");
            }
            if prop.computed {
                if let Some(e) = prop.key.as_expression() {
                    self.canon_expr(e);
                }
            } else if let Some(k) = prop_key_name(&prop.key) {
                self.builder.tok_member(&k);
            }
            self.builder.tok_operator(":");
            self.pattern_value(&prop.value, bind);
        }
        if let Some(r) = &o.rest {
            self.builder.tok_operator("...");
            self.pattern_value(&r.argument, bind);
        }
        self.builder.tok_punct("}");
    }
    fn bind_pattern_then_canon(&mut self, pat: &BindingPattern<'_>) {
        match pat {
            BindingPattern::BindingIdentifier(id) => {
                if self.builder.is_bound(&id.name) {
                    self.builder
                        .skip(format!("shadowed or repeated parameter `{}`", id.name));
                } else {
                    self.builder.bind(&id.name);
                }
                self.ident(&id.name);
            }
            BindingPattern::ObjectPattern(o) => {
                self.object_pattern(o, true);
            }
            BindingPattern::ArrayPattern(a) => {
                self.builder.tok_punct("[");
                for el in a.elements.iter().flatten() {
                    self.bind_pattern_then_canon(el);
                    self.builder.tok_punct(",");
                }
                if let Some(r) = &a.rest {
                    self.builder.tok_operator("...");
                    self.bind_pattern_then_canon(&r.argument);
                }
                self.builder.tok_punct("]");
            }
            BindingPattern::AssignmentPattern(a) => {
                self.bind_pattern_then_canon(&a.left);
                self.builder.tok_operator("=");
                self.canon_expr(&a.right);
            }
        }
    }

    fn ident(&mut self, name: &str) {
        if self.builder.is_bound(name) {
            self.builder.tok_bound(name);
        } else {
            self.builder.tok_free(name);
        }
    }

    fn canon_pattern(&mut self, pat: &BindingPattern<'_>) {
        match pat {
            BindingPattern::BindingIdentifier(id) => self.ident(&id.name),
            BindingPattern::ObjectPattern(o) => {
                self.object_pattern(o, false);
            }
            BindingPattern::ArrayPattern(a) => {
                self.builder.tok_punct("[");
                for el in a.elements.iter().flatten() {
                    self.canon_pattern(el);
                    self.builder.tok_punct(",");
                }
                if let Some(r) = &a.rest {
                    self.builder.tok_operator("...");
                    self.canon_pattern(&r.argument);
                }
                self.builder.tok_punct("]");
            }
            BindingPattern::AssignmentPattern(a) => {
                self.canon_pattern(&a.left);
                self.builder.tok_operator("=");
                self.canon_expr(&a.right);
            }
        }
    }

    fn bind_pattern(&mut self, pat: &BindingPattern<'_>) {
        let mut names = Vec::new();
        collect_pattern_names(pat, &mut names);
        for n in &names {
            if self.builder.is_bound(n) {
                self.builder.skip(format!("shadowed binding `{n}`"));
            }
        }
        for n in &names {
            self.builder.bind(n);
        }
    }

    fn predeclare_block(&mut self, stmts: &[Statement<'_>]) {
        for s in stmts {
            if let Statement::FunctionDeclaration(f) = s {
                if let Some(id) = &f.id {
                    let name = id.name.to_string();
                    if !self.builder.is_bound(&name) {
                        self.builder.bind(&name);
                    }
                }
            }
        }
    }

    fn var_kind(v: &VariableDeclaration<'_>) -> &'static str {
        match v.kind {
            VariableDeclarationKind::Const => "const",
            VariableDeclarationKind::Let => "let",
            _ => "var",
        }
    }

    fn canon_var_decl(&mut self, v: &VariableDeclaration<'_>) {
        self.builder.tok_keyword(Self::var_kind(v));
        for (i, d) in v.declarations.iter().enumerate() {
            if i > 0 {
                self.builder.tok_punct(",");
            }
            // Bind the declared names before canonicalizing the initializer:
            // references to the variable inside its initializer must get the
            // declared name's slot, not a fresh one.
            self.bind_pattern(&d.id);
            self.canon_pattern(&d.id);
            if let Some(init) = &d.init {
                self.builder.tok_operator("=");
                self.canon_expr(init);
            }
        }
    }

    fn canon_for_body(&mut self, body: &Statement<'_>) {
        self.canon_stmt(body);
    }

    fn canon_stmt(&mut self, s: &Statement<'_>) {
        match s {
            Statement::ExpressionStatement(e) => {
                self.canon_expr(&e.expression);
                self.builder.tok_punct(";");
            }
            Statement::ReturnStatement(r) => {
                self.builder.tok_keyword("return");
                if let Some(a) = &r.argument {
                    self.canon_expr(a);
                }
                self.builder.tok_punct(";");
            }
            Statement::VariableDeclaration(v) => {
                self.canon_var_decl(v);
                self.builder.tok_punct(";");
            }
            Statement::IfStatement(i) => {
                self.builder.tok_keyword("if");
                self.builder.tok_punct("(");
                self.canon_expr(&i.test);
                self.builder.tok_punct(")");
                self.canon_stmt(&i.consequent);
                if let Some(a) = &i.alternate {
                    self.builder.tok_keyword("else");
                    self.canon_stmt(a);
                }
            }
            Statement::BlockStatement(b) => self.canon_block(&b.body),
            _ => self.canon_stmt_for(s),
        }
    }

    fn canon_stmt_for(&mut self, s: &Statement<'_>) {
        match s {
            Statement::ForStatement(f) => {
                self.builder.tok_keyword("for");
                self.builder.tok_punct("(");
                if let Some(init) = &f.init {
                    match init {
                        ForStatementInit::VariableDeclaration(v) => self.canon_var_decl(v),
                        other => {
                            if let Some(e) = other.as_expression() {
                                self.canon_expr(e);
                            }
                        }
                    }
                }
                self.builder.tok_punct(";");
                if let Some(t) = &f.test {
                    self.canon_expr(t);
                }
                self.builder.tok_punct(";");
                if let Some(u) = &f.update {
                    self.canon_expr(u);
                }
                self.builder.tok_punct(")");
                self.canon_for_body(&f.body);
            }
            _ => self.canon_stmt_loops(s),
        }
    }

    fn canon_stmt_loops(&mut self, s: &Statement<'_>) {
        match s {
            Statement::ForInStatement(f) => {
                self.builder.tok_keyword("forin");
                self.canon_for_left(&f.left);
                self.canon_expr(&f.right);
                self.canon_stmt(&f.body);
            }
            Statement::ForOfStatement(f) => {
                self.builder.tok_keyword("forof");
                self.canon_for_left(&f.left);
                self.canon_expr(&f.right);
                self.canon_stmt(&f.body);
            }
            Statement::WhileStatement(w) => {
                self.builder.tok_keyword("while");
                self.builder.tok_punct("(");
                self.canon_expr(&w.test);
                self.builder.tok_punct(")");
                self.canon_stmt(&w.body);
            }
            Statement::DoWhileStatement(d) => {
                self.builder.tok_keyword("do");
                self.canon_stmt(&d.body);
                self.builder.tok_keyword("while");
                self.builder.tok_punct("(");
                self.canon_expr(&d.test);
                self.builder.tok_punct(")");
            }
            Statement::BreakStatement(_) => self.builder.tok_keyword("break"),
            Statement::ContinueStatement(_) => self.builder.tok_keyword("continue"),
            Statement::ThrowStatement(t) => {
                self.builder.tok_keyword("throw");
                self.canon_expr(&t.argument);
            }
            _ => self.canon_stmt_try(s),
        }
    }

    fn canon_stmt_try(&mut self, s: &Statement<'_>) {
        match s {
            Statement::TryStatement(t) => {
                self.builder.tok_keyword("try");
                self.canon_block(&t.block.body);
                if let Some(h) = &t.handler {
                    self.builder.tok_keyword("catch");
                    if let Some(p) = &h.param {
                        self.canon_pattern(&p.pattern);
                        self.bind_pattern(&p.pattern);
                    }
                    self.canon_block(&h.body.body);
                }
                if let Some(f) = &t.finalizer {
                    self.builder.tok_keyword("finally");
                    self.canon_block(&f.body);
                }
            }
            _ => self.canon_stmt_switch(s),
        }
    }

    fn canon_stmt_switch(&mut self, s: &Statement<'_>) {
        match s {
            Statement::SwitchStatement(sw) => {
                self.builder.tok_keyword("switch");
                self.builder.tok_punct("(");
                self.canon_expr(&sw.discriminant);
                self.builder.tok_punct(")");
                self.builder.tok_punct("{");
                for c in &sw.cases {
                    match &c.test {
                        Some(t) => {
                            self.builder.tok_keyword("case");
                            self.canon_expr(t);
                        }
                        None => self.builder.tok_keyword("default"),
                    }
                    self.builder.tok_punct(":");
                    for s in &c.consequent {
                        self.canon_stmt(s);
                    }
                }
                self.builder.tok_punct("}");
            }
            _ => self.canon_stmt_declarations(s),
        }
    }

    fn canon_stmt_declarations(&mut self, s: &Statement<'_>) {
        match s {
            Statement::EmptyStatement(_) => {}
            Statement::DebuggerStatement(_) => self.builder.tok_keyword("debugger"),
            Statement::FunctionDeclaration(_) => self.builder.skip("nested declaration"),
            Statement::ClassDeclaration(_) => self.builder.skip("nested class"),
            Statement::LabeledStatement(_) | Statement::WithStatement(_) => {
                self.builder.skip("statement outside normalization support")
            }
            _ => self.builder.skip("statement outside normalization support"),
        }
    }

    fn canon_for_left(&mut self, t: &ForStatementLeft<'_>) {
        if let ForStatementLeft::VariableDeclaration(v) = t {
            self.builder.tok_keyword(Self::var_kind(v));
            for d in &v.declarations {
                // Bind the loop variable before emitting it so the pattern
                // itself canonicalizes as a bound slot, exactly like a `let`/
                // `const` declaration inside the body.
                self.bind_pattern(&d.id);
                self.canon_pattern(&d.id);
            }
            return;
        }
        if let Some(a) = t.as_assignment_target() {
            self.canon_assignment_target(a);
        }
    }

    fn canon_assignment_target(&mut self, t: &AssignmentTarget<'_>) {
        if let Some(s) = t.as_simple_assignment_target() {
            match s {
                SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => self.ident(&id.name),
                SimpleAssignmentTarget::TSAsExpression(x) => self.canon_expr(&x.expression),
                SimpleAssignmentTarget::TSSatisfiesExpression(x) => self.canon_expr(&x.expression),
                SimpleAssignmentTarget::TSNonNullExpression(x) => self.canon_expr(&x.expression),
                SimpleAssignmentTarget::TSTypeAssertion(x) => self.canon_expr(&x.expression),
                other => {
                    if let Some(m) = other.as_member_expression() {
                        self.canon_member(m);
                    }
                }
            }
        } else {
            self.builder.skip("destructuring assignment");
        }
    }

    fn canon_member(&mut self, m: &MemberExpression<'_>) {
        match m {
            MemberExpression::StaticMemberExpression(m) => {
                self.canon_expr(&m.object);
                self.builder.tok_operator(".");
                self.builder.tok_member(&m.property.name);
            }
            MemberExpression::ComputedMemberExpression(m) => {
                self.canon_expr(&m.object);
                self.builder.tok_punct("[");
                self.canon_expr(&m.expression);
                self.builder.tok_punct("]");
            }
            MemberExpression::PrivateFieldExpression(m) => {
                self.canon_expr(&m.object);
                self.builder.tok_operator(".");
                self.builder.tok_member(&format!("#{}", m.field.name));
            }
        }
    }

    fn canon_block(&mut self, stmts: &[Statement<'_>]) {
        self.builder.tok_punct("{");
        self.predeclare_block(stmts);
        for s in stmts {
            self.canon_stmt(s);
        }
        self.builder.tok_punct("}");
    }

    fn literal_text(&self, span: Span) -> String {
        let start = (span.start as usize).min(self.src.len());
        let end = (span.end as usize).min(self.src.len());
        let s =
            if start <= end && self.src.is_char_boundary(start) && self.src.is_char_boundary(end) {
                &self.src[start..end]
            } else {
                "\"\""
            };
        s.replace(['\'', '`'], "\"")
    }

    fn canon_expr(&mut self, e: &Expression<'_>) {
        match e {
            Expression::NumericLiteral(n) => {
                let raw = n
                    .raw
                    .as_ref()
                    .map(|r| r.as_str().to_string())
                    .unwrap_or_else(|| n.value.to_string());
                self.builder.tok_literal(&normalize_number(&raw));
            }
            Expression::StringLiteral(s) => {
                let t = self.literal_text(s.span);
                self.builder.tok_literal(&t);
            }
            Expression::BooleanLiteral(b) => {
                self.builder
                    .tok_literal(if b.value { "true" } else { "false" })
            }
            Expression::NullLiteral(_) => self.builder.tok_literal("null"),
            Expression::BigIntLiteral(b) => {
                let raw = b
                    .raw
                    .as_ref()
                    .map(|r| r.as_str().to_string())
                    .unwrap_or_else(|| b.value.as_str().to_string());
                self.builder.tok_literal(&raw.to_ascii_lowercase());
            }
            Expression::RegExpLiteral(r) => {
                let raw = r
                    .raw
                    .as_ref()
                    .map(|s| s.as_str().to_string())
                    .unwrap_or_default();
                self.builder.tok_literal(&raw);
            }
            _ => self.canon_expr_template(e),
        }
    }

    fn canon_expr_template(&mut self, e: &Expression<'_>) {
        match e {
            Expression::TemplateLiteral(t) => {
                self.builder.tok_operator("`");
                for q in &t.quasis {
                    self.builder
                        .tok_literal(&format!("\"{}\"", q.value.raw.replace('`', "\"")));
                    self.builder.tok_keyword("${");
                }
                for e in &t.expressions {
                    self.canon_expr(e);
                    self.builder.tok_punct("}");
                }
                self.builder.tok_operator("`");
            }
            Expression::Identifier(id) => self.ident(&id.name),
            Expression::ThisExpression(_) => self.builder.tok_free("this"),
            Expression::Super(_) => self.builder.tok_free("super"),
            Expression::ParenthesizedExpression(p) => self.canon_expr(&p.expression),
            _ => self.canon_expr_operators(e),
        }
    }

    fn canon_expr_operators(&mut self, e: &Expression<'_>) {
        match e {
            Expression::BinaryExpression(b) => {
                self.canon_expr(&b.left);
                self.builder.tok_operator(b.operator.as_str());
                self.canon_expr(&b.right);
            }
            Expression::LogicalExpression(l) => {
                self.canon_expr(&l.left);
                self.builder.tok_operator(l.operator.as_str());
                self.canon_expr(&l.right);
            }
            Expression::UnaryExpression(u) => {
                let op = u.operator.as_str();
                self.builder.tok_operator(op);
                self.canon_expr(&u.argument);
            }
            Expression::UpdateExpression(u) => {
                let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = &u.argument else {
                    self.builder.skip("update of member expression");
                    return;
                };
                let op = match u.operator {
                    oxc_syntax::operator::UpdateOperator::Increment => "++",
                    oxc_syntax::operator::UpdateOperator::Decrement => "--",
                };
                if u.prefix {
                    self.builder.tok_operator(op);
                    self.ident(&id.name);
                } else {
                    self.ident(&id.name);
                    self.builder.tok_operator(op);
                }
            }
            _ => self.canon_expr_calls(e),
        }
    }

    fn canon_expr_calls(&mut self, e: &Expression<'_>) {
        match e {
            Expression::AssignmentExpression(a) => {
                self.canon_assignment_target(&a.left);
                self.builder.tok_operator(a.operator.as_str());
                self.canon_expr(&a.right);
            }
            Expression::CallExpression(c) => {
                self.canon_expr(&c.callee);
                self.builder.tok_punct("(");
                for a in &c.arguments {
                    match a {
                        Argument::SpreadElement(s) => {
                            self.builder.tok_operator("...");
                            self.canon_expr(&s.argument);
                        }
                        other => {
                            if let Some(e) = other.as_expression() {
                                self.canon_expr(e);
                            }
                        }
                    }
                    self.builder.tok_punct(",");
                }
                self.builder.tok_punct(")");
            }
            Expression::NewExpression(n) => {
                self.builder.tok_keyword("new");
                self.canon_expr(&n.callee);
                self.builder.tok_punct("(");
                for a in &n.arguments {
                    if let Some(e) = a.as_expression() {
                        self.canon_expr(e);
                    }
                    self.builder.tok_punct(",");
                }
                self.builder.tok_punct(")");
            }
            _ => self.canon_expr_array(e),
        }
    }

    fn canon_expr_array(&mut self, e: &Expression<'_>) {
        match e {
            Expression::ConditionalExpression(c) => {
                self.canon_expr(&c.test);
                self.builder.tok_operator("?");
                self.canon_expr(&c.consequent);
                self.builder.tok_operator(":");
                self.canon_expr(&c.alternate);
            }
            Expression::ArrayExpression(a) => {
                self.builder.tok_punct("[");
                for el in &a.elements {
                    match el {
                        ArrayExpressionElement::SpreadElement(s) => {
                            self.builder.tok_operator("...");
                            self.canon_expr(&s.argument);
                        }
                        ArrayExpressionElement::Elision(_) => self.builder.tok_punct(","),
                        other => {
                            if let Some(e) = other.as_expression() {
                                self.canon_expr(e);
                            }
                        }
                    }
                    self.builder.tok_punct(",");
                }
                self.builder.tok_punct("]");
            }
            _ => self.canon_expr_object(e),
        }
    }

    fn canon_expr_object(&mut self, e: &Expression<'_>) {
        match e {
            Expression::ObjectExpression(o) => {
                self.builder.tok_punct("{");
                for p in &o.properties {
                    match p {
                        ObjectPropertyKind::ObjectProperty(p) => {
                            if p.computed {
                                if let Some(e) = p.key.as_expression() {
                                    self.canon_expr(e);
                                }
                            } else if let Some(k) = prop_key_name(&p.key) {
                                self.builder.tok_member(&k);
                            }
                            if p.shorthand {
                                if let PropertyKey::StaticIdentifier(id) = &p.key {
                                    self.ident(&id.name);
                                }
                            } else {
                                self.builder.tok_operator(":");
                                self.canon_expr(&p.value);
                            }
                            self.builder.tok_punct(",");
                        }
                        ObjectPropertyKind::SpreadProperty(s) => {
                            self.builder.tok_operator("...");
                            self.canon_expr(&s.argument);
                            self.builder.tok_punct(",");
                        }
                    }
                }
                self.builder.tok_punct("}");
            }
            _ => self.canon_expr_chain(e),
        }
    }

    fn canon_expr_chain(&mut self, e: &Expression<'_>) {
        match e {
            Expression::ChainExpression(c) => {
                self.builder.tok_keyword("chain");
                match &c.expression {
                    ChainElement::CallExpression(call) => {
                        self.canon_expr(&call.callee);
                        self.builder.tok_punct("(");
                        for a in &call.arguments {
                            if let Some(e) = a.as_expression() {
                                self.canon_expr(e);
                            }
                            self.builder.tok_punct(",");
                        }
                        self.builder.tok_punct(")");
                    }
                    ChainElement::TSNonNullExpression(t) => self.canon_expr(&t.expression),
                    other => {
                        if let Some(m) = other.as_member_expression() {
                            self.canon_member(m);
                        }
                    }
                }
            }
            _ => self.canon_expr_sequence(e),
        }
    }

    fn canon_expr_sequence(&mut self, e: &Expression<'_>) {
        match e {
            Expression::AwaitExpression(a) => {
                self.builder.tok_keyword("await");
                self.canon_expr(&a.argument);
            }
            Expression::SequenceExpression(s) => {
                for e in &s.expressions {
                    self.canon_expr(e);
                    self.builder.tok_punct(",");
                }
            }
            Expression::TaggedTemplateExpression(t) => {
                self.canon_expr(&t.tag);
                self.builder.tok_operator("`");
                for q in &t.quasi.quasis {
                    self.builder
                        .tok_literal(&format!("\"{}\"", q.value.raw.replace('`', "\"")));
                    self.builder.tok_keyword("${");
                }
                for e in &t.quasi.expressions {
                    self.canon_expr(e);
                    self.builder.tok_punct("}");
                }
                self.builder.tok_operator("`");
            }
            _ => self.canon_expr_typescript(e),
        }
    }

    fn canon_expr_typescript(&mut self, e: &Expression<'_>) {
        match e {
            Expression::TSAsExpression(t) => self.canon_expr(&t.expression),
            Expression::TSSatisfiesExpression(t) => self.canon_expr(&t.expression),
            Expression::TSNonNullExpression(t) => self.canon_expr(&t.expression),
            Expression::TSTypeAssertion(t) => self.canon_expr(&t.expression),
            Expression::TSInstantiationExpression(t) => self.canon_expr(&t.expression),
            Expression::FunctionExpression(_)
            | Expression::ArrowFunctionExpression(_)
            | Expression::ClassExpression(_) => {
                self.builder.tok_keyword("fnval");
            }
            _ => self.canon_expr_yield(e),
        }
    }

    fn canon_expr_yield(&mut self, e: &Expression<'_>) {
        match e {
            Expression::YieldExpression(y) => {
                self.builder.tok_keyword("yield");
                if let Some(a) = &y.argument {
                    self.canon_expr(a);
                }
            }
            Expression::ImportMeta(_) | Expression::NewTarget(_) => {
                self.builder.skip("meta property")
            }
            Expression::ImportExpression(_) => self.builder.skip("dynamic import"),
            Expression::JSXElement(_) | Expression::JSXFragment(_) => self.builder.skip("JSX"),
            other => {
                if let Some(m) = other.as_member_expression() {
                    self.canon_member(m);
                } else {
                    self.builder
                        .skip("expression outside normalization support");
                }
            }
        }
    }
}

/// Parse one JS/TS/JSX/TSX file.
fn declaration_exports(
    ctx: &Ctx,
    body: &[Statement<'_>],
    raw: &mut Vec<RawSpecifier>,
    exports: &mut Vec<ExportEntry>,
) {
    // Declaration files only contribute exports (types), no runtime symbols.
    for stmt in body {
        match stmt {
            Statement::ExportNamedDeclaration(d) => {
                for spec in &d.specifiers {
                    let exported = module_export_name(&spec.exported);
                    exports.push(ExportEntry {
                        name: exported,
                        kind: ExportKind::Named,
                        type_only: true,
                    });
                }
            }
            Statement::ExportFromDeclaration(d) => {
                let (line, column) = ctx.pos(d.source.span.start);
                let idx = raw.len();
                let reexports = parse_export_specifiers(&d.specifiers, idx, raw, exports);
                raw.push(RawSpecifier {
                    specifier: d.source.value.as_str().unwrap_or("").to_string(),
                    type_only: true,
                    side_effect: false,
                    line,
                    column,
                    bindings: Vec::new(),
                    reexports,
                    is_reexport: true,
                });
            }
            Statement::ExportAllDeclaration(d) => {
                let (line, column) = ctx.pos(d.source.span.start);
                raw.push(RawSpecifier {
                    specifier: d.source.value.as_str().unwrap_or("").to_string(),
                    type_only: true,
                    side_effect: false,
                    line,
                    column,
                    bindings: Vec::new(),
                    reexports: vec![("*".into(), "*".into())],
                    is_reexport: true,
                });
            }
            Statement::ExportDeclaration(d) => match &d.declaration {
                Declaration::TSTypeAliasDeclaration(t) => exports.push(ExportEntry {
                    name: t.id.name.to_string(),
                    kind: ExportKind::Named,
                    type_only: true,
                }),
                Declaration::TSInterfaceDeclaration(t) => exports.push(ExportEntry {
                    name: t.id.name.to_string(),
                    kind: ExportKind::Named,
                    type_only: true,
                }),
                Declaration::TSEnumDeclaration(t) => exports.push(ExportEntry {
                    name: t.id.name.to_string(),
                    kind: ExportKind::Named,
                    type_only: false,
                }),
                _ => {}
            },
            Statement::ExportDefaultDeclaration(_) => exports.push(ExportEntry {
                name: "default".into(),
                kind: ExportKind::Default,
                type_only: true,
            }),
            _ => {}
        }
    }
}
/// Parse a JS/TS/JSX/TSX file, or the inline script blocks of a Vue, Svelte
/// or HTML file. Templates and styles are masked out before parsing; source
/// positions stay aligned with the original file.
pub fn parse_js(path: &str, src: &str) -> Result<ParsedJs, String> {
    if crate::embedded::is_embedded_path(path) {
        let extracted = crate::embedded::extract_scripts(path, src).ok_or_else(|| {
            "no inline JavaScript/TypeScript block found (template-only file)".to_string()
        })?;
        let source_type = match extracted.flavor {
            crate::embedded::ScriptFlavor::JavaScript => oxc_span::SourceType::mjs(),
            crate::embedded::ScriptFlavor::Jsx => oxc_span::SourceType::jsx(),
            crate::embedded::ScriptFlavor::TypeScript => oxc_span::SourceType::ts(),
            crate::embedded::ScriptFlavor::Tsx => oxc_span::SourceType::tsx(),
        };
        return parse_js_with(
            path,
            &extracted.masked,
            source_type,
            Some(extracted.language),
        );
    }
    parse_js_with(path, src, source_type_for(path), language_for_path(path))
}

fn parse_js_with(
    path: &str,
    src: &str,
    source_type: oxc_span::SourceType,
    language: Option<crate::model::Language>,
) -> Result<ParsedJs, String> {
    let allocator = Allocator::default();
    let ret = Parser::new(&allocator, src, source_type).parse();
    if ret.fatal_error || !ret.diagnostics.is_empty() {
        let msg = ret
            .diagnostics
            .first()
            .map(|d| d.to_string())
            .unwrap_or_else(|| "syntax error".to_string());
        let first = msg
            .lines()
            .next()
            .unwrap_or("syntax error")
            .trim()
            .to_string();
        return Err(format!(
            "JavaScript/TypeScript syntax error: {}",
            truncate(&first, 160)
        ));
    }
    let is_dts = is_declaration_file(path);
    let mut ctx = Ctx::new(src, path);
    let mut exports: Vec<ExportEntry> = Vec::new();
    let mut raw: Vec<RawSpecifier> = Vec::new();

    if is_dts {
        declaration_exports(&ctx, &ret.program.body, &mut raw, &mut exports);
    } else {
        for stmt in &ret.program.body {
            declare_top(&mut ctx, stmt, &mut raw, &mut exports);
        }
        let mut w = Walker { ctx: &mut ctx };
        for stmt in &ret.program.body {
            w.walk_statement(stmt);
        }
    }

    let mut edges: Vec<ImportEdge> = Vec::new();
    for (i, r) in raw.iter().enumerate() {
        let _ = i;
        edges.push(ImportEdge {
            specifier: r.specifier.clone(),
            target: ImportTarget::Unknown(String::new()),
            type_only: r.type_only,
            side_effect: r.side_effect,
            line: r.line,
            column: r.column,
        });
    }
    let mut functions = std::mem::take(&mut ctx.functions);
    functions.sort_by(|a, b| {
        (a.line, a.column, &a.name, &a.scope).cmp(&(b.line, b.column, &b.name, &b.scope))
    });
    let extras = JsExtras {
        bindings: std::mem::take(&mut ctx.bindings),
        dynamic_imports: std::mem::take(&mut ctx.dynamic_imports),
        specifiers: raw,
        is_declaration_file: is_dts,
        free_identifiers: std::mem::take(&mut ctx.free_identifiers),
        jsx_component_refs: std::mem::take(&mut ctx.jsx_component_refs),
        exported_locals: std::mem::take(&mut ctx.exported_locals),
    };
    Ok(ParsedJs {
        facts: ModuleFacts {
            path: path.to_string(),
            language,
            module: path.to_string(),
            functions,
            imports: edges,
            exports,
            unknown_refs: Vec::new(),
        },
        extras,
    })
}

fn truncate(s: &str, n: usize) -> String {
    if s.len() <= n {
        s.to_string()
    } else {
        let mut end = n;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}...", &s[..end])
    }
}
