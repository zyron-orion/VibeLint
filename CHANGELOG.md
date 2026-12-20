# Changelog

All notable changes to VibeLint are documented in this file. The format follows Keep a Changelog
and the project uses semantic versioning for its CLI, JSON schema, rule IDs and health score
algorithm (`health.algorithm_version`).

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
