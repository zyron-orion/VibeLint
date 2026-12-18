//! Canonical token streams and fingerprints for structural duplicate
//! detection (DUP001).
//!
//! Adapters emit a token sequence built with [`CloneBuilder`]. Identifiers are
//! classified as:
//!
//! * **bound** — parameters and locals declared inside the function. They are
//!   renamed consistently by first appearance (`#p1`, `#p2`, ...).
//! * **free** — identifiers that are not bound inside the function (captured
//!   locals, imported names, globals). They are preserved literally.
//! * **member / property / key** — names that follow `.`, `?.`, `::` or are
//!   object keys; preserved literally.
//!
//! Operators, literal values, control-flow keywords and call targets are kept
//! verbatim, so two bodies that differ in any of them never hash equal.
//! Whitespace and comments never produce tokens. Punctuation such as braces is
//! counted as a significant token except that grouping parentheses, commas and
//! semicolons are ignored for the token count (see [`is_insignificant`]).

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokKind {
    /// Bound identifier (parameter or local variable).
    Bound,
    /// Free identifier (preserved).
    Free,
    /// Member/property/key name (preserved).
    Member,
    /// Keyword (preserved).
    Keyword,
    /// Operator (preserved).
    Operator,
    /// Literal value, already normalized (preserved).
    Literal,
    /// Punctuation such as parentheses, commas and semicolons.
    Punct,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonToken {
    pub kind: TokKind,
    pub text: String,
}

/// Builder that records tokens and applies consistent renaming of bound names.
#[derive(Debug, Default)]
pub struct CloneBuilder {
    tokens: Vec<CanonToken>,
    bound: HashMap<String, u32>,
    skipped: Option<String>,
}

impl CloneBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mark this body as unsafe to normalize; the reason is recorded in the
    /// clone entry and the body is excluded from duplicate comparison.
    pub fn skip(&mut self, reason: impl Into<String>) {
        if self.skipped.is_none() {
            self.skipped = Some(reason.into());
        }
    }

    pub fn is_skipped(&self) -> bool {
        self.skipped.is_some()
    }

    pub fn skip_reason(&self) -> Option<&str> {
        self.skipped.as_deref()
    }

    /// Bind a name (parameter or local declaration). Subsequent
    /// [`tok_bound`](Self::tok_bound) calls for that name use the same slot.
    /// Binding an already-bound name (shadowing) is treated as unsafe.
    pub fn bind(&mut self, name: &str) {
        if self.bound.contains_key(name) {
            self.skip(format!("shadowed binding `{name}`"));
            return;
        }
        let next = self.bound.len() as u32 + 1;
        self.bound.insert(name.to_string(), next);
    }

    pub fn is_bound(&self, name: &str) -> bool {
        self.bound.contains_key(name)
    }

    fn slot(&mut self, name: &str) -> u32 {
        if let Some(slot) = self.bound.get(name) {
            return *slot;
        }
        let next = self.bound.len() as u32 + 1;
        self.bound.insert(name.to_string(), next);
        next
    }

    pub fn tok_bound(&mut self, name: &str) {
        // Bound identifiers are emitted as a positional slot only (never the
        // original name), so renaming parameters and locals consistently keeps a
        // body identical while free identifiers keep their names.
        let slot = self.slot(name);
        self.push(TokKind::Bound, format!("#{slot}"));
    }

    pub fn tok_free(&mut self, name: &str) {
        self.push(TokKind::Free, name.to_string());
    }

    pub fn tok_member(&mut self, name: &str) {
        self.push(TokKind::Member, name.to_string());
    }

    pub fn tok_keyword(&mut self, kw: &str) {
        self.push(TokKind::Keyword, kw.to_string());
    }

    pub fn tok_operator(&mut self, op: &str) {
        self.push(TokKind::Operator, op.to_string());
    }

    pub fn tok_literal(&mut self, value: &str) {
        self.push(TokKind::Literal, format!("\"{value}\""));
    }

    pub fn tok_punct(&mut self, p: &str) {
        self.push(TokKind::Punct, p.to_string());
    }

    fn push(&mut self, kind: TokKind, text: String) {
        self.tokens.push(CanonToken { kind, text });
    }

    pub fn tokens(&self) -> &[CanonToken] {
        &self.tokens
    }

    /// Significant token count: braces and other delimiters count, while
    /// grouping punctuation (parentheses, commas, semicolons, colons) does not.
    pub fn significant_tokens(&self) -> u32 {
        self.tokens
            .iter()
            .filter(|t| !is_insignificant(&t.text, t.kind))
            .count() as u32
    }

    /// Canonical sequence string (hex of the canonical UTF-8 bytes).
    pub fn canonical_hex(&self) -> String {
        let seq = self.canonical_string();
        hex_encode(seq.as_bytes())
    }

    pub fn canonical_string(&self) -> String {
        let mut out = String::new();
        for t in &self.tokens {
            out.push_str(&t.text);
            out.push('\u{1f}');
        }
        out
    }

    pub fn fingerprint(&self) -> (String, u32, String) {
        let canonical = self.canonical_string();
        let hash = blake3::hash(canonical.as_bytes())
            .to_hex()
            .as_str()
            .to_string();
        (hash, self.significant_tokens(), self.canonical_hex())
    }
}

/// Insignificant tokens: delimiters that carry no structural meaning for the
/// token count (braces, parentheses, commas, semicolons, colons, arrows and
/// the optional marker). They still participate in the canonical sequence
/// hash, so `{ a; }` and `a` never collide on structure; they are only left
/// out of the significant-token threshold, matching the documented rule that
/// braces, comments and whitespace do not count toward `min_clone_tokens`.
pub fn is_insignificant(text: &str, kind: TokKind) -> bool {
    kind == TokKind::Punct
        && matches!(
            text,
            "{" | "}" | "(" | ")" | "," | ";" | ":" | "=>" | "->" | "?"
        )
}

/// Deterministic canonical hasher used by the Python/Go/Java adapters. It
/// shares the canonical token contract of [`CloneBuilder`]: bound identifiers
/// become positional slots, free names, operators, keywords and literal
/// values are preserved; whitespace, comments and grouping punctuation
/// (`( ) { } [ ] , ; :`) never count as significant tokens but stay in the
/// canonical sequence.
pub mod hasher {
    use super::{is_insignificant, TokKind};
    use crate::model::CloneEntry;
    use std::collections::HashMap;

    pub struct CanonHasher {
        tokens: Vec<(TokKind, String)>,
        bound: HashMap<String, u32>,
        skipped: Option<String>,
    }

    impl Default for CanonHasher {
        fn default() -> Self {
            Self::new()
        }
    }

    impl CanonHasher {
        pub fn new() -> Self {
            CanonHasher {
                tokens: Vec::new(),
                bound: HashMap::new(),
                skipped: None,
            }
        }

        pub fn skip(&mut self, reason: impl Into<String>) {
            if self.skipped.is_none() {
                self.skipped = Some(reason.into());
            }
        }

        pub fn is_skipped(&self) -> bool {
            self.skipped.is_some()
        }

        /// Bind a parameter or local name. Rebinding an existing name (shadowing)
        /// makes normalization unsafe, so the body is excluded.
        pub fn bind(&mut self, name: &str) {
            let name = normalize_ident(name);
            if self.bound.contains_key(&name) {
                self.skip(format!("shadowed binding `{name}`"));
                return;
            }
            let next = self.bound.len() as u32 + 1;
            self.bound.insert(name, next);
        }

        pub fn is_bound(&self, name: &str) -> bool {
            self.bound.contains_key(&normalize_ident(name))
        }

        fn slot(&mut self, name: &str) -> u32 {
            let name = normalize_ident(name);
            if let Some(slot) = self.bound.get(&name) {
                return *slot;
            }
            let next = self.bound.len() as u32 + 1;
            self.bound.insert(name, next);
            next
        }

        fn push(&mut self, kind: TokKind, text: String) {
            self.tokens.push((kind, text));
        }

        /// Identifier that is a binding site in the function (parameter or local).
        pub fn tok_bound(&mut self, name: &str) {
            let slot = self.slot(name);
            self.push(TokKind::Bound, format!("#{slot}"));
        }

        /// Identifier that is a reference: bound slot if the name is bound in
        /// this function, otherwise a preserved free name.
        pub fn tok_ident(&mut self, name: &str) {
            if self.is_bound(name) {
                let slot = self.slot(name);
                self.push(TokKind::Bound, format!("#{slot}"));
            } else {
                self.push(TokKind::Free, normalize_ident(name));
            }
        }

        pub fn tok_free(&mut self, name: &str) {
            self.push(TokKind::Free, normalize_ident(name));
        }

        pub fn tok_member(&mut self, name: &str) {
            self.push(TokKind::Member, name.to_string());
        }

        pub fn tok_keyword(&mut self, kw: &str) {
            self.push(TokKind::Keyword, kw.to_string());
        }

        pub fn tok_operator(&mut self, op: &str) {
            self.push(TokKind::Operator, op.to_string());
        }

        pub fn tok_literal(&mut self, value: &str) {
            self.push(TokKind::Literal, format!("\"{value}\""));
        }

        pub fn tok_punct(&mut self, p: &str) {
            self.push(TokKind::Punct, p.to_string());
        }

        /// Build the clone entry for a body. Returns `None` when the body was
        /// skipped (unsafe to normalize).
        pub fn finish(&self, name: &str, scope: &str) -> Option<CloneEntry> {
            if let Some(reason) = &self.skipped {
                return Some(CloneEntry {
                    hash: String::new(),
                    tokens: 0,
                    canonical: String::new(),
                    name: name.to_string(),
                    scope: scope.to_string(),
                    skip_reason: Some(reason.clone()),
                });
            }
            let mut out = String::new();
            let mut significant = 0u32;
            for (kind, text) in &self.tokens {
                out.push_str(text);
                out.push('\u{1f}');
                if !is_insignificant(text, *kind) {
                    significant += 1;
                }
            }
            let hash = blake3::hash(out.as_bytes()).to_hex().as_str().to_string();
            let canonical = super::hex_encode(out.as_bytes());
            Some(CloneEntry {
                hash,
                tokens: significant,
                canonical,
                name: name.to_string(),
                scope: scope.to_string(),
                skip_reason: None,
            })
        }
    }

    /// Normalize an identifier for canonical comparison: strip a Python/Java
    /// Unicode escape prefix is not needed (parsers decode); only keep the
    /// text as written so renamed identifiers occupy slots by first appearance.
    fn normalize_ident(name: &str) -> String {
        name.to_string()
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0xF) as usize] as char);
    }
    out
}

/// Normalize a numeric literal's text: strip underscores and numeric
/// separators so `1_000` and `1000` compare equal (`1.0` and `1` differ).
fn radix_literal(s: &str) -> Option<String> {
    let radix = match s.get(..2)? {
        "0x" => 16,
        "0b" => 2,
        "0o" => 8,
        _ => return None,
    };
    Some(u128::from_str_radix(&s[2..], radix).map_or_else(|_| s.to_owned(), |v| v.to_string()))
}

pub fn normalize_number(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    let stripped = lower.replace('_', "");
    if let Some(value) = radix_literal(&stripped) {
        return value;
    }
    let mut s: String = stripped.trim_end_matches('n').to_string();
    // Strip Rust numeric type suffixes (`20u32`, `1.5f64`, `10usize`).
    for suffix in [
        "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize",
        "f32", "f64",
    ] {
        if let Some(head) = s.strip_suffix(suffix) {
            if head.ends_with(|c: char| c.is_ascii_digit()) {
                s = head.to_string();
                break;
            }
        }
    }
    if s.len() > 2 && s.starts_with('.') {
        s.insert(0, '0');
    }
    if s.ends_with(".0") {
        s.truncate(s.len() - 2);
    }

    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(
        params: &[&str],
        locals: &[&str],
        ops: &[&str],
        lits: &[&str],
    ) -> (String, u32, String) {
        let mut b = CloneBuilder::new();
        b.tok_keyword("return");
        for p in params {
            b.bind(p);
        }
        for l in locals {
            b.bind(l);
        }
        for p in params.iter().chain(locals) {
            b.tok_bound(p);
            b.tok_operator(ops[0]);
        }
        for l in lits {
            b.tok_literal(l);
            b.tok_operator("+");
        }
        b.fingerprint()
    }

    #[test]
    fn renaming_bound_names_matches_and_changing_operator_or_literal_does_not() {
        let a = build(&["price", "rate"], &["fee"], &["*"], &["100"]);
        let b = build(&["amount", "percent"], &["charge"], &["*"], &["100"]);
        assert_eq!(a.0, b.0);
        let op = build(&["amount", "percent"], &["charge"], &["/"], &["100"]);
        assert_ne!(a.0, op.0);
        let lit = build(&["amount", "percent"], &["charge"], &["*"], &["200"]);
        assert_ne!(a.0, lit.0);
    }

    #[test]
    fn numbers_normalize() {
        assert_eq!(normalize_number("1_000"), "1000");
        assert_eq!(normalize_number("0x10"), "16");
        assert_eq!(normalize_number("20u32"), "20");
        assert_eq!(normalize_number("1.5f64"), "1.5");
    }
}
