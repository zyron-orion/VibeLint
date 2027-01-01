# Changelog

All notable changes to VibeLint are documented in this file. The format follows Keep a Changelog
and the project uses semantic versioning for its CLI, JSON schema, rule IDs and health score
algorithm (`health.algorithm_version`).

## [0.5.0] - 2026-12-30

### Added

- **Desktop pre-share check.** Choose **Pre-share check**, select a folder or drop a supported archive, then click **Check before sharing**. The local check groups findings by what to clean, exclude from the shared copy or review. It changes no files, uploads nothing and adds no history entry. Green means nothing suspicious was found within the scan limits. It is not a security guarantee.

- **Pre-share security check**: `vibelint share [PATH]` scans a folder or a supported archive before sending or uploading it and reports a plain-language traffic light: green (no findings), yellow (review first) or red (do not share yet, exit code 1). It lists the exact files and folders to remove and the files whose secrets must be cleaned, detects 28 provider and tool token and key patterns, private key blocks (SSH, PuTTY, age, PEM), `.env` variants, credential files, extra dependency/build/cache/editor/OS folders, temporary files, logs, nested archives and local databases, and never prints or stores a matched secret value. Placeholder and example filtering suppresses obvious fake values, a specific token rule takes precedence over the generic rules on the same line, `.pem` private keys are reclassified as key files, and output is capped at 400 findings with `warning.findings_limit`. Formats: `text` (default), `json` (separate schema version `1.0`), `markdown` and self-contained offline `html` with a strict CSP and no scripts; `--lang fa` renders Persian right-to-left. Symlinks, junctions, outside-root links and loops are never followed; long lines are streamed in 1 MiB chunks with a 4096-byte overlap; UTF-16 and binary content are handled; archives reuse the existing private workspace and limits. `-o` never overwrites an existing file.
- **Time-boxed readiness exceptions**: every readiness finding now carries a deterministic `RF-...` fingerprint. `vibelint readiness --exceptions FILE` applies JSON exceptions with `fingerprint`, `kind`, `path`, a non-empty `reason` and a strict `YYYY-MM-DD` expiry (unknown fields rejected). Waived findings are reported explicitly as `waived` and excluded from the score; expired exceptions reactivate automatically as `expired` and count toward the score again. Reports add optional `status` and `exception` per finding and an `exceptions` summary (`evaluated_on`, `total`, `valid`, `expired`, `waived`, `reactivated`, `unmatched`).
- **Readiness baseline writer**: `vibelint readiness --write-baseline FILE --expires YYYY-MM-DD --reason TEXT` writes an exception file for current findings. The expiry must be after today (UTC) and the reason non-empty. High-confidence secret findings are skipped with a warning and never auto-waived.
- **SARIF 2.1.0 output**: `--format sarif` for `scan`, `diff`, `compare` and `readiness`. Code rules use the existing deterministic rule IDs (`DEAD001` to `DEP002`), severities map high to `error`, medium to `warning` and the rest to `note`, locations are root-relative and percent-encoded, and results carry stable partial fingerprints (`vibelint/v1`, 32 hex characters). Diff and compare reports set `baselineState` to `new`, `unchanged` or `absent`. Readiness output uses `VLB-SECRET`, `VLB-ENV`, `VLB-ARTIFACT`, `VLB-VULN` and `VLB-OTHER`, full `RF-...` fingerprints under `vibelint-readiness/v1`, external accepted suppressions for waived findings and an `exceptionExpired` property for expired ones. Raw secret values and finding evidence are never written.
- **Offline project bootstrap**: `vibelint init [PATH] [--github-workflow] [--hook pre-commit|pre-push] [--install-hooks] [--yes] [--dry-run] [--force]`. In an existing project directory (default `.`), generates a commented starter `vibelint.toml`, an optional `.github/workflows/vibelint.yml` that pins `actions/checkout` by commit SHA and uses `contents: read`, and optional `.githooks/pre-commit` or `pre-push` scripts. Never overwrites without `--force`, makes no network calls, refuses symlink escapes, handles linked Git worktrees through `commondir`, and installs hooks into Git only after interactive confirmation or `--yes`. Hooks skip when `vibelint` is not on `PATH` or `VIBELINT_SKIP_HOOKS=1`.
- **MCP tools**: `vibelint_readiness` (directory or supported archive, optional local `advisory_db` and `exceptions`, `refresh`, `RDY-` report IDs) and `vibelint_compare` (required root-relative `base` and `current`, each a directory or supported archive, `RPT-` report IDs compatible with `vibelint_get_finding`). Both are read-only, stay confined to the fixed root, share archive limits, the 120-second timeout, the two-job concurrency bound and archive-workspace cleanup. Readiness uses a separate four-report, 32 MiB cache that includes the evaluation date and optional files in its key; compare reuses the code-report cache keyed by both snapshot content stamps.
- **GitHub Action compare mode and SARIF**: new `mode: compare` with a required `base-path` input compares an earlier folder or archive with `path` without Git history, writes reports to `<workspace root>/.vibelint-action/`, reports added, removed, changed and fixed counts, and gates only `introduced` findings. `format: sarif` writes `.vibelint-action/vibelint-report.sarif` for an optional `upload-sarif` step. `base-path` is validated inside the repository workspace and ignored in `scan` and `diff`.
- Tests: `tests/v050_features.rs` adds 8 end-to-end tests for the readiness scanner fix, SARIF determinism and secret redaction, time-boxed exceptions and baseline writing, and `init` safety; `tests/share_check.rs` adds 15 end-to-end tests for the pre-share check (traffic lights, every secret rule and placeholder filter, `.env` and credential files, extra folders and files, archives and nested archives, binary/UTF-16/long-line handling, links and loops, output safety and determinism, Persian/Markdown/HTML escaping, and the findings cap); 5 new tests in `tests/mcp_server.rs` cover `vibelint_readiness` and `vibelint_compare`; 3 new compare-mode tests are added in `tests/github_action.rs`; readiness unit tests cover fingerprinting, expiry, overlap and binary sniffing.

### Changed

- CLI help lists `compare`, `readiness`, `share`, `init`, `sarif`, compare-mode `--fail-on` semantics and the readiness/share/init options.
- `scripts/package_source.py` is parameterized by `--version` and `--prefix` and produces deterministic archives with a fixed timestamp and executable Unix modes for the tracked shell scripts.
- Current-version references in README/README.fa, installation, GitHub Action and MCP docs, release notes, installers, landing page, social preview, desktop manifests and CI plist metadata are bumped to 0.5.0. Historical 0.4.0 reports, examples, demo data and audits keep their recorded versions.
- `tool_version` is `0.5.0`; `schema_version` stays `"1.0"` and `health.algorithm_version` stays `"1.0"`. Readiness JSON adds optional additive fields; no existing report field changed. The `share` JSON report is a separate document with its own schema version `1.0` and stable English messages. Cards, badges, roast mode, chat and gateway behavior remain unchanged. Offline stays the default and there is still no fixed provider deadline or fixed model output-token cap.

### Fixed

- **Readiness duplicate findings on long lines**: secret scanning now suppresses duplicate matches that cross the 4096-byte chunk overlap on lines longer than 1 MiB.
- **Readiness binary detection**: files with unknown extensions are classified by content (magic signatures, NUL bytes and control-byte ratio) instead of being treated as text based only on their extension.
- **Compare-mode gate**: `--fail-on` in `compare` mode gates only `introduced` findings, matching `diff` mode and the GitHub Action description. Existing or resolved findings no longer trip the gate.
- Readiness `--memory-mb` help text now describes the embedded code-health scan budget (8 to 4096 MiB, default 64).

## [0.4.0] - 2026-12-23

### Chat update within 0.4.0

- Stream long replies more efficiently and finish on an explicit provider stop.
- Keep interrupted replies visible. Continue with a new preview and consent, including the end of the previous answer.
- Simplify the bilingual chat layout, composer and navigation. Generate a fresh report for the updated UI.

### Review corrections

- Protect chat previews and local history, enforce the serialized request budget, and report interrupted streams and provider limits.
- Restore optional desktop history and folder/archive comparisons. Sort diff results by severity before change status.
- Upgrade the ZIP reader to 9.10.1 in both lockfiles. Retain the existing streaming and path checks.
- Restore complete readiness scanning for large text files and test synthetic credentials without embedding whole example tokens.


### Completion pass before public release

#### Added

- **VibeLint AI chat workspace**: dashboard chat interface replacing the level-select menu, six quick action cards (smart analysis, fix, prompt, performance, security, quality), free-form questions, multi-turn conversation memory, true SSE streaming through the gateway `/v1/review` chat level, safe Markdown rendering, syntax-highlighted code blocks, copy answer/code, stop, regenerate, optional report-scoped local history, export conversation JSON, automatic context selection, advanced Project/Language/Module/limit settings and exact payload preview with explicit consent for every send.
- **Gateway chat level**: strict `chat` payload validation (messages, action, counts, findings, snippets, stream), provider streaming SSE relay (`data: {"delta":...}` and final `done`), reasoning-tag stripping across chunks, backup fallback before the first byte, sensitive-text checks, and no fixed response deadline or output-token cap.
- **Smart, full and custom scan scope**: `--scan-mode smart|full|custom`, `--include GLOB`, `--language LANG`, `--ignore SELECTOR`, config keys `scan_mode`, `include`, `languages`, `ignore`, report `scope` summary with visible groups and excluded paths, desktop smart default, dashboard scope panel with include-command builder. Smart mode separates tests, fixtures, benchmarks, samples, generated HTML reports and third-party trees from the main score without lowering coverage or marking scores partial. Scope and ignore settings participate in cache keys.
- **Findings workflow**: confidence and issue/quality badges, advanced filters (confidence and finding kind), multi-select checkboxes with selection bar, bounded code snippets keyed by finding id (`report.snippets`) attached from local files within a 160 KB / 120 finding cap, and finding AI actions that open the chat with the selected finding.
- **Snapshot comparison without Git**: `vibelint compare BASE CURRENT` for folders, archives or a mix, with before/after health and category counts, new/fixed/remaining findings using line-independent matching, added/removed/changed file lists from content hashes, deterministic impact summary and HTML dashboard comparison panel. Archive workspaces clean up on every path.
- **Release readiness**: `vibelint readiness PATH [--advisory-db FILE] [--format text|json|markdown|html]` with weighted checks for documentation, license, ignore/.env configuration, dependencies and lockfiles, secrets, release hygiene, optional local advisory matching, tests and smart-scope code health. Blocked reports exit 1.
- **Language adapters**: tree-sitter AST complexity and duplicate-body adapters for Kotlin, Swift, Dart, Lua, Scala, Shell and PowerShell join C, C++, C#, PHP and Ruby. These twelve syntax adapters do not claim dead-code or dependency inference. Framework convention detection (`framework.rs`) adds Next.js pages/app routes, SvelteKit, Remix, Nuxt and common SPA bootstrap entries as reachability roots; projects report detected `frameworks`.
- **Progress and desktop**: live throughput/ETA via progress events (kept out of serialized reports so output stays deterministic); desktop scan mode/include/memory/threads controls, recent analyses and real health trend from bounded local `history.json`, dark theme, health score in the result summary, and a `scan_history` Tauri command.
- **Dashboard additions**: dark mode, recent report history and real SVG health trend in local storage (when available), language share bar and legend, referenced file tree (1500 paths, full-path filter), comparison panel, scope panel, print-to-PDF styling with reduced whitespace, and summary Markdown + full JSON downloads.
- **Tests**: `tests/new_features.rs` (seven end-to-end tests for scope/full/custom modes, ignore selectors, folder/ZIP comparison parity, readiness with secret/advisory matches, twelve language adapters, framework entry roots and scope cache keys), `scripts/web-tests/chat.mjs` (Playwright checks for chat preview/consent, streaming, markdown/code, copy, stop, regenerate, errors, context redaction, persistence, selection, RTL, mobile 360px, dark mode, comparison panel and offline `file://`), four gateway chat tests (30 total), and expanded desktop Playwright checks for mode/memory/threads/history/trend/theme/ETA.

#### Changed

- `Report` adds optional additive `scope`, `comparison` and `snippets`; `Mode` adds `"compare"`; `projects[]` adds optional `frameworks`. The JSON schema documents all additions. Live throughput/ETA stays on progress events instead of serialized report counters so report bytes remain deterministic across runs and thread counts. Existing scan/diff consumers stay compatible.
- CLI help, README/README.fa, `docs/ai.md`, `docs/desktop.md`, `docs/archives.md`, `docs/languages.md`, `LANGUAGE_SUPPORT.md`, `SECURITY_REVIEW.md`, `ACCURACY_REPORT.md`, `ARCHITECTURE_AUDIT.md`, `IMPLEMENTATION_STATUS.md` and release notes describe the completion pass and honest limits.
- New dependencies: `tree-sitter-kotlin-ng`, `tree-sitter-swift`, `tree-sitter-dart`, `tree-sitter-lua`, `tree-sitter-scala`, `tree-sitter-bash`, `tree-sitter-powershell`, `regex`; desktop adds `serde_json`.

### Fixed

- Files with only inventory support remain excluded from repository and project analysis counts. Reports still list the paths and reasons; the twelve syntax-adapter languages are analyzed rather than inventoried.
- Desktop archive selection omits RAR from the supported filter. The scan and cancel buttons stay visible. Archive size presets apply to preview and extraction.
- Release uploads accept both GNU binary and text checksum markers while checking the exact digest and filename.

### Added

- Per-file syntax caching for CLI and desktop scans, including tree-sitter, Rust and JS/TS parsers. Resolution and rules always run again after a report cache miss.

- **Direct archive inputs (CLI, MCP, desktop)**: `vibelint scan ARCHIVE` accepts ZIP/ZIP64, TAR, TAR.GZ/TGZ, TAR.XZ, TAR.BZ2, TAR.ZST, GZIP and 7Z detected by signature. RAR is detected and rejected explicitly. Secure extraction uses a private temporary workspace, path normalization and Windows reserved-name checks, symlink/hardlink/special-entry skipping, encryption rejection, duplicate first-wins handling (including a raw ZIP central-directory filter that prevents later duplicates from replacing earlier entries), nested-archive depth control, single-root unwrapping and streaming budgets for entries, per-entry bytes, total bytes, expansion ratio, path length and 7z decoder memory. Limits are operator-controlled only through `--archive-*` flags and `VIBELINT_ARCHIVE_*` environment variables; `vibelint.toml` cannot relax them. Archive metadata and skipped entries are reported with original relative paths; temporary paths never enter reports. Docs: `docs/archives.md`.
- **Large-scale streaming scan path**: metadata-only parallel discovery, parallel batch reads/classification/parsing with a configurable memory budget (`--memory-mb`, default 64 MiB) and a fixed 256-file batch cap so JSON reports remain byte-identical across `--threads`, batch progress/cancellation hooks and per-file panic/read-error isolation. `scan_stats` records batch counts, loaded bytes, budget, coverage ratio and failed ratio.
- **Persistent content-addressed report cache**: whole-report cache keyed by tool/schema version, settings fingerprint, category filter, memory budget, root name, discovery metadata and parallel streaming content hashes, with envelope validation, corrupt-entry miss behavior, atomic writes and entry/byte pruning. Controlled by `--no-cache`, `--cache-dir`, `VIBELINT_CACHE_DIR`, `VIBELINT_NO_CACHE`, `VIBELINT_CACHE_MAX_MB` and `VIBELINT_CACHE_MAX_ENTRIES`.
- **Monorepo and project model**: project roots detected from Cargo, package.json plus pnpm/turbo/nx workspace files, Go modules/workspaces, Python, Maven/Gradle, Composer, .NET, CMake, Dart, Ruby and Swift manifests. `DUP001` groups are scoped per project to prevent cross-project false duplicates; `projects[]` carries per-project files, lines, languages, manifests, ecosystems, findings, generated counts and an independent `health` score while top-level `health` stays aggregate. Manifest names (package.json, Cargo.toml, pyproject.toml, composer.json, pubspec.yaml) are extracted for display.
- **Generated/minified source classification and modes**: filename, directory, marker, source-map, bundle-marker, line-length and whitespace heuristics classify authored, generated, minified, bundled and third-party files. `generated_mode = "exclude" | "separate" | "include"` (CLI `--generated-mode`) replaces unconditional skipping of `dist`, `build`, `vendor`, `target`, `coverage` and similar directories; `separate` tags findings with `source-class` evidence and keeps them out of health, and `generated_summary` summarizes counts and lines by class.
- **Coverage-aware health gating**: `health.inputs.coverage_ratio` and `failed_ratio`; fewer than 50% analyzed among discovered non-VCS files marks the score `partial` (provisional, capped at 94) with a Low coverage note. VCS metadata is no longer counted as excluded project files. Per-project health uses the same rules and coverage gating.
- **Broader language and format support**: inline JavaScript/TypeScript extraction from Vue, Svelte and HTML script blocks with masks that preserve original line/column positions; real JSON and TOML syntax validation; bounded XML tag-balance, CSS/SCSS delimiter, YAML tab-indentation and inventory checks for Markdown, SQL, Dockerfile and build metadata. Tree-sitter checks named functions for complexity and duplicate bodies in C, C++, C#, PHP, Ruby, Kotlin, Swift, Dart, Lua, Scala, Shell and PowerShell (the last seven were added in the completion pass; they do not claim dead-code or dependency inference). UTF-16 LE/BE with or without BOM decoding alongside UTF-8 and UTF-8 BOM. Honest matrix in `LANGUAGE_SUPPORT.md`.
- **Dashboard upgrades**: project overview cards with independent scores, a project filter, a coverage and inputs panel (analyzed/skipped/failed, actual coverage, language counts, generated summary, streaming stats, bounded skip/diagnostic details), `source-class` badges on findings, and local-only Project/Language/Module controls in the optional AI chat workspace. Bounded rendering limits: 40 findings per page, 60 projects initially (Show more in 60s), 150 coverage entries, 1500 file-tree paths, and 12 findings plus 3 snippets per chat request.
- **AI scoping and aggregation**: `--ai-project`, `--ai-language` and `--ai-module` local-only filters (traversal/absolute paths rejected, scope flags require `--ai`); scoped summary counts and prioritized findings; identical sanitized `DUP001` payloads aggregated with an explicit count; scope text appears only in the local preview and never in the wire payload. Preview, explicit consent, redaction, gateway schemas, server-side provider settings and quotas are unchanged; no fixed 45-second deadline or fixed model output-token limit was added. Dashboard AI panel mirrors project/language/module scoping.
- **Desktop 0.4.0 workflow**: Tauri commands `choose_folder`, `choose_archive` (`pick_file` with archive filters plus All Files fallback), `inspect_target`, `analyze_target`, `cancel_scan`, `reopen`; explicit **Open Folder** / **Open Archive** / **Drag & Drop** UI in English and Persian; preview metadata from signature inspection; real progress phases and cancel button; single active job; atomic report output preserving the previous report on error, empty or cancel; private workspace cleanup; bilingual stable error codes for every archive error. Updated desktop integration and mocked Playwright frontend tests.
- **New reports and docs**: `ARCHITECTURE_AUDIT.md`, `PERFORMANCE_REPORT.md`, `ACCURACY_REPORT.md`, `SECURITY_REVIEW.md`, `LANGUAGE_SUPPORT.md`, `IMPLEMENTATION_STATUS.md`, `docs/archives.md`, `docs/languages.md`, `docs/release-v0.4.0.md`; updated README/README.fa, CHANGELOG, health-score, AI and desktop docs, JSON schema, website copy and version references.
- **Tests**: `tests/archives.rs` (16 tests across formats, signature detection, ZIP64, traversal, links/special files, duplicates, encryption, corruption, limits, ratio bombs, nesting, Persian/Unicode long paths, cleanup, cancellation), `tests/languages_monorepo.rs` (monorepo boundaries/health, generated modes, embedded scripts and structural formats, UTF-16 encodings, thread determinism, cache hit/invalidation, low-coverage gating), `tests/ai_scope.rs`, MCP archive test, expanded `tests/desktop.rs`, AI scope/aggregation unit tests and rewritten desktop Playwright checks.

### Changed

- Tool and desktop versions bumped to `0.4.0` in Cargo manifests, lockfiles, Tauri config, documentation examples and CLI tests. `schema_version` stays `"1.0"` and `health.algorithm_version` stays `"1.0"`.
- JSON report adds optional additive fields `projects`, `generated_summary`, `scan_stats` (later extended with `scope`, `comparison`, `snippets` and `projects[].frameworks`) and optional health input ratios `coverage_ratio`/`failed_ratio`; the JSON Schema documents them. `coverage.languages` now includes `vue`, `svelte`, `html`, structural format labels and the twelve syntax adapters. Inventory-only files are excluded with reasons.
- CLI scan uses the streaming plan/cache path and accepts archive paths; archive scans may write `-o/--card/--badge` outside the private extraction root while directory scans keep the inside-root rule. MCP `vibelint_scan` uses the streaming path and content-stamp key, accepts archives inside the fixed root and returns `archive-no-git` for archive diff.
- `vibelint.toml` receives the optional `generated_mode` key; unknown keys remain rejected. `scan` help, `docs/health-score.md`, README and FAQ copy describe coverage gating and project scores.
- Discovery is split into metadata-only candidate discovery and pure per-file loading shared by eager and streaming paths, yielding identical coverage, diagnostics and finding objects.
- Dependency additions: `tempfile`, `tar`, `flate2`, `bzip2`, `xz2`, `zstd`, `zip 9.10.1`, `sevenz-rust2 0.28.0`, `encoding_rs`; desktop gains `tokio-util` for the shared cancellation token. All are compiled into the binaries; no runtime extraction tools are required.
- Development builds set `debug = 0` for the `vibelint` package to keep link memory bounded; release profile remains unchanged.

### Fixed

- Duplicate ZIP entries can no longer let a later entry replace an earlier one in the ZIP reader; first occurrence wins and later duplicates are reported as skipped.
- Archive skipped-entry paths are rebased after single top-level archive roots are unwrapped, so diagnostics use project-relative names.
- Content-based minified detection no longer flags ordinary files with one long import line; thresholds now require dense whitespace/line profiles.
- `record_skips` no longer counts `.git`/`.hg`/`.svn` metadata as excluded project files, preventing false low-coverage provisional scores on every Git repository.
- An over-broad ratio allowance was removed from the actual-bytes expansion check so compression-ratio limits take effect on real payloads; stream allowance is bounded to 16 MiB for decoder/container overhead.
- `Cargo.lock` version metadata, desktop Tauri version and schema docs now match 0.4.0.

### Security

- See `SECURITY_REVIEW.md` for archive threat controls, cache validation, MCP root confinement, AI scope privacy, desktop CSP/error handling and residual risks (native interactive desktop verification status, retained parsed facts, eager diff base, Latin-1 not supported, ZIP64 duplicate >4 GiB not exercised).

## [0.3.0] - 2026-12-19

### Added

- **Project health score (`health-v1.0`)**: deterministic 0 to 100 score with grades A+ to F,
  category and per-rule breakdowns, contributions, explanations and suggestions. Size-aware
  denominators with smoothing (`+10`), explicit `insufficient` state (no score for empty, tiny or
  fully failed scans), `partial` provisional state capped at 94, `--only` awareness and
  `not applicable` reasons for rules without measurable units. Documented in
  `docs/health-score.md`. Shown in text/compact/markdown/prompt/JSON/HTML, share cards, badges
  and the GitHub Action.
- **Roast My Code**: offline, template-based humor engine (`--roast`, `--lang en|fa`,
  `--roast-seed N`) with 77 original messages per language across 11 categories (154 total),
  deterministic FNV-1a selection over the report fingerprint, non-mocking handling of partial and
  insufficient scans, optional `roast` JSON field and a working dashboard button.
- **Shareable result cards**: `--card FILE.png|FILE.svg` with `--card-theme light|dark`,
  `--card-size social|square`, `--lang`, `--project-name` and `--roast`. Local SVG generation and
  PNG rasterization with `resvg`/`tiny-skia` using bundled OFL fonts (Vazirmatn, JetBrains Mono);
  English and Persian RTL layouts; privacy-safe defaults; deterministic output. Dashboard studio
  with canvas preview and real offline PNG/SVG downloads.
- **SVG badges**: `--badge [KIND=]FILE` for health, grade, dead code, duplicates, complexity and
  dependency counts. Accessible `<title>`/`role="img"`, accurate grade colors, XML escaping,
  insufficient-data states, no scripts and no external references.
- **GitHub Action** (`action.yml`, `scripts/action-run.sh`): composite action for `ubuntu-latest`
  with scan/diff modes, base auto-detection and validation, `fail-on` and `min-health-score`
  gates, roast/language/format inputs, job summary, machine-readable outputs, optional pinned
  artifact upload and opt-in PR comments that update instead of duplicating. Checksum-verified
  binary download, explicit unsupported-runner and shallow-clone errors, `vibelint-bin` input for
  local testing and `scripts/test-action-locally.sh`.
- **Installers**: `install.sh` (Linux/macOS) and `install.ps1` (Windows PowerShell 5.1/7) with
  OS/CPU detection, SHA-256 verification, atomic install, preservation of existing installs on
  failed upgrades, path-with-spaces handling, cleanup, PATH guidance without editing shell files
  and inspect-first instructions.
- **Expanded CI targets**: Linux x86_64 musl, Linux ARM64 musl, macOS x86_64 and experimental
  Windows ARM64 builds alongside the existing Linux x86_64, Windows x86_64 and macOS ARM64
  targets; `release-assets.yml` now verifies and attaches the new artifacts (Windows ARM64
  optional).
- **Static landing page** in `site/` with English/Persian RTL, light/dark themes, real recorded
  terminal tabs, an interactive demo of five real sample projects, roast toggle, share-card
  preview/downloads, install tabs with copy buttons, privacy and GitHub sections. Manual-only
  GitHub Pages workflow (`workflow_dispatch`, pinned actions, minimal permissions).
- **Dashboard upgrades**: health score panel with category cards and "Why this score?" details,
  scoring inputs, grade scale, insufficient/partial notices, share-card studio and Roast My Code
  card, while keeping language switching, RTL, charts, search, filters, details, keyboard
  shortcuts, JSON export and printing.
- **New documentation**: `docs/health-score.md`, `docs/share-cards.md`, `docs/roast-mode.md`,
  `docs/github-action.md`, `docs/installation.md`, `docs/badges.md`, `docs/website.md`,
  `docs/release-v0.3.0.md`; rewritten bilingual `README.md` and `README.fa.md`; social preview
  (`docs/assets/social-preview.png`), sample cards (`docs/assets/cards/`), screenshots
  (`docs/assets/screenshots/`), showcase fixtures and `IMPLEMENTATION_STATUS.md`.
- **Optional AI review (opt-in)**: `vibelint scan . --ai` previews and confirms exact outgoing JSON before sending to the VibeLint gateway. Three levels: `summary` (aggregate rule counts), `findings` (up to 15 sanitized finding summaries with redacted evidence and measurements), and `context` (one finding plus a minimal redacted source snippet; `--ai-finding ID` and `--ai-goal explain|fix|prompt`). `--ai-confirm` gives explicit noninteractive consent. Dashboard AI panel adds mode/finding/goal/snippet controls, exact payload preview, consent checkbox, loading, cancel, retry, clear quota/unavailable messages, copy response and copy repair prompt, and safe text-only rendering; it stays offline on load and works from `file://`. The optional Cloudflare Worker (`gateway/`) validates strict VibeLint schemas, supports OpenAI-compatible primary and backup providers with bounded single-attempt fallback, returns generic `{text}` or error responses, and enforces per-IP hourly and global daily quotas in a SQLite Durable Object. The manual `ai-gateway.yml` workflow validates secrets before deploying and attaches `vibelint.zyrondev.ir` without overriding conflicting DNS. Documented in `docs/ai.md`.
- **Tests**: `tests/health_score.rs`, `tests/roast_mode.rs`, `tests/cards_badges.rs`,
  `tests/installers.rs`, `tests/github_action.rs`; unit tests for `health`, `roast`, `card`,
  `badge` and `ai`; gateway tests in `gateway/test.mjs`; extended CLI privacy/redaction and
  Playwright browser checks for the landing page, dashboard and mocked AI review flows.

### Changed

- Version bumped to `0.3.0` in `Cargo.toml`/`Cargo.lock`; CLI help documents the new flags.
- JSON schema 1.0 adds the optional additive `health` and `roast` definitions (no breaking change).
- Example reports, dashboard screenshots and sample cards regenerated with the 0.3.0 engine.
- `Report` gains optional `health` and `roast` fields; library callers constructing `Report`
  literals add `health: None, roast: None`.
- High-complexity helpers added for the dashboard, share-card renderer, landing page, CLI diff
  path, benchmark and GIF scripts were split into smaller functions with unchanged behavior, as
  were the pre-existing `charts`, `describe`, `table` and `render` hotspots in the dashboard script.
  The full Rust suite and all Playwright checks were re-run after the refactor.
- Dashboard AI panel, optional CLI flags and gateway deployment workflow are additive; version
  remains `0.3.0`, and the JSON report schema is unchanged.
- Optional AI gateway hardening: `reasoning_effort` now defaults to `high` when unspecified,
  supports `low`/`medium`/`high`/`max` and `default` (which omits the parameter), and is applied
  uniformly to summary, findings and context reviews. Output length follows provider defaults. Reasoning
  trace tags and separate reasoning fields are stripped/ignored, single-provider operation works
  without backup secrets, and clients cannot override provider/model/reasoning configuration.

### Fixed

- Reject incomplete model replies and unsupported browser origins. Forward request cancellation and mask Cloudflare API tokens.

- DUP001 health magnitude now counts redundant copies (extra members) rather than all members.
- Action script no longer treats a missing Python 3 alias as a fatal error when another Python
  binary is available; path validation no longer matches every path through an empty NUL pattern.
- Diff mode now applies the same discovery policy to base commit blobs as to the working tree, so
  tracked images, documentation, lockfiles and other non-source files in the base no longer decode
  as failed analysis or make every diff partial; base-only binary and oversized source files are
  reported as partial analysis with diagnostics. Ignore-file loading rejects symlinked
  `.gitignore`/`.ignore` files.
- AI redaction no longer truncates long JWTs, bearer tokens, AWS keys or fine-grained GitHub tokens
  at 80 characters; multi-line PEM/PGP private-key blocks and inline markers are redacted across
  lines in both CLI context snippets and the dashboard; camelCase credential identifiers, cookies
  and URL userinfo credentials are redacted; bare file names with `:line:column` suffixes are
  stripped from finding evidence.
- AI context review rejects credential-like path components and symlinked targets inside the scan
  root, strips control and bidi formatting characters from findings and snippets, and handles
  self-closing, stray closing, mismatched and deeply nested reasoning tags in linear time in both
  the Worker and dashboard. Terminal, Markdown and prompt renderers neutralize bidi controls in
  repository-derived text.
- The deployment workflow validates reasoning effort without accepting internal whitespace,
  rejects
  provider URLs with credentials/query/fragment, writes disabled backup placeholders when backup
  secrets are absent, and pins third-party actions used by CI. The composite Action downloads over
  HTTPS only and only updates VibeLint bot comments when refreshing PR comments.

## [0.2.0] - 2026-12-18

- Added Tree-sitter analysis for Python, Go and Java, portable English and Persian HTML dashboards and read-only MCP tools.
- Fixed Python recursion and decorator references, import-only Java cycles, stale MCP coverage and mobile report overflow.
- Added reproducible labeled accuracy runs with compiler failure checks. See docs/accuracy.md.

## [0.1.0] - 2026-12-17

First complete increment.

### Added

- `vibelint scan [PATH]`, `vibelint diff [PATH] [--base REV]`, `--help` and `--version`.
- Six rules with stable IDs: `DEAD001`, `DEAD002`, `DUP001`, `CPLX001`, `DEP001`, `DEP002`.
- Rust adapter (syn 2 with spans, Cargo manifests read as data, workspace members, module and
  `use` resolution, lexical macro/attribute mention scan for guarded functions, function
  canonicalization and cyclomatic complexity).
- JavaScript/TypeScript/JSX/TSX adapter (Oxc 0.158.0: imports/exports, barrels, type-only
  imports, side-effect imports, literal and computed dynamic imports, JSX uses, package.json and
  tsconfig path resolution, Next.js route protection, canonicalization and complexity).
- Git comparison using local Git object access via `gix`: base tree blobs without checkout,
  working tree including staged/unstaged/untracked files, identical-content rename matching,
  rule-specific line-independent identities, `introduced`/`existing`/`resolved`/`unknown`
  statuses, partial-analysis handling.
- Discovery and safety: ignore rules, default exclusions, config excludes, symlink safety,
  oversized/malformed coverage failures, read-only target handling, refusal to overwrite existing
  paths, inputs or symlinks, atomic report writes.
- Report formats `text`, `json`, `markdown` and `prompt` rendered from one typed model, JSON
  Schema 1.0 (`docs/schema/vibelint-report-v1.0.schema.json`) and example reports generated from
  the committed fixtures (`docs/examples/`).
- Configuration via `vibelint.toml` or `--config` with strict validation of unknown keys,
  patterns, paths and numeric ranges.
- Exit codes 0/1/2/3 with precedence 2 > 3 > 1 > 0, `--only` category filtering and
  `--fail-on off|low|medium|high` gating on visible findings (introduced only in diff mode).
- Bounded parallel parsing (`--threads N`) with deterministic merged output and panic isolation
  per file.
- Test suite: unit tests plus integration suites for the demo acceptance, Rust acceptance, JS/TS
  rules, CLI contract, diff scenarios and discovery edge cases, including JSON Schema and
  example validation.
- Documentation: README, rule/language coverage matrix, contribution guide, JSON Schema,
  example reports, CI workflow for Linux/macOS/Windows with native release binaries and SHA-256
  checksums as artifacts, and a reproducible benchmark generator example.
