# VibeLint 0.4.0 Accuracy Report

Date: 2026-12-21

This report records accuracy checks actually executed for 0.4.0. It does not invent metrics or claim production accuracy from small fixtures.

## 1. Labelled corpus and holdout parity

The repository's labelled accuracy fixtures (`bench/accuracy/corpus` and `bench/accuracy/holdout`, four language projects each: Python, Go, Java, JavaScript/TypeScript) were scanned with the 0.4.0 release binary. `scripts/accuracy_v04.py` normalized 0.4.0 findings to the same function/file/clone-pair identities as the frozen 0.3.0 evaluation and compared complete prediction sets.

Result (`bench/accuracy/results-v0.4.0-compat.json`):

- `vibelint 0.4.0`
- `all_predictions_match_0_3_0: true` for all 8 language fixtures and all rule families present.
- No regression or new false positive was introduced in the full-adapter families on these fixtures.
- Because predictions are identical, the oracle precision/recall/F1 below are the frozen reviewed 0.3.0 values from `bench/accuracy/results/*/metrics.json`, not recomputed against different predictions.
- The original external-tool comparison harness was **not** rerun: pinned external tools (Vulture, Radon, Ruff, gocyclo, Staticcheck, PMD, ESLint, jscpd, Knip) are not installed in this build environment. This report therefore verifies VibeLint 0.4.0 parity against the reviewed labels and frozen VibeLint predictions, not new external-tool comparisons.

| Dataset | Language | Family | TP / FP / FN | Precision | Recall | F1 | Labeled positives | Labeled negatives |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| corpus | go | clones | 5 / 0 / 0 | 1.0 | 1.0 | 1.0 | 5 | 50 |
| corpus | go | complexity | 1 / 0 / 0 | 1.0 | 1.0 | 1.0 | 1 | 34 |
| corpus | go | dead_functions | 3 / 0 / 0 | 1.0 | 1.0 | 1.0 | 3 | 7 |
| corpus | java | clones | 5 / 0 / 0 | 1.0 | 1.0 | 1.0 | 5 | 50 |
| corpus | java | complexity | 1 / 0 / 0 | 1.0 | 1.0 | 1.0 | 1 | 32 |
| corpus | java | dead_functions | 2 / 0 / 0 | 1.0 | 1.0 | 1.0 | 2 | 2 |
| corpus | javascript | clones | 5 / 0 / 0 | 1.0 | 1.0 | 1.0 | 5 | 50 |
| corpus | javascript | complexity | 1 / 0 / 0 | 1.0 | 1.0 | 1.0 | 1 | 27 |
| corpus | javascript | dead_files | 2 / 0 / 0 | 1.0 | 1.0 | 1.0 | 2 | 0 |
| corpus | javascript | dead_functions | 2 / 0 / 0 | 1.0 | 1.0 | 1.0 | 2 | 4 |
| corpus | python | clones | 5 / 0 / 0 | 1.0 | 1.0 | 1.0 | 5 | 50 |
| corpus | python | complexity | 1 / 0 / 0 | 1.0 | 1.0 | 1.0 | 1 | 36 |
| corpus | python | dead_functions | 3 / 0 / 0 | 1.0 | 1.0 | 1.0 | 3 | 5 |
| holdout | go | clones | 4 / 0 / 0 | 1.0 | 1.0 | 1.0 | 4 | 11 |
| holdout | go | complexity | 1 / 0 / 0 | 1.0 | 1.0 | 1.0 | 1 | 20 |
| holdout | go | dead_functions | 3 / 0 / 0 | 1.0 | 1.0 | 1.0 | 3 | 7 |
| holdout | java | clones | 4 / 0 / 0 | 1.0 | 1.0 | 1.0 | 4 | 17 |
| holdout | java | complexity | 1 / 0 / 0 | 1.0 | 1.0 | 1.0 | 1 | 17 |
| holdout | java | dead_functions | 2 / 0 / 0 | 1.0 | 1.0 | 1.0 | 2 | 2 |
| holdout | javascript | clones | 4 / 0 / 0 | 1.0 | 1.0 | 1.0 | 4 | 32 |
| holdout | javascript | complexity | 1 / 0 / 0 | 1.0 | 1.0 | 1.0 | 1 | 20 |
| holdout | javascript | dead_files | 2 / 0 / 0 | 1.0 | 1.0 | 1.0 | 2 | 0 |
| holdout | javascript | dead_functions | 0 / 0 / 0 | n/a | n/a | n/a | 0 | 0 |
| holdout | python | clones | 4 / 0 / 0 | 1.0 | 1.0 | 1.0 | 4 | 32 |
| holdout | python | complexity | 1 / 0 / 0 | 1.0 | 1.0 | 1.0 | 1 | 4 |
| holdout | python | dead_functions | 3 / 0 / 0 | 1.0 | 1.0 | 1.0 | 3 | 5 |

These are small synthetic developer checks with reviewed labels. They are not evidence of production-wide accuracy. The existing caveats in `docs/accuracy.md` still apply (threshold boundaries, clone normalization, unreachable/dynamic taint, language-specific eligibility).

## 2. Archive parity

`scripts/accuracy_v04.py` also zipped the Python corpus fixture under a single top-level directory and scanned it directly as an archive:

- ZIP exit code: 0
- Findings identical to the equivalent extracted folder scan: **true**
- Analyzed files folder / ZIP: 9 / 9
- Failed files in ZIP: 0
- Temporary workspace path leaked into report: **false**

Larger archive/folder parity is covered by `tests/archives.rs::folder_and_zip_report_findings_health_and_paths_match` (findings, health score, analyzed count, languages all equal) and `tests/desktop.rs::desktop_inspects_and_analyzes_archives_with_cleanup_and_parity`.

## 3. New 0.4.0 behavior checks (constructed fixtures)

These are deterministic regression/acceptance checks, not statistical precision/recall claims.

| Behavior | Test | Observed result |
| --- | --- | --- |
| Monorepo boundaries and independent health | `tests/languages_monorepo.rs::monorepo_projects_have_independent_health_and_scoped_duplicates` | Package roots `@acme/a` and `@acme/b` each scored independently; no DUP001 group contained paths from two projects; Go/Python/Rust project roots and names detected (`acme-py`, `acme-core`). |
| Duplicate scoping per project | Same test | Every DUP001 group's primary and related paths fell in exactly one project. |
| Generated modes | `generated_mode_exclude_separate_and_include_behave_as_documented` | Exclude removed minified/generated files and reported them in coverage; separate tagged generated findings with `source-class` and kept authored health at 100; include untagged generated findings and lowered health; `generated_mode` config and CLI override both worked. |
| Content-based minified detection | Same test plus regression discovered during benchmark fixture work | A one-huge-line authored main file is not classified minified; dense one-line bundle and `.min.js` files are. The initial too-aggressive `max_line >= 1000` rule was tightened after a false positive was observed on a benchmark fixture. |
| Embedded Vue/Svelte/HTML scripts | `embedded_vue_svelte_html_and_structural_inventory_work` | Vue DEAD002 reported at original line 5; HTML inline function reported at its original file; JSON script blocks, templates and styles were not parsed as JS; coverage languages included vue/svelte/html. |
| Structural/inventory honesty | Same test | JSON/TOML/XML/CSS/YAML/Markdown/SQL/Dockerfile files were inventoried or checked with bounded validation; invalid JSON produced a bounded warning with `failed: 0`. C and Kotlin files were analyzed by their syntax adapters (`coverage.languages` included `c` and `kotlin`) and their trivial functions produced no rule findings. |
| Encodings | `utf16_utf8_bom_and_no_bom_encodings_are_decoded` | UTF-16LE BOM, UTF-16BE BOM and UTF-8 BOM files analyzed without failure, with encoding diagnostics; UTF-16 findings preserved original line 1. Malformed unpaired surrogate files still fail as `invalid-encoding` in `tests/health_score.rs`. |
| Streaming determinism | `streaming_reports_are_deterministic_across_threads` | 272 candidates, 271 analyzed TS files, at least 2 batches with 8 MiB budget, report stdout byte-identical for `--threads 1` and `--threads 4`, no DEAD001 because all modules were reachable. |
| Cache correctness | `persistent_cache_hits_on_unchanged_content_and_invalidates_on_change` | Second unchanged run returned byte-identical JSON without rewriting the cache file; editing a file produced a new cache entry and changed findings; `--no-cache` neither read nor wrote cache. |
| Coverage-aware health | `coverage_aware_health_marks_low_coverage_partial` | 20 excluded `dist` files with 1 analyzed file gave `partial`, provisional score capped at 94, `coverage_ratio < 0.5`, Low coverage note; include mode restored full coverage. |
| AI scope and aggregation | `tests/ai_scope.rs`, `ai::tests::review_scope_filters_locally_and_aggregates_duplicate_findings` | Scoped summary counts and findings payloads reflected only selected project/module/language; scope not in wire payload; paths redacted in payload line; empty scope sent nothing; identical DUP001 payloads collapsed to one representative with `[aggregated: 2 ...]` while total stayed 2. |
| MCP parity | `tests/mcp_server.rs::scan_accepts_archives_inside_root_and_rejects_diff_archive` | MCP scan findings equal CLI JSON findings for the same ZIP; second call hit session cache; archive diff returned `archive-no-git`; RAR returned `unsupported-archive`; path escape rejected. |
| Desktop parity | `tests/desktop.rs`, `scripts/web-tests/desktop.mjs` | Archive and folder desktop scans matched in analyzed/failed/findings/health score; embedded report data matched; no temp path in HTML; frontend tests passed. |

## 4. Completion pass checks (v0.4.0 pre-release)

The following deterministic checks were added on top of the labelled baseline report. They are constructed acceptance tests, not claims of broad precision or recall.

| Area | Test | Observed result |
| --- | --- | --- |
| Scope modes and exclusions | `tests/new_features.rs::smart_full_and_custom_scope_keep_excluded_files_visible` | Smart mode reported tests, benchmarks, fixtures, samples and generated HTML report groups; excluded paths stayed visible, no test path produced findings, scope exclusions did not count as failures; full mode analyzed more files and included test findings; custom include and language filters narrowed results as selected. |
| Ignore selectors | `ignored_findings_are_suppressed_by_rule_path_and_id_selector` | Rule ID, `RULE:path` and finding ID selectors suppressed the intended finding only; unrelated findings remained; an `ignored-findings` diagnostic was recorded. |
| Folder/archive comparison parity | `compare_folders_and_archives_without_git_reports_deltas_and_changes` | Folder and ZIP snapshot comparisons agreed on new/fixed/remaining findings, changed file count, finding count and absence of temporary paths; added/removed/changed paths and resolved duplicates were reported. |
| Release readiness | `release_readiness_reports_secrets_hygiene_and_local_advisory_matches` | High-confidence token, `.env`, generated artifact and local advisory match were found; blocked status exited 1; all nine checks rendered in JSON and HTML. |
| New language adapters | `new_language_adapters_extract_complexity_and_duplicates_without_unsupported_files` | C, C++, C#, PHP, Ruby, Kotlin, Swift, Dart, Lua, Scala, Shell and PowerShell each produced CPLX001 for an 11-branch function, zero failed/unsupported source files, and a Kotlin DUP001 group across two files. |
| Framework entry roots | `framework_route_files_become_reachability_roots` | Next.js `pages/index.tsx` and its imported component were treated as reachable, an unreferenced component remained DEAD001, and the project reported the Next.js framework label. |
| Scope cache invalidation | `config_scan_mode_and_ignores_participate_in_cache_keys` | Smart and full scans of the same project produced different scopes, analyzed counts and distinct cache entries. |
| Chat UI and streaming | `scripts/web-tests/chat.mjs` | Mocked gateway streaming verified exact preview/request equality, fresh consent per send/regenerate, conversation history, markdown and syntax-highlighted code blocks, copy answer/code, hostile HTML as text, stop, error retry, redacted snippets, snippet toggle, opt-in persistence, finding selection, RTL, mobile 360px no overflow, dark mode, summary export, comparison panel and offline `file://` behavior. |
| Gateway chat protocol | `gateway/test.mjs` (30 tests) | Strict chat validation, context/history forwarding, SSE delta assembly with reasoning-tag stripping, fallback before first byte, mid-stream secret refusal and existing level regressions all passed. |

## 5. Known accuracy limits and false-positive/false-negative controls

- Generated/minified heuristics are bounded and deliberately conservative after narrowing the line-length rule. `generated_mode = "separate"` makes any heuristic mistake visible in tagged findings instead of silently deleting or over-weighting code; `exclude` reports skipped generated entries in coverage.
- Structural syntax checks are warnings and do not fail the scan; JSON/TOML use real parsers, while YAML/XML/CSS/SQL/Dockerfile checks are bounded and not full validators. No rule findings are produced for structural formats.
- Vue/Svelte/HTML analysis covers inline `<script>` blocks only; template expressions, styles and external scripts are not analyzed, and script imports may need explicit entries.
- Monorepo duplicate scoping prevents cross-project false duplicate groups. Language-specific dead/dependency rules retain their existing conservative taint/suppression behavior; those were not loosened in 0.4.0.
- Archive extraction correctness depends on format decoders (`zip`, `tar`, `flate2`, `bzip2`, `xz2`, `zstd`, `sevenz-rust2`) and the tested safety checks documented in `SECURITY_REVIEW.md`.
- AI review output can be inaccurate; it remains opt-in with preview and consent, and no AI suggestion is treated as ground truth. Chat context selection and streaming do not change deterministic rule results.
- The twelve syntax adapters (C, C++, C#, PHP, Ruby, Kotlin, Swift, Dart, Lua, Scala, Shell, PowerShell) were verified on constructed complexity/duplicate fixtures only; no external comparator was run for them and they make no dead-code or dependency claims. The frozen labelled baseline metrics were not recomputed for new language rules.
- Release readiness secret detection and advisory matching are heuristic and depend on the supplied local advisory database; they are not a substitute for dedicated secret scanning or a maintained vulnerability database.
