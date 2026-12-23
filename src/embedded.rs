//! Safe extraction of inline JavaScript/TypeScript from Vue, Svelte and HTML.
//!
//! The extractor never executes templates, never fetches `src=` scripts and
//! never evaluates HTML. It masks everything outside inline script bodies with
//! spaces while preserving newlines and byte offsets, so line and column
//! numbers reported for embedded scripts match the original file exactly.

use crate::model::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptFlavor {
    JavaScript,
    Jsx,
    TypeScript,
    Tsx,
}

#[derive(Debug, Clone)]
pub struct ExtractedScript {
    /// Same byte length and newlines as the input; only script bodies kept.
    pub masked: String,
    pub flavor: ScriptFlavor,
    pub language: Language,
    /// Number of inline script blocks included.
    pub blocks: usize,
}

pub fn is_embedded_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".vue")
        || lower.ends_with(".svelte")
        || lower.ends_with(".html")
        || lower.ends_with(".htm")
}

fn find_ci(hay: &[u8], needle_lower: &[u8], from: usize) -> Option<usize> {
    if needle_lower.is_empty() || from >= hay.len() {
        return None;
    }
    let first = needle_lower[0];
    let mut i = from;
    while i + needle_lower.len() <= hay.len() {
        if hay[i].to_ascii_lowercase() == first
            && hay[i..i + needle_lower.len()]
                .iter()
                .zip(needle_lower)
                .all(|(a, b)| a.to_ascii_lowercase() == *b)
        {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn attr_value(attrs: &str, name: &str) -> Option<String> {
    let lower = attrs.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut from = 0usize;
    while let Some(rel) = lower[from..].find(name) {
        let start = from + rel;
        let before_ok =
            start == 0 || matches!(bytes[start - 1], b' ' | b'\t' | b'\n' | b'\r' | b'/');
        let after = start + name.len();
        if before_ok && after < bytes.len() {
            let rest = attrs[after..].trim_start();
            if let Some(rest) = rest.strip_prefix('=') {
                let rest = rest.trim_start();
                let quote = rest.chars().next()?;
                if quote == '"' || quote == '\'' {
                    let value = &rest[1..];
                    let end = value.find(quote).unwrap_or(value.len());
                    return Some(value[..end].to_string());
                }
                let end = rest
                    .find(|c: char| c.is_whitespace() || c == '>')
                    .unwrap_or(rest.len());
                return Some(rest[..end].to_string());
            }
        }
        from = start + name.len();
    }
    None
}

fn has_attr(attrs: &str, name: &str) -> bool {
    let lower = attrs.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut from = 0usize;
    while let Some(rel) = lower[from..].find(name) {
        let start = from + rel;
        let before_ok =
            start == 0 || matches!(bytes[start - 1], b' ' | b'\t' | b'\n' | b'\r' | b'/');
        let after = start + name.len();
        if before_ok
            && (after == bytes.len()
                || matches!(
                    bytes[after],
                    b' ' | b'\t' | b'\n' | b'\r' | b'/' | b'>' | b'='
                ))
        {
            return true;
        }
        from = start + name.len();
    }
    false
}

fn should_skip_script(attrs: &str) -> bool {
    if has_attr(attrs, "src") {
        return true;
    }
    if let Some(ty) = attr_value(attrs, "type") {
        let t = ty.trim().to_ascii_lowercase();
        if !t.is_empty() {
            // Only JavaScript/TypeScript module/classic script types are code.
            let js_ok = matches!(
                t.as_str(),
                "module"
                    | "text/javascript"
                    | "application/javascript"
                    | "text/ecmascript"
                    | "application/ecmascript"
                    | "text/typescript"
                    | "application/typescript"
            );
            if !js_ok {
                return true;
            }
        }
    }
    false
}

fn flavor_from(attrs: &str, default: ScriptFlavor) -> ScriptFlavor {
    if let Some(lang) = attr_value(attrs, "lang") {
        match lang.trim().to_ascii_lowercase().as_str() {
            "ts" | "typescript" => ScriptFlavor::TypeScript,
            "tsx" => ScriptFlavor::Tsx,
            "jsx" => ScriptFlavor::Jsx,
            "js" | "javascript" => ScriptFlavor::JavaScript,
            _ => default,
        }
    } else if let Some(ty) = attr_value(attrs, "type") {
        match ty.trim().to_ascii_lowercase().as_str() {
            "text/typescript" | "application/typescript" => ScriptFlavor::TypeScript,
            _ => default,
        }
    } else {
        default
    }
}

fn embedded_language(path: &str, flavor: ScriptFlavor) -> Language {
    let lower = path.to_ascii_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    let _ = flavor;
    match ext {
        "vue" => Language::Vue,
        "svelte" => Language::Svelte,
        "html" | "htm" => Language::Html,
        "tsx" => Language::Tsx,
        _ => Language::JavaScript,
    }
}

/// Extract inline script bodies from a Vue/Svelte/HTML file. Returns `None`
/// when no analyzable inline script exists. External `src=` scripts and JSON
/// script blocks are ignored (never fetched).
pub fn extract_scripts(path: &str, text: &str) -> Option<ExtractedScript> {
    if !is_embedded_path(path) {
        return None;
    }
    let lower = path.to_ascii_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    let default_flavor = ScriptFlavor::JavaScript;
    let bytes = text.as_bytes();
    let mut masked: Vec<u8> = text
        .bytes()
        .map(|b| if b == b'\n' || b == b'\r' { b } else { b' ' })
        .collect();
    let mut idx = 0usize;
    let mut blocks = 0usize;
    let mut flavor = default_flavor;
    let mut in_html_comment = 0usize;
    while let Some(rel) = find_ci(bytes, b"<script", idx) {
        let start = rel;
        let after = start + 7;
        if after < bytes.len()
            && !matches!(bytes[after], b' ' | b'\t' | b'\n' | b'\r' | b'>' | b'/')
        {
            idx = after;
            continue;
        }
        // Ignore `<script>` examples inside HTML comments.
        if ext != "svelte" {
            if let Some(cstart) = find_ci(bytes, b"<!--", in_html_comment) {
                if cstart < start {
                    if let Some(cend) = find_ci(bytes, b"-->", cstart + 4) {
                        if cend > start {
                            idx = cend + 3;
                            continue;
                        }
                        in_html_comment = cend + 3;
                    } else {
                        break;
                    }
                }
            }
        }
        let Some(gt_rel) = text[after..].find('>') else {
            break;
        };
        let gt = after + gt_rel;
        let attrs = &text[after..gt];
        let content_start = gt + 1;
        let Some(close_rel) = find_ci(bytes, b"</script", content_start) else {
            break;
        };
        let content_end = close_rel;
        let tag_end = text[close_rel..]
            .find('>')
            .map(|p| close_rel + p + 1)
            .unwrap_or(bytes.len());
        if !should_skip_script(attrs) {
            masked[content_start..content_end].copy_from_slice(&bytes[content_start..content_end]);
            blocks += 1;
            if blocks == 1 {
                flavor = flavor_from(attrs, default_flavor);
            }
        }
        idx = tag_end;
    }
    if blocks == 0 {
        return None;
    }
    let masked = String::from_utf8(masked).ok()?;
    Some(ExtractedScript {
        masked,
        flavor,
        language: embedded_language(path, flavor),
        blocks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vue_extracts_script_and_preserves_lines() {
        let src = "<template>\n  <button>hi</button>\n</template>\n<script setup lang=\"ts\">\n  function unused(): number { return 1; }\n</script>\n<style>.x{color:red}</style>\n";
        let out = extract_scripts("src/App.vue", src).unwrap();
        assert_eq!(out.blocks, 1);
        assert_eq!(out.flavor, ScriptFlavor::TypeScript);
        assert_eq!(out.language, Language::Vue);
        assert_eq!(out.masked.len(), src.len());
        assert_eq!(out.masked.lines().count(), src.lines().count());
        assert!(out
            .masked
            .contains("function unused(): number { return 1; }"));
        assert!(!out.masked.contains("button"));
        // The function still starts on line 5.
        let line = out.masked.lines().nth(4).unwrap();
        assert!(line.contains("function unused"));
    }

    #[test]
    fn html_skips_json_and_external_scripts() {
        let src = "<script type=\"application/json\">{\"a\":1}</script>\n<script src=\"https://evil.invalid/x.js\"></script>\n<script type=\"module\">\nconst ok = 1;\n</script>\n";
        let out = extract_scripts("index.html", src).unwrap();
        assert_eq!(out.blocks, 1);
        assert_eq!(out.language, Language::Html);
        assert!(out.masked.contains("const ok = 1;"));
        assert!(!out.masked.contains("evil.invalid"));
        assert!(!out.masked.contains("\"a\":1"));
    }

    #[test]
    fn vue_without_script_is_not_extracted() {
        let src = "<template><p>hello</p></template>\n<style>p { color: red; }</style>\n";
        assert!(extract_scripts("App.vue", src).is_none());
    }
}
