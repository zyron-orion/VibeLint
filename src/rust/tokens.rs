//! Token-stream canonicalization for macro invocations in Rust bodies, plus
//! small textual canonicalizers for patterns and types.

use crate::clone_hash::{normalize_number, CloneBuilder};
use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};

/// Cursor over macro tokens that classifies hidden identifiers and applies
/// bound-name renaming.
pub struct TokCursor<'a> {
    pub b: &'a mut CloneBuilder,
    prev: Option<String>,
}

impl<'a> TokCursor<'a> {
    pub fn new(b: &'a mut CloneBuilder) -> Self {
        TokCursor { b, prev: None }
    }
}

/// Canonicalize a whole macro invocation body. When `opaque` is true the macro
/// is not on the allow-list of transparent std macros and its body is skipped.
pub fn canon_whole_macro(cur: &mut TokCursor<'_>, tts: TokenStream, opaque: bool) {
    if opaque {
        cur.b.skip("macro invocation with unparsed body");
        return;
    }
    cur.b.tok_punct("(");
    canon_stream(cur, tts);
    cur.b.tok_punct(")");
}

fn canon_stream(cur: &mut TokCursor<'_>, tts: TokenStream) {
    for tt in tts {
        match tt {
            TokenTree::Group(g) => emit_group(cur, g),
            TokenTree::Punct(p) => {
                let ch = p.as_char();
                if p.spacing() == Spacing::Joint {
                    cur.b.tok_operator(&format!("{ch}"));
                } else if matches!(ch, ';' | ',' | '#') {
                    cur.b.tok_punct(&ch.to_string());
                } else if ch == '\'' {
                    // lifetime / hygiene marker ignored
                } else {
                    cur.b.tok_operator(&ch.to_string());
                }
                cur.prev = Some(ch.to_string());
            }
            TokenTree::Ident(id) => emit_identifier(cur, id),
            TokenTree::Literal(lit) => emit_literal(cur, lit),
        }
    }
}

fn emit_group(cur: &mut TokCursor<'_>, g: proc_macro2::Group) {
    let (open, close) = match g.delimiter() {
        Delimiter::Parenthesis => ("(", ")"),
        Delimiter::Brace => ("{", "}"),
        Delimiter::Bracket => ("[", "]"),
        Delimiter::None => ("", ""),
    };
    if !open.is_empty() {
        cur.b.tok_punct(open);
    }
    canon_stream(cur, g.stream());
    if !close.is_empty() {
        cur.b.tok_punct(close);
    }
    cur.prev = Some(close.to_string());
}
fn emit_identifier(cur: &mut TokCursor<'_>, id: proc_macro2::Ident) {
    let name = id.to_string();
    match name.as_str() {
        "true" | "false" => cur.b.tok_literal(&name),
        "self" | "Self" | "super" | "crate" => cur.b.tok_free(&name),
        _ if super::lexer::is_keyword(&name) => cur.b.tok_keyword(&name),
        _ if matches!(cur.prev.as_deref(), Some(".") | Some("::")) => cur.b.tok_member(&name),
        _ if cur.b.is_bound(&name) => cur.b.tok_bound(&name),
        _ => cur.b.tok_free(&name),
    }
    cur.prev = Some(name);
}
fn emit_literal(cur: &mut TokCursor<'_>, lit: proc_macro2::Literal) {
    let text = lit.to_string();
    let norm = if text.starts_with('"')
        || text.starts_with('r')
        || text.starts_with('\'')
        || (text.starts_with('b') && text.chars().nth(1) == Some('"'))
    {
        text
    } else {
        normalize_number(&text)
    };
    cur.b.tok_literal(&norm);
    cur.prev = Some(norm);
}
/// Canonical text of a pattern: binding names become positional placeholders
/// and paths/struct names are preserved.
pub fn pat_canonical(pat: &syn::Pat) -> String {
    match pat {
        syn::Pat::Ident(p) => {
            if p.ident == "_" {
                "_".to_string()
            } else {
                "bind".to_string()
            }
        }
        syn::Pat::Wild(_) => "_".to_string(),
        syn::Pat::Path(p) => path_text(&p.path),
        syn::Pat::Lit(l) => format!("lit:{}", expr_text(&syn::Expr::Lit(l.clone()))),
        syn::Pat::Struct(s) => {
            let mut fields: Vec<String> = s
                .fields
                .iter()
                .map(|f| {
                    let m = match &f.member {
                        syn::Member::Named(n) => n.to_string(),
                        syn::Member::Unnamed(i) => i.index.to_string(),
                    };
                    format!("{m}:{}", pat_canonical(&f.pat))
                })
                .collect();
            fields.sort();
            format!(
                "{}{{{}{}}}",
                path_text(&s.path),
                fields.join(","),
                if s.rest.is_some() { ",.." } else { "" }
            )
        }
        syn::Pat::TupleStruct(t) => format!(
            "{}({})",
            path_text(&t.path),
            t.elems
                .iter()
                .map(pat_canonical)
                .collect::<Vec<_>>()
                .join(",")
        ),
        syn::Pat::Tuple(t) => format!(
            "({})",
            t.elems
                .iter()
                .map(pat_canonical)
                .collect::<Vec<_>>()
                .join(",")
        ),
        syn::Pat::Slice(s) => format!(
            "[{}]",
            s.elems
                .iter()
                .map(pat_canonical)
                .collect::<Vec<_>>()
                .join(",")
        ),
        other => pattern_wrapper(other),
    }
}
fn pattern_wrapper(pat: &syn::Pat) -> String {
    match pat {
        syn::Pat::Reference(r) => format!("&{}", pat_canonical(&r.pat)),
        syn::Pat::Type(t) => format!("{}:{}", pat_canonical(&t.pat), type_canonical(&t.ty)),
        syn::Pat::Or(o) => format!(
            "({})",
            o.cases
                .iter()
                .map(pat_canonical)
                .collect::<Vec<_>>()
                .join("|")
        ),
        syn::Pat::Paren(p) => pat_canonical(&p.pat),
        syn::Pat::Range(r) => format!("range:{}", expr_text(&syn::Expr::Range(r.clone()))),
        syn::Pat::Rest(_) => "..".to_string(),
        syn::Pat::Const(_) => "const".to_string(),
        _ => "<pat>".to_string(),
    }
}

fn path_text(p: &syn::Path) -> String {
    p.segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect::<Vec<_>>()
        .join("::")
}

fn literal_text(l: &syn::ExprLit) -> String {
    match &l.lit {
        syn::Lit::Int(x) => normalize_number(&x.token().to_string()),
        syn::Lit::Float(x) => normalize_number(&x.token().to_string()),
        syn::Lit::Str(s) => s.token().to_string(),
        syn::Lit::Bool(b) => b.value.to_string(),
        syn::Lit::Char(c) => c.token().to_string(),
        _ => "<lit>".to_string(),
    }
}
fn expr_text(e: &syn::Expr) -> String {
    match e {
        syn::Expr::Path(p) => path_text(&p.path),
        syn::Expr::Lit(l) => literal_text(l),

        syn::Expr::Unary(u) => format!(
            "{}{}",
            if matches!(u.op, syn::UnOp::Neg(_)) {
                "-"
            } else {
                "!"
            },
            expr_text(&u.expr)
        ),
        syn::Expr::Binary(b) => format!(
            "({}{}{})",
            expr_text(&b.left),
            op_sym(&b.op),
            expr_text(&b.right)
        ),
        syn::Expr::Range(r) => {
            let start = r.start.as_ref().map(|s| expr_text(s)).unwrap_or_default();
            let end = r.end.as_ref().map(|s| expr_text(s)).unwrap_or_default();
            format!("range:{start}..{end}")
        }
        syn::Expr::Paren(p) => expr_text(&p.expr),
        other => format!(
            "<expr:{}>",
            syn::spanned::Spanned::span(other).byte_range().start
        ),
    }
}

fn op_sym(op: &syn::BinOp) -> &'static str {
    use syn::BinOp::*;
    match op {
        Add(_) => "+",
        Sub(_) => "-",
        Mul(_) => "*",
        Div(_) => "/",
        Rem(_) => "%",
        Eq(_) => "==",
        Lt(_) => "<",
        Le(_) => "<=",
        Ne(_) => "!=",
        Ge(_) => ">=",
        Gt(_) => ">",
        And(_) => "&&",
        Or(_) => "||",
        BitAnd(_) => "&",
        BitOr(_) => "|",
        BitXor(_) => "^",
        Shl(_) => "<<",
        Shr(_) => ">>",
        _ => "?",
    }
}

/// Canonical text of a type. Lifetimes are dropped and explicit type
/// arguments are ignored so generic instantiations don't fragment clones.
pub fn type_canonical(ty: &syn::Type) -> String {
    match ty {
        syn::Type::Path(p) => {
            let mut parts = Vec::new();
            if let Some(q) = &p.qself {
                parts.push(format!("<{}>", type_canonical(&q.ty)));
            }
            parts.push(path_text(&p.path));
            parts.join("")
        }
        syn::Type::Reference(r) => type_canonical(&r.elem),
        syn::Type::Paren(p) => type_canonical(&p.elem),
        syn::Type::Tuple(t) => format!(
            "({})",
            t.elems
                .iter()
                .map(type_canonical)
                .collect::<Vec<_>>()
                .join(",")
        ),
        syn::Type::Slice(s) => format!("[{}]", type_canonical(&s.elem)),
        syn::Type::Array(a) => format!("[{};{}]", type_canonical(&a.elem), expr_text(&a.len)),
        syn::Type::Ptr(p) => format!("*{}", type_canonical(&p.elem)),
        syn::Type::Group(g) => type_canonical(&g.elem),
        syn::Type::Never(_) => "!".to_string(),
        syn::Type::Infer(_) => "_".to_string(),
        _ => "<type>".to_string(),
    }
}

/// Normalize a type annotation on an item so that references and lifetimes do
/// not affect clone equality (`&i32` and `i32` are the same shape).
pub fn type_key(ty: &syn::Type) -> String {
    fn go(ty: &syn::Type) -> String {
        match ty {
            syn::Type::Reference(r) => go(&r.elem),
            syn::Type::Paren(p) => go(&p.elem),
            syn::Type::Group(g) => go(&g.elem),
            syn::Type::Path(p) => {
                if p.path.is_ident("i32")
                    || p.path.is_ident("u32")
                    || p.path.is_ident("isize")
                    || p.path.is_ident("usize")
                    || p.path.is_ident("i64")
                    || p.path.is_ident("u64")
                    || p.path.is_ident("i16")
                    || p.path.is_ident("u16")
                    || p.path.is_ident("i8")
                    || p.path.is_ident("u8")
                    || p.path.is_ident("i128")
                    || p.path.is_ident("u128")
                    || p.path.is_ident("f32")
                    || p.path.is_ident("f64")
                    || p.path.is_ident("bool")
                    || p.path.is_ident("char")
                    || p.path.is_ident("str")
                    || p.path.is_ident("String")
                {
                    return p
                        .path
                        .segments
                        .last()
                        .map(|s| s.ident.to_string())
                        .unwrap_or_default();
                }
                "T".to_string()
            }
            syn::Type::Tuple(t) => {
                format!("({})", t.elems.iter().map(go).collect::<Vec<_>>().join(","))
            }
            syn::Type::Slice(s) => format!("[{}]", go(&s.elem)),
            syn::Type::Array(a) => format!("[{};{}]", go(&a.elem), expr_text(&a.len)),
            _ => "T".to_string(),
        }
    }
    go(ty)
}
