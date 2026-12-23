# VibeLint 0.4.0 Architecture Audit

Date: 2026-12-20
Baseline: VibeLint 0.3.0 complete source archive (CLI, HTML dashboard, MCP server, AI gateway, Tauri desktop launcher).
Repository size at baseline: 57 Rust source files (~38k lines under `src/`), 78 test files (~10k lines), desktop Tauri launcher (15 files, ~9k lines including embedded fonts/assets), 4 gateway files, 254 Rust tests and 26 gateway tests.

This audit was produced before implementation. It records the concrete bottlenecks, correctness gaps, and security risks found in the existing architecture and the work planned for 0.4.0.

## 1. System overview (baseline)

```
CLI (clap) ──┐
MCP (rmcp) ──┼─> api::plan_scan / finish_scan ─> discover -> pipeline::analyze_sources -> rules -> report
Desktop ─────┘                                     │                         │
                                                   │                         └─> health/roast/render/html/dashboard
                                                   └─> Settings (vibelint.toml), git diff snapshots

Archive input: not supported anywhere in the baseline.
HTML dashboard ──> optional AI review (explicit consent) ──> Cloudflare Worker ──> OpenAI-compatible provider
Desktop (Tauri v2 + rfd) ──> choose() pick_folder() only, scan::generate(root: &Path) only
```

- **Rust engine** owns discovery, parsing, rules, health, reports, HTML generation, MCP and AI payload building.
- **Dashboard** is a self-contained generated HTML file. Findings are paginated client-side (40 per page), all data is embedded as escaped JSON and rendered with text nodes. No source files are read by the browser.
- **Desktop** is a separate Tauri v2 crate (`desktop/`) with a static frontend; its Rust commands are `choose`, `analyze`, `reopen`.
- **Gateway** is a standalone Cloudflare Worker (`gateway/worker.mjs`) with strict schemas, provider fallback, quotas and reasoning-trace sanitization.

## 2. Findings

### P0 - Analysis correctness and archive security

1. **No archive support at all.** `discover::discover` requires a directory, `api::plan_scan` accepts a directory, the CLI takes a path and passes it to `canonicalize` + directory checks, MCP validates directories only, and desktop uses `rfd::pick_folder()` and rejects non-directories in `scan::generate`. A ZIP downloaded from GitHub cannot be selected or analyzed. This is the root cause of the critical desktop limitation.
2. **No archive resource model.** There is no decompression budget, no compression-ratio guard, no entry count limit, no symlink/hardlink policy, no duplicate-entry policy, no nested archive handling, and no archive-backed temporary workspace with guaranteed cleanup. Supporting archives by naively extracting them would introduce Zip Slip, decompression bombs, disk exhaustion and special-file attacks.
3. **File reads are eager and unbounded as a set.** `discover` reads every relevant file into `Vec<SourceFile>` before any parsing starts. For repositories with 10k-100k files or multi-gigabyte trees this holds the whole source corpus in memory at once. `analyze_sources` then moves all `SourceFile`s into `classify` (decoded `String`s) and keeps all Rust sources again in `SideAnalysis::rust_src`.
4. **Hard-coded single-file limit only.** `max_file_bytes` (2 MiB) bounds one file, but there is no total memory budget, no file-count budget, and no configurable worker/memory policy. A large number of valid small files can exhaust memory.
5. **Discovery is sequential and synchronous.** `ignore::WalkBuilder` walks on one thread; file reading and BOM/UTF-8/binary checks happen serially before parsing. Parsing is parallel (`run_pool`), but I/O is not, and cancellation is only checked between files.
6. **Diff base snapshots still materialize every blob.** `git::read_base_snapshot` clones all blob data for the base tree up to the per-file limit, and `filter_base` keeps all relevant base files live at once. Header-size rejection exists only after the v0.3.0 fix; there is no total budget or streaming path for base trees.
7. **Discovery-time failures are only partially wired into partial-analysis taint.** `record_discovery_failures` exists in the 0.3.0 baseline for error diagnostics, but the eager discovery path mixes skip policy, generated-file policy and read failures in a single pass, making it hard to report precise coverage and generated classifications.
8. **Desktop archive workflow does not exist.** No native "Open Archive" file picker, no archive filter list, no "All Files" fallback, no signature validation, no archive preview, no progress phases, no cancel command, no archive extraction in the desktop worker. Drag-and-drop only accepts a single path and passes it to a folder-only scan.

### P0 - Generated/minified code and multilingual detection

9. **Generated/minified detection relies mostly on filenames.** `discover::skipped_by_default_policy` and `is_generated_file_name` recognize `*.min.js`, lockfiles, protobuf names and a fixed set of generated directories. There is no content-based line-length/whitespace/entropy/token-density analysis, no source-map handling, and no distinction between authored, generated, bundled, minified and third-party code.
10. **Directory policy is coarse.** `dist`, `build`, `vendor`, `target`, `coverage` and similar directories are skipped unconditionally by the walker, so user-authored code placed there can never be analyzed. There is no three-mode policy (exclude / separate / include) and generated code cannot be separated from the health score.
11. **Language coverage is narrow.** Only Rust, JavaScript/TypeScript/JSX/TSX, Python, Go and Java have AST adapters. Vue, Svelte, HTML with embedded JS/CSS and PHP-mixed HTML are treated as unsupported. C, C++, C#, Kotlin, Swift, Ruby, Dart, Lua, Scala, Shell, PowerShell, CSS/SCSS, SQL and structural formats (JSON/YAML/TOML/XML/Dockerfile/Markdown) are not recognized in the language model. Extension-only recognition must not be presented as full support.
12. **Encoding support is UTF-8 only.** `String::from_utf8` rejects UTF-16 and other common source encodings as failed files (BOM stripping only handles UTF-8 BOM in `decode`).

### P0 - Project boundaries, monorepos and health scoring

13. **Project boundaries are only partial.** JS/TS packages are detected from `package.json`; Cargo members from manifests; Python/Go/Java have package graphs. Other manifests (`pnpm-workspace.yaml`, `turbo.json`, `nx.json`, `go.work`, `pyproject.toml`, `pom.xml`, Gradle, Composer, .NET solutions/projects, CMake, pubspec) are not used to define project roots. Duplicate detection (`DUP001`) compares all functions in a language family across the whole scan, so identical boilerplate in unrelated applications in one repository can be reported as one duplicate group. `DEP002` is scoped per `package.json`, but there is no repository/project/module model or per-project health score.
14. **Report contract has no project or coverage-summary model.** `Report` contains global coverage, summary, findings, diagnostics, health and roast. There is no project tree, language distribution per project, skip/failure detail summary beyond `coverage.unsupported`, or generated-file summary. The JSON schema uses `additionalProperties: false`, so any additive fields require a deliberate schema update.
15. **Health score lacks coverage-aware gating.** The density-based formula is already size-aware and caps partial reports at 94, but a scan that skipped/excluded most discovered files or failed to analyze a large fraction of in-scope files can still be scored as complete as long as at least 30 logical lines parsed. There is no `actual analysis coverage` ratio or insufficient-coverage warning, and generated code is not separated from scoring.

### P1 - Performance, incremental analysis and duplicate detection

16. **All-file global structures dominate memory.** `SideAnalysis.files` stores parsed facts for every file, `rust_src` stores every Rust source as a `String`, and several stages build `BTreeMap<String, ...>` clones of file lists/resolvers. The cross-file rules fundamentally need symbols, imports and functions, but not all raw bytes at once.
17. **No persistent cache.** MCP has an in-memory cache capped at 4 reports/32 MiB for a single process; CLI/desktop re-analyze everything on every invocation. There is no content-hash based cache, no cache invalidation policy, no warm-scan path and no archive cache.
18. **Duplicate detection is exact-canonical only.** `DUP001` uses canonical token hashes (rename-normalized within function) and hash buckets, which avoids quadratic comparison for identical bodies, but there is no winnowing/rolling-hash near-clone detection, no cross-language labeling, and no project-boundary separation. Boilerplate/generated code can still dominate duplicate groups.
19. **No reproducible benchmark harness for large repositories.** Existing `bench/` contains accuracy corpus fixtures and a benchmark generator, but there is no v0.3-vs-v0.4 benchmark matrix for 1k/10k/50k/100k files, archives, cache hits or dashboard rendering.

### P1 - Desktop and dashboard scalability

20. **Desktop UI has no archive flow, no preview, no progress, no cancel.** `app.js` has only a folder picker/drop zone, a blocking busy state and a two-line result summary. Rust `analyze` runs `scan::generate` in `spawn_blocking` without progress events, cancellation token or archive handling. It returns only counts and report path.
21. **Dashboard pagination exists, but large-report metadata is limited.** Findings are rendered 40 at a time (good), but there is no project/module selector, language distribution filter beyond existing chips, coverage/skip/failure section, performance statistics or virtualized tree navigation. The full findings array is still embedded in one JSON blob and parsed at load; for tens of thousands of findings this can block first render. HTML size grows linearly with every finding/evidence item.
22. **Native file picker filter is missing.** `rfd::pick_folder()` cannot show archive files; there is no `add_filter` for `.zip`, `.7z`, `.rar`, `.tar`, `.tar.gz`, `.tgz`, `.tar.xz`, `.tar.bz2`, `.tar.zst`, `.gz` or an All Files fallback.

### P1 - AI integration for large projects

23. **AI payload selection is fixed to first 15 findings of the whole report.** There is no module/language/project scoping in the CLI or dashboard, no duplicate aggregation across chunks, no hierarchical module summaries, and no token-aware selection strategy for large projects beyond a hard 15-finding cap and request-size rejection. Existing consent, preview, redaction, server-side provider config and gateway cost controls are good and must be preserved. The 0.3.0 baseline correctly removed the arbitrary 45-second timeout and fixed output-token cap; 0.4.0 must not reintroduce them.

### P2 - Additional language support, docs and visual refinements

24. **Additional languages requested in 0.4.0 are mostly absent.** Structural formats and CSS/HTML/Vue/Svelte/PHP-mixed files have no first-class model. Adding every requested language with full six-rule parity is not feasible honestly in one change; the implementation must separate full, partial and structural support and publish a capability matrix rather than claiming extension-level support.
25. **Documentation and versioning are 0.3.0.** Cargo manifests, desktop manifest/config, README/README.fa, CHANGELOG, release notes, install/help strings, website copy and generated examples still reference 0.3.0 (or 0.2.0 stable notes). Required 0.4.0 reports (`ARCHITECTURE_AUDIT.md`, `PERFORMANCE_REPORT.md`, `ACCURACY_REPORT.md`, `SECURITY_REVIEW.md`, `LANGUAGE_SUPPORT.md`, `IMPLEMENTATION_STATUS.md`) do not exist.

## 3. Positive controls to preserve

- Offline-by-default behavior; AI is opt-in with explicit preview/consent.
- Server-side provider configuration; clients never send API keys/provider URLs/model names.
- Strict gateway schema validation, opaque errors, quotas, reasoning trace stripping and origin allowlist.
- Path-containment checks, no following symlinks in discovery, output overwrite protection and atomic writes.
- Per-file panic isolation for Rust/JS/Tree-sitter parsers and deterministic sorted output.
- Health score density normalization, partial-score cap and insufficient-data rules.
- Existing dashboard visual identity, bilingual EN/FA RTL support, CSP, dark/light share cards, badges, MCP tools and GitHub Action behaviour.
- Existing tests must continue to pass; no silent skipping and no silent downgrade of security.

## 4. 0.4.0 design decisions

### Archive subsystem
- Add `src/archive.rs` with signature-based format detection (ZIP/ZIP64, TAR, TAR.GZ/TGZ, TAR.XZ, TAR.BZ2, TAR.ZST, GZIP, 7Z; RAR detected with explicit unsupported error).
- Safe extraction into a private `tempfile::TempDir` workspace; validate every entry path (relative only, no `..`, no absolute/drive/UNC, Windows reserved names/trailing dot/space/control characters rejected, length bounded), reject or skip symlinks/hardlinks/special entries with explicit diagnostics, reject encrypted archives, enforce configurable entry count, per-entry bytes, total actual decompressed bytes, compression ratio, nesting depth and path length budgets using streaming reads (never trust headers alone).
- Duplicate entries: first occurrence preserved, later duplicates skipped with an explicit diagnostic; never overwrite.
- Single top-level root directory unwrapped (ignoring harmless OS metadata files) so findings match scanning the extracted project directory; multiple roots remain a multi-project workspace.
- `ArchiveWorkspace` owns the temp directory and cleans it on Drop; archive origin metadata never leaks the temp path into reports. Workspace survives through report generation and CLI AI context review; dashboard context uses user-pasted snippets as before.
- Nested archives detected by signature; recursive extraction is controlled by `archive_max_depth` (default 0 = detect and report without extracting; higher values extract into a safe namespaced subdirectory sharing the same budgets).

### Desktop direct archive workflow
- Add Tauri commands: `choose_folder`, `choose_archive` (rfd `pick_file` with archive filters plus All Files), `inspect_target`, `analyze_target`, `cancel_scan`, `reopen`.
- Drag-and-drop accepts filesystem folders and archives; frontend validates via backend inspect and shows bilingual errors.
- Preview card shows real metadata from archive inspection (archive name/format/sizes/entry counts/languages/project roots/estimated workload) and folder metadata; metadata is treated as untrusted and never rendered as HTML.
- Progress events use phase keys (validating, reading, preparing, detecting, indexing, analyzing, duplicates, generating, cleaning, completed) with counts/current path where available, emitted from real library progress hooks; cancel sets a cancellation token checked by archive extraction, discovery and batch parsing.
- Report paths keep original relative paths; no temp path is displayed or embedded in findings. Temporary workspace cleanup is explicit before reporting completion.

### Large repositories, memory and cache
- Add bounded streaming scan path (new API while preserving existing `plan_scan`/`finish_scan` for compatibility) that discovers metadata without loading bytes, reads and parses files in memory-budgeted batches, releases raw source after extracting compact facts/lexical indexes, and merges parsed facts deterministically.
- Parallelize file reads inside bounded batches with configurable worker threads; preserve per-file panic isolation and deterministic output ordering.
- Add progress + cancellation hooks in discovery, archive extraction, batch parsing and rule stages.
- Add persistent content-addressed report cache keyed by tool version, settings fingerprint, generated mode, archive identity/content hash or working-tree content hashes; validate cache entries, bound cache size, atomic writes; document that a changed project triggers full reanalysis (whole-report cache, not per-file incremental parse cache) unless time permits a finer-grained cache.

### Generated/minified classification
- Classify source files as Authored, Generated, Minified, Bundled or ThirdParty using filename, directory, generated markers, line-length distribution, whitespace ratio, token density, source-map references and bundle markers.
- `generated_mode = "exclude" | "separate" | "include"` (default exclude). Exclude removes generated/third-party code from rules/health while reporting counts/reasons; separate reports findings without letting generated code affect the main health score; include treats them as normal source. Local `.map` files are read only if inside the workspace and bounded; remote source maps are never fetched.

### Project boundaries and reports
- Add a project model detecting roots from Cargo, npm/pnpm/Yarn workspaces, Nx/Turbo, Go, Python, Maven/Gradle, Composer, .NET, CMake and Flutter/pubspec manifests plus nested standalone manifests.
- Assign analyzed files to the nearest project root; scope duplicate detection groups per project (same project or explicit shared library boundary) and expose per-project file/language/finding counts and independent health scores plus an aggregated repository score.
- Add additive optional report fields (`projects`, `generated_summary`, `scan_stats`/coverage ratios) with a schema update while keeping `schema_version` compatible; keep existing fields/CLI behaviours.
- Update dashboard with module/project selector, language filters, coverage/skip/failure details, source-class badges, and bounded rendering for large report data.

### Languages and structural formats
- Extend language detection/inventory and encoding support (UTF-8, UTF-8 BOM, UTF-16 LE/BE with/without BOM, Latin-1/Windows-1252 fallback reported explicitly).
- Add structural support for JSON, YAML, TOML, XML, Dockerfile, Markdown and HTML/CSS/SCSS/SQL/Vue/Svelte, including embedded JS/TS script extraction where safely feasible. Add Tree-sitter-backed support for additional languages where feasible within build/time constraints; report every other requested language as detected-but-structurally-only or unsupported with an explicit capability matrix. No extension-only claims of full support.

### AI for large projects and desktop UX
- Add scope selectors (`--ai-module`, `--ai-language`, project filter) and dashboard module/language selection for findings/context; aggregate duplicate findings and prioritize introduced/high-severity findings; keep preview/consent/redaction and gateway contract unchanged. Do not reintroduce fixed 45-second timeout or fixed `max_tokens`.
- Dashboard/desktop retain visual identity and bilingual UI; desktop adds three explicit selection options (Open Folder, Open Archive, Drag & Drop) with Persian labels, archive preview, progress, cancel and error states.

## 5. Verification plan and honest limits

- Unit/integration tests for archive formats, security attacks, nested archives, Unicode/Persian/long paths, duplicate entries, encrypted/corrupt archives, cleanup, CLI/MCP/desktop parity.
- Synthetic benchmark repositories at 1k/10k/50k/100k files (and generated multilingual/monorepo variants), measuring wall time, peak working set where available, throughput, cache hit/miss and duplicate-rule scaling, comparing the baseline 0.3.0 binary with 0.4.0 on the same machine.
- Accuracy validation against labelled fixtures and optional external tools when installed; never fabricate metrics.
- Native desktop interactive testing requires a working Tauri/WebView2 build environment and a GUI session. If the build toolchain or interactive platform is unavailable, this report must state the exact blocker and mark those native checks unverified while still running Rust integration tests and Playwright frontend tests with Tauri IPC/event mocks.

## 6. Implementation outcome (0.4.0)

This section was added after implementation; sections 1-5 are the pre-implementation audit.

| Planned area | Outcome in 0.4.0 |
| --- | --- |
| Archive subsystem | Implemented in `src/archive.rs` with signature detection, private workspace, budgets, duplicate first-wins raw ZIP filtering, links/special entries, encryption, nesting, cleanup, CLI/MCP/desktop integration. Tests: `tests/archives.rs`, MCP archive test, desktop tests. |
| Desktop archive workflow | Implemented with new commands and UI, preview, real progress, cancel, bilingual errors and cleanup. Native verification result is recorded in `IMPLEMENTATION_STATUS.md`. |
| Streaming/large repositories | Implemented for scan (CLI, MCP, desktop, archive): metadata-only candidate discovery, bounded parallel batches, fixed 256-file cap, batch stats, progress/cancel. Parsed compact facts and Rust lexical source remain retained; `diff` base snapshots remain eager. |
| Persistent cache | Whole-report content-addressed cache with validation, atomic writes and bounded pruning, plus the incoming snapshot's bounded per-file syntax cache (default 128 MiB slots) reused on report cache misses. Scope, ignore and language settings are part of the report cache key. |
| Generated classification and modes | Implemented with filename/directory/marker/source-map/bundle/line-profile heuristics and three modes plus `generated_summary`. |
| Project/monorepo model | Implemented with manifest/workspace detection across ecosystems, nearest-root assignment, project-scoped DUP001, per-project health and coverage gating. |
| Languages and encodings | Embedded Vue/Svelte/HTML script extraction, JSON/TOML validation, bounded structural checks/inventory, UTF-16 LE/BE and UTF-8 BOM, plus tree-sitter AST complexity/duplicate adapters for C, C++, C#, PHP, Ruby, Kotlin, Swift, Dart, Lua, Scala, Shell and PowerShell. These twelve adapters do not claim dead-code or dependency rules. Latin-1/Windows-1252 fallback is not implemented; details in `LANGUAGE_SUPPORT.md`. |
| Dashboard | Implemented project cards/filter, coverage panel, generated-source badges, and local-only AI scope controls. The report data is still one embedded JSON document for `file://` use; DOM rendering is bounded. |
| AI large-project scoping | Implemented local-only `--ai-project`, `--ai-language`, `--ai-module`, scoped counts, prioritized selection and DUP001 aggregation plus dashboard controls. Gateway contract remains compatible (language label set expanded); no fixed timeout or token cap was reintroduced. |
| Reports and verification | `PERFORMANCE_REPORT.md`, `ACCURACY_REPORT.md`, `SECURITY_REVIEW.md`, `LANGUAGE_SUPPORT.md`, `IMPLEMENTATION_STATUS.md` and `docs/release-v0.4.0.md` record actual measured/observed results and unverified items. |

### Completion pass outcome

| Follow-up area | Outcome |
| --- | --- |
| 1. AI chat redesign | New standalone `src/dashboard/chat.js` chat workspace (six quick actions, multi-turn streaming, Markdown/code, stop/regenerate/copy, opt-in local history, automatic context, advanced scope/limits, preview dialog with per-send consent); gateway `chat` level streams provider deltas over SSE with fallback and reasoning stripping. Old level-menu panel removed from the UI while CLI legacy levels remain. |
| 2. Smart scope | New `src/scope.rs` classifies tests, fixtures, benchmarks, samples, third-party trees and generated HTML reports; smart/full/custom modes in CLI, config, desktop and dashboard scope panel; exclusions stay visible in `report.scope` and do not harm coverage. |
| 3. Analysis engine | `src/framework.rs` adds framework route entry roots and project labels; finding confidence/issue-quality badges, advanced filters, code snippets and ignore selectors. External tool comparison remains unavailable here. |
| 4. Language support | Seven new tree-sitter AST adapters (Kotlin, Swift, Dart, Lua, Scala, Shell, PowerShell) complete function complexity/duplicate coverage alongside C/C++/C#/PHP/Ruby; capability matrix and docs state dead/dependency limits honestly. |
| 5. Large-project performance | Per-file syntax cache and report cache key updates, ETA/throughput events, elapsed/rate stats, bounded dashboard panels, desktop memory/thread controls, and large-scale run evidence recorded in status/performance reports. |
| 6. Desktop and dashboard | Dark mode, recent reports/history, real health trend, file tree, language share, snippets, multi-select, comparison panel, scope panel, print/PDF styling, summary Markdown/full JSON export, desktop history command, ETA/speed and scan controls. |
| 7. Non-Git comparison | New `src/compare.rs` and `vibelint compare` for folders/archives, Mode::Compare report model, renderers, dashboard comparison panel and archive workspace cleanup. |
| 8. Release readiness | New `src/readiness.rs` and `vibelint readiness` producing scored checklists, secret/env/ignore/dependency checks, optional local advisory matching, bounded file scanning and HTML/JSON/Markdown/text output. |
