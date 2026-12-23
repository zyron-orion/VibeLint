//! Framework conventions for reachability roots and project labels.
//!
//! Detection is file-name/config based and deliberately conservative: it only
//! adds roots for files that actually exist, and only for well-known routing
//! or bootstrap conventions. It never hides dead code inside ordinary modules.

use std::collections::BTreeSet;

#[derive(Debug, Clone, Default)]
pub struct FrameworkDetection {
    pub frameworks: Vec<String>,
    /// Existing JS/TS files that act as framework roots.
    pub js_entries: Vec<String>,
}

fn lower_ext(path: &str) -> &str {
    path.rsplit('.').next().unwrap_or("")
}

fn is_js_ext(path: &str) -> bool {
    matches!(
        lower_ext(path),
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "vue" | "svelte"
    )
}

fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn any_suffix(paths: &BTreeSet<String>, suffixes: &[&str]) -> bool {
    paths
        .iter()
        .any(|p| suffixes.iter().any(|s| p.eq_ignore_ascii_case(s)))
}

/// Detect frameworks and extra JS/TS entry roots from root-relative paths.
pub fn detect<I, S>(paths: I) -> FrameworkDetection
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let set: BTreeSet<String> = paths
        .into_iter()
        .map(|p| p.as_ref().replace('\\', "/"))
        .collect();
    let mut frameworks: Vec<String> = Vec::new();
    let mut entries: BTreeSet<String> = BTreeSet::new();
    let mut add_fw = |name: &str| {
        if !frameworks.iter().any(|f| f == name) {
            frameworks.push(name.to_string());
        }
    };

    detect_next(&set, &mut add_fw, &mut entries);
    detect_remix(&set, &mut add_fw, &mut entries);
    detect_sveltekit(&set, &mut add_fw, &mut entries);
    detect_nuxt(&set, &mut add_fw, &mut entries);
    detect_astro(&set, &mut add_fw);
    detect_spa(&set, &mut add_fw, &mut entries);
    detect_vue_svelte(&set, &mut add_fw);
    detect_node(&set, &mut add_fw, &mut entries);
    detect_python(&set, &mut add_fw);
    detect_platforms(&set, &mut add_fw);
    detect_spring(&set, &mut add_fw);
    frameworks.sort();
    frameworks.dedup();
    FrameworkDetection {
        frameworks,
        js_entries: entries.into_iter().collect(),
    }
}
fn detect_next(
    set: &BTreeSet<String>,
    add_fw: &mut impl FnMut(&str),
    entries: &mut BTreeSet<String>,
) {
    // Next.js App/Pages routers.
    let next_cfg = set.iter().any(|p| {
        base_name(p)
            .to_ascii_lowercase()
            .starts_with("next.config.")
    });
    let mut next_entries = Vec::new();
    for p in set {
        if !is_js_ext(p) {
            continue;
        }
        let b = base_name(p);
        let segments: Vec<&str> = p.split('/').collect();
        let in_app = segments.windows(2).any(|w| w[0] == "app");
        let in_pages = segments
            .windows(2)
            .any(|w| w[0] == "pages" || w[0] == "src" && w.len() == 2 && w[1] == "pages");
        let is_app_root = in_app
            && ([
                "page.",
                "layout.",
                "route.",
                "loading.",
                "error.",
                "not-found.",
                "template.",
            ]
            .iter()
            .any(|prefix| b.starts_with(prefix)));
        let is_pages_root = in_pages && !b.starts_with('_');
        if is_app_root || is_pages_root {
            next_entries.push(p.clone());
        }
    }
    if next_cfg || !next_entries.is_empty() {
        add_fw("Next.js");
        entries.extend(
            next_entries
                .into_iter()
                .filter(|p| matches!(lower_ext(p), "ts" | "tsx" | "js" | "jsx")),
        );
    }
}

fn detect_remix(
    set: &BTreeSet<String>,
    add_fw: &mut impl FnMut(&str),
    entries: &mut BTreeSet<String>,
) {
    // Remix / React Router file routes.
    let remix = set.iter().any(|p| {
        matches!(p.as_str(), "app/root.tsx" | "app/root.ts" | "app/root.jsx")
            || p.starts_with("app/routes/") && is_js_ext(p)
    });
    if remix {
        add_fw("Remix");
        for p in set {
            if (matches!(p.as_str(), "app/root.tsx" | "app/root.ts" | "app/root.jsx")
                || matches!(p.as_str(), "app/entry.server.tsx" | "app/entry.client.tsx")
                || p.starts_with("app/routes/") && is_js_ext(p))
                && !p.ends_with(".vue")
                && !p.ends_with(".svelte")
            {
                entries.insert(p.clone());
            }
        }
    }
}

fn detect_sveltekit(
    set: &BTreeSet<String>,
    add_fw: &mut impl FnMut(&str),
    entries: &mut BTreeSet<String>,
) {
    // SvelteKit routes and hooks.
    let is_hook = |p: &str| matches!(p, "src/hooks.server.ts" | "src/hooks.client.ts");
    let sveltekit = set.iter().any(|p| {
        p.starts_with("src/routes/")
            && (base_name(p).starts_with("+page.")
                || base_name(p).starts_with("+layout.")
                || base_name(p).starts_with("+server."))
            || is_hook(p)
    });
    if sveltekit {
        add_fw("SvelteKit");
        for p in set {
            let b = base_name(p);
            if (p.starts_with("src/routes/")
                && (b.starts_with("+page.") || b.starts_with("+server."))
                || is_hook(p))
                && !p.ends_with(".vue")
                && !p.ends_with(".svelte")
            {
                entries.insert(p.clone());
            }
        }
    }
}

fn detect_nuxt(
    set: &BTreeSet<String>,
    add_fw: &mut impl FnMut(&str),
    entries: &mut BTreeSet<String>,
) {
    // Nuxt pages/server routes.
    let nuxt = any_suffix(set, &["nuxt.config.ts", "nuxt.config.js"])
        || set
            .iter()
            .any(|p| p.starts_with("pages/") || p.starts_with("server/api/"));
    if nuxt {
        add_fw("Nuxt");
        for p in set {
            if (p.starts_with("pages/")
                || p.starts_with("server/api/")
                || p.starts_with("server/routes/"))
                && p.ends_with(".vue")
            {
                entries.insert(p.clone());
            }
        }
    }
}

fn detect_astro(set: &BTreeSet<String>, add_fw: &mut impl FnMut(&str)) {
    // Astro pages.
    let astro = set
        .iter()
        .any(|p| p.starts_with("src/pages/") && p.ends_with(".astro"))
        || any_suffix(set, &["astro.config.mjs", "astro.config.ts"]);
    if astro {
        add_fw("Astro");
    }
}

fn detect_spa(
    set: &BTreeSet<String>,
    add_fw: &mut impl FnMut(&str),
    entries: &mut BTreeSet<String>,
) {
    let has_index_html = any_suffix(set, &["index.html", "public/index.html", "src/index.html"]);
    let has_frontend_cfg = set.iter().any(|p| {
        let b = base_name(p).to_ascii_lowercase();
        matches!(
            b.as_str(),
            "vite.config.ts"
                | "vite.config.js"
                | "vite.config.mjs"
                | "svelte.config.js"
                | "svelte.config.ts"
                | "vue.config.js"
                | "vue.config.ts"
                | "angular.json"
                | "astro.config.mjs"
                | "astro.config.ts"
                | "nuxt.config.ts"
                | "nuxt.config.js"
        )
    });

    // SPA bootstrap files when a frontend shell/config exists.
    if has_index_html || has_frontend_cfg {
        let mut found_spa = false;
        for p in set {
            if is_js_ext(p)
                && (matches!(
                    p.as_str(),
                    "src/main.ts"
                        | "src/main.tsx"
                        | "src/main.js"
                        | "src/main.jsx"
                        | "src/main.mjs"
                        | "main.ts"
                        | "main.tsx"
                        | "main.js"
                        | "main.jsx"
                ) || (has_index_html
                    && matches!(p.as_str(), "src/index.tsx" | "src/index.jsx")))
            {
                entries.insert(p.clone());
                found_spa = true;
            }
        }
        if found_spa {
            add_fw(spa_framework(set));
        }
    }
}

fn detect_vue_svelte(set: &BTreeSet<String>, add_fw: &mut impl FnMut(&str)) {
    let has_index_html = any_suffix(set, &["index.html", "public/index.html", "src/index.html"]);
    // Vue Router / Svelte / Vite conventional entry when the shell exists even
    // if the bootstrap file has a non-standard name.
    if has_index_html
        && set
            .iter()
            .any(|p| p == "src/App.vue" || p == "src/App.svelte")
    {
        add_fw(if set.iter().any(|p| p == "src/App.vue") {
            "Vue"
        } else {
            "Svelte"
        });
    }
}

fn detect_node(
    set: &BTreeSet<String>,
    add_fw: &mut impl FnMut(&str),
    entries: &mut BTreeSet<String>,
) {
    // Node server frameworks: register route/server files only for known layouts.
    if set
        .iter()
        .any(|p| p.starts_with("src/app/api/") && base_name(p).starts_with("route."))
    {
        add_fw("Next.js");
        for p in set {
            if p.starts_with("src/app/") && base_name(p).starts_with("route.") {
                entries.insert(p.clone());
            }
        }
    }
}

fn detect_python(set: &BTreeSet<String>, add_fw: &mut impl FnMut(&str)) {
    // Python web frameworks: file-layout signals only.
    if any_suffix(set, &["manage.py"])
        && set
            .iter()
            .any(|p| p.ends_with("/urls.py") || p == "urls.py")
    {
        add_fw("Django");
    }
    if set.iter().any(|p| {
        let b = base_name(p);
        b == "wsgi.py" || b == "asgi.py" || b == "main.py" || b == "app.py"
    }) {
        add_fw("WSGI/ASGI or Python app");
    }
}

fn detect_platforms(set: &BTreeSet<String>, add_fw: &mut impl FnMut(&str)) {
    if any_suffix(set, &["artisan"]) && set.iter().any(|p| p.starts_with("routes/")) {
        add_fw("Laravel");
    }
    if any_suffix(set, &["config/application.rb", "bin/rails"]) {
        add_fw("Rails");
    }
    if any_suffix(set, &["config.ru"]) {
        add_fw("Rack");
    }
    if set.iter().any(|p| p.ends_with(".csproj")) {
        add_fw("ASP.NET or .NET");
    }
    if any_suffix(set, &["angular.json"]) {
        add_fw("Angular");
    }
    if set.iter().any(|p| p == "pubspec.yaml") {
        add_fw("Flutter/Dart");
    }
}

fn detect_spring(set: &BTreeSet<String>, add_fw: &mut impl FnMut(&str)) {
    if any_suffix(set, &["build.gradle.kts", "build.gradle"])
        && set.iter().any(|p| {
            p.contains("spring") || p.ends_with("Application.java") || p.ends_with("Application.kt")
        })
    {
        add_fw("Spring");
    }
}

fn spa_framework(set: &BTreeSet<String>) -> &'static str {
    if any_suffix(set, &["angular.json"]) {
        "Angular"
    } else if set.iter().any(|p| p.ends_with(".vue")) {
        "Vue"
    } else if set.iter().any(|p| p.ends_with(".svelte")) {
        "Svelte"
    } else {
        "React or Vite"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_pages_and_spa_bootstrap_become_roots_but_plain_files_do_not() {
        let det = detect([
            "next.config.js",
            "pages/index.tsx",
            "pages/_app.tsx",
            "components/Dead.tsx",
        ]);
        assert!(det.frameworks.iter().any(|f| f == "Next.js"));
        assert_eq!(det.js_entries, vec!["pages/index.tsx".to_string()]);
        let plain = detect(["src/foo.ts", "src/bar.ts"]);
        assert!(plain.frameworks.is_empty());
        assert!(plain.js_entries.is_empty());
        let spa = detect(["index.html", "src/main.tsx", "src/App.tsx"]);
        assert!(spa.js_entries.contains(&"src/main.tsx".to_string()));
    }
}
