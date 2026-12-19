# VibeLint 0.3.0 verification review

Date: 2026-12-19. Scope: local upgrade of VibeLint from 0.2.0 to 0.3.0 in `C:\Users\User\Documents\Default Project\VibeLint`.

Nothing was pushed, tagged, released, published to a package registry, enabled in GitHub Pages or deployed. All results below were produced locally on the machine described in section 6.

## 1. Executive summary

VibeLint 0.3.0 adds ten feature areas on top of the existing 0.2.0 analyzer without rewriting it: a deterministic project health score (`health-v1.0`), local SVG/PNG share cards, an offline "Roast My Code" engine (154 original messages in English and Persian), a composite GitHub Action, one-line installers for Linux, macOS and Windows, four new CI build targets, a static bilingual landing page with a manual-only GitHub Pages workflow, local SVG badges, a rewritten bilingual README with fresh branding assets, and a dashboard upgrade with a health panel, share-card studio and roast card.

- **Baseline:** authentic v0.2.0 from commit `2117320` (git worktree) passed all 150 existing tests. All 150 tests are preserved and pass in 0.3.0; **235 Rust tests pass in total** (85 new).
- **Quality gates:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, `cargo build --release --locked` and `cargo run --locked -- --help` all pass.
- **Frontend:** 118 Playwright checks pass against Chrome 159 (landing page and offline dashboard at 360, 390, 768, 1024, 1440 and 1920 px; English and Persian RTL; light and dark; no console errors; no horizontal overflow; real PNG/SVG/JSON downloads; `file://` offline load with zero network requests).
- **Self-scan:** with fixture/benchmark corpora excluded through a documented config, VibeLint 0.3.0 scores its own product source **96/100 (A+)**: dead code 100, duplicates 100, complexity 79, dependencies 100. The 34 remaining findings are all `CPLX001` in pre-existing analyzer modules and every one of them existed in 0.2.0; the baseline had 39 findings (38 `CPLX001` + 1 `DEAD001`). All 21 complexity findings introduced during 0.3.0 development and 3 pre-existing `src/dashboard/dashboard.js` findings were refactored below the limit, 2 genuine new duplicates were removed, and no rule or source file was excluded from the scan. Details are in Appendix A.
- **Performance:** on a 432-file generated Rust + TypeScript benchmark (median of 5 runs; the harness counts 893 files recursively when `.git` metadata is included), scan time is 0.1670 s vs 0.1663 s (+0.7 ms), diff time is 0.2616 s vs 0.2566 s (+5.0 ms), peak working set is 16.1 MB vs 16.0 MB for scan and 19.5 MB vs 19.5 MB for diff, and startup is effectively unchanged (0.01964 s vs 0.01945 s). Earlier runs of the same harness showed both slightly faster and slightly slower 0.3.0 timings, so these differences are within run-to-run noise rather than a claimed speedup or regression. Release binary size grew from 13.03 MB to 16.34 MB (+25.4%) and the polyglot HTML report from 180 KB to 272 KB (+50.9%), explained by the new UI, embedded roast catalogs, `resvg` rendering, bundled fonts and the small helper functions introduced by the complexity refactor.
- **Not verified in this environment:** GitHub-hosted CI jobs, the new cross-compiled targets, actual downloads of release assets from GitHub Releases, GitHub API PR comment creation/update (only failure and skip paths were exercised with a fake `gh`), PowerShell 7, real mobile devices and screen readers, browsers other than Chrome, and the Pages deployment. Each item is listed in section 11.

## 2. Implemented features

| # | Feature | Status | Evidence |
| --- | --- | --- | --- |
| 1 | Project health score (`health-v1.0`) | **Implemented and tested** | `src/health.rs`, `src/pipeline.rs`, `src/report.rs`, `src/api.rs`, `src/render.rs`, `src/html.rs`, `src/dashboard/*`; `tests/health_score.rs` (14 tests), 13 unit tests, `docs/health-score.md`. Shown in text, compact, JSON, Markdown, prompt, HTML, cards, badges and the Action. |
| 2 | Shareable result cards (PNG + SVG) | **Implemented and tested** | `src/card.rs`, bundled OFL fonts in `src/assets/fonts/`, `--card` CLI flags, dashboard studio; 11 unit tests, `tests/cards_badges.rs`, Playwright PNG/SVG downloads, real samples in `docs/assets/cards/`; `docs/share-cards.md`. |
| 3 | Roast My Code | **Implemented and tested** | `src/roast.rs`, `src/roast/catalog_{en,fa}.json` (77 messages each), CLI `--roast/--lang/--roast-seed`, dashboard button; 6 unit tests, `tests/roast_mode.rs` (9 tests), Playwright button and "another roast"; `docs/roast-mode.md`. |
| 4 | GitHub Action | **Implemented; logic tested locally, not run on GitHub-hosted runners** | `action.yml`, `scripts/action-run.sh`, `scripts/test-action-locally.sh`; `tests/github_action.rs` (12 tests) covering validation, scan/diff, gates, partial, untrusted content, unsupported runners and PR-comment failure handling; `docs/github-action.md`. |
| 5 | One-line installation + new targets | **Installers implemented and tested locally; new targets configured in CI but not built here** | `install.sh`, `install.ps1`; `tests/installers.rs` (10 tests) against a local `file://` mirror. CI `targets` job adds Linux x64 musl, Linux arm64 musl, macOS x64 and experimental Windows arm64. `docs/installation.md`. |
| 6 | Interactive landing page | **Implemented and tested locally; Pages workflow not executed and Pages not enabled** | `site/` (HTML/CSS/JS, self-hosted fonts, generated real demo data, cards, reports and screenshots), `.github/workflows/pages.yml`; 118 Playwright checks; `docs/website.md`. |
| 7 | Health badges | **Implemented and tested** | `src/badge.rs`, `--badge [KIND=]FILE`, 4 unit tests, CLI coverage in `tests/cards_badges.rs`; `docs/badges.md`. |
| 8 | README and open-source presentation | **Implemented; visual assets generated and inspected locally** | Rewritten `README.md` (English + Persian in one file) and `README.fa.md`; `docs/assets/social-preview.png` (1280×640, rendered locally), `docs/assets/cards/`, `docs/assets/screenshots/`, `docs/assets/demo-terminal.gif`, refreshed `docs/dashboard.png` and `docs/dashboard-fa.png`. |
| 9 | HTML dashboard upgrade | **Implemented and tested** | `src/html.rs` payload additions, `src/dashboard/dashboard.{js,css}`; existing tests pass, Playwright 118 checks, `tests/html_report.rs` unchanged in behavior. |
| 10 | Performance and code quality review | **Implemented and measured** | Measured authentic baseline vs 0.3.0; removed duplicate helpers; refactored every complexity finding introduced in 0.3.0 plus 3 pre-existing `dashboard.js` findings below the limit (`src/card.rs`, `src/cli.rs`, `src/dashboard/dashboard.js`, `scripts/bench.py`, `scripts/render_terminal_gif.py`, `site/assets/site.js`). The remaining 34 `CPLX001` findings are pre-existing analyzer functions in `src/langs/*`, `src/mcp.rs`, `src/pipeline.rs` and `src/rules/langs_rules.rs`; they were left untouched to avoid unrelated large rewrites (Appendix A). |

Schema: `schema_version` stays `"1.0"`; `health` and `roast` are optional additive fields and are documented in `docs/schema/vibelint-report-v1.0.schema.json`. `tool_version` is `0.3.0`.

## 3. Architecture changes

- **Metrics collection (`src/pipeline.rs`):** `SideAnalysis` now carries `health_metrics: HealthMetrics` (logical lines counted during classification; function, clone-eligible, cycle-capable and `DEP002`-measurable counts derived after parsing). `rules::deps::dep002_coverage` exposes measurable vs unmeasurable packages without changing `DEP002` output.
- **Health model (`src/health.rs`):** a pure function `score_health(metrics, coverage, findings, only, unknown_comparisons) -> HealthReport`; no I/O, no clock, no randomness. Helpers separate rule scoring, category construction, insufficient-data handling, partial notes and largest-remainder contribution allocation.
- **Report model (`src/model.rs`, `src/report.rs`, `src/api.rs`):** `Report` gains `health: Option<HealthReport>` and `roast: Option<RoastReport>`, both skipped in JSON when absent so library callers and older payloads remain valid. `build_scan_report` takes the computed health; `build_diff_report` scores the current side from non-`resolved`/non-`unknown` findings.
- **Roast engine (`src/roast.rs`):** embedded JSON catalogs parsed once with `OnceLock`; FNV-1a 32-bit template selection over `category|language|seed|fingerprint`; the same algorithm is mirrored in `src/dashboard/dashboard.js` and `site/assets/site.js` so CLI, dashboard and site agree at seed 0 (verified in the browser).
- **Cards (`src/card.rs`):** a layout model (`CardModel`) renders one SVG string for both outputs. SVG export embeds base64 TTF `@font-face` rules; PNG export parses the same layout without CSS fonts and rasterizes with `resvg` using an in-memory `fontdb` database containing only the bundled fonts. Custom base64 encoder avoids an extra dependency.
- **Badges (`src/badge.rs`):** small standalone SVG builder shared with cards for current-finding counts.
- **Renderers and dashboard:** text/compact/markdown/prompt gained health/roast blocks; HTML payload now includes `health`, `roast` and `roast_catalog` inside the existing inert JSON script (still exactly two `<script>` elements and the original CSP). The dashboard was extended, not replaced: existing charts, table, filters, search, details, printing and JSON export remain, with new health, studio and roast sections and new navigation anchors.
- **CLI (`src/cli.rs`):** new flags on the shared argument struct; extra outputs are validated up front with the same path rules as `-o`, generated before writing, and written atomically through a shared `write_bytes`. `run_scan`/`run_diff` share `parse_common_extras`, `check_extras`, `apply_roast` and `emit_report`.
- **Automation:** composite Action (`action.yml` + env-driven `scripts/action-run.sh`), standalone installers (POSIX sh and PowerShell), CI `targets` matrix, updated `release-assets.yml`, manual `pages.yml`.
- **Static site:** no framework or build step; relative URLs for the `/VibeLint/` base path; generated `demo-data.js`, demo HTML/JSON reports and cards from real CLI runs by `scripts/build_site_demo.py`.
- **Complexity refactor:** after the feature work, card canvas/SVG rendering (`src/card.rs`), the dashboard health, card studio, roast, charts, table and render builders (`src/dashboard/dashboard.js`), the landing page roast and finding-description helpers (`site/assets/site.js`), the diff setup (`src/cli.rs`) and the benchmark/GIF scripts were decomposed into small top-level helpers with identical behavior, verified by the full Rust suite and 118 Playwright checks.

## 4. Files added and modified

### Added (main)

- Health/roast/cards/badges: `src/health.rs`, `src/roast.rs`, `src/roast/catalog_en.json`, `src/roast/catalog_fa.json`, `src/card.rs`, `src/badge.rs`, `src/assets/fonts/` (Vazirmatn Regular/Bold, JetBrains Mono Regular subsets, `OFL-Vazirmatn.txt`, `OFL-JetBrainsMono.txt`).
- Automation: `action.yml`, `install.sh`, `install.ps1`, `.github/workflows/pages.yml`, `.gitattributes`, `.gitignore` updates.
- Scripts: `scripts/action-run.sh`, `scripts/test-action-locally.sh`, `scripts/build_site_demo.py`, `scripts/regen_examples.py`, `scripts/py_common.py`, `scripts/bench.py`, `scripts/render_terminal_gif.py`, `scripts/web-tests/{package.json,run.mjs}`.
- Site: `site/index.html`, `site/assets/{site.css,site.js,demo-data.js,favicon.svg}`, `site/assets/fonts/{vazirmatn.woff2,jetbrains-mono.woff2}`, `site/assets/demo/` (5 JSON reports, 5 HTML dashboards, 20 cards), `site/assets/screenshots/{dashboard-en.png,dashboard-fa.png}`.
- Docs/assets: `docs/health-score.md`, `docs/share-cards.md`, `docs/roast-mode.md`, `docs/github-action.md`, `docs/installation.md`, `docs/badges.md`, `docs/website.md`, `docs/release-v0.3.0.md`, `docs/assets/social-preview.png`, `docs/assets/demo-terminal.gif`, `docs/assets/cards/` (12 files including one SVG), `docs/assets/screenshots/`, `docs/dashboard.png`, `docs/dashboard-fa.png`, `IMPLEMENTATION_STATUS.md`, `REVIEW.md`.
- Examples/fixtures/tests: `examples/render_social_preview.rs`, `tests/fixtures/showcase/{clean,duplicates,dead,complex}/...` (28 files), `tests/health_score.rs`, `tests/roast_mode.rs`, `tests/cards_badges.rs`, `tests/installers.rs`, `tests/github_action.rs`.

### Modified

- `Cargo.toml`, `Cargo.lock` (version 0.3.0; `resvg`, `png`).
- `src/lib.rs`, `src/model.rs`, `src/pipeline.rs`, `src/report.rs`, `src/api.rs`, `src/rules/deps.rs`, `src/render.rs`, `src/html.rs`, `src/cli.rs`, `src/mcp.rs` (test literal update only), `src/dashboard/dashboard.js`, `src/dashboard/dashboard.css`.
- `docs/schema/vibelint-report-v1.0.schema.json`, `docs/examples/*` (regenerated with 0.3.0: `scan-rust.json` now shows the honest insufficient-data state; `diff-demo.json/md/prompt.txt/html`, `scan-polyglot.html` regenerated).
- `README.md`, `README.fa.md`, `CHANGELOG.md`, `CONTRIBUTING.md`.
- `.github/workflows/ci.yml`, `.github/workflows/release-assets.yml`.
- Existing tests updated only where the model/version changed: `tests/cli_contract.rs` (version 0.2.0 -> 0.3.0), `tests/html_report.rs` (new `health: None, roast: None` fields in two `Report` literals). No existing assertion was weakened or removed.

## 5. New dependencies and justification

| Crate | Version | Why | Notes |
| --- | --- | --- | --- |
| `resvg` (features `text`, `fontdb`, default features off) | 0.51.0 | Rasterize the generated card SVG to PNG locally without system fonts or network; pulls `usvg`, `tiny-skia`, `fontdb`, `harfrust`, `skrifa` and friends transitively. | Pure Rust; MSRV 1.89 (crate declares Rust 1.97). `system-fonts`, `raster-images` and `svgz` features are disabled to avoid system font access and extra decoders. |
| `png` | 0.18.1 | Deterministic RGBA PNG encoding from the rendered pixmap. | Pure Rust. |

No runtime network dependencies were added. Tooling-only packages (`playwright-core` for browser checks, Pillow for the optional GIF generator, `psutil` for the benchmark harness) are not part of the Rust crate or the binary; `node_modules` is ignored and excluded from the source archive.

## 6. Actual test commands and results

Environment: Windows 11 Pro, AMD Ryzen 7 7730U (8 cores / 16 threads), 9.8 GB RAM. Rust 1.100.1 (`stable-x86_64-pc-windows-gnu`, MinGW gcc 16.2.0), Cargo 1.100.1, Git 2.56.1, Python 3.14.3, Node 24.21.0, Chrome 159.0.8154.59. Builds used `CARGO_TARGET_DIR=D:\vibelint-target` because the system drive had limited free space; this does not change compiler flags or artifacts.

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Pass (exit 0) |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Pass, no warnings |
| `cargo test --workspace --locked` | **235 passed, 0 failed, 0 ignored** (exit 0; full suite re-run after the final refactors) |
| `cargo build --release --locked` | Pass; `vibelint.exe` 16,339,456 bytes |
| `cargo run --locked -- --help` | Pass; lists new flags |
| `cargo run --release --locked --example render_social_preview` | Pass; wrote 1280×640 PNG |
| `node scripts/web-tests/run.mjs --bin target/release/vibelint.exe` | **118 passed, 0 failed** |
| `python scripts/bench.py ... --runs 5 --threads 4` | Completed; results in section 7 |
| `python scripts/build_site_demo.py --bin target/release/vibelint.exe` | Regenerated demo data, reports and sample cards |
| `python scripts/regen_examples.py --bin target/release/vibelint.exe` | Regenerated `docs/examples/` |

Rust test breakdown (from the final run):

| Suite | Tests |
| --- | --- |
| Unit tests (`src/lib.rs`) | 52 |
| `tests/acceptance_demo.rs` | 7 |
| `tests/acceptance_rust.rs` | 10 |
| `tests/cards_badges.rs` (new) | 9 |
| `tests/cli_contract.rs` | 21 |
| `tests/diff_scenarios.rs` | 18 |
| `tests/discovery_edge.rs` | 10 |
| `tests/github_action.rs` (new) | 12 |
| `tests/health_score.rs` (new) | 14 |
| `tests/html_report.rs` | 5 |
| `tests/installers.rs` (new) | 10 |
| `tests/mcp_server.rs` | 12 |
| `tests/roast_mode.rs` (new) | 9 |
| `tests/rules_js.rs` | 23 |
| `tests/rules_new_langs.rs` | 23 |
| **Total** | **235** |

Note: `tests/installers.rs` copies the compiled test binary as a fake Windows release asset, so it is slow on Windows (about 40 to 55 s); it is still a deterministic local `file://` test with no network. Formatting and clippy were re-run on the final source after the refactors and remained clean.

## 7. Performance measurements

Method: the same machine, thread count (`--threads 4`), release profile, benchmark directory, commands and measurement script (`scripts/bench.py`) for both binaries. Baseline binary was built from a clean git worktree at commit `2117320` (authentic v0.2.0). One warm-up run was discarded and the median of 5 measured runs is reported. Peak memory is the OS-reported peak working set sampled through `psutil` every 4 ms. The benchmark input was generated with `cargo run --release --locked --example gen_bench -- D:\vibelint-tmp\bench` (432 working-tree files: 203 Rust, 225 TypeScript, 2 TOML and 2 JSON; the harness's recursive count including `.git` metadata is 893), committed to a local Git repository for diff measurements.

| Metric | v0.2.0 | v0.3.0 | Delta |
| --- | --- | --- | --- |
| Scan JSON, bench project | 0.1663 s, peak 16.0 MB | 0.1670 s, peak 16.1 MB | +0.4% time (noise), +0.1 MB |
| Diff JSON (`--base HEAD`), bench project | 0.2566 s, peak 19.5 MB | 0.2616 s, peak 19.5 MB | +2.0% time (noise), 0.0 MB |
| Startup (`--version`, median of 10) | 0.01945 s | 0.01964 s | +1.0% (+0.2 ms) |
| Scan to HTML report, polyglot fixture | 0.0571 s, HTML 180,201 bytes | 0.0584 s, HTML 271,887 bytes | +2.3% time (noise), +50.9% HTML size |
| Scan with PNG share card, polyglot fixture | n/a | 0.0734 s total; plain scan 0.0509 s; derived card export delta ~0.0225 s; PNG 43,667 bytes | new |
| Release binary size | 13,033,472 bytes | 16,339,456 bytes | +25.4% (+3,305,984 bytes) |

Honest interpretation:

- Timings for scan and diff are within run-to-run noise. Earlier runs of the same harness (with intermediate 0.3.0 builds) measured scan at 0.1883 s vs 0.1836 s and diff at 0.2904 s vs 0.2852 s, while another measured diff at +10.2 ms; the final run measured +0.7 ms on scan and +5.0 ms on diff. Across runs there is no consistent speedup or regression; the health score adds only arithmetic over already-collected facts. No optimization is claimed.
- Peak working set overhead is 0.0 to 0.3 MB across runs for scan and diff because fonts are embedded as static data and card rendering happens only when `--card` is requested.
- Binary growth comes from `resvg`/`usvg`/`tiny-skia`/font crates, the three subset fonts, and the two roast catalogs. HTML growth from 180,201 to 271,887 bytes (+50.9%) comes from the larger dashboard script (feature additions plus the small helper functions from the complexity refactor), styles, the embedded roast catalogs (about 28 KB) and the new payload fields. Both are direct costs of requested features.
- Card generation (about 22 ms for 1200?630 PNG on the polyglot fixture) is measured as the difference between `scan --card` and a plain scan median; it is a derived estimate, not an isolated in-process benchmark.

## 8. Platform compatibility matrix

| Platform / asset | Local build | Local execution | CI configuration | Status |
| --- | --- | --- | --- | --- |
| Windows x86_64 (`x86_64-pc-windows-gnu` locally, MSVC on CI) | Built | Full test suite, CLI, installers, Action script (Git Bash), Playwright on Windows | `verify (windows-latest)` | **Built and tested locally**; CI job not executed here |
| Windows ARM64 (`aarch64-pc-windows-msvc`) | Not built | Not run | `targets` matrix entry, `continue-on-error: true`; optional in `release-assets.yml` | **Experimental** |
| Linux x86_64 glibc (`x86_64-unknown-linux-gnu`) | Not built here | Not run locally | `verify (ubuntu-latest)` | Existing target; CI job not executed here |
| Linux x86_64 musl (`x86_64-unknown-linux-musl`) | Not built here | Not run locally | `targets` with `cross`; native smoke test on Ubuntu runner | **Configured, unverified** |
| Linux ARM64 musl (`aarch64-unknown-linux-musl`) | Not built here | Not run | `targets` with `cross` | **Configured, unverified** |
| macOS ARM64 (`aarch64-apple-darwin`) | Not built here | Not run | `verify (macos-latest)` | Existing target; unverified here |
| macOS x86_64 (`x86_64-apple-darwin`) | Not built here | Not run | `targets` on `macos-latest` without cross toolchain setup | **Configured, unverified** |
| Other (FreeBSD, x86 32-bit, RISC-V, etc.) | n/a | n/a | none | **Unsupported** (no official assets) |

Installer tests ran on Windows with Git Bash for `install.sh` (fake `file://` assets) and Windows PowerShell 5.1 for `install.ps1` (copy of the test binary as the fake asset). PowerShell 7 and real Linux/macOS hosts were not available.

## 9. Screenshots and generated assets

| Asset | Dimensions / size | Source |
| --- | --- | --- |
| `docs/assets/social-preview.png` | 1280×640, 63,017 bytes | `examples/render_social_preview.rs` (local resvg render) |
| `docs/assets/demo-terminal.gif` | 1040?590, 157,557 bytes, 42 stored frames (43 rendered, one merged by the GIF optimizer) | `scripts/render_terminal_gif.py` from real recorded CLI output |
| `docs/assets/cards/polyglot-en-light.png`, `polyglot-en-dark.png`, `polyglot-fa-light.png`, `polyglot-fa-dark.png` | 1200×630 | CLI `--card` on `tests/fixtures/polyglot` with `--roast` |
| `docs/assets/cards/polyglot-en-light-square.png`, `polyglot-fa-dark-square.png` | 1080×1080 | CLI `--card-size square` |
| `docs/assets/cards/polyglot-en-light.svg` | self-contained SVG with embedded fonts | CLI `--card report.svg` |
| `docs/assets/cards/{clean-en-light,clean-en-dark,duplicates-en-light,dead-en-dark,complex-en-light}.png` | 1200×630 | CLI on `tests/fixtures/showcase/*` |
| `docs/dashboard.png`, `docs/dashboard-fa.png`, `docs/assets/screenshots/dashboard-{en,fa}.png` | 1440×900 viewport screenshots | Playwright + Chrome on `site/assets/demo/polyglot.html` |
| `docs/assets/screenshots/landing-*.png`, `dashboard-insufficient.png` | various viewports | Playwright + Chrome |
| `site/assets/demo/<project>.html`, `<project>.json`, `cards/<project>-<lang>-<theme>.png` | 5 projects × (HTML, JSON, 4 cards) | `scripts/build_site_demo.py` with the release binary |

Screenshots were inspected visually during the work (English and Persian cards, English and Persian dashboards, landing page desktop/mobile, social preview). Visual inspection found and fixed: clipped footer text on the social preview, clipped REST label in the terminal GIF header, a redundant "findings" caption on cards (replaced with category score), a 768 px dashboard toolbar overflow (jump navigation hidden below 880 px), mobile tap targets under 44 px on the landing page, and an initial mismatch in the Playwright roast comparison (test assumed seed 0 after the seed had been incremented).

## 10. Known limitations

- Health score limits are documented in `docs/health-score.md`: six rules only, heuristic logical lines, conservative Rust `DEAD002`, `DEP002` limited to `package.json`, expert-chosen saturation constants, and static-analysis limits.
- Share cards support one project name and a single roast line (up to 3 wrapped lines); long names are truncated. Dashboard-exported SVG uses an extracted Vazirmatn font face and falls back to system fonts if extraction fails.
- Roast catalogs are fixed templates; adding categories requires updating both Rust and JavaScript selectors.
- The GitHub Action supports Linux x86_64 runners only and deliberately refuses other runners. It requires a published release tag for the default download path, or `vibelint-bin` before assets exist.
- The landing page demo shows bundled sample analyses only; it does not scan arbitrary code in the browser.
- Self-scan reports 34 `CPLX001` findings, all in pre-existing analyzer modules: `src/langs/python.rs` (7), `src/rules/langs_rules.rs` (7), `src/langs/java.rs` (6), `src/langs/go.rs` (4), `src/langs/resolve.rs` (4), `src/mcp.rs` (4) and `src/pipeline.rs` (2). No file added or refactored for 0.3.0 appears in the report, and no rules or source files were weakened; see section 2 and Appendix A.
- The full repository scan with the committed `vibelint.toml` (which excludes only `tests/fixtures/**`) reports 91 findings and health 84/100 (B): 55 findings are in `bench/` corpora that intentionally contain bad code, 34 are the pre-existing analyzer `CPLX001` findings above, and 2 are intentional structural mirrors of the roast algorithm between the standalone landing page script (`site/assets/site.js`) and the embedded dashboard script. The product-source configuration yields 96/100 (A+).

## 11. Features that were not verified

- **GitHub-hosted runner execution:** `.github/workflows/ci.yml` (`verify`, `targets`), `release-assets.yml` and `pages.yml` were not run on GitHub. YAML was reviewed and the Action/installer logic tested locally, but hosted execution, `cross` installation, macOS x64 cross-build, Windows ARM64 build and artifact upload/download are unverified.
- **Release asset download in the Action:** the HTTPS download and checksum verification path from `github.com/zyron-orion/VibeLint/releases` was not exercised because the `v0.3.0` release does not exist. Local tests used `vibelint-bin`.
- **Installers against real GitHub Releases:** tested against a local `file://` mirror including missing/mismatched checksums and upgrades; not tested over HTTPS against the actual release or on real Linux/macOS hosts. Installer's `curl` network-failure path was simulated by an unreachable local base, not by a real network outage.
- **GitHub PR comments:** creation/update via the real GitHub API was not exercised. Tests covered the non-PR skip note, missing/failing `gh` warning path and the marker-based update logic by code review only.
- **GitHub Pages deployment:** not enabled and not deployed.
- **PowerShell 7 parity:** `install.ps1` was run on Windows PowerShell 5.1 only.
- **Browsers/devices:** Playwright used Google Chrome 159 on Windows only. Firefox, Safari/WebKit, Edge, physical phones/tablets and screen readers were not tested. Keyboard checks covered tab semantics in code, `/` search focus, Escape menu close, focus return and arrow-key tab navigation design, not a full screen-reader audit.
- **Animated GIF:** frame timing was verified by inspecting frames; it was not uploaded to GitHub to check rendering there.
- **Font rendering in exported dashboard SVG** was verified to contain the font CSS and open in Chrome (download content checks); opening the SVG in non-browser editors was not tested.

## 12. Remaining work

1. Review and commit the working tree; create the `v0.3.0` tag only when CI passes on GitHub.
2. Push the repository and confirm the `ci.yml` verification, `targets` and updated `release-assets.yml` jobs succeed; fix any runner-specific issues (especially `cross` for ARM64 musl, macOS x64, Windows ARM64).
3. Create an unpublished draft release, run `release-assets.yml`, verify `SHA256SUMS`, then publish the release and test both one-line installers over HTTPS on real Linux, macOS (Intel and Apple Silicon) and Windows hosts.
4. Smoke-test the published Action (asset download, artifact upload, PR comment with `pull-requests: write` and a forked PR).
5. Enable GitHub Pages (Source: GitHub Actions) and run `pages.yml` manually; check `/VibeLint/` base path and fonts on the live site.
6. Optionally refactor the remaining pre-existing analyzer `CPLX001` hotspots (`src/langs/*`, `src/mcp.rs`, `src/pipeline.rs`, `src/rules/langs_rules.rs`) and review Persian copy with a native speaker.
7. Optional: add browser tests to CI with a pinned Playwright browser, add code signing/notarization for Windows and macOS binaries, and review the `windows-arm64` job on a real ARM64 machine.

## 13. Exact reproduction instructions

```powershell
# From C:\Users\User\Documents\Default Project\VibeLint on Windows with the GNU toolchain:
$env:CARGO_TARGET_DIR = "D:\vibelint-target"   # optional; any target dir works
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
cargo run --locked -- --help

# Regenerate docs examples, site demo data, sample cards, GIF and social preview:
python scripts/regen_examples.py --bin target/release/vibelint.exe
python scripts/build_site_demo.py --bin target/release/vibelint.exe
python scripts/render_terminal_gif.py
cargo run --release --locked --example render_social_preview

# Browser checks (inside scripts/web-tests; set CHROME_PATH if Chrome is not in the default location):
cd scripts\web-tests
npm install
node run.mjs --bin ..\..\..\..\..\D:\vibelint-target\release\vibelint.exe   # or absolute path to vibelint.exe
# (from the repository root: node scripts\web-tests\run.mjs --bin D:\vibelint-target\release\vibelint.exe)

# Benchmarks (authentic baseline worktree at commit 2117320):
git worktree add D:\vibelint-v020-src 2117320
# build D:\vibelint-v020-src with the same toolchain/profile, generate the bench project, then:
python scripts/bench.py --old D:\vibelint-target-v020b\release\vibelint.exe --new D:\vibelint-target\release\vibelint.exe --bench-dir D:\vibelint-tmp\bench --runs 5 --threads 4

# Trusted local Action run:
cargo build --release --locked
bash scripts/test-action-locally.sh . scan INPUT_FAIL_ON=medium INPUT_ROAST=true
```

## 14. Release preparation checklist

- [x] Version 0.3.0 in `Cargo.toml` and `Cargo.lock`.
- [x] `CHANGELOG.md`, bilingual README, `CONTRIBUTING.md`, schema, examples and all new docs updated.
- [x] `cargo fmt`, `cargo clippy -D warnings`, `cargo test` (235), `cargo build --release`, `--help` pass locally.
- [x] Installer, Action, health, roast, card and badge tests pass locally.
- [x] Sample cards, social preview, screenshots, GIF and site demo data regenerated from the release binary.
- [x] Source archive `VibeLint-v0.3.0-source.zip` created outside the repository without `target/`, `.git/`, `node_modules/`, caches or temporary files.
- [x] No fabricated claims, benchmarks, stars, downloads or testimonials.
- [ ] Push to GitHub (not done, needs maintainer).
- [ ] Tag `v0.3.0` after green CI (not done).
- [ ] Publish GitHub release with binaries and `SHA256SUMS` (not done).
- [ ] Verify download URLs and installers against the real release (not done).
- [ ] Enable Pages and run the Pages workflow (not done).
- [ ] Set repository social preview image to `docs/assets/social-preview.png` in GitHub settings (not done; maintainer action).
- [ ] Optional: add repository topics/homepage link to the Pages URL.

## Appendix A: Self-scan investigation

Config used for the product-source self-scan (kept outside the repository to avoid weakening the committed `vibelint.toml`):

```toml
exclude = ["tests/fixtures/**", "bench/**", "site/**", "docs/**"]
entries = ["src/main.rs", "src/lib.rs"]
```

- Final v0.3.0 result: score 96/100 (A+), status `scored`; dead 100 (weight 30, contribution 30, 0 findings), duplicates 100 (weight 20, contribution 20, 0), complexity 79 grade C (weight 20, contribution 16, 34 `CPLX001`), deps 100 (weight 30, contribution 30, 0); inputs: 70 source files, 34,896 logical lines, 1,505 functions, 687 clone-eligible functions, 9 cycle-capable modules, 0 measurable dependencies.
- Baseline v0.2.0 scanned on its own tree with the same exclusions: 39 findings (38 `CPLX001`, 1 `DEAD001` for `scripts/check_html.py`). Comparing finding sets, every current finding existed in baseline (no added findings), and the baseline findings no longer present are 4 `CPLX001` in `src/dashboard/dashboard.js` (`charts` 13, `describe` 11, `render` 22, `table` 16) and the `DEAD001` on `scripts/check_html.py` (the file is kept; both 0.2.0 and 0.3.0 binaries report no `DEAD001` on the current tree because new files under `scripts/` changed the analyzed layout).
- Before the refactor pass, the 0.3.0 self-scan was 93/100 (A) with 58 `CPLX001`. The 24 findings removed by the pass were: the 21 complexity findings introduced during 0.3.0 development, namely 16 in `src/dashboard/dashboard.js` (12 named functions: `healthSection` 48, `catSuggestions` 18, `roastContext` 17, `drawSocial` 16, `drawSquare` 17, `wrapLines` 15, `buildCardSvg` 32, `wrapSvg` 13, `scoreRow` 13, `cardModel` 13, `drawScoreRow` 11 and `render` 24; plus four inline arrow callbacks at 11, 12, 15 and 19), 2 in `src/card.rs` (`build_social` 19, `build_square` 21), 1 in `src/cli.rs::run_diff` (11 vs limit 10) and 2 in Python helper scripts (`scripts/bench.py::main` 24, `scripts/render_terminal_gif.py::main` 17); and 3 pre-existing `dashboard.js` findings (`charts` 13, `describe` 11, `table` 16). The old baseline `render` 22 had already disappeared when `render` was rewritten for 0.3.0; the new `render` 24 was cleared by the pass.
- Outside the product-source config, `site/assets/site.js` (excluded via `site/**`) had its two new hotspots split as well: `describeFinding` 11 and `makeRoast` 19.
- Fixed duplicates and dead code: removed the duplicate `count_findings`/`count_rules` helper (`DUP001` in `src/badge.rs` and `src/card.rs`) and the duplicate Python `run` helper (`DUP001` in two scripts, now shared via `scripts/py_common.py`); refactored health suggestions/scoring, roast context, badge rendering, card layout/wrapping, dashboard rendering and CLI scan/diff helpers so they no longer appear.
- Not changed: the remaining 34 pre-existing analyzer complexity findings (`src/langs/python.rs` 7, `src/rules/langs_rules.rs` 7, `src/langs/java.rs` 6, `src/langs/go.rs` 4, `src/langs/resolve.rs` 4, `src/mcp.rs` 4, `src/pipeline.rs` 2). Rewriting those would be a large unrelated refactor; they stay visible in the report and in the self-scan score instead of being suppressed.
- Verified after the refactor: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` (235 passed), `cargo build --release --locked`, 118 Playwright checks, regenerated examples/site demo/cards/GIF, and the benchmark above with the final binary.

## Appendix B: UI Delivery Gate (antislop, DURING mode selected by the user)

Design read: developer-tool landing page and offline report dashboard for developers reviewing AI-generated code; warm cream/burnt orange/deep chocolate editorial language; dial ENERGY 2 / RHYTHM 2 / MOTION 1. The user supplied the palette, tagline, CTAs, sections and references, and chose DURING mode.

| Rule | Result | Evidence |
| --- | --- | --- |
| R-02 em dashes | PASS | Authored files checked with a literal search: only two test assertion strings contain the character to assert its absence; existing renderer/project-title dashes are pre-existing 0.2.0 code protected by existing tests. |
| R-03 mobile | PASS | Playwright: no horizontal overflow at 360, 390, 768, 1024, 1440, 1920 px on landing and dashboard; 44 px tap-target check passes on mobile controls after CSS fix. |
| R-17 / R-18 / R-36 / R-38 real data | PASS | All demo numbers, cards, reports and benchmarks come from real binary runs or measurements; no stars, downloads, testimonials or awards anywhere. |
| R-23 / R-37 assets and direction | PASS | User brief specified identity and assets; logo mark reuses the existing repository V identity; design dials and reasons recorded in `docs/website.md`. |
| R-24 / R-26 navigation and controls | PASS | Every nav item targets an existing anchor or real GitHub URL; Playwright clicked tabs, copy, project switcher, filters, details, roast, card theme, downloads, theme/lang toggles, mobile menu and dashboard controls; zero dead controls. |
| R-25 contrast | PASS | `contrast-check.py` verified key light and dark pairs (e.g. 16.03:1 ink on cream, 5.86:1 muted on cream, 5.18:1 white on button, 16.76:1 dark ink, 6.48:1 orange on chocolate, 5.66:1 to 8.18:1 new dashboard chips/notices); all pass 4.5:1. |
| R-27 states | PASS | Insufficient-data dashboard and card states, partial/provisional notices, empty filter state for findings, error summary for failed action runs; pages use embedded data so there is no asynchronous loading state to show. |
| R-28 FAQ | PASS (not applicable) | No FAQ section was added. |
| R-32 / R-39 keyboard and semantics | PASS | Native buttons/links/summary/selects, visible `:focus-visible`, Escape closes and returns focus from mobile menu, `/` focuses search, arrow keys switch tabs, reduced motion respected, landmarks/lang/title, `cursor: pointer` on enabled controls and `not-allowed` on disabled ones. |
| R-33 no patch scripts | PASS | No script rewrites source or CSS; generator scripts only produce data/assets from the real binary. |
| R-34 both themes | PASS | Light and dark screenshots, tests and contrast checks pass. |
| R-35 verification | PASS | Build, tests, Playwright click-through and screenshot inspection recorded in sections 6 and 9 (issues found and fixed are listed there). |
| R-01 gradients | PASS with reason | One subtle surface gradient in the score feature block and the pre-existing dashboard hero background; no page-wide gradient, glow or orb. |
| R-04 / R-06 / R-08 icons, typography, arrows | PASS | Hand-drawn minimal inline icons tied to actions (copy, print, sun/moon, chevrons only for disclosure); Vazirmatn + JetBrains Mono chosen for Persian/Latin coverage and technical labels; no decorative arrows on CTAs. |
| R-07 / R-10 / R-12 / R-13 backgrounds, glass, shadow, glow | PASS | No grids/patterns, no glassmorphism, shadows only on terminal/proof frames/cards for elevation, no added glow (existing dashboard hero keeps its 0.2.0 artwork). |
| R-14 / R-05 rhythm and feature cards | PASS | Hero split, offset proof shots, workbench demo, asymmetric flagship blocks plus definition rows, manifest-style language table, dark privacy band; sections vary in composition and spacing. |
| R-19 motion | PASS | Short hover/focus transitions and 200 ms panel swap only; all non-essential motion disabled under `prefers-reduced-motion: reduce`; no endless loops in the UI. |
| R-22 illustrations | PASS | Only real product screenshots, real rendered cards, real recorded terminal output and original SVG marks; no stock or 3D blob art. |
| R-40 performance mechanisms | PASS | Hero screenshot is an `<img>` with width/height, `fetchpriority="high"`, not lazy; second image lazy; fonts preloaded/self-hosted; no third-party scripts; no unmeasured performance claims. |
