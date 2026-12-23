//! Self-contained offline HTML report.
//!
//! The report is one portable HTML file: no network, no CDN, no remote fonts
//! and no build step. All report data is embedded as JSON inside a
//! `<script type="application/json">` element (with `<`, `>` and `&` escaped so
//! no closing-script sequence can appear) and rendered by JavaScript through
//! DOM text nodes (`textContent`) — never by HTML interpolation. A `<noscript>`
//! block carries a server-rendered (Rust-rendered) text equivalent of the
//! summary and findings so the document stays usable without JavaScript.
//!
//! The page works both for `scan` and `diff` reports: the same typed `Report`
//! model used by JSON, text, Markdown, prompt and MCP.

use crate::model::*;
use std::fmt::Write as _;

/// Content Security Policy for the report: no network access at all. Inline
/// style/script are required because the file must be self-contained.
pub const CSP: &str = "default-src 'none'; connect-src https://vibelint.zyrondev.ir/v1/review; img-src data:; font-src data:; style-src 'unsafe-inline'; script-src 'unsafe-inline'; base-uri 'none'; form-action 'none'";

/// Escape a string for HTML text content.
pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if crate::text::is_bidi_control(c) => out.push_str("&#xFFFD;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Serialize the report as JSON safe to embed in an HTML `<script>` element.
///
/// `serde_json` escapes `"`, `\` and control characters. Additionally `<`, `>`,
/// `&` and the Unicode line/paragraph separators are escaped as `\uXXXX` so a
/// hostile path or message can never close the script element, open a comment
/// or start an HTML tag.
pub fn script_json(report: &Report) -> Result<String, serde_json::Error> {
    let raw = serde_json::to_string(&HtmlReport::from_report(report))?;
    let mut out = String::with_capacity(raw.len() + 64);
    for ch in raw.chars() {
        match ch {
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    Ok(out)
}

/// Server-rendered fallback content (also the first paint) — no script needed.
fn noscript_section(report: &Report) -> String {
    let mut s = String::new();
    s.push_str("<noscript><section class=\"fallback\" aria-label=\"Static summary\">");
    let _ = write!(
        s,
        "<h2>Static summary · خلاصهٔ گزارش</h2><p dir=\"rtl\" lang=\"fa\">برای تغییر زبان و استفاده از نمودارها جاوااسکریپت را فعال کنید.</p><p>{} visible findings. JavaScript is disabled, so interactive filtering, charts and details are unavailable. This table lists every finding in the report.</p>",
        report.findings.len()
    );
    s.push_str("<table class=\"static-table\"><thead><tr><th>Severity</th><th>Rule</th><th>Location</th><th>Status</th><th>Summary</th></tr></thead><tbody>");
    for f in &report.findings {
        let _ = write!(
            s,
            "<tr><td>{}</td><td>{}</td><td><code>{}:{}:{}</code></td><td>{}</td><td>{}</td></tr>",
            escape_html(f.severity.as_str()),
            escape_html(&f.rule_id),
            escape_html(&f.location.path),
            f.location.line,
            f.location.column,
            escape_html(f.status.as_str()),
            escape_html(&f.message)
        );
    }
    s.push_str("</tbody></table></section></noscript>");
    s
}

/// JSON payload embedded in the page. It mirrors the report model and adds a
/// derived `language` field per finding (from the path extension) so table
/// filters work without re-parsing paths in the browser.
#[derive(Debug, serde::Serialize)]
struct RoastCatalog {
    version: &'static str,
    en: &'static serde_json::Value,
    fa: &'static serde_json::Value,
}

#[derive(Debug, serde::Serialize)]
struct HtmlReport<'a> {
    schema_version: &'a str,
    tool_version: &'a str,
    mode: &'a Mode,
    base_revision: &'a Option<String>,
    coverage: &'a Coverage,
    summary: &'a Summary,
    diagnostics: &'a [Diagnostic],
    findings: Vec<HtmlFinding<'a>>,
    health: Option<&'a crate::health::HealthReport>,
    roast: Option<&'a crate::roast::RoastReport>,
    roast_catalog: RoastCatalog,
    projects: &'a [crate::projects::ProjectReport],
    generated_summary: Option<&'a GeneratedSummary>,
    scan_stats: Option<&'a ScanStats>,
    scope: Option<&'a crate::scope::ScopeSummary>,
    comparison: Option<&'a crate::compare::CompareSummary>,
    snippets: &'a std::collections::BTreeMap<String, CodeSnippet>,
}

#[derive(Debug, serde::Serialize)]
struct HtmlFinding<'a> {
    id: &'a str,
    rule_id: &'a str,
    category: &'a Category,
    severity: &'a Level,
    confidence: &'a Level,
    status: &'a Status,
    message: &'a str,
    location: &'a Location,
    related_locations: &'a [Location],
    evidence: &'a [EvidenceItem],
    suggestion: &'a str,
    language: &'static str,
}

pub fn language_for_path(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    if name == "dockerfile" || name.starts_with("dockerfile.") {
        return "dockerfile";
    }
    if matches!(name, "makefile" | "gnumakefile" | "cmakelists.txt") {
        return "build";
    }
    let ext = lower.rsplit('.').next().unwrap_or("");
    const EXTENSIONS: &[(&str, &str)] = &[
        ("bash", "shell"),
        ("c", "c"),
        ("cc", "cpp"),
        ("cjs", "javascript"),
        ("cpp", "cpp"),
        ("cs", "csharp"),
        ("css", "css"),
        ("cts", "typescript"),
        ("cxx", "cpp"),
        ("dart", "dart"),
        ("gemspec", "ruby"),
        ("go", "go"),
        ("h", "c"),
        ("hh", "cpp"),
        ("hpp", "cpp"),
        ("htm", "html"),
        ("html", "html"),
        ("hxx", "cpp"),
        ("java", "java"),
        ("js", "javascript"),
        ("json", "json"),
        ("jsonc", "json"),
        ("jsx", "jsx"),
        ("ksh", "shell"),
        ("kt", "kotlin"),
        ("kts", "kotlin"),
        ("less", "css"),
        ("lua", "lua"),
        ("markdown", "markdown"),
        ("md", "markdown"),
        ("mjs", "javascript"),
        ("mts", "typescript"),
        ("php", "php"),
        ("phtml", "php"),
        ("plist", "xml"),
        ("ps1", "powershell"),
        ("psd1", "powershell"),
        ("psm1", "powershell"),
        ("py", "python"),
        ("pyi", "python"),
        ("rb", "ruby"),
        ("rs", "rust"),
        ("sass", "css"),
        ("sc", "scala"),
        ("scala", "scala"),
        ("scss", "css"),
        ("sh", "shell"),
        ("sql", "sql"),
        ("svelte", "svelte"),
        ("swift", "swift"),
        ("toml", "toml"),
        ("ts", "typescript"),
        ("tsx", "tsx"),
        ("vue", "vue"),
        ("xml", "xml"),
        ("xsd", "xml"),
        ("xsl", "xml"),
        ("xslt", "xml"),
        ("yaml", "yaml"),
        ("yml", "yaml"),
        ("zsh", "shell"),
    ];
    EXTENSIONS
        .binary_search_by_key(&ext, |&(key, _)| key)
        .ok()
        .map(|i| EXTENSIONS[i].1)
        .unwrap_or("other")
}

impl<'a> HtmlReport<'a> {
    fn from_report(r: &'a Report) -> Self {
        HtmlReport {
            schema_version: &r.schema_version,
            tool_version: &r.tool_version,
            mode: &r.mode,
            base_revision: &r.base_revision,
            coverage: &r.coverage,
            summary: &r.summary,
            diagnostics: &r.diagnostics,
            findings: r
                .findings
                .iter()
                .map(|f| HtmlFinding {
                    id: &f.id,
                    rule_id: &f.rule_id,
                    category: &f.category,
                    severity: &f.severity,
                    confidence: &f.confidence,
                    status: &f.status,
                    message: &f.message,
                    location: &f.location,
                    related_locations: &f.related_locations,
                    evidence: &f.evidence,
                    suggestion: &f.suggestion,
                    language: language_for_path(&f.location.path),
                })
                .collect(),
            health: r.health.as_ref(),
            roast: r.roast.as_ref(),
            roast_catalog: RoastCatalog {
                version: crate::roast::ROAST_CATALOG_VERSION,
                en: crate::roast::catalog_json(crate::roast::RoastLanguage::En),
                fa: crate::roast::catalog_json(crate::roast::RoastLanguage::Fa),
            },
            projects: &r.projects,
            generated_summary: r.generated_summary.as_ref(),
            scan_stats: r.scan_stats.as_ref(),
            scope: r.scope.as_ref(),
            comparison: r.comparison.as_ref(),
            snippets: &r.snippets,
        }
    }
}

/// Render the full HTML document for a report.
pub fn render_html(report: &Report) -> String {
    render_localized(report, None)
}

/// Set an initial dashboard locale for the desktop launcher.
pub fn render_localized(report: &Report, persian: Option<bool>) -> String {
    let data = script_json(report).unwrap_or_else(|_| "{}".to_string());
    let title = format!("VibeLint — {} report", mode_label(report.mode));

    let mut out = String::with_capacity(data.len() + 24_000);
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str(&format!(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"{}\">\n",
        escape_html(CSP)
    ));
    out.push_str("<meta name=\"color-scheme\" content=\"light dark\">\n");
    let _ = writeln!(out, "<title>{}</title>", escape_html(&title));
    out.push_str("<style>\n");
    out.push_str(CSS);
    out.push_str("</style>\n</head>\n<body>\n");

    out.push_str(include_str!("dashboard/stack.svg"));
    out.push_str("<div id=\"app\"></div>");
    out.push_str(&noscript_section(report));
    // Embedded data (escaped, inert).
    out.push_str("<script id=\"report-data\" type=\"application/json\">");
    out.push_str(&data);
    out.push_str("</script>\n");
    out.push_str("<script>\n");
    if let Some(fa) = persian {
        out.push_str(if fa {
            "document.documentElement.dataset.locale='fa';"
        } else {
            "document.documentElement.dataset.locale='en';"
        });
    }
    out.push_str(include_str!("../site/assets/hash.js"));
    out.push_str(include_str!("dashboard/shared.js"));
    out.push_str(JS);
    out.push_str(ENHANCE_JS);
    out.push_str(CHAT_JS);
    out.push_str("</script>\n</body>\n</html>\n");
    out
}

fn mode_label(m: Mode) -> &'static str {
    match m {
        Mode::Scan => "Scan",
        Mode::Diff => "Diff",
        Mode::Compare => "Compare",
    }
}

// ---------------------------------------------------------------------------
const CSS: &str = concat!(
    include_str!("dashboard/font.css"),
    include_str!("dashboard/dashboard.css"),
    include_str!("dashboard/chat.css")
);
const JS: &str = include_str!("dashboard/dashboard.js");
const ENHANCE_JS: &str = include_str!("dashboard/enhance.js");
const CHAT_JS: &str = include_str!("dashboard/chat.js");
