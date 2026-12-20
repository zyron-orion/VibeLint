//! Text helpers: byte-offset to 1-based line/column mapping and identifier
//! scanning for source languages.

/// A position in a source file. Lines and columns are one-based; the column
/// unit is the Unicode scalar value (char), not the byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub line: u32,
    pub column: u32,
}

/// Default column unit documented in the JSON contract: Unicode scalar values.
pub const COLUMN_UNIT: &str = "unicode-scalar";

/// Bidi embedding/override/isolate controls and directional marks that can
/// visually reorder otherwise harmless text.
pub(crate) fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

/// Precomputed line start offsets for fast offset → (line, column) mapping.
#[derive(Debug, Clone)]
pub struct LineIndex {
    starts: Vec<u32>,
    len: u32,
}

impl LineIndex {
    pub fn new(text: &str) -> Self {
        let mut starts = vec![0u32];
        for (i, b) in text.bytes().enumerate() {
            if b == b'\n' {
                starts.push(i as u32 + 1);
            }
        }
        let len = u32::try_from(text.len()).unwrap_or(u32::MAX);
        Self { starts, len }
    }

    /// Line and column of a byte offset. Offsets past the end are clamped.
    pub fn position(&self, text: &str, offset: u32) -> Position {
        let off = offset.min(self.len) as usize;
        let line_idx = match self.starts.binary_search(&(off as u32)) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        let line_start = self.starts[line_idx] as usize;
        let mut column = 1u32;
        let mut i = line_start;
        let bytes = text.as_bytes();
        while i < off && i < bytes.len() {
            let b = bytes[i];
            // Skip UTF-8 continuation bytes: count one column per scalar value.
            if b & 0xC0 != 0x80 {
                column += 1;
            }
            i += 1;
        }
        Position {
            line: line_idx as u32 + 1,
            column,
        }
    }

    /// The line slice (without trailing newline) for a 1-based line number.
    pub fn line_text<'a>(&self, text: &'a str, line: u32) -> Option<&'a str> {
        let idx = line.checked_sub(1)? as usize;
        let start = *self.starts.get(idx)? as usize;
        let end = self.starts.get(idx + 1).map_or(text.len(), |s| *s as usize);
        Some(text[start..end].trim_end_matches(['\n', '\r']))
    }

    pub fn line_count(&self) -> usize {
        self.starts.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_are_one_based_and_unicode_aware() {
        let text = "ab\ncdé\n\nx";
        let idx = LineIndex::new(text);
        assert_eq!(idx.position(text, 0), Position { line: 1, column: 1 });
        assert_eq!(idx.position(text, 3), Position { line: 2, column: 1 });
        // 'é' starts at byte 5 (8 bytes total for the first two lines): it is
        // two bytes but one column, so the offset just after it is column 4.
        assert_eq!(idx.position(text, 5), Position { line: 2, column: 3 });
        assert_eq!(idx.position(text, 7), Position { line: 2, column: 4 });
        assert_eq!(idx.position(text, 9), Position { line: 4, column: 1 });
        assert_eq!(idx.line_text(text, 2), Some("cdé"));
        assert_eq!(idx.line_text(text, 4), Some("x"));
        assert_eq!(idx.line_text(text, 9), None);
    }
}
