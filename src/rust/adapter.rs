//! Rust language adapter: parses `.rs` files with `syn`, emits module facts
//! (functions, complexity, clone fingerprints) and collects the syntactic
//! information needed to resolve Cargo packages and `mod` edges.

use crate::clone_hash::{normalize_number, CloneBuilder};
use crate::model::{CloneEntry, FunctionFact, Language, ModuleFacts};
use crate::rust::tokens::{canon_whole_macro, pat_canonical, type_canonical, type_key, TokCursor};
use crate::text::LineIndex;
use proc_macro2::{TokenStream, TokenTree};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Attribute, Block, Expr, ImplItem, Item, Macro, Meta, Stmt, TraitItem, UseTree};

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModKind {
    Outlined,
    Inline,
    /// `include!("...")`: the file is textually included into this module.
    Include,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct ModRef {
    pub name: String,
    pub kind: ModKind,
    pub line: u32,
    /// Enclosing inline module names (outermost first).
    pub enclosing: Vec<String>,
    /// `#[path = "..."]` override or the literal path of an `include!`.
    pub path_attr: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReexportKind {
    Glob,
    Single,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct Reexport {
    pub path: Vec<String>,
    pub kind: ReexportKind,
    pub names: Vec<String>,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct FnDef {
    pub name: String,
    /// Module path inside the file (dot separated, empty at file top level).
    pub module: String,
    pub line: u32,
    pub column: u32,
    pub is_pub: bool,
    /// An attribute on the fn (or on its enclosing `impl`) mentions `test`.
    pub test_attr: bool,
    pub export_or_no_mangle: bool,
    pub cfg_gate: bool,
    pub under_cfg_test: bool,
    pub has_self_param: bool,
    /// True for associated functions/methods declared inside an `impl` block or
    /// trait (including trait default methods). DEAD002 only reports private
    /// free functions, so these are guarded.
    pub in_impl: bool,
    /// `Some` reason when the function is generated inside a macro invocation.
    pub macro_generated: Option<String>,
    /// Byte offset of the function name identifier.
    pub name_offset: u32,
    /// Byte offset just past the closing brace of the body.
    pub body_end: u32,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct ParsedRust {
    pub protected_names: std::collections::BTreeSet<String>,
    pub facts: ModuleFacts,
    pub mods: Vec<ModRef>,
    pub reexports: Vec<Reexport>,
    pub fn_defs: Vec<FnDef>,
    pub is_crate_root: bool,
}

// Index opaque references once while the parsed syntax is available. Tokens
// preserve string attributes and nested macro bodies without scanning comments.
#[derive(Default)]
struct OpaqueNames(std::collections::BTreeSet<String>);

impl OpaqueNames {
    fn add(&mut self, text: &str) {
        self.0.extend(
            text.split(|c: char| c != '_' && !c.is_alphanumeric())
                .filter(|word| !word.is_empty())
                .map(str::to_owned),
        );
    }
}

impl<'ast> Visit<'ast> for OpaqueNames {
    fn visit_expr_path(&mut self, expr: &'ast syn::ExprPath) {
        let path = &expr.path;
        if path.segments.len() > 1
            && path
                .segments
                .first()
                .is_some_and(|s| matches!(s.ident.to_string().as_str(), "super" | "self" | "crate"))
        {
            if let Some(tail) = path.segments.last() {
                self.0.insert(tail.ident.to_string());
            }
        }
        visit::visit_expr_path(self, expr);
    }

    fn visit_macro(&mut self, mac: &'ast Macro) {
        self.add(&mac.tokens.to_string());
    }
    fn visit_attribute(&mut self, attr: &'ast Attribute) {
        if attr.path().is_ident("doc") {
            return;
        }
        if let Some(span) = attr.span().source_text() {
            self.add(&span);
        }
        visit::visit_attribute(self, attr);
    }
}

struct PendingFn {
    name: String,
    module: String,
    line: u32,
    column: u32,
    is_pub: bool,
    test_attr: bool,
    export_or_no_mangle: bool,
    cfg_gate: bool,
    under_cfg_test: bool,
    has_self_param: bool,
    in_impl: bool,
    macro_generated: Option<String>,
    clone: Option<CloneEntry>,
    cyclomatic: u32,
    scope: String,
    name_offset: u32,
    body_end: u32,
}

#[derive(Clone)]
struct ImplFrame {
    test_attr: bool,
    cfg_gate: bool,
}

struct Ctx {
    module_path: Vec<String>,
    impl_stack: Vec<ImplFrame>,
    trait_depth: usize,
    under_cfg_test: bool,
}

struct Collector<'a> {
    src: &'a str,
    line_index: LineIndex,
    file_module: String,
    pending: Vec<PendingFn>,
    mods: Vec<ModRef>,
    reexports: Vec<Reexport>,
    ctx: Ctx,
}

fn attrs_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        let p = a.path();
        if p.is_ident("bench")
            || p.is_ident("test")
            || p.is_ident("rstest")
            || p.is_ident("test_case")
            || p.is_ident("wasm_bindgen_test")
        {
            return true;
        }
        if let Meta::List(l) = &a.meta {
            let path_ok = l.path.is_ident("tokio")
                || l.path.is_ident("async_std")
                || l.path.is_ident("actix")
                || l.path.is_ident("sqlx");
            if path_ok {
                return l.tokens.to_string().contains("test");
            }
            if l.path.is_ident("cfg_attr") {
                return l.tokens.to_string().contains("test");
            }
        }
        false
    })
}

fn attrs_cfg_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        if let Meta::List(l) = &a.meta {
            if l.path.is_ident("cfg") {
                let compact: String = l
                    .tokens
                    .to_string()
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                return compact == "test" || compact.starts_with("test,");
            }
        }
        false
    })
}

fn attrs_cfg_gate(attrs: &[Attribute]) -> bool {
    attrs
        .iter()
        .any(|a| a.path().is_ident("cfg") || a.path().is_ident("cfg_attr"))
}

fn attrs_export(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        let p = a.path();
        let own = |path: &syn::Path| {
            path.segments
                .iter()
                .any(|s| s.ident == "no_mangle" || s.ident == "export_name")
        };
        if own(p) {
            return true;
        }
        if let syn::Meta::List(l) = &a.meta {
            if own(&l.path) {
                return true;
            }
            let t = l.tokens.to_string();
            if (l.path.is_ident("unsafe") || l.path.is_ident("cfg_attr"))
                && (t.contains("no_mangle") || t.contains("export_name") || t.contains("test"))
            {
                return true;
            }
        }
        false
    })
}

fn has_self_param(sig: &syn::Signature) -> bool {
    sig.inputs
        .iter()
        .any(|a| matches!(a, syn::FnArg::Receiver(_)))
}

impl<'a> Collector<'a> {
    fn pos(&self, offset: u32) -> (u32, u32) {
        let p = self.line_index.position(self.src, offset);
        (p.line, p.column)
    }

    fn current_module(&self) -> String {
        self.ctx.module_path.join(".")
    }

    fn current_scope(&self, impl_names: &[String]) -> String {
        let mut s = self.file_module.clone();
        for seg in &self.ctx.module_path {
            s.push_str("::");
            s.push_str(seg);
        }
        for n in impl_names {
            s.push_str("::");
            s.push_str(n);
        }
        s
    }

    fn build_clone(&self, block: &Block) -> (Option<CloneEntry>, u32) {
        let mut cx = CloneCtx { cyclomatic: 1 };
        let mut b = CloneBuilder::new();
        cx.block(&mut b, &block.stmts);
        let cyc = cx.cyclomatic;
        if b.is_skipped() {
            return (None, cyc);
        }
        let (hash, tokens, canonical) = b.fingerprint();
        (
            Some(CloneEntry {
                hash,
                tokens,
                canonical,
                name: String::new(),
                scope: String::new(),
                skip_reason: None,
            }),
            cyc,
        )
    }

    fn record_fn(
        &mut self,
        sig: &syn::Signature,
        block: &Block,
        attrs: &[Attribute],
        impl_names: &[String],
        is_pub: bool,
        in_impl: bool,
    ) {
        let name = sig.ident.to_string();
        // Signature shape: const/async/unsafe, parameter count and type keys.
        let mut sig_key = format!("p{}", sig.inputs.len());
        if sig.constness.is_some() {
            sig_key.push_str("|const");
        }
        if sig.asyncness.is_some() {
            sig_key.push_str("|async");
        }
        for input in &sig.inputs {
            match input {
                syn::FnArg::Receiver(_) => sig_key.push_str("|&self"),
                syn::FnArg::Typed(t) => {
                    sig_key.push('|');
                    sig_key.push_str(&type_key(&t.ty));
                }
            }
        }
        let off = sig.fn_token.span.byte_range().start;
        let (line, column) = self.pos(off as u32);
        let in_trait_impl = false;
        let _ = in_trait_impl;
        let impl_test = self.ctx.impl_stack.iter().any(|f| f.test_attr);
        let impl_cfg = self.ctx.impl_stack.iter().any(|f| f.cfg_gate);
        let test_attr = attrs_test(attrs) || impl_test;
        let export_or_no_mangle = attrs_export(attrs);
        let cfg_gate = attrs_cfg_gate(attrs) || impl_cfg;
        let name_offset = sig.ident.span().byte_range().start as u32;
        let body_end = block.span().byte_range().end as u32;
        let (mut clone, cyc) = self.build_clone(block);
        let scope = self.current_scope(impl_names);
        if let Some(c) = clone.as_mut() {
            c.name = name.clone();
            c.scope = scope.clone();
            c.canonical = format!("{}|{}", sig_key, c.canonical);
        }
        self.pending.push(PendingFn {
            name,
            module: self.current_module(),
            line,
            column,
            is_pub,
            test_attr,
            export_or_no_mangle,
            cfg_gate,
            under_cfg_test: self.ctx.under_cfg_test,
            has_self_param: has_self_param(sig),
            in_impl,
            macro_generated: None,
            clone,
            cyclomatic: cyc,
            scope,
            name_offset,
            body_end,
        });
    }

    fn handle_use(&mut self, tree: &UseTree) {
        let mut prefix = Vec::new();
        self.walk_use(tree, &mut prefix);
    }

    fn walk_use(&mut self, tree: &UseTree, prefix: &mut Vec<String>) {
        match tree {
            UseTree::Path(p) => {
                prefix.push(p.ident.to_string());
                self.walk_use(&p.tree, prefix);
                prefix.pop();
            }
            UseTree::Name(n) => {
                let name = n.ident.to_string();
                let names = if name == "self" {
                    prefix.last().cloned().map(|l| vec![l]).unwrap_or_default()
                } else {
                    vec![name]
                };
                if !names.is_empty() {
                    self.reexports.push(Reexport {
                        path: prefix.clone(),
                        kind: ReexportKind::Single,
                        names,
                    });
                }
            }
            UseTree::Rename(r) => {
                let name = r.ident.to_string();
                self.reexports.push(Reexport {
                    path: prefix.clone(),
                    kind: ReexportKind::Single,
                    names: vec![name],
                });
            }
            UseTree::Glob(_) => {
                self.reexports.push(Reexport {
                    path: prefix.clone(),
                    kind: ReexportKind::Glob,
                    names: vec![],
                });
            }
            UseTree::Group(g) => {
                for item in &g.items {
                    let mut local = prefix.clone();
                    self.walk_use(item, &mut local);
                }
            }
        }
    }

    fn handle_impl_block(&mut self, attrs: &[Attribute], self_ty: &syn::Type, items: &[ImplItem]) {
        let test_attr = attrs_test(attrs) || attrs_cfg_test(attrs);
        let cfg_gate = attrs_cfg_gate(attrs);
        let name = type_name(self_ty);
        self.ctx.impl_stack.push(ImplFrame {
            test_attr,
            cfg_gate,
        });
        let impl_names = vec![name];
        for it in items {
            match it {
                ImplItem::Fn(f) => {
                    let is_pub = !matches!(f.vis, syn::Visibility::Inherited);
                    self.record_fn(&f.sig, &f.block, &f.attrs, &impl_names, is_pub, true);
                }
                ImplItem::Macro(m) => {
                    self.record_macro_generated(&m.mac);
                }
                _ => {}
            }
        }
        self.ctx.impl_stack.pop();
    }

    /// Functions generated inside macro invocations at module level. They are
    /// protected from DEAD002 and named in evidence for related functions.
    fn record_macro_generated(&mut self, mac: &Macro) {
        let mut found = Vec::new();
        find_fn_names(mac.tokens.clone(), &mut found);
        if found.is_empty() {
            return;
        }
        let path = mac
            .path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        let start = mac.path.span().byte_range().start as u32;
        let (line, column) = self.pos(start);
        for name in found {
            self.pending.push(PendingFn {
                name,
                module: self.current_module(),
                line,
                column,
                is_pub: false,
                test_attr: true,
                export_or_no_mangle: false,
                cfg_gate: true,
                under_cfg_test: self.ctx.under_cfg_test,
                has_self_param: false,
                in_impl: false,
                macro_generated: Some(format!("macro `{path}!`")),
                clone: None,
                cyclomatic: 1,
                scope: self.current_scope(&[]),
                name_offset: 0,
                body_end: 0,
            });
        }
    }

    fn record_trait_default(&mut self, tr: &syn::ItemTrait, f: &syn::TraitItemFn, block: &Block) {
        let impl_names = vec![tr.ident.to_string()];
        self.record_fn(&f.sig, block, &f.attrs, &impl_names, true, true);
    }

    fn trait_item(&mut self, tr: &syn::ItemTrait, item: &TraitItem) {
        if let TraitItem::Fn(f) = item {
            if let Some(block) = &f.default {
                self.record_trait_default(tr, f, block);
            }
        }
    }
}

fn path_attribute(attrs: &[Attribute]) -> Option<String> {
    for a in attrs {
        if a.path().is_ident("path") {
            if let Meta::NameValue(nv) = &a.meta {
                if let syn::Expr::Lit(l) = &nv.value {
                    if let syn::Lit::Str(s) = &l.lit {
                        return Some(s.value());
                    }
                }
            }
        }
    }
    None
}

fn include_literal(tts: TokenStream) -> Option<String> {
    let v: Vec<TokenTree> = tts.into_iter().collect();
    if v.len() == 1 {
        if let TokenTree::Literal(l) = &v[0] {
            let text = l.to_string();
            if text.starts_with('"') && text.ends_with('"') && text.len() >= 2 {
                return Some(text[1..text.len() - 1].to_string());
            }
        }
    }
    None
}

fn find_fn_names(tts: TokenStream, out: &mut Vec<String>) {
    let v: Vec<TokenTree> = tts.into_iter().collect();
    for w in v.windows(2) {
        if let (TokenTree::Ident(kw), TokenTree::Ident(id)) = (&w[0], &w[1]) {
            if kw == "fn" && !crate::rust::lexer::is_keyword(&id.to_string()) {
                out.push(id.to_string());
            }
        }
    }
}

fn type_name(ty: &syn::Type) -> String {
    match ty {
        syn::Type::Path(p) => p
            .path
            .segments
            .last()
            .map(|s| s.ident.to_string())
            .unwrap_or_else(|| "<T>".into()),
        syn::Type::Reference(r) => type_name(&r.elem),
        syn::Type::Paren(p) => type_name(&p.elem),
        _ => "<T>".into(),
    }
}

impl Collector<'_> {
    fn visit_item_macro_body(&mut self, m: &syn::ItemMacro) {
        if m.mac.path.is_ident("macro_rules") {
            return;
        }
        if m.mac.path.is_ident("include") {
            if let Some(lit) = include_literal(m.mac.tokens.clone()) {
                let (line, _) = self.pos(m.mac.path.span().byte_range().start as u32);
                self.mods.push(ModRef {
                    name: "#include".to_string(),
                    kind: ModKind::Include,
                    line,
                    enclosing: self.ctx.module_path.clone(),
                    path_attr: Some(lit),
                });
            }
        }
        self.record_macro_generated(&m.mac);
    }
    fn visit_module(&mut self, m: &syn::ItemMod) {
        let name = m.ident.to_string();
        let attrs = &m.attrs;
        let (line, _) = self.pos(m.ident.span().byte_range().start as u32);
        let enclosing = self.ctx.module_path.clone();
        let path_attr = path_attribute(attrs);
        match &m.content {
            None => {
                self.mods.push(ModRef {
                    name,
                    kind: ModKind::Outlined,
                    line,
                    enclosing,
                    path_attr,
                });
            }
            Some((_, items)) => {
                self.mods.push(ModRef {
                    name: name.clone(),
                    kind: ModKind::Inline,
                    line,
                    enclosing,
                    path_attr,
                });
                self.ctx.module_path.push(name);
                let prev_test = self.ctx.under_cfg_test;
                if attrs_cfg_test(attrs) {
                    self.ctx.under_cfg_test = true;
                }
                for item in items {
                    self.visit_item(item);
                }
                self.ctx.under_cfg_test = prev_test;
                self.ctx.module_path.pop();
            }
        }
    }
}
impl<'ast> Visit<'ast> for Collector<'_> {
    fn visit_item(&mut self, i: &'ast Item) {
        match i {
            Item::Mod(m) => {
                self.visit_module(m);
                return;
            }
            Item::Use(u) => {
                self.handle_use(&u.tree);
                return;
            }
            Item::ExternCrate(_) => return,
            Item::Macro(m) => {
                self.visit_item_macro_body(m);
                return;
            }
            Item::Fn(f) => {
                let is_pub = !matches!(f.vis, syn::Visibility::Inherited);
                self.record_fn(&f.sig, &f.block, &f.attrs, &[], is_pub, false);
                return;
            }
            Item::Impl(imp) => {
                self.handle_impl_block(&imp.attrs, &imp.self_ty, &imp.items);
                return;
            }
            Item::Trait(tr) => {
                self.ctx.trait_depth += 1;
                for it in &tr.items {
                    self.trait_item(tr, it);
                }
                self.ctx.trait_depth -= 1;
                return;
            }
            _ => {}
        }
        visit::visit_item(self, i);
    }
}

/// Complexity and clone canonicalization for a Rust function body.
struct CloneCtx {
    cyclomatic: u32,
}

impl CloneCtx {
    fn block(&mut self, b: &mut CloneBuilder, stmts: &[Stmt]) {
        b.tok_punct("{");
        for s in stmts {
            self.stmt(b, s);
        }
        b.tok_punct("}");
    }

    fn stmt(&mut self, b: &mut CloneBuilder, s: &Stmt) {
        match s {
            Stmt::Local(l) => {
                b.tok_keyword("let");
                if let Some(init) = &l.init {
                    self.expr(b, &init.expr);
                }
                let mut names = Vec::new();
                collect_pat_names(&l.pat, &mut names);
                for n in &names {
                    if b.is_bound(n) {
                        b.skip(format!("shadowed binding `{n}`"));
                    }
                }
                self.pat(b, &l.pat);
                for n in &names {
                    b.bind(n);
                }
                b.tok_punct(";");
            }
            Stmt::Item(_) => {
                b.skip("local item inside function body");
            }
            Stmt::Expr(e, semi) => {
                self.expr(b, e);
                if semi.is_some() {
                    b.tok_punct(";");
                }
            }
            Stmt::Macro(m) => {
                self.mac(b, &m.mac, m.semi_token.is_some());
            }
        }
    }

    fn mac(&mut self, b: &mut CloneBuilder, mac: &Macro, semi: bool) {
        let name = mac
            .path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        let transparent = matches!(
            name.as_str(),
            "vec"
                | "assert"
                | "assert_eq"
                | "assert_ne"
                | "debug_assert"
                | "debug_assert_eq"
                | "debug_assert_ne"
                | "println"
                | "print"
                | "eprintln"
                | "eprint"
                | "format"
                | "write"
                | "writeln"
                | "dbg"
                | "matches"
        );
        let simple = name == "vec"
            || name == "matches"
            || name == "assert"
            || name == "assert_eq"
            || name == "assert_ne";
        if name == "matches" {
            // `matches!(expr, pat)` is a conditional expression.
            self.cyclomatic += 1;
        }
        b.tok_free(&name);
        b.tok_operator("!");
        let opaque = !transparent || !simple;
        let mut cur = TokCursor::new(b);
        canon_whole_macro(&mut cur, mac.tokens.clone(), opaque);
        if semi {
            b.tok_punct(";");
        }
    }

    fn pat(&mut self, b: &mut CloneBuilder, pat: &syn::Pat) {
        let text = pat_canonical(pat);
        b.tok_free(&format!("pat:{text}"));
    }

    fn closure(&mut self, b: &mut CloneBuilder, c: &syn::ExprClosure) {
        if c.capture.is_some() {
            b.tok_keyword("move");
        }
        b.tok_operator("|");
        let mut names = Vec::new();
        for p in &c.inputs {
            collect_pat_names(p, &mut names);
        }
        for n in &names {
            if b.is_bound(n) {
                b.skip(format!("closure parameter `{n}` shadows an outer binding"));
            }
        }
        for p in &c.inputs {
            self.pat(b, p);
        }
        for n in &names {
            if !b.is_bound(n) {
                b.bind(n);
            }
        }
        b.tok_operator("|");
        // Nested closure bodies are excluded from the parent's complexity.
        let saved = self.cyclomatic;
        self.cyclomatic = 1;
        self.expr(b, &c.body);
        self.cyclomatic = saved;
    }

    fn expr(&mut self, b: &mut CloneBuilder, e: &Expr) {
        match e {
            Expr::Lit(l) => {
                let tok = match &l.lit {
                    syn::Lit::Str(s) => s.token().to_string(),
                    syn::Lit::ByteStr(s) => s.token().to_string(),
                    syn::Lit::CStr(s) => s.token().to_string(),
                    syn::Lit::Char(s) => s.token().to_string(),
                    syn::Lit::Byte(s) => s.token().to_string(),
                    syn::Lit::Bool(x) => x.value.to_string(),
                    syn::Lit::Int(x) => normalize_number(&x.token().to_string()),
                    syn::Lit::Float(x) => normalize_number(&x.token().to_string()),
                    _ => "<lit>".to_string(),
                };
                b.tok_literal(&tok);
            }
            _ => self.expr_path(b, e),
        }
    }

    fn expr_path(&mut self, b: &mut CloneBuilder, e: &Expr) {
        match e {
            Expr::Path(p) => {
                if p.path.leading_colon.is_some() {
                    b.tok_operator("::");
                }
                for (i, seg) in p.path.segments.iter().enumerate() {
                    let s = seg.ident.to_string();
                    if i == 0 {
                        match s.as_str() {
                            "self" | "Self" | "super" | "crate" => b.tok_free(&s),
                            _ => {
                                if b.is_bound(&s) {
                                    b.tok_bound(&s);
                                } else {
                                    b.tok_free(&s);
                                }
                            }
                        }
                    } else {
                        b.tok_operator("::");
                        b.tok_member(&s);
                    }
                }
            }
            _ => self.expr_calls(b, e),
        }
    }

    fn expr_calls(&mut self, b: &mut CloneBuilder, e: &Expr) {
        match e {
            Expr::Call(c) => {
                self.expr(b, &c.func);
                b.tok_punct("(");
                for (i, a) in c.args.iter().enumerate() {
                    if i > 0 {
                        b.tok_punct(",");
                    }
                    self.expr(b, a);
                }
                b.tok_punct(")");
            }
            Expr::MethodCall(m) => {
                self.expr(b, &m.receiver);
                b.tok_operator(".");
                b.tok_member(&m.method.to_string());
                b.tok_punct("(");
                for (i, a) in m.args.iter().enumerate() {
                    if i > 0 {
                        b.tok_punct(",");
                    }
                    self.expr(b, a);
                }
                b.tok_punct(")");
            }
            _ => self.expr_operators(b, e),
        }
    }

    fn expr_operators(&mut self, b: &mut CloneBuilder, e: &Expr) {
        match e {
            Expr::Binary(x) => {
                self.expr(b, &x.left);
                if matches!(x.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) {
                    self.cyclomatic += 1;
                }
                b.tok_operator(binary_op_text(&x.op));
                self.expr(b, &x.right);
            }
            Expr::Unary(u) => {
                let op = match u.op {
                    syn::UnOp::Not(_) => "!",
                    syn::UnOp::Neg(_) => "-",
                    syn::UnOp::Deref(_) => "*",
                    _ => "?",
                };
                b.tok_operator(op);
                self.expr(b, &u.expr);
            }
            _ => self.expr_branches(b, e),
        }
    }

    fn expr_branches(&mut self, b: &mut CloneBuilder, e: &Expr) {
        match e {
            Expr::If(i) => {
                self.cyclomatic += 1;
                b.tok_keyword("if");
                self.expr(b, &i.cond);
                self.block(b, &i.then_branch.stmts);
                if let Some((_, els)) = &i.else_branch {
                    b.tok_keyword("else");
                    self.expr(b, els);
                }
            }
            Expr::Match(m) => {
                b.tok_keyword("match");
                self.expr(b, &m.expr);
                b.tok_punct("{");
                let n = m.arms.len();
                for (i, arm) in m.arms.iter().enumerate() {
                    let catch_all = matches!(&arm.pat, syn::Pat::Ident(p) if p.subpat.is_none());
                    let fallback = arm_has_wildcard(&arm.pat) || catch_all;
                    if !fallback {
                        self.cyclomatic += 1;
                    }
                    self.pat(b, &arm.pat);
                    if let Some((_, guard)) = &arm.guard {
                        b.tok_keyword("if");
                        b.tok_punct("(");
                        self.expr(b, guard);
                        b.tok_punct(")");
                    }
                    b.tok_operator("=>");
                    self.expr(b, &arm.body);
                    if i + 1 < n {
                        b.tok_punct(",");
                    }
                }
                b.tok_punct("}");
            }
            _ => self.expr_loops(b, e),
        }
    }

    fn expr_loops(&mut self, b: &mut CloneBuilder, e: &Expr) {
        match e {
            Expr::ForLoop(f) => {
                self.cyclomatic += 1;
                b.tok_keyword("for");
                let mut names = Vec::new();
                collect_pat_names(&f.pat, &mut names);
                for n in &names {
                    if b.is_bound(n) {
                        b.skip(format!("shadowed binding `{n}`"));
                    }
                }
                self.pat(b, &f.pat);
                for n in &names {
                    b.bind(n);
                }
                b.tok_keyword("in");
                self.expr(b, &f.expr);
                self.block(b, &f.body.stmts);
            }
            Expr::While(w) => {
                self.cyclomatic += 1;
                b.tok_keyword("while");
                self.expr(b, &w.cond);
                self.block(b, &w.body.stmts);
            }
            Expr::Loop(l) => {
                self.cyclomatic += 1;
                b.tok_keyword("loop");
                self.block(b, &l.body.stmts);
            }
            Expr::Block(bl) => {
                if bl.label.is_some() {
                    b.skip("labeled block");
                }
                self.block(b, &bl.block.stmts);
            }
            _ => self.expr_jumps(b, e),
        }
    }

    fn expr_jumps(&mut self, b: &mut CloneBuilder, e: &Expr) {
        match e {
            Expr::Return(r) => {
                b.tok_keyword("return");
                if let Some(v) = &r.expr {
                    self.expr(b, v);
                }
            }
            Expr::Break(br) => {
                b.tok_keyword("break");
                if br.label.is_some() {
                    b.skip("labeled break");
                }
                if let Some(v) = &br.expr {
                    self.expr(b, v);
                }
            }
            Expr::Continue(c) => {
                b.tok_keyword("continue");
                if c.label.is_some() {
                    b.skip("labeled continue");
                }
            }
            _ => self.expr_places(b, e),
        }
    }

    fn expr_places(&mut self, b: &mut CloneBuilder, e: &Expr) {
        match e {
            Expr::Assign(a) => {
                self.expr(b, &a.left);
                b.tok_operator("=");
                self.expr(b, &a.right);
            }
            Expr::Field(f) => {
                self.expr(b, &f.base);
                b.tok_operator(".");
                match &f.member {
                    syn::Member::Named(n) => b.tok_member(&n.to_string()),
                    syn::Member::Unnamed(i) => b.tok_member(&i.index.to_string()),
                }
            }
            Expr::Index(i) => {
                self.expr(b, &i.expr);
                b.tok_punct("[");
                self.expr(b, &i.index);
                b.tok_punct("]");
            }
            _ => self.expr_sequences(b, e),
        }
    }

    fn expr_sequences(&mut self, b: &mut CloneBuilder, e: &Expr) {
        match e {
            Expr::Array(a) => {
                b.tok_punct("[");
                for (i, el) in a.elems.iter().enumerate() {
                    if i > 0 {
                        b.tok_punct(",");
                    }
                    self.expr(b, el);
                }
                b.tok_punct("]");
            }
            Expr::Tuple(t) => {
                b.tok_punct("(");
                for (i, el) in t.elems.iter().enumerate() {
                    if i > 0 {
                        b.tok_punct(",");
                    }
                    self.expr(b, el);
                }
                b.tok_punct(")");
            }
            _ => self.expr_struct(b, e),
        }
    }

    fn expr_struct(&mut self, b: &mut CloneBuilder, e: &Expr) {
        match e {
            Expr::Struct(s) => {
                let path = s
                    .path
                    .segments
                    .iter()
                    .map(|x| x.ident.to_string())
                    .collect::<Vec<_>>()
                    .join("::");
                b.tok_free(&format!("struct:{path}"));
                b.tok_punct("{");
                for (i, f) in s.fields.iter().enumerate() {
                    if i > 0 {
                        b.tok_punct(",");
                    }
                    match &f.member {
                        syn::Member::Named(n) => {
                            b.tok_member(&n.to_string());
                            if f.colon_token.is_some() {
                                self.expr(b, &f.expr);
                            } else if b.is_bound(&n.to_string()) {
                                b.tok_bound(&n.to_string());
                            } else {
                                b.tok_free(&n.to_string());
                            }
                        }
                        syn::Member::Unnamed(i) => {
                            b.tok_member(&i.index.to_string());
                            self.expr(b, &f.expr);
                        }
                    }
                }
                b.tok_punct("}");
            }
            Expr::Closure(c) => self.closure(b, c),
            _ => self.expr_wrappers(b, e),
        }
    }

    fn expr_wrappers(&mut self, b: &mut CloneBuilder, e: &Expr) {
        match e {
            Expr::Range(r) => {
                if let Some(s) = &r.start {
                    self.expr(b, s);
                }
                b.tok_operator("..");
                if let Some(e) = &r.end {
                    self.expr(b, e);
                }
            }
            Expr::Paren(p) => {
                b.tok_punct("(");
                self.expr(b, &p.expr);
                b.tok_punct(")");
            }
            Expr::Try(t) => {
                self.expr(b, &t.expr);
                b.tok_operator("?");
            }
            Expr::Reference(r) => {
                if r.mutability.is_some() {
                    b.tok_operator("&mut");
                } else {
                    b.tok_operator("&");
                }
                self.expr(b, &r.expr);
            }
            _ => self.expr_async_and_bindings(b, e),
        }
    }

    fn expr_async_and_bindings(&mut self, b: &mut CloneBuilder, e: &Expr) {
        match e {
            Expr::Cast(c) => {
                self.expr(b, &c.expr);
                b.tok_keyword("as");
                let t = type_canonical(&c.ty);
                b.tok_free(&format!("ty:{t}"));
            }
            Expr::Await(a) => {
                self.expr(b, &a.base);
                b.tok_operator(".await");
            }
            Expr::Async(a) => {
                b.tok_keyword("async");
                if a.capture.is_some() {
                    b.tok_keyword("move");
                }
                self.block(b, &a.block.stmts);
            }
            Expr::Let(l) => {
                b.tok_keyword("let");
                self.pat(b, &l.pat);
                b.tok_operator("=");
                self.expr(b, &l.expr);
            }
            Expr::Macro(m) => {
                self.mac(b, &m.mac, false);
            }
            Expr::Const(_) => {
                b.skip("inline const block");
            }
            _ => {
                b.skip("expression outside normalization support");
            }
        }
    }
}

fn collect_pat_names(pat: &syn::Pat, out: &mut Vec<String>) {
    match pat {
        syn::Pat::Ident(p) => out.push(p.ident.to_string()),
        syn::Pat::Tuple(t) => t.elems.iter().for_each(|p| collect_pat_names(p, out)),
        syn::Pat::TupleStruct(t) => t.elems.iter().for_each(|p| collect_pat_names(p, out)),
        syn::Pat::Struct(s) => s.fields.iter().for_each(|f| collect_pat_names(&f.pat, out)),
        syn::Pat::Slice(s) => s.elems.iter().for_each(|p| collect_pat_names(p, out)),
        syn::Pat::Reference(r) => collect_pat_names(&r.pat, out),
        syn::Pat::Type(t) => collect_pat_names(&t.pat, out),
        syn::Pat::Or(o) => o
            .cases
            .iter()
            .take(1)
            .for_each(|p| collect_pat_names(p, out)),
        syn::Pat::Paren(p) => collect_pat_names(&p.pat, out),
        _ => {}
    }
}

fn arm_has_wildcard(pat: &syn::Pat) -> bool {
    match pat {
        syn::Pat::Wild(_) => true,
        syn::Pat::Ident(i) => i.ident == "_",
        syn::Pat::Tuple(t) => t.elems.iter().any(arm_has_wildcard),
        syn::Pat::Or(o) => o.cases.iter().any(arm_has_wildcard),
        syn::Pat::Struct(s) => {
            s.fields.iter().any(|f| arm_has_wildcard(&f.pat)) || s.rest.is_some()
        }
        syn::Pat::TupleStruct(t) => t.elems.iter().any(arm_has_wildcard),
        syn::Pat::Reference(r) => arm_has_wildcard(&r.pat),
        syn::Pat::Paren(p) => arm_has_wildcard(&p.pat),
        syn::Pat::Type(t) => arm_has_wildcard(&t.pat),
        _ => false,
    }
}

fn binary_op_text(op: &syn::BinOp) -> &'static str {
    use syn::BinOp::*;
    match op {
        Add(_) => "+",
        Sub(_) => "-",
        Mul(_) => "*",
        Div(_) => "/",
        Rem(_) => "%",
        And(_) => "&&",
        Or(_) => "||",
        BitXor(_) => "^",
        BitAnd(_) => "&",
        BitOr(_) => "|",
        Shl(_) => "<<",
        Shr(_) => ">>",
        Eq(_) => "==",
        Lt(_) => "<",
        Le(_) => "<=",
        Ne(_) => "!=",
        Ge(_) => ">=",
        Gt(_) => ">",
        AddAssign(_) => "+=",
        SubAssign(_) => "-=",
        MulAssign(_) => "*=",
        DivAssign(_) => "/=",
        RemAssign(_) => "%=",
        BitXorAssign(_) => "^=",
        BitAndAssign(_) => "&=",
        BitOrAssign(_) => "|=",
        ShlAssign(_) => "<<=",
        ShrAssign(_) => ">>=",
        _ => "?",
    }
}

/// Parse one Rust source file into facts and resolution metadata.
pub fn parse_rust(path: &str, src: &str) -> Result<ParsedRust, String> {
    let syntax = syn::parse_file(src).map_err(|e| {
        let span = e.span();
        format!(
            "Rust syntax error at line {}: {}",
            span.start().line,
            first_line(&e.to_string())
        )
    })?;
    let line_index = LineIndex::new(src);
    let file_stem = path.rsplit('/').next().unwrap_or(path);
    let stem = file_stem.trim_end_matches(".rs");
    let is_dir_mod = stem == "mod";
    let is_crate_root = matches!(stem, "main" | "lib") || is_dir_mod || stem == "build";
    // `mod.rs`, `main.rs` and `lib.rs` are their directory's module.
    let file_module = if is_dir_mod || stem == "main" || stem == "lib" {
        path.rsplit('/')
            .nth(1)
            .or(if path.contains('/') { Some("") } else { None })
            .unwrap_or("crate")
            .to_string()
    } else {
        stem.to_string()
    };
    let mut collector = Collector {
        src,
        line_index,
        file_module,
        pending: Vec::new(),
        mods: Vec::new(),
        reexports: Vec::new(),
        ctx: Ctx {
            module_path: Vec::new(),
            impl_stack: Vec::new(),
            trait_depth: 0,
            under_cfg_test: false,
        },
    };
    collector.visit_file(&syntax);

    let pending = std::mem::take(&mut collector.pending);
    let mut facts = Vec::with_capacity(pending.len());
    let mut fn_defs = Vec::with_capacity(pending.len());
    for p in pending {
        fn_defs.push(FnDef {
            name: p.name.clone(),
            module: p.module,
            line: p.line,
            column: p.column,
            is_pub: p.is_pub,
            test_attr: p.test_attr,
            export_or_no_mangle: p.export_or_no_mangle,
            cfg_gate: p.cfg_gate,
            under_cfg_test: p.under_cfg_test,
            has_self_param: p.has_self_param,
            in_impl: p.in_impl,
            macro_generated: p.macro_generated,
            name_offset: p.name_offset,
            body_end: p.body_end,
        });
        facts.push(FunctionFact {
            name: p.name,
            scope: p.scope,
            line: p.line,
            column: p.column,
            cyclomatic: p.cyclomatic,
            clone: p.clone,
        });
    }
    facts.sort_by(|a, b| {
        (a.line, a.column, &a.name, &a.scope).cmp(&(b.line, b.column, &b.name, &b.scope))
    });
    fn_defs.sort_by(|a, b| (a.line, a.column, &a.name).cmp(&(b.line, b.column, &b.name)));
    let mut mods = collector.mods;
    mods.sort_by_key(|m| m.line);
    let mut opaque = OpaqueNames::default();
    opaque.visit_file(&syntax);
    Ok(ParsedRust {
        protected_names: opaque.0,
        facts: ModuleFacts {
            path: path.to_string(),
            language: Some(Language::Rust),
            module: collector.file_module.clone(),
            functions: facts,
            ..Default::default()
        },
        mods,
        reexports: collector.reexports,
        fn_defs,
        is_crate_root,
    })
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or(s).trim().to_string()
}
