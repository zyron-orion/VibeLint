//! A small, tolerant Rust lexer used for lexical identifier analysis (macro
//! escape detection) and as a fallback when a file is not valid UTF-8 but can
//! still be approximated. It never panics on malformed input.

/// A lexical identifier occurrence in Rust source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentOcc {
    // Rust keywords are excluded from the output.
    pub name: String,
    pub offset: u32,
    /// Preceded by a path separator `::`, `.` or `@`.
    pub after_path: bool,
    /// Preceded by `!` (a macro invocation name).
    pub macro_bang: bool,
}

/// Tokens produced by the lexer: identifiers only.
pub fn lex_idents(src: &str) -> Vec<IdentOcc> {
    let mut out = Vec::new();
    let mut prev = None;
    let mut i = 0;
    while i < src.len() {
        let rest = &src[i..];
        if let Some(len) = trivia(rest) {
            i += len;
        } else if let Some(len) = literal(rest) {
            bump(&mut prev, b'"');
            i += len;
        } else if let Some((name, len)) = identifier(rest) {
            let offset = i + len - name.len();
            i += len;
            if name != "_" && (!is_keyword(name) || rest.starts_with("r#")) {
                out.push(IdentOcc {
                    name: name.into(),
                    offset: offset as u32,
                    after_path: matches!(prev, Some((b':', Some(b':')) | (b'.', _) | (b'@', _))),
                    macro_bang: followed_by_bang(src.as_bytes(), i),
                });
            }
            bump(&mut prev, b'x');
        } else {
            bump(&mut prev, rest.as_bytes()[0]);
            i += rest.chars().next().unwrap().len_utf8();
        }
    }
    out
}

fn identifier(rest: &str) -> Option<(&str, usize)> {
    let raw = rest.strip_prefix("r#").unwrap_or(rest);
    let first = raw.chars().next()?;
    if first != '_' && !first.is_alphabetic() {
        return None;
    }
    let end = raw
        .find(|c: char| c != '_' && !c.is_alphanumeric())
        .unwrap_or(raw.len());
    Some((&raw[..end], rest.len() - raw.len() + end))
}

fn trivia(rest: &str) -> Option<usize> {
    if rest.as_bytes()[0].is_ascii_whitespace() {
        return Some(1);
    }
    if rest.starts_with("//") {
        return Some(rest.find('\n').unwrap_or(rest.len()));
    }
    rest.starts_with("/*")
        .then(|| block_comment(rest.as_bytes()))
}

fn block_comment(bytes: &[u8]) -> usize {
    let mut depth = 1;
    let mut i = 2;
    while i < bytes.len() && depth > 0 {
        match &bytes[i..] {
            [b'/', b'*', ..] => {
                depth += 1;
                i += 2;
            }
            [b'*', b'/', ..] => {
                depth -= 1;
                i += 2;
            }
            _ => i += 1,
        }
    }
    i
}

fn literal(rest: &str) -> Option<usize> {
    let raw = rest
        .strip_prefix("br")
        .or_else(|| rest.strip_prefix("cr"))
        .or_else(|| rest.strip_prefix('r'));
    if let Some(raw) = raw {
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        if raw.as_bytes().get(hashes) == Some(&b'"') {
            let body = &raw[hashes + 1..];
            let closing = format!("{}{}", char::from(34), &raw[..hashes]);
            return Some(body.find(&closing).map_or(rest.len(), |idx| {
                rest.len() - body.len() + idx + closing.len()
            }));
        }
    }
    match rest.as_bytes() {
        [b'b', 39, ..] => Some(1 + char_len(&rest[1..])),
        [39, ..] => Some(char_len(rest)),
        [b'b' | b'c', 34, ..] => Some(1 + string_len(&rest[1..])),
        [34, ..] => Some(string_len(rest)),
        _ => None,
    }
}

fn char_len(rest: &str) -> usize {
    let mut chars = rest[1..].chars();
    match chars.next() {
        Some('\\') => {
            chars.next();
            chars
                .as_str()
                .find(char::from(39))
                .map_or(1, |end| rest.len() - chars.as_str().len() + end + 1)
        }
        Some(_) if chars.as_str().as_bytes().first() == Some(&39) => {
            rest.len() - chars.as_str().len() + 1
        }
        _ => 1, // Lifetime
    }
}

fn string_len(rest: &str) -> usize {
    let mut chars = rest[1..].chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '"' => break,
            _ => {}
        }
    }
    rest.len() - chars.as_str().len()
}

fn bump(prev: &mut Option<(u8, Option<u8>)>, c: u8) {
    let last = prev.map(|(a, _)| a);
    *prev = Some((c, last));
}

/// True when the next non-whitespace byte after `end` is `!` but not `!=`.
fn followed_by_bang(bytes: &[u8], mut k: usize) -> bool {
    while k < bytes.len() && bytes[k].is_ascii_whitespace() {
        k += 1;
    }
    k < bytes.len() && bytes[k] == b'!' && !(k + 1 < bytes.len() && bytes[k + 1] == b'=')
}

pub fn is_keyword(name: &str) -> bool {
    matches!(
        name,
        "as" | "async"
            | "await"
            | "break"
            | "const"
            | "continue"
            | "crate"
            | "dyn"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lex_skips_comments_strings_and_picks_context() {
        let src = r#"
            // helper in comment
            fn run() {
                let s = "helper";
                let c = 'x';
                helper!();
                crate::helper();
                self.helper();
                helper();
            }
        "#;
        let idents = lex_idents(src);
        let helpers: Vec<_> = idents
            .iter()
            .filter(|i| i.name.as_str() == "helper")
            .collect();
        assert_eq!(helpers.len(), 4);
        assert!(helpers[0].macro_bang);
        assert!(helpers[1].after_path);
        assert!(helpers[2].after_path);
        assert!(!helpers[3].after_path && !helpers[3].macro_bang);
    }

    #[test]
    fn raw_strings_and_nested_comments() {
        let src = r####"/* outer /* inner */ still */ let x = r#"hidden"#; /* still hidden */ visible();"####;
        let idents = lex_idents(src);
        assert_eq!(
            idents.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
            vec!["x", "visible"]
        );
    }

    #[test]
    fn comments_do_not_change_following_identifier_context() {
        // A comment ending in `.` or `::` on the line above must not mark the
        // identifier on the next line as a member/path access.
        let src = "// see the note.\nfoo();\n/* path:: */ bar();\nself.baz();\n";
        let idents = lex_idents(src);
        let get = |name: &str| idents.iter().find(|i| i.name == name).unwrap().clone();
        assert!(!get("foo").after_path, "comment-ending dot must not leak");
        assert!(
            !get("bar").after_path,
            "comment-ending colons must not leak"
        );
        assert!(
            get("baz").after_path,
            "real member access is still detected"
        );
    }
}
