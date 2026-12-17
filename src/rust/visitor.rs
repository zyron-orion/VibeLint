//! Lexical identifier collection over the shared lexer, used to find possible
//! references to private functions outside `syn` syntax (macros, attributes,
//! non-UTF-8 files).

use super::lexer::lex_idents;

#[derive(Debug, Clone)]
pub struct LexRef {
    pub name: String,
    pub offset: u32,
    pub after_path: bool,
    pub macro_bang: bool,
}

/// Collect identifier occurrences (keywords, strings and comments excluded).
pub fn collect(src: &str) -> Vec<LexRef> {
    lex_idents(src)
        .into_iter()
        .map(|i| LexRef {
            name: i.name,
            offset: i.offset,
            after_path: i.after_path,
            macro_bang: i.macro_bang,
        })
        .collect()
}

/// Name mentioned anywhere as an identifier (macro, attribute or path tail).
pub fn mentions(idents: &[LexRef], name: &str) -> bool {
    idents.iter().any(|i| i.name == name)
}

/// Name used as a plain (non-path) identifier: the conservative evidence
/// needed to prove a reference.
pub fn plain_uses(idents: &[LexRef], name: &str) -> u32 {
    idents
        .iter()
        .filter(|i| i.name == name && !i.after_path)
        .count() as u32
}
