# Website and GitHub Pages

The product landing page is a static site in [`site/`](../site). It uses semantic HTML, modern CSS and vanilla JavaScript with no framework, no build step and no external runtime resources. The 0.5.0 source updates the visible brand version and install command examples to 0.5.0; the bundled interactive demo reports remain recorded with the 0.3.0 engine and are labelled that way rather than being presented as regenerated 0.5.0 output. The 0.5.0 features (readiness scanner fix, time-boxed readiness exceptions, SARIF output, `vibelint init`, MCP readiness/compare tools and GitHub Action compare mode) are documented in the README, `docs/github-action.md`, `docs/mcp/README.md`, `CHANGELOG.md` and `docs/release-v0.5.0.md`. The 0.4.0 feature set (archive inputs, streaming/cache, project scopes, language matrix) remains documented in `docs/archives.md`, `LANGUAGE_SUPPORT.md` and the 0.4.0 release notes.

## Structure

```
site/
  index.html               English markup with Persian translations applied by JS
  assets/
    site.css               design system, light and dark themes, responsive layout
    site.js                i18n, theme, tabs, copy buttons, interactive demo, roast engine
    demo-data.js           generated from real VibeLint runs (never edited by hand)
    favicon.svg
    fonts/
      vazirmatn.woff2      Vazirmatn variable font, SIL OFL 1.1 (44 KB subset)
      jetbrains-mono.woff2 JetBrains Mono Regular subset, SIL OFL 1.1 (32 KB)
    demo/
      <project>.json       real JSON reports for the five sample projects
      <project>.html       real offline HTML dashboards (downloadable samples)
      cards/<project>-<lang>-<theme>.png
    screenshots/           dashboard-en.png, dashboard-fa.png used in the proof section
```

All URLs in `index.html`, `site.css` and `site.js` are **relative** (`assets/...`, `fonts/...`, `#anchors`). The site works under the GitHub Pages project base path `/VibeLint/` without a build step or `<base>` tag. External links point only to the real GitHub repository, issues, releases and documentation.

## Sections

1. **Navigation:** logo and version, Features, Demo, Install, Documentation, GitHub, EN/فارسی switch, light/dark toggle. On narrow screens a labelled Menu button opens a keyboard-accessible sheet (Escape closes it and returns focus).
2. **Hero:** the release tagline "Your AI writes code. Who cleans up the mess?", supporting text, "Get VibeLint" and "Try the Demo" buttons, three factual points (default-offline analysis, no accounts/telemetry, optional AI review only with explicit approval), and an interactive terminal with three recorded real outputs (`scan`, `roast · فارسی`, `diff`) plus a copy button.
3. **Product proof:** real English and Persian dashboard screenshots with intrinsic dimensions and `fetchpriority="high"` on the first image.
4. **Interactive demo:** five bundled sample projects (clean, duplicates, dead code, complex, mixed-language polyglot). Visitors can switch projects, inspect the health score and category bars, filter findings by category, expand findings, enable roast mode and request another roast, preview the real light/dark share card and download the card PNG, HTML report or JSON report. The section is explicitly labelled as sample analyses with no live scanning.
5. **Features:** three flagship blocks and a definition-style list of the remaining capabilities, using rule IDs (`DEAD001`, `DUP001`, …) as an identity motif.
6. **Languages:** all eight language chips and a five-row coverage table that states the differences between language families.
7. **Installation:** tabs for Windows, Linux, macOS, Cargo and manual download with working copy buttons and honest notes about release availability.
8. **Privacy:** dark chocolate band with five concrete commitments. The copy distinguishes default offline analysis from optional opt-in AI review: nothing is uploaded or sent silently, the website itself makes no AI or analytics requests, and network access happens only when a user runs `--ai` or confirms a dashboard send.
9. **GitHub links:** star, download latest release, report an issue, contribute, documentation, release history. No fabricated stars, downloads, testimonials or adoption metrics are shown.
10. **Footer:** branding, links, language switch and a "no cookies, no analytics" note.

## Optional AI copy

The landing page stays static, offline and tracker-free. Its hero fact, feature text and privacy
section were updated in English and Persian so the default offline guarantee is not confused with
the optional AI feature. They state that network access happens only when a user runs `--ai` or
confirms an AI send in the dashboard, that users never enter provider keys or accounts, and that
optional AI shares only previewed levels (counts, sanitized findings, or one finding with a
minimal redacted snippet). Full data and operator details live in [`docs/ai.md`](ai.md). No AI
request is made by the landing page; the sample dashboards are downloaded offline reports whose AI
panel sends nothing until the visitor opens it and confirms.

## Design notes

- Palette: warm cream `#FFF8EF`, white surfaces, burnt orange `#FF7A21` / `#EA580C`, deep chocolate `#241B16`, muted warm grey. Dark mode uses chocolate surfaces with cream ink and orange accents.
- Typography: Vazirmatn variable for Latin and Persian, JetBrains Mono for commands, rule IDs, numbers and metadata. Fonts are self-hosted subsets with OFL licenses in `src/assets/fonts/OFL-*.txt`.
- Accessibility: semantic landmarks, one `h1`, no skipped heading levels, visible `:focus-visible` outlines, native buttons and links, ARIA tabs with arrow-key navigation, `aria-pressed` on toggles, `aria-expanded` on the mobile menu, 44 px minimum touch targets, AA contrast for text, and no color-only status.
- Motion: only short hover/focus transitions and a 200 ms panel swap, all disabled under `prefers-reduced-motion: reduce`.
- No gradients as a default treatment, no glow, no glassmorphism, no dot grids, no fake terminal chrome or decorative emoji.

## Regenerating the demo data

`site/assets/demo-data.js`, `site/assets/demo/*.html`, `site/assets/demo/*.json` and `site/assets/demo/cards/*.png` are produced from real VibeLint runs by:

```sh
cargo build --release --locked
python scripts/build_site_demo.py --bin target/release/vibelint
```

The script:

- copies `tests/fixtures/showcase/{clean,duplicates,dead,complex}` and `tests/fixtures/polyglot` into temporary directories;
- runs `vibelint scan ... --format json --roast --lang en|fa`, `--format html -o report.html`, and `--card ... --card-theme light|dark` in both languages;
- builds the hero terminal recordings (`scan`, `roast --lang fa`, and a real `diff --base HEAD` run on the reproducible demo repository from the README);
- reads `src/roast/catalog_en.json` and `catalog_fa.json` into the bundle so the "Another roast" button works offline;
- writes sample cards into `docs/assets/cards/`.

Requires Python 3.9+ and `git` (for the diff recording). The output is deterministic for a given binary.

## Local preview

```sh
python -m http.server 8080 --directory site
# open http://localhost:8080/
```

Use a local HTTP server rather than `file://` if you want to verify the self-hosted fonts in Chromium, because `file://` font requests are subject to CORS restrictions in that browser. The dashboard reports (`site/assets/demo/*.html`) work from `file://` with embedded fonts and no server.

## GitHub Pages deployment

The [live site](https://zyron-orion.github.io/VibeLint/) is served from the root of the `gh-pages` branch. Its tree is the contents of `site/`, including `.nojekyll`. Pushing to `main` alone does not change the public site.

To update the site after reviewing a committed build on main, use a separate worktree and a normal fast-forward push. Check the diff before committing.

```sh
git fetch origin gh-pages
git worktree add --detach ../vibelint-pages origin/gh-pages
git -C ../vibelint-pages read-tree --reset -u "$(git rev-parse HEAD:site)"
git -C ../vibelint-pages diff --cached --stat
git -C ../vibelint-pages commit -m "Refresh VibeLint website"
git -C ../vibelint-pages push origin HEAD:gh-pages
git worktree remove ../vibelint-pages
```

Check the Pages deployment in Actions and open both [Persian](https://zyron-orion.github.io/VibeLint/?lang=fa) and [English](https://zyron-orion.github.io/VibeLint/?lang=en). The manual Pages workflow is an alternative only if the source is switched to GitHub Actions.
