# Website and GitHub Pages

The product landing page is a static site in [`site/`](../site). It uses semantic HTML, modern CSS and vanilla JavaScript with no framework, no build step and no external runtime resources.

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
2. **Hero:** the release tagline "Your AI writes code. Who cleans up the mess?", supporting text, "Get VibeLint" and "Try the Demo" buttons, three factual points, and an interactive terminal with three recorded real outputs (`scan`, `roast · فارسی`, `diff`) plus a copy button.
3. **Product proof:** real English and Persian dashboard screenshots with intrinsic dimensions and `fetchpriority="high"` on the first image.
4. **Interactive demo:** five bundled sample projects (clean, duplicates, dead code, complex, mixed-language polyglot). Visitors can switch projects, inspect the health score and category bars, filter findings by category, expand findings, enable roast mode and request another roast, preview the real light/dark share card and download the card PNG, HTML report or JSON report. The section is explicitly labelled as sample analyses with no live scanning.
5. **Features:** three flagship blocks and a definition-style list of the remaining capabilities, using rule IDs (`DEAD001`, `DUP001`, …) as an identity motif.
6. **Languages:** all eight language chips and a five-row coverage table that states the differences between language families.
7. **Installation:** tabs for Windows, Linux, macOS, Cargo and manual download with working copy buttons and honest notes about release availability.
8. **Privacy:** dark chocolate band with five concrete commitments.
9. **GitHub links:** star, download latest release, report an issue, contribute, documentation, release history. No fabricated stars, downloads, testimonials or adoption metrics are shown.
10. **Footer:** branding, links, language switch and a "no cookies, no analytics" note.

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

`.github/workflows/pages.yml` deploys `site/` with `actions/configure-pages`, `actions/upload-pages-artifact` and `actions/deploy-pages`, pinned to immutable commit SHAs.

- Trigger: **`workflow_dispatch` only**. It does not run on push or pull request, so normal development never publishes the site.
- Permissions: `contents: read` at workflow level; the deploy job requests only `pages: write` and `id-token: write`, with the `github-pages` environment.
- The build job verifies the required files exist and that no root-absolute `href="/` or `src="/` appears in `index.html`.
- Target URL once enabled: `https://zyron-orion.github.io/VibeLint/`.

**Not done by this release work:** GitHub Pages was not enabled, the workflow was not executed and nothing was deployed. To publish, the maintainer must enable Pages (Source: GitHub Actions), merge the workflow to the default branch, confirm the repository allows the `github-pages` environment, and run the workflow manually.

## Verification

Frontend checks were run with Playwright driving the locally installed Google Chrome against a local HTTP server (see `scripts/web-tests/run.mjs` and the results in `REVIEW.md`):

- viewports 360, 390, 768, 1024, 1440 and 1920 px;
- English and Persian (RTL), light and dark themes;
- project switching, finding filters, expandable rows, roast toggle and "another roast", card theme switch and real PNG downloads;
- install and terminal tabs, copy feedback, mobile menu open/Escape close;
- zero console errors, zero page errors, zero failed requests, zero horizontal overflow at every width;
- real dashboard checks: language and theme switch, search, filter, details, roast, PNG/SVG downloads, offline `file://` loading.

Screenshots are stored in `docs/assets/screenshots/`.
