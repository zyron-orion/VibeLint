# VibeLint 0.4.0 Security Review

Date: 2026-12-21

Scope: archive ingestion, streaming scan/caching, language extraction, monorepo scoping, MCP, optional AI scope controls, AI gateway changes and the Tauri desktop workflow. This review reflects the code in this source archive and tests actually run in the build environment; unverified items are listed at the end.

## 1. Summary of controls

| Area | Control | Verification |
| --- | --- | --- |
| Archive detection | Signature first; extension only used to classify generic files for desktop/CLI errors | `tests/archives.rs` (ZIP without zip extension, RAR, encrypted 7z, corrupted ZIP) |
| Archive paths | Reject absolute, drive/UNC, `..`, colon/ADS, control chars, trailing dot/space, Windows reserved device names, over-long segments/paths | `gzip_slip_and_windows_reserved_names_are_always_rejected_by_normalizer`, `zip_slip_absolute_drive_reserved_and_traversal_paths_are_rejected` |
| Archive links/special entries | Symlink, hardlink, FIFO, device and anti-item entries skipped with diagnostics; never materialized | `duplicate_entries_keep_first_occurrence_and_zip_symlinks_are_skipped`, `tar_links_hardlinks_and_special_files_are_skipped` |
| Duplicate entries | First occurrence kept; later duplicates skipped. ZIP raw central directory is filtered before the IndexMap-based ZIP reader can replace earlier names | `duplicate_entries_keep_first_occurrence_and_zip_symlinks_are_skipped` |
| Encryption | ZIP encryption flag, 7z AES/header encryption and password-required archives rejected before extraction | `encrypted_and_corrupted_archives_fail_cleanly`, `desktop_reports_archive_errors_and_supports_cancellation` |
| Resource budgets | Entry count, total streamed payload bytes, per-entry bytes, actual compression ratio, nesting depth, 7z memory and path length enforced from operator-controlled limits only | `resource_limits_cover_entries_bytes_file_size_ratio_and_paths`, `nested_archives_follow_depth_and_share_budgets`, `gzip_single_stream_limit_and_name_handling` |
| Temporary storage | Private `tempfile::TempDir`, owned by `ArchiveWorkspace`, explicit cleanup plus Drop cleanup, conversion of skipped paths after root unwrapping, no temp paths in reports/progress | `cancellation_and_cleanup_remove_private_workspaces`, `folder_and_zip_report_findings_health_and_paths_match` (`!report.contains("vibelint-archive-")`), desktop custom-temp cleanup tests |
| Archive limits vs config | `vibelint.toml` has `deny_unknown_fields`; archive limits are never read from project config, only CLI flags/environment | `archive_limits_are_not_loaded_from_project_config`, `src/archive.rs` |
| MCP confinement | Fixed canonical root; relative paths only; no `..`, drive, `.git` or symlink escapes; archives must be inside the fixed root; archive diff returns `archive-no-git` | `tests/mcp_server.rs` including `scan_accepts_archives_inside_root_and_rejects_diff_archive` |
| Persistent cache | Content-hash key includes tool/schema version, settings, filter, memory budget, root name, discovery metadata and content hashes of all candidates; load validates envelope format/version/key, tool/schema version, scan mode and absence of roast; bounded entry/byte pruning; atomic write; Unix dir 0700/file 0600 | `src/cache.rs` unit tests, `persistent_cache_hits_on_unchanged_content_and_invalidates_on_change`, `cache_key_includes_the_project_root_name` |
| AI privacy | Local preview before send, explicit consent (`--ai-confirm` or checkbox), server-side provider config, no API keys/provider/model from clients, redaction, path/symbol stripping, opaque gateway errors, origin allowlist, quotas, reasoning stripping | `src/ai.rs` unit tests, `tests/ai_scope.rs`, `gateway/test.mjs` (30 tests) |
| AI scope | `--ai-project`, `--ai-language`, `--ai-module` are local filters only; traversal rejected; scope text appears only in the local preview; no paths added to the payload; unknown scope sends nothing | `tests/ai_scope.rs`, `review_scope_filters_locally_and_aggregates_duplicate_findings` |
| AI timeout/token limit | No fixed 45-second provider deadline and no fixed model output-token cap were reintroduced; output follows provider defaults; quotas remain the cost control | `gateway/test.mjs`: `no application deadline and no fallback after caller cancellation`, `large replies survive fallback without client or gateway token limits` |
| Desktop surface | Tauri capabilities unchanged (only event listen/unlisten); CSP local-only; metadata rendered with textContent; picker filters are hints with signature validation; stable error codes; cancelled/error jobs leave previous report unchanged | `scripts/web-tests/desktop.mjs`, `tests/desktop.rs` |
| HTML report | Self-contained CSP, escaped embedded JSON, DOM text rendering, no external fonts/scripts; offline `file://` load tested | `tests/html_report.rs`, Playwright dashboard checks |

## 2. Archive security details

### 2.1 ZIP duplicate handling

The `zip` crate stores central-directory entries in an index map keyed by name, so a later duplicate silently replaces the earlier entry. VibeLint therefore parses the raw ZIP/ZIP64 central directory (`parse_zip_central`), validates every raw name (including entries that will later be skipped as duplicates), marks duplicates, and, when duplicates exist, writes a private staging copy containing only the first occurrence of each path. Compressed bytes are copied verbatim; central-directory entries are rebuilt with corrected local offsets, ZIP64 extra fields when needed and both classic/ZIP64 end records. The staging file is removed on drop. All resource checks still run on the extracted stream.

Limits of this control: duplicate staging is tested for standard ZIP archives. ZIP64 central-directory offset rewriting is implemented, but no test creates a >4 GiB duplicate-entry ZIP64 archive in this environment. The central directory read is capped at 512 MiB and 10,000,000 declared entries before allocation.

### 2.2 Budgets

- Budgets are checked while streaming chunks to a private destination; declared header sizes are untrusted.
- Per-entry, total byte and expansion-ratio checks use actual bytes written. The stream decoder also has a compressed-size × ratio + 16 MiB allowance so tar headers cannot bypass the budget; actual payload bytes remain bounded by the stricter ratio check without the allowance.
- `create_new` prevents overwrite of existing extracted files; a path collision returns `Unsafe` or is skipped with diagnostics.
- RAR is never decompressed. Standalone bzip2/xz/zstd (not TAR) are rejected. GZIP is treated as a single-file stream and limited by the same file/total/ratio budgets.
- On Windows, extraction uses extended-length (`\\?\`) paths built only after segment validation; absolute paths and prefixes cannot enter `fs_join_extended`.

### 2.3 Workspace lifecycle

- `open_workspace` creates a private temporary directory under `tempfile::tempdir_in` (OS temp or `VIBELINT_ARCHIVE_TEMP_DIR`), with mode 0700 on Unix.
- On success, failure, cancellation or panic unwind, `TempDir` removes the tree. Successful CLI/MCP/desktop paths call explicit `cleanup()` before report completion. Desktop also verifies cleanup failure and reports `cleanup` without replacing the previous report.
- Only the extracted root is passed to the scanner; all report paths are workspace-relative. `coverage.unsupported` paths from archive skips are stripped of the unwrapped top-level root before reporting.

## 3. Streaming, cache and resource safety

The follow-up CLI and desktop changes also store compressed syntax facts under `syntax-v1`. These may contain identifiers, literals, paths and reversible token data. Treat this directory as private source material. Use `VIBELINT_NO_CACHE=1` before starting the app or `--no-cache` for CLI scans on sensitive projects. This disables future cache access and does not erase older files. The digest detects mismatches and accidental corruption. Use a trusted cache directory because the digest does not authenticate other local writers.

- Discovery collects candidate metadata without reading bytes. Reads, classification and parsing happen in parallel per batch; raw bytes and decoded text are dropped after each batch. The batch byte budget is operator-selectable (`--memory-mb` or `VIBELINT_MEMORY_MB`, 8-4096 MiB, default 64 MiB) and a fixed 256-file cap keeps batch boundaries independent of worker count.
- Residual memory is not zero: compact parsed facts for all files are retained for cross-file resolution/rules, and Rust source strings are retained for lexical macro/attribute scans. Very large repositories can therefore exceed the batch budget in retained facts; see `PERFORMANCE_REPORT.md` for measured peak working sets and limits.
- Content hashing streams each file in 64 KiB chunks in parallel; oversized files are represented by a size marker and never read. Persistent cache reads validate the full envelope and never deserialize into the Rust report without checking version, schema, mode and key. Invalid or corrupt entries are treated as misses.
- Cache entries may contain findings, paths and evidence; they are local-only files under the user cache directory. Unix permissions are 0700/0600; on Windows they inherit the user profile ACL. Users who consider reports sensitive should disable or clear the cache (`VIBELINT_NO_CACHE=1`, `VIBELINT_CACHE_DIR`).
- Duplicate detection is not quadratic: functions are grouped in a `BTreeMap` keyed by `(language family, project root, canonical hash)`, then verified by exact canonical string equality. No all-pairs comparison exists. Generated/minified bundles are excluded by default or isolated by mode.

## 4. AI review and gateway

- Client wire schema is unchanged in 0.4.0. Scope selectors do not add fields to the payload. `DUP001` aggregation only changes the local selection/representative evidence string inside the existing `findings` array.
- The gateway `LANGUAGES` set was expanded only to accept the new local preview language labels (for example `vue`, `rust`, `json`); unknown values are still rejected by strict validation. No new user-controlled fields were added to request schemas.
- Redaction and blocked-path behavior in `src/ai.rs` are unchanged, including long tokens, PEM blocks, camelCase secret identifiers, URL userinfo and Windows reserved credential names. Context review still refuses credential-like paths and reads only files inside the scan root under a size cap.
- Gateway tests confirm 26/26 pass, including origin allowlist, unfinished reply suppression, no application deadline, no fallback after caller cancellation, quota reservation behavior and large replies surviving fallback without client/gateway token limits.
- The desktop launcher never calls the AI path; AI review exists only in the generated offline dashboard with explicit consent.

### 4.1 Chat workspace and streaming gateway

- The gateway adds a strict `chat` level with exact keys (`level`, `lang`, `mode`, `messages`, `context`, `action`, `stream`), 1 to 12 messages, 4,000 characters per message, at most 12 sanitized findings and at most 3 redacted snippets. Existing summary/findings/context schemas and quotas are unchanged. `gateway/test.mjs` now runs 30 tests including chat validation, history/context forwarding, SSE delta assembly, reasoning-tag stripping across chunks, fallback before first byte and mid-stream secret refusal.
- The dashboard chat makes no request on load or quick-action click. Every send, regeneration and finding action opens an exact JSON preview dialog and requires a fresh consent checkbox. The preview includes all conversation messages and snippets. Snippets are locally redacted for PEM blocks, provider token shapes, Bearer tokens, long tokens, credential assignments and URL userinfo; finding payloads omit paths. Client-side redaction is defense in depth and cannot guarantee removal of every secret, so the preview remains the final gate.
- Streaming deltas pass through reasoning-tag filtering and per-chunk sensitive-text checks; if a secret-like value or provider/model/private host appears in a delta, the gateway sends an error event and stops. Bytes already emitted cannot be retracted, which is a residual streaming risk; the provider is instructed not to emit secrets and outputs are rendered as untrusted Markdown text.
- Optional chat history is off by default. When enabled, messages are stored in `localStorage` under a report-scoped key (`vibelint.chat.v1.<fingerprint>`), can be exported as JSON, and are cleared by New chat. Users should clear or avoid history on shared machines. The summary export and full JSON download are generated locally from real report data.
- Tauri desktop history is stored locally as `history.json` in the app data directory with target paths, names, counts and scores, bounded to 20 entries and written atomically. It is never uploaded. The `scan_history` command is read-only.

### 4.2 Smart scope, comparison and readiness

- Smart/custom scope exclusions are policy decisions recorded in `report.scope` (bounded to 2,000 paths plus aggregate counts). They are not counted as failures or coverage loss. Explicit `--include` globs can add paths back; custom mode validates include, language and ignore selectors through the configuration parser.
- Ignore selectors suppress findings by rule ID, finding ID (`compute_id` after evidence annotation) or `RULE:path` prefix and emit an `ignored-findings` diagnostic. Ignore lists are part of the report cache key.
- `compare` accepts directories and archives, opens each archive in its own private `ArchiveWorkspace` with the same operator limits, uses content hashes only on candidate files inside each snapshot, rejects parent traversal in paths, and cleans both workspaces on success and error. Reports contain snapshot labels and relative paths, never temporary extraction paths. `compare` output follows the existing no-overwrite, atomic output rule and allows a new file outside the snapshots like archive scans.
- `readiness` walks files without following symlinks, skips dependency/build directories, caps scanning at 20,000 files and 1 MB per file for text checks, and never executes project code. Secret detection is pattern-based and explicitly not proof that no secret exists. `.env` files trigger release-hygiene findings; their contents are not fed to the generic source secret scan. A gitignored `.env` produces a warning, while a non-ignored `.env` or private key marks the report blocked. Advisory matching only runs with a supplied local JSON database (`--advisory-db`) and reports `not_checked` otherwise.

### 4.3 New language parsers

- Seven new tree-sitter grammars (Kotlin, Swift, Dart, Lua, Scala, Bash, PowerShell) parse untrusted source in Rust with existing file size caps, panic isolation, cancellation checks and bounded recursion via explicit stacks. Parsing failures produce syntax diagnostics and partial exit status; no code is executed. New crates increase binary size and parser attack surface, so dependency updates should follow normal supply-chain review.

## 5. MCP

- Archive paths are resolved through the same root confinement as directories: raw path validation, component validation, canonicalization and root prefix check before archive signature inspection.
- Raw archive entries are normalized inside the archive workspace; unsafe membership never reaches MCP output except as a sanitized `unsafe-archive` tool error.
- Cached MCP report IDs remain content-derived from the streaming cache key, category filter, relative path and tool version. Archive bytes and archive metadata diagnostics are part of the key, so changing archive contents or skipped entries changes the report ID.
- Tool schemas/docs are updated so agents know archive inputs are accepted and archives have no Git history.

## 6. Desktop

- Tauri commands are explicit and narrow: `choose_folder`, `choose_archive`, `inspect_target`, `analyze_target`, `cancel_scan`, `reopen`. The capability set remains `core:event:allow-listen`/`unlisten` only; no filesystem plugin is exposed to the webview.
- Selected paths come from native picker/drag-drop or `inspect_target`; scanned content never executes in the webview. Preview warnings/messages are inserted with `textContent`.
- Output is written atomically to the app-local-data path; the frontend never passes an arbitrary output path. The backend rejects relative targets, symlink targets and non-regular files where applicable.
- Picker filters (including RAR) are convenience only. RAR and unsupported formats return `archive-unsupported`; encrypted, unsafe, over-budget and corrupted archives return their own stable codes.
- Only one job can be active; `cancel_scan` can only cancel that job's token. Progress events carry relative paths only.
- Native verification in this environment: `cargo build --manifest-path desktop/Cargo.toml --locked -j 1` (GNU debug) succeeded, the app launched with WebView2 and rendered the bilingual UI, and clicking Open Folder opened the native `Select Folder` dialog. The native archive picker dialog/filter UI and real OS drag-and-drop were not automated natively; mocked Chromium and Rust tests cover their logic. See `IMPLEMENTATION_STATUS.md` for exact build details and limits.

## 7. Residual risks and honest limits

- **No native verification of every interactive desktop path.** The GNU native debug build, window, WebView2 rendering and the native Select Folder dialog were verified; the native archive picker dialog/filter UI, real OS drag-and-drop and full interactive scan/cancel were not automated natively. Rust scan-core tests and mocked Chromium frontend tests cover backend commands and UI logic. The status report records the exact outcome; a Windows release build should use MSVC in CI.
2. **Retained parsed facts** are not bounded by the batch memory budget; the budget bounds transient raw/decoded batch data. Token-level fact storage can still grow with file count.
3. **`vibelint diff` base snapshots remain eager.** Streaming batching applies to scan (including archives, CLI, MCP scan and desktop). Diff mode keeps the existing Git base snapshot behavior.
4. **Encrypted ZIP detection test** sets the ZIP encryption flag on a stored archive rather than exercising a real password-encrypted ZIP writer, because the bundled `zip` build does not include an encryption writer. The reader path rejects the flag before extraction; encrypted 7z is tested with a real encrypted archive.
5. **ZIP64 duplicate rewriting** is covered by code paths and ZIP64 single-entry/forced-ZIP64 format tests, not by a >4 GiB duplicate archive on this machine.
6. **Latin-1/Windows-1252** are not decoded; such files fail as invalid encoding with a diagnostic.
7. **Full YAML/XML/CSS/SQL/Dockerfile validation** is not claimed; checks are bounded as documented in `LANGUAGE_SUPPORT.md`.
8. **Dashboard embeds all findings in one JSON document.** DOM output is bounded (findings 40/page, projects 60 initially, coverage 150 entries, file tree 1500 paths, chat 12 findings and 3 snippets per request), but a very large report still requires the browser to parse the embedded JSON. This is a performance limit, not a code-execution risk; the JSON is escaped and rendered with text nodes.
9. **Structural format syntax checks are warnings only.** Malformed JSON/YAML/CSS does not make a scan partial; users should still validate those files with their normal tools.
10. **Chat streaming and local history.** Streaming checks each emitted chunk and stops on secret-like output, but cannot retract bytes already delivered. Opt-in `localStorage` chat history and desktop `history.json` can contain project paths, questions and model answers; clear them on shared machines. Readiness secret detection is heuristic and cannot prove absence of secrets. Chat model output can be wrong and is never presented as verified fact.
11. **External tools and deployment.** The pinned external accuracy analyzers are not installed here; the production AI gateway was tested with local mocks, not deployed or called against real providers. Permission was not granted to publish or deploy, so the gateway, release assets, desktop release build and site remain unpublished.
