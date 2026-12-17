//! package.json discovery, runtime dependency classification and tsconfig
//! `paths` alias extraction.

use serde::Deserialize;
use std::collections::BTreeMap;

/// A `package.json` found in the scanned file set.
#[derive(Debug, Clone)]
pub struct JsPackage {
    /// Directory containing the manifest ("" for the scan root).
    pub dir: String,
    pub name: Option<String>,
    pub dependencies: BTreeMap<String, String>,
    pub peer_dependencies: BTreeMap<String, String>,
    pub optional_dependencies: BTreeMap<String, String>,
    pub dev_dependencies: BTreeMap<String, String>,
    /// Static entry paths declared in the manifest (relative to the package dir).
    pub entries: Vec<EntrySpec>,
    /// Text of all `scripts` values: a package launched by a script is an
    /// implicit dependency of that script.
    pub script_text: String,
    pub next: bool,
    /// Analyzed files that belong to this package (relative to the scan root).
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntrySpec {
    /// Literal path from a field such as `main`, `module`, `exports`.
    File(String),
    /// A pattern such as `./dist/*.js`.
    Glob(String),
}

#[derive(Debug, Deserialize, Default)]
struct RawPackageJson {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    main: Option<String>,
    #[serde(default, rename = "module")]
    module: Option<String>,
    #[serde(default, rename = "browser")]
    browser: Option<serde_json::Value>,
    #[serde(default)]
    bin: Option<serde_json::Value>,
    #[serde(default)]
    exports: Option<serde_json::Value>,
    #[serde(default)]
    imports: Option<serde_json::Value>,
    #[serde(default)]
    scripts: Option<BTreeMap<String, String>>,
    #[serde(default)]
    dependencies: Option<BTreeMap<String, String>>,
    #[serde(default)]
    peer_dependencies: Option<BTreeMap<String, String>>,
    #[serde(default)]
    optional_dependencies: Option<BTreeMap<String, String>>,
    #[serde(default)]
    dev_dependencies: Option<BTreeMap<String, String>>,
    #[serde(default)]
    workspaces: Option<serde_json::Value>,
}

/// Parse a package.json. Returns the package and workspace member globs.
pub fn parse_package_json(dir: &str, text: &str) -> Result<(JsPackage, Vec<String>), String> {
    let raw: RawPackageJson = serde_json::from_str(text).map_err(|e| {
        format!(
            "package.json is not valid JSON: {}",
            first_line(&e.to_string())
        )
    })?;
    let mut entries: Vec<EntrySpec> = Vec::new();
    let mut push_path = |p: &str| {
        let p = p.trim();
        if p.is_empty() {
            return;
        }
        let norm = normalize_rel(p);
        if norm.contains('*') {
            entries.push(EntrySpec::Glob(norm));
        } else {
            entries.push(EntrySpec::File(norm));
        }
    };
    for path in [&raw.main, &raw.module].into_iter().flatten() {
        push_path(path);
    }
    for value in [&raw.browser, &raw.bin, &raw.exports, &raw.imports]
        .into_iter()
        .flatten()
    {
        collect_export_targets(value, &mut push_path);
    }
    let scripts = raw.scripts.unwrap_or_default();
    let script_text = scripts.values().cloned().collect::<Vec<_>>().join("\n");
    let deps = raw.dependencies.unwrap_or_default();
    let is_next = deps.contains_key("next") || script_has_token(&script_text, "next");
    let pkg = JsPackage {
        dir: dir.to_string(),
        name: raw.name,
        dependencies: deps,
        peer_dependencies: raw.peer_dependencies.unwrap_or_default(),
        optional_dependencies: raw.optional_dependencies.unwrap_or_default(),
        dev_dependencies: raw.dev_dependencies.unwrap_or_default(),
        entries,
        script_text,
        next: is_next,
        files: Vec::new(),
    };
    let workspace_globs = raw
        .workspaces
        .as_ref()
        .and_then(|v| v.get("packages").unwrap_or(v).as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str())
        .map(|v| v.trim_end_matches('/').to_string())
        .collect();
    Ok((pkg, workspace_globs))
}

fn collect_export_targets(v: &serde_json::Value, push: &mut dyn FnMut(&str)) {
    match v {
        serde_json::Value::String(s) => push(s),
        serde_json::Value::Array(a) => {
            for x in a {
                collect_export_targets(x, push);
            }
        }
        serde_json::Value::Object(t) => {
            for (k, val) in t {
                // In `browser` maps, keys are the original module paths.
                if k.starts_with('.') && val.is_string() {
                    push(k);
                }
                collect_export_targets(val, push);
            }
        }
        _ => {}
    }
}

fn normalize_rel(p: &str) -> String {
    let p = p.replace('\\', "/");
    if let Some(stripped) = p.strip_prefix("./") {
        stripped.to_string()
    } else {
        p
    }
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or(s).trim().to_string()
}

fn script_has_token(text: &str, token: &str) -> bool {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '@' | '/' | '.')))
        .any(|w| w == token || w.trim_end_matches(".js").ends_with(token) && w.contains('/'))
        || text.lines().any(|l| l.trim() == token)
}

/// Next.js conventional route, layout and API files. These are framework
/// entry points even though nothing imports them.
pub fn is_next_convention_file(rel_path: &str) -> bool {
    let parts: Vec<&str> = rel_path.split('/').collect();
    let dirs = &parts[..parts.len().saturating_sub(1)];
    let in_app_or_pages = dirs.iter().any(|d| *d == "pages" || *d == "app");
    if !in_app_or_pages {
        return false;
    }
    let file = parts.last().copied().unwrap_or("");
    let stem = match file.find('.') {
        Some(i) => &file[..i],
        None => file,
    };
    let parent = dirs.last().copied().unwrap_or("");
    if parent == "pages" || parent == "api" {
        // pages/*.ts, pages/api/*.ts, pages/a/b.ts — config files at the
        // pages root that are not routes are rare and still harmless to keep.
        return !matches!(stem, "_app" | "_document" | "_error" | "_middleware");
    }
    matches!(
        stem,
        "layout"
            | "page"
            | "loading"
            | "error"
            | "global-error"
            | "template"
            | "not-found"
            | "route"
            | "default"
            | "opengraph-image"
            | "twitter-image"
            | "icon"
            | "apple-icon"
            | "sitemap"
            | "robots"
    )
}

/// tsconfig.json `compilerOptions.paths` mapping (pattern → targets).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TsPaths {
    pub base_url: Option<String>,
    pub paths: Vec<(String, Vec<String>)>,
    /// True when `extends` is present: inherited `paths` are not followed.
    pub extends: Option<String>,
}

/// Parse the path mapping out of a tsconfig file. Unknown or malformed files
/// produce `Err`, which makes alias handling uncertain for the project.
pub fn parse_tsconfig_paths(text: &str) -> Result<TsPaths, String> {
    let root: serde_json::Value = serde_json::from_str(&strip_json_comments(text))
        .map_err(|e| format!("tsconfig.json is not valid JSON: {e}"))?;
    let co = root.get("compilerOptions");
    let mut out = TsPaths::default();
    if let Some(ext) = root.get("extends").and_then(|v| v.as_str()) {
        out.extends = Some(ext.to_string());
    }
    if let Some(base) = co.and_then(|c| c.get("baseUrl")).and_then(|v| v.as_str()) {
        out.base_url = Some(base.to_string());
    }
    if let Some(paths) = co.and_then(|c| c.get("paths")).and_then(|v| v.as_object()) {
        for (k, v) in paths {
            if let Some(arr) = v.as_array() {
                let targets: Vec<String> = arr
                    .iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect();
                out.paths.push((k.clone(), targets));
            }
        }
    }
    out.paths.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

/// Minimal JSON-with-comments support for tsconfig files (line and block
/// comments plus trailing commas).
fn strip_json_comments(text: &str) -> String {
    let mut chars = text.chars().peekable();
    let mut out = String::with_capacity(text.len());
    let mut comma = None;
    while let Some(c) = chars.next() {
        if c == '/' && skip_comment(&mut chars) {
            out.push(' ');
            continue;
        }
        if c.is_whitespace() {
            out.push(c);
            continue;
        }
        if let Some(at) = comma.take() {
            if matches!(c, ']' | '}') {
                out.truncate(at);
            }
        }
        if c == ',' {
            comma = Some(out.len());
        }
        out.push(c);
        if c == '"' {
            copy_quoted(&mut chars, &mut out);
        }
    }
    out
}

fn skip_comment(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> bool {
    match chars.peek() {
        Some('/') => {
            chars.find(|c| *c == '\n');
            true
        }
        Some('*') => {
            chars.next();
            while let Some(c) = chars.next() {
                if c == '*' && chars.next_if_eq(&'/').is_some() {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

fn copy_quoted(chars: &mut impl Iterator<Item = char>, out: &mut String) {
    while let Some(c) = chars.next() {
        out.push(c);
        match c {
            '\\' => out.extend(chars.next()),
            '"' => break,
            _ => {}
        }
    }
}

/// Package name from an import specifier (`@scope/pkg/sub` → `@scope/pkg`,
/// `lodash/fp` → `lodash`). Returns None for relative and builtin specifiers.
pub fn package_name(specifier: &str) -> Option<String> {
    if specifier.starts_with('.')
        || specifier.starts_with('/')
        || specifier.starts_with("node:")
        || specifier.starts_with('#')
    {
        return None;
    }
    let parts: Vec<&str> = specifier.split('/').collect();
    if parts[0].starts_with('@') {
        if parts.len() >= 2 && !parts[1].is_empty() {
            return Some(format!("{}/{}", parts[0], parts[1]));
        }
        return None;
    }
    if parts[0].is_empty() {
        return None;
    }
    Some(parts[0].to_string())
}

/// Packages used implicitly by common tooling; never reported as unused.
pub fn is_tooling_package(name: &str) -> bool {
    const TOOLING: &[&str] = &[
        "typescript",
        "ts-node",
        "tsx",
        "esbuild",
        "vite",
        "webpack",
        "webpack-cli",
        "rollup",
        "parcel",
        "turbo",
        "jest",
        "vitest",
        "mocha",
        "ava",
        "tap",
        "karma",
        "jasmine",
        "cypress",
        "playwright",
        "puppeteer",
        "eslint",
        "prettier",
        "stylelint",
        "gulp",
        "grunt",
        "nodemon",
        "concurrently",
        "cross-env",
        "rimraf",
        "husky",
        "lint-staged",
        "commitlint",
        "semantic-release",
        "size-limit",
        "serve",
        "http-server",
        "postcss",
        "tailwindcss",
        "sass",
        "less",
        "stylus",
        "tslib",
        "dotenv",
        "npm-run-all",
        "wait-on",
        "shx",
        "cpy",
        "copyfiles",
        "npm-check-updates",
        "depcheck",
        "knip",
        "webpack-dev-server",
        "nx",
        "lerna",
        "@vitejs",
        "@vitest",
        "@jest",
        "@types",
        "@babel",
        "@eslint",
        "@tailwindcss",
        "@commitlint",
        "@storybook",
        "@changesets",
        "@testing-library",
        "@playwright",
        "@rollup",
        "@swc",
        "@typescript-eslint",
        "@cypress",
        "@vue",
        "@angular",
        "@sveltejs",
        "@nuxt",
        "@next",
        "@remix-run",
        "@parcel",
        "@webpack-cli",
        "@tsconfig",
        "bufferutil",
        "utf-8-validate",
        "canvas",
        "fsevents",
        "sharp",
        "eslint-config",
        "eslint-plugin",
        "prettier-plugin",
        "babel",
        "core-js",
        "source-map-support",
        "regenerator-runtime",
        "zone.js",
        "ts-node-dev",
        "nodemon",
        "pm2",
        "vercel",
        "netlify-cli",
        "wrangler",
        "supabase",
        "prisma",
        "@prisma",
    ];
    let base = name.rsplit('/').next().unwrap_or(name);
    let scope = name.split('/').next().unwrap_or(name);
    TOOLING.iter().any(|t| {
        if t.starts_with('@') {
            scope == *t || name == *t
        } else {
            name == *t || name.starts_with(&format!("{t}-")) || base == *t
        }
    })
}

/// Implicit framework dependencies (Next.js apps do not `import React`, etc.).
pub fn is_implicit_framework_dependency(name: &str, pkg: &JsPackage) -> bool {
    if script_has_token(&pkg.script_text, name) {
        return true;
    }
    if pkg.next && matches!(name, "react" | "react-dom") {
        return true;
    }
    if name == "next"
        && pkg.files.iter().any(|f| {
            let file = f.rsplit('/').next().unwrap_or(f);
            file.starts_with("next.config.")
        })
    {
        return true;
    }
    if name.starts_with("@next/") || name.starts_with("@types/") {
        return true;
    }
    false
}

/// True when the package is excluded from "unused" claims for a declarative
/// or implicit reason. Returns the reason for evidence.
pub fn not_provable_unused(name: &str, pkg: &JsPackage) -> Option<&'static str> {
    if is_tooling_package(name) {
        return Some("tooling or build-time package");
    }
    if is_implicit_framework_dependency(name, pkg) {
        return Some("implicit framework or script dependency");
    }
    if script_has_token(&pkg.script_text, name) {
        return Some("launched by a package script");
    }
    None
}

/// Match a path (relative to the package dir) against a simple glob pattern
/// with `*` (within a segment) and `**` (across segments).
pub fn glob_like_match(pattern: &str, path: &str) -> bool {
    let pat: Vec<&str> = pattern.split('/').collect();
    let segs: Vec<&str> = path.split('/').collect();
    fn seg_match(p: &str, s: &str) -> bool {
        if !p.contains('*') {
            return p == s;
        }
        // Simple wildcard within a path segment.
        let parts: Vec<&str> = p.split('*').collect();
        let mut rest = s;
        if !s.starts_with(parts[0]) {
            return false;
        }
        rest = &rest[parts[0].len()..];
        for (i, part) in parts.iter().enumerate().skip(1) {
            if i == parts.len() - 1 {
                return rest.ends_with(part);
            }
            match rest.find(part) {
                Some(pos) => rest = &rest[pos + part.len()..],
                None => return false,
            }
        }
        true
    }
    fn go(pat: &[&str], segs: &[&str]) -> bool {
        match pat.first() {
            None => segs.is_empty(),
            Some(&"**") => go(&pat[1..], segs) || (!segs.is_empty() && go(pat, &segs[1..])),
            Some(p) => !segs.is_empty() && seg_match(p, segs[0]) && go(&pat[1..], &segs[1..]),
        }
    }
    go(&pat, &segs)
}
