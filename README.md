<a name="english"></a>
<p align="center" dir="ltr"><a href="#persian"><b>فارسی</b></a> &nbsp; · &nbsp; <a href="#english"><b>English</b></a></p>

<h1 align="center">VibeLint</h1>
<p align="center"><strong>Your AI writes code. Who cleans up the mess?</strong></p>
<p align="center"><a href="https://zyron-orion.github.io/VibeLint/?lang=en">Website</a> · <a href="https://zyron-orion.github.io/VibeLint/?lang=en#demo">Try five sample projects</a> · <a href="https://github.com/zyron-orion/VibeLint/releases/latest">Download</a> · <a href="docs/">Docs</a></p>

<p align="center">
  <a href="https://github.com/zyron-orion/VibeLint/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/zyron-orion/VibeLint?color=FF7A21&label=release"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-241B16"></a>
  <a href="https://github.com/zyron-orion/VibeLint/actions/workflows/ci.yml"><img alt="CI status" src="https://github.com/zyron-orion/VibeLint/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <img alt="Platforms: Linux, macOS, Windows" src="https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows-241B16">
  <img alt="Rust 1.97 or newer" src="https://img.shields.io/badge/Rust-1.97%2B-FF7A21?logo=rust&logoColor=white">
  <img alt="Offline by default" src="https://img.shields.io/badge/default-offline-241B16">
</p>

**Review what changed before you commit.** VibeLint is an offline Rust CLI that flags unused code, duplicate logic, complex functions and dependency issues. Check your edits against Git, inspect the evidence, then pass the findings to a coding agent. Your code stays on your machine during analysis.

```sh
vibelint diff . --base HEAD --format html -o changes.html
vibelint diff . --base HEAD --format prompt
```

Open `changes.html` locally. Use a fresh filename inside the project. Outside a Git repository, start with `vibelint scan .`.

> [Download VibeLint 0.5.0](https://github.com/zyron-orion/VibeLint/releases/tag/v0.5.0). Choose a `vibelint-desktop` archive for Windows, Linux or macOS to scan a folder or archive without a terminal. [Release notes](docs/release-v0.5.0.md)

[![English dashboard showing the health score and category breakdown](docs/dashboard.png)](https://zyron-orion.github.io/VibeLint/?lang=en#demo)

<details><summary>Watch a terminal scan</summary>

![Recorded scan of the multilingual sample](docs/assets/demo-terminal.gif)

</details>

## Quick start

**Prefer a desktop app?** Build the launcher from `desktop/` (or extract a published release archive), open `VibeLint.exe`, then choose **Open Folder**, **Open Archive** or drop a folder/archive on the window. Check the preview metadata and click **Analyze and build report**. The HTML dashboard opens automatically. [Desktop guide and build instructions](docs/desktop.md)

| I want to... | Command |
| --- | --- |
| Scan the current directory | `vibelint scan . --format compact` |
| Scan a ZIP/7z/TAR archive directly | `vibelint scan project.zip --format html -o report.html` |
| Scan a monorepo with per-project health | `vibelint scan . --format json` |
| Handle generated/minified code separately | `vibelint scan . --generated-mode separate` |
| Use smart scope (recommended) | `vibelint scan . --scan-mode smart` |
| Custom folders, languages or ignored rules | `vibelint scan . --scan-mode custom --include 'src/**' --ignore CPLX001` |
| Compare two folders or ZIPs without Git | `vibelint compare before.zip after.zip --format html -o compare.html` |
| Check release readiness and secrets | `vibelint readiness . --format text` |
| Time-box existing readiness findings | `vibelint readiness . --write-baseline readiness-baseline.json --expires 2027-03-31 --reason "Legacy release triage"` |
| Apply a readiness exception file | `vibelint readiness . --exceptions readiness-baseline.json --format json -o readiness.json` |
| Check a folder or ZIP before sharing it | `vibelint share ./my-project` |
| Export SARIF 2.1.0 for code scanning | `vibelint scan . --format sarif -o vibelint.sarif` |
| Set up config, workflow and hooks offline | `vibelint init . --github-workflow --hook pre-commit --dry-run` |
| Reuse the persistent content cache | `vibelint scan .` (second unchanged run skips parsing) |
| Generate an offline dashboard | `vibelint scan . --format html -o report.html` |
| Preview optional AI advice (counts only) | `vibelint scan . --ai` |
| Review sanitized findings with AI | `vibelint scan . --ai --ai-mode findings` |
| Explain one finding with a snippet | `vibelint scan . --ai --ai-mode context --ai-finding <id>` |
| Review changes before committing | `vibelint diff . --base HEAD --format html -o changes.html` |
| Prepare a prompt for a coding agent | `vibelint diff . --base HEAD --format prompt` |
| Gate CI on new issues | `vibelint diff . --base origin/main --fail-on medium --format json` |
| Get a roast in Persian | `vibelint scan . --roast --lang fa` |
| Export a share card | `vibelint scan . --card report.png --card-theme dark` |
| Export a README badge | `vibelint scan . --badge health.svg` |
| Expose VibeLint to a coding agent | `vibelint mcp --stdio --root /absolute/path/to/project` |

The HTML report is a single self-contained file. Open it in a browser; switch between **English** and **فارسی** in the header without losing filters or expanded evidence. Press `/` to search, click chart bars or rows to filter, click a finding to see evidence and the suggested next check. Download a PNG or SVG share card from the built-in studio. Everything offline works from `file://` with no server and no remote requests; optional AI review is the only feature that uses the network, and only after explicit confirmation.

## What's new in 0.5.0

- **Pre-share security check.** `vibelint share [PATH]` checks a folder or a supported archive before you send or upload it and prints a plain-language traffic light: green (nothing found), yellow (review first) or red (do not share yet, exit code 1). It lists the exact files and folders to remove and the exact files whose secrets must be cleaned and rotated, detects provider tokens, private key blocks, `.env` files, credential files, extra dependency/build/cache folders, temporary files, logs, nested archives and local databases, and never prints or stores a matched secret value. Output formats are `text`, `json`, `markdown` and offline `html`; `--lang fa` renders Persian right-to-left.
- **Readiness scanner accuracy.** Secret scanning no longer reports the same match twice when it crosses the 4096-byte read overlap on lines longer than 1 MiB. Files with unknown extensions are also classified by content (magic bytes, NUL bytes and control-byte ratio), so opaque binaries are skipped even without a known binary extension.
- **Time-boxed readiness exceptions.** Every readiness finding carries a stable `RF-...` fingerprint. `vibelint readiness PATH --exceptions FILE` applies waivers that each have a reason and an expiry date: waived findings leave the score and are listed explicitly, and expired exceptions reactivate automatically and count toward the score again. `--write-baseline FILE --expires YYYY-MM-DD --reason TEXT` writes an exception file for the current findings and never auto-waives high-confidence secrets.
- **SARIF 2.1.0 output.** `--format sarif` works for `scan`, `diff`, `compare` and `readiness`. Code rule IDs are the existing deterministic rule IDs, readiness reports use `VLB-SECRET`, `VLB-ENV`, `VLB-ARTIFACT`, `VLB-VULN` and `VLB-OTHER`, severities map high to `error`, medium to `warning` and the rest to `note`, artifact URIs are relative, and every result carries a stable fingerprint. Diff and compare reports mark `new`, `unchanged` and `absent` baseline states. Raw secret values and secret evidence are never written to SARIF.
- **Offline project bootstrap.** `vibelint init [PATH]` initializes an existing project directory (default `.`) with a starter `vibelint.toml` and, when requested, `.github/workflows/vibelint.yml` and `.githooks/pre-commit` or `pre-push`. It supports `--dry-run`, never overwrites existing files without `--force`, makes no network calls, and installs hooks into Git only after explicit confirmation (`--install-hooks` plus an interactive prompt or `--yes`).
- **MCP readiness and comparison tools.** Two new read-only tools, `vibelint_readiness` and `vibelint_compare`, join the four existing tools. Every input stays relative to the fixed root, archive limits, the 120-second timeout and the two-job concurrency bound are shared, and archive workspaces are cleaned up. Readiness reports use a separate cache with the same four-report and 32 MiB limits; compare reports reuse the report cache and work with `vibelint_get_finding`.
- **GitHub Action compare mode and SARIF.** `mode: compare` compares `base-path` (an earlier folder or supported archive inside the repository) with `path`, reports added, removed, changed and fixed counts, and applies `fail-on` only to `introduced` findings. `format: sarif` writes `vibelint-report.sarif` in the action report directory (at the workspace root in compare mode), which can be uploaded to GitHub code scanning by an optional step.
- **Desktop.** Choose **Pre-share check**, select a folder or drop a supported archive, then click **Check before sharing**. The local check groups findings by what to clean, exclude from the shared copy or review. It changes no files, uploads nothing and adds no history entry. Green means nothing suspicious was found within the scan limits. It is not a security guarantee.
- **Compatibility.** `schema_version` stays `"1.0"` and `health.algorithm_version` stays `"1.0"`; readiness JSON adds optional `fingerprint`, `status`, `exception` and `exceptions` fields. Cards, badges, roast mode, chat and gateway behavior remain unchanged. The four existing MCP tools keep their contracts and two read-only tools are added. Offline stays the default, and there is still no fixed provider deadline or fixed model output-token cap.

## What's new in 0.4.0

- **Archive files are first-class inputs.** `vibelint scan ARCHIVE`, the MCP `vibelint_scan` tool and the desktop **Open Archive**/drag-and-drop flow accept ZIP/ZIP64, TAR, TAR.GZ/TGZ, TAR.XZ, TAR.BZ2, TAR.ZST, GZIP and 7Z. Formats are detected by signature. RAR is detected and rejected with a clear error. Extraction happens in a private temporary workspace with path-traversal, reserved-name, symlink/hardlink/special-entry, encryption, duplicate-entry, nesting and real streamed byte/ratio/entry/size budgets enforced before files are written. [Archive input and security guide](docs/archives.md)
- **Incremental parsing.** CLI and desktop scans reuse compressed parser facts for unchanged files when a full report misses the cache. Facts can contain names and literals from your code. Use `--no-cache` or set `VIBELINT_NO_CACHE=1` to disable both caches. The syntax cache uses separate slots of up to 8 KiB each, with a default maximum of 128 MiB of file content in addition to the report cache. Larger entries and slot collisions can require reparsing.
- **Desktop archive limits.** Choose 25,000 files / 256 MiB, 100,000 / 1 GiB (default) or 200,000 / 2 GiB before opening a large archive. Explicit environment limits take precedence.
- **Large-repository streaming scan.** Discovery is metadata-only; files are read, classified and parsed in parallel in bounded batches (64 MiB default, `--memory-mb` 8-4096) and raw/decoded text is dropped after each batch. Reports are deterministic across worker counts and include `scan_stats` (batch count, loaded bytes, budget, coverage ratios). A persistent content-addressed cache stores whole reports keyed by content hashes, settings and archive metadata; unchanged runs skip parsing and changed files automatically invalidate the key. `--no-cache`, `--cache-dir DIR`, `VIBELINT_CACHE_DIR` and `VIBELINT_NO_CACHE=1` control it.
- **Monorepos and per-project health.** Project roots come from Cargo, package.json/pnpm/turbo/nx workspaces, Go modules/workspaces, Python, Maven/Gradle, Composer, .NET, CMake, Dart, Ruby and Swift manifests. Findings are attributed to the nearest project, `DUP001` is scoped per project, and each `projects[]` entry has its own health score while top-level `health` remains the aggregate. Health is now coverage-aware: if fewer than 50% of discovered files were actually analyzed because files were excluded or skipped, the score becomes provisional and capped at 94 with an explicit note.
- **Generated/minified code modes.** `generated_mode = "exclude" | "separate" | "include"` (CLI `--generated-mode`) replaces unconditional filename/directory skipping. Content and filename classification recognizes authored, generated, minified, bundled and third-party files. `separate` tags generated findings with `source-class` evidence and excludes them from health; reports summarize counts in `generated_summary`.
- **Broader truthful language coverage.** Vue, Svelte and HTML inline scripts are analyzed with the JS/TS adapter on masked text while keeping original line/column numbers. JSON and TOML receive real syntax validation; XML, CSS/SCSS, YAML, Markdown, SQL, Dockerfile and build metadata get bounded structural checks and inventory. Tree-sitter AST adapters extract named functions and count complexity/duplicate bodies for C, C++, C#, PHP, Ruby, Kotlin, Swift, Dart, Lua, Scala, Shell and PowerShell; these twelve adapters do not claim dead-code or dependency inference. UTF-16 LE/BE with or without BOM is decoded alongside UTF-8 and UTF-8 BOM. See [LANGUAGE_SUPPORT.md](LANGUAGE_SUPPORT.md).
- **AI chat workspace instead of a level menu.** The dashboard opens a chat interface with six quick actions (smart analysis, fixes, prompt, performance, security, quality), free-form questions, conversation memory, streamed answers, safe Markdown with highlighted code blocks, stop and regenerate, copy answer/code, optional local history, Persian and English, automatic scoped context selection, advanced scope/limit settings, and an exact payload preview with explicit consent before every send. See [docs/ai.md](docs/ai.md).
- **Smart and custom scan scope.** `--scan-mode smart` separates tests, fixtures, benchmarks, samples, generated HTML reports and third-party trees from the main score while listing every group and excluded path in `report.scope`; scope exclusions do not lower coverage or mark a score partial. `full` analyzes everything; `custom` combines `--include` globs, `--language`, `--only` and `--ignore SELECTOR` (rule ID, finding ID or `RULE:path` prefix). The dashboard scope panel builds an include command from selected excluded files. The desktop app defaults to smart mode with the same controls.
- **Snapshot comparison without Git.** `vibelint compare BEFORE AFTER` accepts two folders, two archives or one of each, and reports before/after health, findings by category, new/fixed/remaining findings, added/removed/changed files and a local impact summary. The dashboard renders the same comparison table and path lists. `vibelint compare ... --ai` adds optional AI review of the new and fixed findings.
- **Release readiness report.** `vibelint readiness PATH [--advisory-db FILE]` produces a 0 to 100 checklist for documentation, license, `.gitignore` and `.env` coverage, dependency manifests/lockfiles, secret-like tokens, release hygiene, test evidence and smart-scope code health, with optional offline matching against a local JSON advisory database. It is pattern-based and does not claim to prove the absence of secrets. Exit code is 1 when blocked.
- **Dashboard upgrades.** Project cards and filter, coverage/inputs panel, AI chat workspace, dark mode, scope panel, language share, referenced file tree, local report history and real health trend, comparison panel, finding snippets, confidence and issue/quality badges, advanced filters, multi-select findings for AI, summary Markdown and full JSON exports and print-to-PDF styling. Large lists remain bounded: 40 findings per page, 60 projects initially, 150 coverage entries, 1500 file-tree paths and 12 findings per chat request.
- **Optional AI scoping.** `--ai-project`, `--ai-language` and `--ai-module` filter which active findings are considered for the preview and payload; `DUP001` payloads aggregate identical sanitized entries. Scope is local-only and is not added to the wire payload. Preview, consent, redaction, gateway schemas, provider-side config and quotas are preserved. The gateway adds a strict `chat` level with true provider streaming (SSE), reasoning-tag stripping and provider fallback before the first byte. No fixed 45-second provider timeout or fixed model output-token limit is reintroduced.
- **Desktop archive workflow and history.** Three explicit options (Open Folder, Open Archive, Drag & Drop / انتخاب پوشه، انتخاب فایل فشرده، کشیدن و رها کردن), native archive picker with filters plus All Files, preview metadata from signature inspection, scan mode/memory/thread controls, real progress phases with throughput and ETA, cancellation, private workspace cleanup, bilingual errors, report parity, recent analyses, health trend, dark mode and report summary score.
- **Reports and compatibility.** `schema_version` stays `"1.0"`; `projects` (with `frameworks`), `generated_summary`, `scan_stats`, `scope`, `comparison`, `snippets` and health `coverage_ratio`/`failed_ratio` are optional additive fields documented in the JSON Schema. Live throughput and ETA are delivered through progress events, not report fields, so serialized reports stay byte-identical across runs and thread counts. `mode` adds `"compare"`. `health.algorithm_version` remains `"1.0"`. Cargo manifests, desktop app, action/install defaults, docs, examples and site copy are updated to 0.4.0.

## Snapshot comparison, release readiness and CI output

```sh
# Compare two folders or archives without Git history
vibelint compare before.zip after.zip --format markdown -o compare.md
vibelint compare before-folder after-folder --format html -o compare.html

# Release readiness with optional local advisory database
vibelint readiness . --format text
vibelint readiness project.zip --format json --advisory-db advisories.json -o readiness.json

# Time-boxed exceptions: write a baseline, then apply it on later runs
vibelint readiness . --write-baseline readiness-baseline.json --expires 2027-03-31 --reason "Legacy release triage"
vibelint readiness . --exceptions readiness-baseline.json --format json -o readiness.json

# SARIF 2.1.0 for code scanning or CI annotations
vibelint scan . --format sarif -o vibelint.sarif
vibelint diff . --base origin/main --format sarif -o vibelint.sarif
vibelint readiness . --format sarif -o readiness.sarif

# Pre-share check before sending or uploading a folder or archive
vibelint share ./my-project
vibelint share ./my-project.zip --format html -o share-report.html
vibelint share ./my-project --lang fa --no-color
```

`compare` matches findings by the same line-independent identities used by Git diff, so the report distinguishes new, fixed and remaining findings without requiring a repository. File changes use candidate content hashes. Health before/after comes from independent smart/full/custom scans of each snapshot. The local impact summary always states measured counts; AI commentary is optional and labeled as model output. In compare mode, `--fail-on` gates only findings whose status is `introduced`, matching diff mode.

`readiness` checks real project files and emits pass, warn, fail or not-checked rows. Known-vulnerability matching only runs when a local JSON advisory database is provided; without it the row is explicitly `not_checked`. Secret detection uses provider-specific and generic patterns and skips gitignored `.env` content from the secret check while still warning that `.env` files are unsuitable for release. Long lines are scanned in overlapping chunks with duplicate suppression, and files with unknown extensions are sniffed by content so binary files are skipped.

Every readiness finding has a deterministic `RF-...` fingerprint derived from its kind, severity, path, line and message; the message names the rule or pattern but never includes a matched value. Exception files are JSON: `{"schema_version":"1.0","exceptions":[{"fingerprint":"RF-...","kind":"env","path":".env","reason":"...","expires":"YYYY-MM-DD"}]}`; unknown fields are rejected. A finding covered by an unexpired exception is reported as `waived`, keeps its reason and expiry, and is excluded from the score. After the expiry date (UTC), the finding is reported as `expired` and counts toward the score again. `--write-baseline` requires `--expires` (a future `YYYY-MM-DD`) and a non-empty `--reason`, and skips high-confidence secret findings with a warning instead of waiving them. Readiness reports add optional `status`, `exception` per finding and an `exceptions` summary.

SARIF output is deterministic for a given input; code reports are independent of `--threads`. Code reports use the rule IDs from the table below; readiness reports use `VLB-SECRET`, `VLB-ENV`, `VLB-ARTIFACT`, `VLB-VULN` and `VLB-OTHER`. Code results carry a partial fingerprint under `vibelint/v1` (32 hex characters), readiness results carry their full `RF-...` fingerprint under `vibelint-readiness/v1`, and waived readiness findings are emitted with an accepted external suppression. Locations are root-relative and percent-encoded. Messages contain pattern names, paths and counts only: matched secret values and finding evidence are omitted. Diff and compare reports set `baselineState` to `new` for introduced findings, `unchanged` for existing findings and `absent` for resolved findings. VibeLint never uploads SARIF itself; the GitHub Action can write it for an optional code-scanning upload step.

## Pre-share security check

`vibelint share [PATH]` is a simple offline check for the moment before you send a folder, upload a ZIP or hand a project to someone. It answers three questions: what should I remove, what should I clean, and is it safe to share? It never modifies, deletes or moves any input file and never prints, logs or stores a matched secret value. Paths and file names still appear in the report, so treat the report itself as private.

| Result | Meaning | Exit code |
| --- | --- | --- |
| **Red** | At least one high-severity finding: possible secret, `.env` file, private key or credential file. Do not share yet. | 1 |
| **Yellow** | No high-severity finding, but extra files or folders, warnings or manual-review items exist. Review before sharing. | 0 |
| **Green** | No findings in the scanned scope. Still review the files yourself once before sending. | 0 |

What it checks:

- **Secrets in text files.** Provider and tool tokens (AWS, GitHub, GitLab, OpenAI/Anthropic and compatible keys, Stripe, Slack, Discord, Google, SendGrid, Twilio, npm, PyPI, Hugging Face, DigitalOcean, Telegram, age, Azure and registry auth), private key blocks including PuTTY, generic hardcoded passwords and tokens, credentials in connection URLs, JWTs and Bearer headers. Each finding reports the rule ID, path and line; specific token rules take precedence over the generic rules on the same line.
- **Environment files.** `.env`, `.env.local`, `.env.*` variants and `.envrc` are high-severity removals; `.env.example`, `.env.sample`, `.env.template`, `.env.dist`, `.env.defaults` and variants containing those words are treated as templates. Templates and examples are still scanned for real-looking secrets.
- **Private keys and credentials.** SSH private keys, `.key`, `.p12`, `.pfx`, `.p8`, `.jks`, `.keystore`, `.ppk`, `.kdbx`, `.pem` files that contain private key material, and credential files such as `.git-credentials`, `.netrc`, `.pypirc`, `.aws/credentials`, `.docker/config.json`, `.kube/config`, gcloud and GitHub CLI credentials, Cargo and gem credentials, `.pgpass`, `.vault-token` and `credentials.tfrc.json`.
- **Extra folders.** Dependency folders (`node_modules`, `bower_components`, `.pnpm-store`, `Pods`), build output (`target`, `dist`, `build`, `coverage`, `.next`, `.svelte-kit`, ...), caches and virtual environments (`.venv`, `venv`, `__pycache__`, `.gradle`, `.terraform`, ...), version control folders (`.git`, `.svn`, `.hg`), editor metadata (`.idea`, `.vscode`) and OS metadata folders. Each is reported once and is not scanned inside; removing the folder removes everything in it.
- **Extra files.** OS metadata (`.DS_Store`, `Thumbs.db`, `desktop.ini`), temporary and backup files (`.bak`, `.tmp`, `.swp`, `~`, ...), logs, nested archives and local databases (`.sqlite`, `.db`, ...; database files are review items and are not added to the removal list automatically).

Placeholder hygiene keeps the result readable: obvious examples such as `your_api_key_here`, `${VAR}`, `process.env.KEY`, `[REDACTED]`, all-`x` tokens, `test`/`fake`/`example` values, simple counters, the jwt.io sample token and `postgres://user:password@localhost` are skipped. The heuristics are deliberately conservative for high-confidence rules and stricter for generic assignments. A real secret that looks like a placeholder can be missed; a real key in a test fixture can still be red.

```text
VibeLint pre-share security check
Target: my-project
Result: RED - do not share yet

Remove these files and folders before sharing (3):
  - .env
  - deploy/id_rsa
  - node_modules/

Clean these files, and rotate the key if it was real (2):
  - .env
  - src/config.js

Findings (6):
  [high] .env (env_file, remove): environment file; it holds local settings and often secrets
  [high] .env:1 (secret.openai_key, clean): possible OpenAI, Anthropic or compatible API key
  ...
```

Behavior and limits:

- **Inputs.** Any folder or any archive format supported by VibeLint (ZIP/ZIP64, TAR, TAR.GZ, TAR.XZ, TAR.BZ2, TAR.ZST, GZIP, 7Z; RAR is rejected). Archives are extracted to the same private temporary workspace used by `scan` with the same safety limits and skipped-entry disclosure, and nested archives are scanned up to the archive depth limit. Symlinks, junctions and special entries are never followed; links that leave the target or loop back are reported as warnings.
- **Formats.** `--format text` (default, human reading), `json` (stable field names, schema version `1.0`), `markdown` and `html` (self-contained, offline, no scripts, strict CSP). `--lang fa` translates text, Markdown and HTML; JSON stays English for tooling. Output is deterministic for a given input, and ANSI color is used only for interactive text output and can be disabled with `--no-color` or `NO_COLOR`.
- **Coverage and caps.** Text files are scanned up to 64 MiB; larger files produce a `warning.truncated` finding. Lines are streamed in 1 MiB chunks with a 4096-byte overlap so one secret is not reported twice; a very long line adds `warning.long_line`. UTF-8, UTF-8 BOM and UTF-16 LE/BE text are decoded; binary content (known magic numbers, NUL bytes or a high control-byte ratio) is skipped. Unreadable files and skipped archive entries are reported as warnings. At most 400 findings are listed and the last one is `warning.findings_limit`.
- **Exit codes.** `0` for green or yellow, `1` for red, `2` for invalid usage, an unreadable path, an unsupported or unsafe archive, or a refused output path. `-o` never overwrites an existing file. Findings never include the matched secret value in any format.

## Project health score (introduced in 0.3.0, extended in 0.4.0)

Every report includes a deterministic score from 0 to 100 with a letter grade, a category breakdown and an explanation you can inspect.

| Grade | Score | Meaning |
| --- | --- | --- |
| `A+` | 95 to 100 | Excellent |
| `A` | 90 to 94 | Great |
| `B` | 80 to 89 | Good |
| `C` | 70 to 79 | Needs improvement |
| `D` | 60 to 69 | Poor |
| `F` | 0 to 59 | Critical |

- Four weighted categories: dead code (30), duplicates (20), complexity (20), dependencies (30).
- Findings are weighted by severity, confidence and magnitude (duplicate group size, complexity over the limit, modules in a cycle) and divided by size-aware denominators with smoothing, so a large project is not punished for being large.
- Unmeasurable rules are marked **not applicable** with a reason instead of silently scoring 100.
- Empty, tiny (under 30 logical lines) or fully failing scans are **Insufficient data** (`score: null`), never 100.
- Partial analysis produces a **provisional** score capped at 94.
- `--only` marks disabled categories and excludes them from the weighting.

```sh
vibelint scan . --format json | python -c "import json,sys; h=json.load(sys.stdin)['health']; print(h['score'], h['grade'], h['status'])"
```

Read the full model, formulas, worked examples and limitations in [docs/health-score.md](docs/health-score.md). The score is an indicator of the issues VibeLint can detect, not a guarantee of correctness, security, performance or overall quality.

## Shareable cards, badges and roast mode

**Share cards** (`--card FILE.png|FILE.svg`) are rendered locally with bundled OFL fonts (Vazirmatn and JetBrains Mono), with no image API and no network. Two themes (warm cream, deep chocolate), two sizes (1200×630 social, 1080×1080 square), English and Persian RTL, optional `--project-name` (empty by default) and optional `--roast`. Cards never include source code, paths or usernames.

![Light share card with the sample project score and four categories](docs/assets/cards/polyglot-en-light.png)

More real samples, including Persian and square cards, live in [docs/assets/cards/](docs/assets/cards/). See [docs/share-cards.md](docs/share-cards.md).

**Badges** (`--badge [KIND=]FILE`) generate deterministic, accessible SVG badges with `<title>`, accurate grade colors and a clear insufficient-data state, with no JavaScript and no external references. See [docs/badges.md](docs/badges.md).

```sh
vibelint scan . --badge health.svg --badge grade=grade.svg --badge dead=dead.svg
```

**Roast My Code** (`--roast`, `--lang en|fa`, `--roast-seed N`) is an offline, template-based humor engine: 77 original messages per language across 11 categories, chosen from the actual dominant findings. It never uses an LLM or network, never fabricates findings, and never mocks partial or empty scans. The dashboard includes a working **Roast My Code** button too. See [docs/roast-mode.md](docs/roast-mode.md).

## Rules and supported languages

| Rule | Default severity | Category | What it reports |
| --- | --- | --- | --- |
| `DEAD001` | medium | dead | A module unreachable from all known entry points; disconnected chains are one finding with evidence. Suppressed when dynamic imports or unresolved evidence could reach it. |
| `DEAD002` | low | dead | A private Rust free function, non-exported JS/TS function, internal Python/Go callable or private Java method with no resolved reference. Callbacks, function values and JSX uses count as uses. |
| `DUP001` | medium | duplicates | Function bodies in one language family with the same canonical token sequence. Structural match only: behavior may differ. |
| `CPLX001` | low | complexity | Cyclomatic complexity per function, reported strictly above `max_complexity` (default 10). |
| `DEP001` | medium | deps | Local runtime import cycles (strongly connected components with a real closed path) in JS/TS, Python, Go and Java. |
| `DEP002` | low | deps | Direct runtime dependencies in `package.json` never imported by analyzed files, only when import evidence is complete. |

| Family | Parser | Notes |
| --- | --- | --- |
| Rust (`.rs`) | `syn` 2 | Module reachability, private free functions, clones, complexity. `mod` containment is never a runtime cycle. |
| JavaScript, TypeScript, JSX, TSX | Oxc 0.158 | All six rules, including `tsconfig` paths, barrels, runtime cycles and `package.json` unused dependencies. |
| Python (`.py`, `.pyi`) | tree-sitter | Reachability, private module functions, clones, complexity, runtime import cycles. |
| Go (`.go`, `go.mod`) | tree-sitter | Package reachability from `main` and tests, unexported functions and methods, clones, complexity, package import cycles. |
| Java (`.java`) | tree-sitter | Package reachability, private methods, clones, complexity, runtime package reference cycles. |

All parsers are compiled into the executable; none of these languages need to be installed. The complete per-rule matrix and documented limits are in [docs/rules-coverage.md](docs/rules-coverage.md), with accuracy results in [docs/accuracy.md](docs/accuracy.md).

## Git diff awareness

```sh
vibelint diff . --base HEAD --format html -o changes.html
vibelint diff . --base origin/main --fail-on medium --format json
```

`diff` analyzes the base commit's tree (read via `gix` without checkout) and the working tree (staged, unstaged and eligible untracked files). Findings become `introduced`, `existing`, `resolved` or `unknown` using rule-specific line-independent identities; identical-content renames are detected by content hash. Removing the last import of an old file reports the dead module in the file you never edited. When a file fails to analyze, affected comparison claims become `unknown` and the command exits 3.

## Configuration

Create `vibelint.toml` in the scan root or pass `--config FILE`. Unknown keys, malformed patterns, absolute or escaping paths and out-of-range numbers are rejected with exit 2.

```toml
exclude = ["**/generated/**", "fixtures/vendor/**"]
entries = ["src/main.tsx", "crates/app/src/main.rs"]
min_clone_tokens = 20
max_complexity = 10
max_file_bytes = 2097152
# optional: exclude (default), separate (tag generated findings, keep out of health) or include
generated_mode = "exclude"
```

`vibelint init [PATH]` generates a starter config offline in an existing project directory (default `.`). Existing files are kept unless `--force` is passed, and `--dry-run` prints the plan without writing anything. Optional flags add `.github/workflows/vibelint.yml` (`--github-workflow`) and `.githooks/pre-commit` or `.githooks/pre-push` (`--hook`, repeatable). `--install-hooks` copies the selected hooks into Git's hook directory only after an interactive confirmation or with `--yes`; otherwise enable them with `git config core.hooksPath .githooks`. The generated workflow uses `contents: read`, pins `actions/checkout`, and runs the action in `scan` mode with `fail-on: high`. Generated hooks are skipped with `VIBELINT_SKIP_HOOKS=1` and also skip when `vibelint` is not on `PATH`.

## CLI reference

```
vibelint scan [PATH] [OPTIONS]
vibelint diff [PATH] [--base REV] [OPTIONS]
vibelint compare BASE CURRENT [OPTIONS]
vibelint readiness [PATH] [OPTIONS]
vibelint share [PATH] [OPTIONS]
vibelint init [PATH] [OPTIONS]
vibelint mcp --stdio --root ABSOLUTE_DIR
vibelint --help
vibelint --version
```

| Option | Meaning |
| --- | --- |
| `--format text\|compact\|json\|markdown\|html\|prompt\|sarif` | Output format, default `text`. `sarif` emits SARIF 2.1.0. Readiness accepts `text`, `json`, `markdown`, `html` and `sarif`; `share` accepts `text`, `json`, `markdown` and `html`. |
| `-o, --output FILE` | Write the report to `FILE` instead of stdout. Must be inside the scan root, must not already exist, must not be a symlink or an analyzed input. Atomic write. |
| `--threads N` | Worker threads, 1 to 256. JSON and SARIF are byte-identical for any thread count. |
| `--no-color` | Disable ANSI color (`NO_COLOR` is honored). |
| `--config FILE` | Configuration file instead of `<PATH>/vibelint.toml`. |
| `--only LIST` | Comma-separated categories: `dead,duplicates,complexity,deps`. Also marks other categories not applicable for the health score. |
| `--fail-on off\|low\|medium\|high` | Exit 1 when a visible finding meets the threshold. `diff` and `compare` gate only `introduced` findings. |
| `--roast`, `--lang en\|fa`, `--roast-seed N` | Offline roast message, language and seed. |
| `--card FILE`, `--card-theme light\|dark`, `--card-size social\|square`, `--project-name NAME` | Share card export. |
| `--badge [KIND=]FILE` | SVG badge export (repeatable). |
| `--generated-mode exclude\|separate\|include` | Generated/minified/bundled/third-party source handling. |
| `--memory-mb MB` | Streaming batch memory budget, 8-4096 MiB (default 64). For `readiness` it budgets the embedded code-health scan. |
| `--no-cache`, `--cache-dir DIR` | Disable or relocate the persistent content-addressed report cache. |
| `--archive-max-depth N`, `--archive-max-mb MB`, `--archive-max-file-mb MB`, `--archive-max-files N`, `--archive-max-ratio R` | Operator-only archive limits (defaults 1, 1024 MiB, 256 MiB, 100000, 512). |
| `--ai-module PREFIX`, `--ai-language LANG`, `--ai-project NAME` | Local-only filters for optional AI review; require `--ai`. |
| `readiness --advisory-db FILE` | Optional local JSON advisory database for offline vulnerability matching. |
| `readiness --exceptions FILE` | Apply time-boxed exceptions and report waived or expired findings. |
| `readiness --write-baseline FILE --expires YYYY-MM-DD --reason TEXT` | Write a time-boxed exception file for current findings. `--expires` must be after today (UTC); high-confidence secrets are skipped. |
| `share [PATH]` | Pre-share security check of a folder or supported archive. Exit 1 only when the light is red. |
| `share --format text\|json\|markdown\|html` | Report format for `share`, default `text`. JSON uses schema `1.0` and stays English. |
| `share --lang en\|fa` | Language of `share` text, Markdown and HTML labels, default `en`. |
| `init --github-workflow` | Also generate `.github/workflows/vibelint.yml`. |
| `init --hook pre-commit\|pre-push` | Generate `.githooks/` hooks (repeatable). |
| `init --install-hooks`, `--yes` | Copy generated hooks into Git's hook directory after interactive confirmation (or with `-y`/`--yes`). |
| `init --dry-run`, `--force` | Print the plan without writing; replace generated targets that already exist. |

Paths for `scan` may be a directory or a supported archive; `compare` accepts a directory or supported archive for each of `BASE` and `CURRENT`, and `readiness` and `share` accept either. For archive scans, `-o`, `--card` and `--badge` may point to any new regular file, while directory scans still require outputs inside the scanned directory. `share -o` writes to any new file whose parent folder exists and never overwrites an existing file or follows a symlink.

Exit codes, in precedence order: **0** completed and no gate reached, **1** a finding met `--fail-on` (or a readiness report is `blocked`, or a `share` report is red), **2** invalid arguments/configuration, missing base or fatal error (no report), **3** partial analysis (usable report still emitted). `share` exits 0 for green and yellow, 1 for red and 2 for usage, input or output errors.

## GitHub Action

> This example uses the v0.5.0 release. Use `vibelint-bin` to test a local build.

A composite action at the repository root runs VibeLint on pushes and pull requests in `scan`, `diff` or `compare` mode, uploads a report artifact, writes a job summary and exposes `health-score`, `grade`, `total-findings`, `introduced-findings`, `dead-code-count`, `duplicate-count`, `complexity-count`, `analysis-status` and `report-path` outputs. `mode: compare` compares `base-path` (an earlier folder or archive inside the repository) with `path` and gates only `introduced` findings. `format: sarif` writes `vibelint-report.sarif` in the action report directory (at the workspace root in compare mode) for an optional GitHub code-scanning upload step.

```yaml
name: VibeLint
on:
  pull_request:
  push:
    branches: [main]
permissions:
  contents: read
jobs:
  analyze:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: zyron-orion/VibeLint@v0.5.0
        with:
          path: .
          mode: diff
          fail-on: high
          roast: false
```

```yaml
      # Compare two committed snapshots without Git history and emit SARIF.
      - uses: zyron-orion/VibeLint@v0.5.0
        with:
          path: snapshots/current
          base-path: snapshots/base
          mode: compare
          format: sarif
          fail-on: medium
```

Least privilege by default (`contents: read`), checksum-verified release binaries, no `pull_request_target`, no shell interpolation of inputs, explicit shallow-clone guidance, and opt-in PR comments that never duplicate. For local testing, pass `vibelint-bin` with a local build. Full reference, six example workflows and local testing instructions: [docs/github-action.md](docs/github-action.md).

## MCP server

`vibelint mcp --stdio --root /absolute/path/to/project` starts a local, read-only Model Context Protocol server over stdio. It exposes six tools: `vibelint_scan`, `vibelint_diff`, `vibelint_compare`, `vibelint_readiness`, `vibelint_explain_rule` and `vibelint_get_finding`. Every call is confined to the fixed root. Setup examples for Cursor, VS Code and Claude Desktop are in [docs/mcp/README.md](docs/mcp/README.md).

## Installation

[Download the latest stable release](https://github.com/zyron-orion/VibeLint/releases/latest) and verify the file against `SHA256SUMS`. The 0.5.0 source in this tree can be built from a checkout with Rust 1.97+ and a C compiler using `cargo install --path . --locked`.

### CLI targets

Check the release assets for available builds. The macOS desktop package contains both Intel and Apple Silicon binaries.

| Platform | x64 | ARM64 |
| --- | --- | --- |
| Linux | glibc and musl | musl |
| macOS | Intel | Apple Silicon |
| Windows | x64 | ARM64 (experimental) |

Previous 0.3.0 sample scan results for all seven targets. [Main checks](https://github.com/zyron-orion/VibeLint/actions/runs/50488462488) · [Additional hardware tests](https://github.com/zyron-orion/VibeLint/actions/runs/50488935854)

See [docs/installation.md](docs/installation.md) for options (`--version`, `--dir`, `-InstallDir`, `-AddToPath`), checksum verification, manual download steps, uninstall commands and the exact support status of every target.

## Optional AI review

VibeLint is offline by default. Optional online AI review is opt-in, works through the project gateway at `https://vibelint.zyrondev.ir/v1/review`, and never asks users for API keys, provider URLs or model names. Three levels are available:

- `summary` (default): `vibelint scan . --ai` previews language, mode and six aggregate rule counts. No source code, paths, file names or project names.
- `findings`: `vibelint scan . --ai --ai-mode findings` adds up to 15 sanitized finding summaries (rule, severity, confidence, category, status, redacted/truncated evidence and measurements). No paths or source code.
- `context`: `vibelint scan . --ai --ai-mode context --ai-finding <id> --ai-goal explain|fix|prompt` sends one sanitized finding plus a minimal snippet around its line (at most 25 lines and 4000 characters after redaction). The CLI refuses credential-like files.

Before sending, the CLI prints the exact JSON payload and asks for interactive confirmation; noninteractive use requires `--ai-confirm`. The dashboard panel shows the same exact preview, requires a checked consent box, supports summary/findings/context, loading, cancel, retry, quota and unavailable messages, copy response and copy repair prompt. It sends nothing on load and works from `file://`. Model text is rendered as text, never as HTML. AI failure or quota exhaustion keeps the offline report and exit code unchanged.

The gateway is operated with GitHub Actions secrets and can switch providers, models, base URLs, backup provider, reasoning effort, enable/disable state and quotas without rebuilding the CLI. Defaults are 5 reviews per IP per hour, 50 globally per UTC day and high reasoning effort (`default`, `low`, `medium`, `high` and `max` are supported; `default` omits the reasoning parameter). The client uses the system `curl` with HTTPS only and a five-second connection setup timeout. The provider controls output length. There is no fixed model response deadline. Use Ctrl+C or the dashboard Cancel button to stop waiting. [Full privacy, data, redaction, cost and operator guide](docs/ai.md)

## Privacy

- Local analysis by default: parsing, rules, scoring, cards, dashboards, MCP and roast mode run inside the VibeLint process with no network access.
- No telemetry and no model calls by default. Optional AI review runs only after explicit consent through Cloudflare and an external AI provider, with an optional backup provider. Level 1 shares language, mode and rule counts; Level 2 adds redacted, path-stripped and truncated finding summaries; Level 3 adds one finding and a minimal snippet you provide or approve. Responses never include API keys, raw upstream errors or model metadata. Model identity cannot be made absolutely undiscoverable, and model output may be inaccurate.
- Read-only: repository files are data; project code is never executed and source is never edited. `vibelint share` never modifies, deletes or moves an input and never prints, logs or stores a matched secret value; its report still lists file paths and names, so treat the report as private.
- Normal local writes are the outputs you explicitly request with `-o`, `--write-baseline`, `--card` and `--badge`, files generated by `vibelint init` (starter config, optional workflow, `.githooks/` scripts and, only with explicit confirmation, Git hooks), persistent content-cache entries under the user cache directory (`--no-cache` or `VIBELINT_NO_CACHE=1` disables them), and a private temporary archive workspace that is removed on completion, failure or cancellation. Archive limits come only from CLI flags/environment, never from an archive's config.
- The landing page in `site/` is static, has no cookies or trackers and serves its fonts from its own directory.
- The HTML report embeds project paths and evidence; review it before sharing.

## Known limitations (0.5.0)

- **Readiness:** detection is pattern-based and cannot prove the absence of secrets; exceptions are only as trustworthy as the exception file. Baseline writing requires an explicit future expiry and reason, never waives high-confidence secrets, and expired exceptions reactivate automatically. Generated hooks skip themselves when `vibelint` is not on `PATH`.
- **Share check:** the pre-share check is a heuristic pattern scanner, not a proof that a folder is safe. It does not crack encrypted archives or password-protected documents, does not scan inside the extra folders it reports (the whole folder is listed for removal), skips binary content, caps text files at 64 MiB and lists at most 400 findings. A real secret that looks like a placeholder can be missed, and a test fixture can still produce a red light. Git history, commit messages and file metadata are not checked.
- **SARIF:** output is written locally only and is never uploaded by VibeLint. GitHub code scanning requires a separate `upload-sarif` step with the appropriate permissions and is not available for every repository type. SARIF contains rule IDs, relative paths, fingerprints and pattern names, never matched secret values or evidence payloads.
- **Archives:** RAR is detected but not extracted; standalone `.bz2`/`.xz`/`.zst` (not TAR) are not supported; ZIP64 duplicate-entry rewriting is not exercised with a >4 GiB fixture; encryption is rejected rather than prompted for.
- **Streaming scope:** bounded batches apply to `scan` (CLI, MCP scan, desktop, archives). `vibelint diff` still materializes its Git base snapshot eagerly; compact parsed facts and Rust source used for lexical macro scans are retained after each batch.
- **Languages:** full six-rule analysis remains limited to Rust, JS/TS/JSX/TSX, Python, Go and Java. Vue/Svelte/HTML inline scripts are analyzed without templates/styles; C, C++, C#, PHP, Ruby, Kotlin, Swift, Dart, Lua, Scala, Shell and PowerShell have tree-sitter AST adapters for complexity and duplicate bodies only; inventory-only formats and structural checks never claim six-rule coverage. Latin-1/Windows-1252 are not decoded.
- **Health:** coverage-aware gating marks a score provisional when fewer than 50% of discovered files were analyzed; VCS metadata (`.git`) is excluded from that denominator. Per-project scores are `insufficient` for tiny projects just like aggregate scores.
- **Dashboard:** all report data is still embedded in one JSON document for offline `file://` use; rendering is bounded by pagination and caps, but initial JSON parsing grows with report size.
- Rust `DEAD002` covers private free functions only; public items, `#[test]`, `#[cfg]` items, macro-referenced names and `impl`/trait items are guarded or skipped. Macro bodies are not expanded.
- JS/TS resolution covers relative imports, `tsconfig` paths/baseUrl, package exports and common Next.js entries; computed specifiers, webpack/vite aliases outside `tsconfig.json` and unknown framework conventions are unresolved and suppress affected claims with diagnostics.
- `DUP001` is a structural token match, not proof of identical behavior. Very small bodies and bodies with opaque macros are skipped.
- `DEP002` only evaluates `package.json` and only when import evidence for the package is complete.
- The health score reflects only the six rules and the files VibeLint could parse. Logical lines are counted heuristically. Saturation constants and weights are expert choices for `health-v1.0`.
- Files that are invalid UTF-8, fail to parse or exceed `max_file_bytes` count as failed coverage; the report is still written and the exit code is 3.
- Discovery respects ignore files and skips `.git`, `node_modules`, `target`, `vendor`, `dist`, `build`, `coverage`, caches and minified/lock files. Symlinks and junctions are never followed.
- The MCP server uses local stdio only. There is no hosted daemon, watch mode or automatic editing.
- The landing page demo shows bundled sample analyses only; it does not scan arbitrary code in the browser.
- Optional AI review requires a deployed gateway and system `curl`; when the service is unavailable or the quota is exhausted the offline report and exit code are unchanged, but no AI advice is added.
- AI redaction is pattern-based and cannot catch every custom secret; review the exact payload preview before sending and never paste credentials. Model output can be wrong, does not inspect the whole repository, never executes code and never edits files; suggestions and repair prompts must be reviewed and tested.

## Development and verification

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
cargo run --locked -- --help
```

Additional tooling in the repository:

- `python scripts/build_site_demo.py --bin target/release/vibelint` regenerates the landing page demo data, sample reports and sample cards from real runs.
- `scripts/test-action-locally.sh` runs the GitHub Action logic locally with a built binary.
- `scripts/web-tests/run.mjs` (Playwright + Chrome) checks the landing page and HTML dashboard across viewports, languages, themes, downloads and mocked AI review flows.
- `scripts/web-tests/chat.mjs` (Playwright + Chrome) checks the dashboard AI chat workspace, preview/consent, streaming, markdown/code, redaction, persistence, comparison panel, dark mode and mobile layout; `scripts/web-tests/desktop.mjs` checks the desktop UI with mocked IPC.
- `node --test gateway/test.mjs` checks the optional AI gateway validation, failover, redaction, error opacity and Durable Object quota logic; `.github/workflows/ai-gateway.yml` is a manual deployment workflow.
- `examples/gen_bench.rs` generates a deterministic benchmark project; `examples/render_social_preview.rs` renders `docs/assets/social-preview.png`.
- `IMPLEMENTATION_STATUS.md` records the 0.5.0 implementation and verification status; `ARCHITECTURE_AUDIT.md`, `PERFORMANCE_REPORT.md`, `ACCURACY_REPORT.md`, `SECURITY_REVIEW.md` and `LANGUAGE_SUPPORT.md` contain the v0.4.0 audits and measurements (the language capability set is unchanged in 0.5.0). `REVIEW.md` and `AI_REVIEW.md` are historical 0.3.0 verification records.

Test suites: unit tests in `src/`, integration suites in `tests/` for the demo, Rust acceptance, JS/TS rules, Python/Go/Java rules, CLI contract, diff scenarios, discovery edges, HTML report, MCP server, health score, roast mode, cards and badges, installers, the GitHub Action, archives (`tests/archives.rs`), languages/monorepo/streaming/cache (`tests/languages_monorepo.rs`), AI scoping (`tests/ai_scope.rs`), scope/compare/readiness/languages/framework/ignore (`tests/new_features.rs`), 0.5.0 features (`tests/v050_features.rs`), the pre-share security check (`tests/share_check.rs`) and the desktop scan core (`tests/desktop.rs`).

## Documentation

- [Archive inputs and security](docs/archives.md)
- [Language capability matrix](LANGUAGE_SUPPORT.md) and [docs/languages.md](docs/languages.md)
- [Desktop launcher](docs/desktop.md)
- [Security review](SECURITY_REVIEW.md), [performance report](PERFORMANCE_REPORT.md), [accuracy report](ACCURACY_REPORT.md) and [implementation status](IMPLEMENTATION_STATUS.md)
- [Health score](docs/health-score.md)
- [Share cards](docs/share-cards.md)
- [Roast mode](docs/roast-mode.md)
- [GitHub Action](docs/github-action.md)
- [Installation and platforms](docs/installation.md)
- [Badges](docs/badges.md)
- [Optional AI review](docs/ai.md) including the dashboard chat workspace and local scope selectors
- [Website and GitHub Pages](docs/website.md)
- [Release notes 0.5.0](docs/release-v0.5.0.md) and [0.4.0](docs/release-v0.4.0.md)
- [Rules coverage](docs/rules-coverage.md) and [accuracy](docs/accuracy.md)
- [MCP setup](docs/mcp/README.md)
- [JSON Schema 1.0](docs/schema/vibelint-report-v1.0.schema.json) and [example reports](docs/examples/)
- [Changelog](CHANGELOG.md), [contributing](CONTRIBUTING.md), [AI verification report](AI_REVIEW.md) and [verification review](REVIEW.md)

## Contributing and license

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first: build, test, review and reporting guidelines are the same as for the 0.2.0 baseline. Please report security or privacy concerns privately through GitHub's security advisory flow when possible.

MIT licensed. See [LICENSE](LICENSE). Third-party fonts in `src/assets/fonts/` are licensed under the SIL Open Font License 1.1 (see `OFL-Vazirmatn.txt` and `OFL-JetBrainsMono.txt`).

---

<a name="persian"></a>
<p align="center" dir="ltr"><a href="#persian"><b>فارسی</b></a> &nbsp; · &nbsp; <a href="#english"><b>English</b></a></p>

<div dir="rtl">

## وایب‌لینت | راهنمای فارسی

**بدون ترمینال** از [فایل‌های انتشار](https://github.com/zyron-orion/VibeLint/releases/tag/v0.5.0) بستهٔ `vibelint-desktop` مناسب ویندوز، لینوکس یا مک را بگیرید و از حالت فشرده خارج کنید. در برنامه، پوشه یا آرشیو پروژه را انتخاب کنید و روی «تحلیل و ساخت گزارش» بزنید. [راهنمای دسکتاپ](docs/desktop.md)

[وب‌سایت فارسی](https://zyron-orion.github.io/VibeLint/?lang=fa) · [دموی تعاملی](https://zyron-orion.github.io/VibeLint/?lang=fa#demo) · [دانلود نسخهٔ پایدار](https://github.com/zyron-orion/VibeLint/releases/latest)

**قبل از کامیت ببینید با تغییرات اخیر چه مشکلاتی وارد پروژه شده‌اند.** وایب‌لینت ابزاری متن‌باز است که با Rust نوشته شده و کد را روی دستگاه خودتان تحلیل می‌کند. کدهای احتمالاً بلااستفاده، منطق تکراری، توابع پیچیده و مشکلات وابستگی‌ها را پیدا می‌کند. برای تحلیل به اینترنت یا کلید API نیاز ندارید.

### بررسی تغییرات ایجنت

بعد از پایان کار ایجنت، دستور اول را در پوشهٔ پروژه اجرا کنید تا تغییرات با آخرین کامیت مقایسه شوند. با دستور دوم می‌توانید گزارش را به شکل پرامپت به همان ایجنت بدهید.

</div>

```sh
vibelint diff . --base HEAD --format html -o changes.html
vibelint diff . --base HEAD --format prompt
```

<div dir="rtl">

فایل `changes.html` را در مرورگر باز کنید. اگر فایل هم‌نام دارید، نام تازه‌ای انتخاب کنید. اگر پروژه مخزن گیت ندارد، از `vibelint scan .` استفاده کنید.

> [دانلود نسخهٔ ۰.۵.۰](https://github.com/zyron-orion/VibeLint/releases/tag/v0.5.0) · [تغییرات این نسخه](docs/release-v0.5.0.md)

[![داشبورد فارسی با امتیاز سلامت و جزئیات چهار دسته](docs/dashboard-fa.png)](https://zyron-orion.github.io/VibeLint/?lang=fa#demo)

### شروع سریع

| کاربرد | دستور |
| --- | --- |
| اسکن کامل | `vibelint scan . --format compact` |
| اسکن مستقیم فایل فشرده | `vibelint scan project.zip --format html -o report.html` |
| تحلیل مونوریپو با سلامت هر پروژه | `vibelint scan . --format json` |
| جداسازی کد تولیدشده یا فشرده | `vibelint scan . --generated-mode separate` |
| محدودهٔ هوشمند (پیشنهادی) | `vibelint scan . --scan-mode smart` |
| محدودهٔ سفارشی با پوشه، زبان و نادیده‌گرفتن قاعده | `vibelint scan . --scan-mode custom --include 'src/**' --ignore CPLX001` |
| مقایسهٔ دو پوشه یا ZIP بدون Git | `vibelint compare before.zip after.zip --format html -o compare.html` |
| بررسی آمادگی انتشار و اطلاعات حساس | `vibelint readiness . --format text` |
| استثنای زمان‌دار برای یافته‌های فعلی آمادگی | `vibelint readiness . --write-baseline readiness-baseline.json --expires 2027-03-31 --reason "Legacy release triage"` |
| اعمال فایل استثنای آمادگی | `vibelint readiness . --exceptions readiness-baseline.json --format json -o readiness.json` |
| بررسی امنیتی پوشه یا ZIP پیش از اشتراک‌گذاری | `vibelint share ./my-project` |
| خروجی SARIF 2.1.0 برای اسکن کد | `vibelint scan . --format sarif -o vibelint.sarif` |
| ساخت آفلاین کانفیگ، ورک‌فلو و هوک | `vibelint init . --github-workflow --hook pre-commit --dry-run` |
| ساخت گزارش آفلاین | `vibelint scan . --format html -o report.html` |
| کارت فارسی تیره | `vibelint scan . --card report.png --lang fa --card-theme dark` |
| نقد طنزآمیز | `vibelint scan . --roast --lang fa` |
| پیش‌نمایش بررسی اختیاری AI (فقط شمارش) | `vibelint scan . --ai` |
| بررسی یافته‌های پاک‌سازی‌شده با AI | `vibelint scan . --ai --ai-mode findings` |
| توضیح یک یافته با قطعهٔ کد | `vibelint scan . --ai --ai-mode context --ai-finding <id>` |

### تازه‌های نسخهٔ ۰.۵.۰

- **بررسی امنیتی پیش از اشتراک‌گذاری:** `vibelint share [PATH]` پوشه یا آرشیو پشتیبانی‌شده را پیش از ارسال یا بارگذاری بررسی می‌کند و با چراغ راهنمای ساده نتیجه را می‌گوید: سبز یعنی چیزی پیدا نشد، زرد یعنی پیش از اشتراک‌گذاری بازبینی کنید و قرمز یعنی هنوز به اشتراک نگذارید (خروج ۱). فهرست دقیق فایل‌ها و پوشه‌هایی که باید حذف شوند و فایل‌هایی که باید پاک‌سازی و در صورت واقعی بودن کلیدشان عوض شود را می‌دهد و هرگز مقدار خود کلید را چاپ یا ذخیره نمی‌کند. توکن‌های سرویس‌دهنده‌ها، کلیدهای خصوصی، فایل‌های `.env`، فایل‌های اعتبارنامه، پوشه‌های وابستگی/ساخت/کش، فایل‌های موقت، لاگ‌ها، آرشیوهای تودرتو و پایگاه‌های دادهٔ محلی را پیدا می‌کند. قالب‌های `text`، `json`، `markdown` و `html` آفلاین؛ `--lang fa` برای فارسی راست‌به‌چپ.
- **دقت اسکنر آمادگی:** اسکن توکن‌های حساس دیگر در خطوط بلندتر از ۱ مگابایت که تطابق از مرز هم‌پوشانی ۴۰۹۶ بایتی می‌گذرد یافتهٔ تکراری نمی‌سازد. فایل‌های با پسوند ناشناخته بر پایهٔ محتوا (امضای فایل، بایت صفر و نسبت بایت‌های کنترلی) تشخیص داده می‌شوند تا فایل‌های دودویی بدون پسوند شناخته‌شده هم رد شوند.
- **استثناهای زمان‌دار آمادگی:** هر یافتهٔ آمادگی اثرانگشت پایدار `RF-...` دارد. `vibelint readiness PATH --exceptions FILE` موارد waiveشده با دلیل و تاریخ انقضا را اعمال می‌کند: موارد waiveشده از امتیاز خارج و صریحاً گزارش می‌شوند و پس از پایان تاریخ انقضا خودکار فعال شده و دوباره در امتیاز شمرده می‌شوند. `--write-baseline FILE --expires YYYY-MM-DD --reason TEXT` فایل استثنا برای یافته‌های فعلی می‌سازد و هرگز توکن‌های حساس با اطمینان بالا را خودکار waive نمی‌کند.
- **خروجی SARIF 2.1.0:** `--format sarif` برای `scan`، `diff`، `compare` و `readiness` کار می‌کند. شناسهٔ قوانین همان شناسه‌های قطعی موجود است، شدت high به error، medium به warning و بقیه به note نگاشت می‌شوند، مسیرها نسبی‌اند و هر نتیجه اثرانگشت پایدار دارد. گزارش‌های diff و compare وضعیت پایه را new، unchanged یا absent علامت می‌زنند. مقدار خام توکن‌های حساس و شواهد هرگز در SARIF نوشته نمی‌شود.
- **راه‌اندازی آفلاین پروژه:** `vibelint init [PATH]` در یک پوشهٔ موجود پروژه (پیش‌فرض `.`) فایل شروع `vibelint.toml` و در صورت درخواست `.github/workflows/vibelint.yml` و `.githooks/pre-commit` یا `pre-push` را می‌سازد. `--dry-run` برنامه را بدون نوشتن نشان می‌دهد، بدون `--force` فایل موجود را بازنویسی نمی‌کند، هیچ درخواست شبکه‌ای ندارد و هوک‌ها را فقط پس از تأیید صریح (`--install-hooks` همراه با پرسش تعاملی یا `--yes`) در گیت نصب می‌کند.
- **ابزارهای MCP برای آمادگی و مقایسه:** دو ابزار جدید فقط‌خواندنی `vibelint_readiness` و `vibelint_compare` به چهار ابزار قبلی اضافه شدند. ورودی‌ها نسبت به ریشهٔ ثابت محدود می‌مانند، محدودیت آرشیو، مهلت ۱۲۰ ثانیه و سقف دو کار هم‌زمان مشترک است و فضای موقت آرشیو پاک می‌شود. گزارش آمادگی کش جداگانه‌ای با همان سقف چهار گزارش و ۳۲ مگابایت دارد و گزارش مقایسه از کش گزارش استفاده می‌کند و با `vibelint_get_finding` کار می‌کند.
- **اکشن گیت‌هاب در حالت compare و SARIF:** حالت `mode: compare` پوشه یا آرشیو قبلی `base-path` را با `path` مقایسه می‌کند، تعداد فایل‌های اضافه/حذف/تغییرکرده و یافته‌های رفع‌شده را گزارش می‌دهد و `fail-on` را فقط روی یافته‌های `introduced` اعمال می‌کند. `format: sarif` فایل `.vibelint-action/vibelint-report.sarif` را می‌نویسد که با یک مرحلهٔ اختیاری به GitHub code scanning فرستاده می‌شود.
- **سازگاری:** `schema_version` همان `"1.0"` و `health.algorithm_version` همان `"1.0"` است؛ گزارش JSON آمادگی فیلدهای اختیاری `fingerprint`، `status`، `exception` و `exceptions` را اضافه کرده است. کارت‌ها، بج‌ها، رست، چت، درگاه و دسکتاپ بدون تغییر مانده‌اند؛ چهار ابزار موجود MCP قرارداد خود را حفظ کرده‌اند و دو ابزار فقط‌خواندنی اضافه شده است. آفلاین پیش‌فرض است و همچنان مهلت ثابت ارائه‌دهنده یا سقف ثابت توکن خروجی مدل وجود ندارد.

### تازه‌های نسخهٔ ۰.۴.۰

- **فایل فشرده به‌عنوان ورودی مستقیم:** `vibelint scan ARCHIVE`، ابزار MCP و دسکتاپ (انتخاب فایل فشرده یا کشیدن و رها کردن) قالب‌های ZIP/ZIP64، TAR، TAR.GZ/TGZ، TAR.XZ، TAR.BZ2، TAR.ZST، GZIP و 7Z را بر اساس امضای فایل می‌پذیرند. RAR شناسایی و با خطای روشن رد می‌شود. استخراج در فضای موقت خصوصی با محدودیت‌های واقعی حجم، تعداد ورودی، نسبت فشرده‌سازی، عمق تودرتویی و طول مسیر انجام می‌شود؛ مسیرهای ناامن، نام‌های رزرو ویندوز، پیوندها، فایل‌های ویژه، ورودی‌های رمزدار و تکراری پیش از نوشتن بررسی می‌شوند. [راهنمای فایل‌های فشرده](docs/archives.md)
- **اسکن جریانی و حافظهٔ محدود:** کشف فایل‌ها فقط فراداده است؛ خواندن، دسته‌بندی و تجزیه در دسته‌های محدود (پیش‌فرض ۶۴ مگابایت، `--memory-mb` از ۸ تا ۴۰۹۶) و به‌صورت موازی انجام می‌شود و متن خام/رمزگشایی‌شده پس از هر دسته آزاد می‌شود. گزارش برای هر تعداد ریسه یکسان است و `scan_stats` (تعداد دسته‌ها، بایت بارگذاری‌شده، سقف حافظه و نسبت پوشش) دارد. کش ماندگار محتوامحور گزارش کامل را با هش محتوا، تنظیمات و فرادادهٔ فشرده ذخیره می‌کند؛ اجرای بدون تغییر از تجزیه صرف‌نظر می‌کند و تغییر فایل کلید را باطل می‌کند. `--no-cache`، `--cache-dir`، `VIBELINT_CACHE_DIR` و `VIBELINT_NO_CACHE=1` آن را کنترل می‌کنند.
- **مونوریپو و سلامت هر پروژه:** ریشه‌های پروژه از Cargo، package.json و workspaceهای pnpm/turbo/nx، Go، Python، Maven/Gradle، Composer، .NET، CMake، Dart، Ruby و Swift شناسایی می‌شوند. یافته‌ها به نزدیک‌ترین پروژه نسبت داده می‌شوند، `DUP001` در هر پروژه جداگانه گروه‌بندی می‌شود و هر عضو `projects[]` امتیاز سلامت مستقل دارد؛ `health` بالا امتیاز کل مخزن است. اگر به‌خاطر حذف یا رد شدن فایل‌ها کمتر از ۵۰٪ فایل‌های کشف‌شده تحلیل شده باشند، امتیاز موقت و با سقف ۹۴ اعلام می‌شود.
- **حالت‌های کد تولیدشده:** `generated_mode` برابر `exclude` (پیش‌فرض)، `separate` یا `include` و پرچم `--generated-mode`؛ دسته‌بندی authored/generated/minified/bundled/third-party بر پایهٔ نام و محتوا. در حالت `separate` یافته‌های تولیدشده شاهد `source-class` می‌گیرند و از امتیاز سلامت خارج می‌شوند و `generated_summary` شمارش‌ها را نشان می‌دهد.
- **کش فایل‌ها** در اسکن دسکتاپ و خط فرمان، اطلاعات ساختاری فایل‌های تغییرنکرده دوباره استفاده می‌شود. این اطلاعات ممکن است شامل نام‌ها و مقادیر موجود در کد باشد. برای غیرفعال کردن هر دو کش از `--no-cache` یا `VIBELINT_NO_CACHE=1` استفاده کنید. کش فایل‌ها به‌طور پیش‌فرض تا ۱۲۸ مگابایت جدا از کش گزارش فضا مصرف می‌کند.
- **سقف آرشیو** در برنامه بین ۲۵ هزار فایل و ۲۵۶ مگابایت، ۱۰۰ هزار فایل و ۱ گیگابایت یا ۲۰۰ هزار فایل و ۲ گیگابایت انتخاب کنید. تنظیمات صریح محیط اولویت دارند.
- **پشتیبانی صادقانه از زبان‌ها:** اسکریپت‌های درون Vue، Svelte و HTML با آداپتور JS/TS روی متن پوشانده‌شده تحلیل می‌شوند و شمارهٔ خط و ستون اصلی حفظ می‌شود. JSON و TOML اعتبارسنجی واقعی دارند؛ XML، CSS/SCSS، YAML، Markdown، SQL، Dockerfile و فراداده‌های ساخت بررسی ساختاری محدود و فهرست‌برداری می‌شوند. آداپتورهای AST مبتنی بر Tree-sitter برای C، C++، C#، PHP، Ruby، Kotlin، Swift، Dart، Lua، Scala، Shell و PowerShell توابع نام‌دار را استخراج کرده و پیچیدگی و تکرار بدنه را می‌سنجند؛ این دوازده آداپتور ادعای تحلیل کد مرده یا وابستگی ندارند. UTF-16 LE/BE با یا بدون BOM در کنار UTF-8 و UTF-8 BOM رمزگشایی می‌شود. [ماتریس توانمندی‌ها](LANGUAGE_SUPPORT.md)
- **کارگاه چت VibeLint AI به‌جای منوی سطح تحلیل:** صفحهٔ اصلی داشبورد یک محیط چت با شش کار سریع (تحلیل هوشمند، رفع مشکلات، تولید پرامپت، بهینه‌سازی، بررسی امنیت، ارزیابی کیفیت)، پرسش آزاد، حفظ مکالمه، پاسخ جریانی، Markdown و رنگ‌بندی کد، توقف و تولید دوباره، کپی پاسخ و کد، تاریخچهٔ اختیاری محلی، فارسی/انگلیسی، انتخاب خودکار داده‌های لازم، تنظیمات پیشرفته و پیش‌نمایش دقیق داده با تأیید صریح پیش از هر ارسال دارد. [docs/ai.md](docs/ai.md)
- **محدودهٔ هوشمند و سفارشی:** `--scan-mode smart` تست‌ها، فیکسچرها، بنچمارک‌ها، نمونه‌ها، گزارش‌های HTML تولیدشده و کتابخانه‌های شخص ثالث را از امتیاز اصلی جدا می‌کند و همهٔ گروه‌ها و مسیرهای مستثنا را در `report.scope` نشان می‌دهد؛ این موارد پوشش را کم یا امتیاز را ناقص نمی‌کنند. `full` همه‌چیز را تحلیل می‌کند و `custom` با `--include`، `--language`، `--only` و `--ignore` (شناسهٔ قاعده، شناسهٔ یافته یا `RULE:path`) کار می‌کند. پنل محدوده در داشبورد از فایل‌های انتخابی فرمان include می‌سازد. دسکتاپ به‌صورت پیش‌فرض هوشمند است.
- **مقایسهٔ دو نسخه بدون Git:** `vibelint compare BEFORE AFTER` دو پوشه، دو فایل فشرده یا ترکیب آن‌ها را می‌پذیرد و سلامت قبل/بعد، یافته‌های هر دسته، مشکلات جدید/برطرف‌شده/باقی‌مانده، فایل‌های اضافه/حذف/تغییرکرده و خلاصهٔ اثر تغییرات را گزارش می‌کند. داشبورد همین جدول و فهرست مسیرها را نشان می‌دهد. `--ai` بررسی اختیاری یافته‌های جدید و برطرف‌شده را اضافه می‌کند.
- **گزارش آمادگی انتشار:** `vibelint readiness PATH [--advisory-db FILE]` چک‌لیست ۰ تا ۱۰۰ برای مستندات، مجوز، پوشش `.gitignore` و `.env`، مانیفست/قفل وابستگی‌ها، توکن‌های حساس، بهداشت انتشار، شواهد تست و سلامت کد در محدودهٔ هوشمند می‌سازد و در صورت ارائهٔ پایگاه دادهٔ محلی JSON، تطابق با آسیب‌پذیری‌های شناخته‌شده را بررسی می‌کند. این بررسی الگومحور است و نبود قطعی اطلاعات حساس را اثبات نمی‌کند. خروج ۱ یعنی مسدود.
- **داشبورد:** کارت‌ها و فیلتر پروژه، پنل پوشش و ورودی‌ها، کارگاه چت AI، حالت تاریک، پنل محدوده، سهم زبان‌ها، درخت فایل‌های ارجاع‌شده، تاریخچهٔ محلی گزارش‌ها و نمودار واقعی روند سلامت، پنل مقایسه، قطعه‌کد یافته‌ها، نشان اطمینان و «مشکل احتمالی/پیشنهاد کیفیت»، فیلترهای پیشرفته، انتخاب چندگانهٔ یافته‌ها برای AI، خروجی خلاصهٔ Markdown و JSON کامل و چاپ/PDF بهینه. فهرست‌ها محدود می‌مانند: ۴۰ یافته در صفحه، ۶۰ پروژه، ۱۵۰ مورد پوشش، ۱۵۰۰ مسیر درخت و ۱۲ یافته در هر درخواست چت.
- **محدودهٔ اختیاری AI:** `--ai-project`، `--ai-language` و `--ai-module` فقط یافته‌های فعال در محدودهٔ انتخابی را برای پیش‌نمایش و payload در نظر می‌گیرند و `DUP001`های یکسان را خلاصه می‌کنند. محدوده فقط محلی است و به payload ارسالی اضافه نمی‌شود. پیش‌نمایش، رضایت صریح، پاک‌سازی، طرح‌واره‌های درگاه، تنظیمات سمت سرور و سهمیه‌ها حفظ شده‌اند. درگاه سطح سخت‌گیرانهٔ `chat` با جریان واقعی ارائه‌دهنده (SSE)، حذف برچسب‌های استدلال و جایگزین پیش از نخستین بایت اضافه شده است. مهلت ثابت ۴۵ ثانیه‌ای یا سقف ثابت توکن خروجی مدل دوباره اضافه نشده است.
- **دسکتاپ:** سه گزینهٔ صریح انتخاب پوشه، انتخاب فایل فشرده و کشیدن و رها کردن؛ انتخابگر بومی با فیلترهای فشرده و گزینهٔ همهٔ فایل‌ها؛ پیش‌نمایش فراداده؛ کنترل حالت اسکن/حافظه/هسته‌ها؛ پیشرفت واقعی با سرعت و زمان باقی‌مانده؛ لغو؛ پاک‌سازی فضای موقت؛ خطاهای دوزبانه؛ هم‌ارزی گزارش؛ تحلیل‌های اخیر، روند سلامت، حالت تاریک و امتیاز سلامت در خلاصهٔ نتیجه.
- **سازگاری:** `schema_version` همان `"1.0"` است و `projects` (با `frameworks`)، `generated_summary`، `scan_stats`، `scope`، `comparison`، `snippets` و نسبت‌های پوشش در `health.inputs` فیلدهای اختیاری افزایشی هستند؛ `mode` مقدار `"compare"` را می‌پذیرد. سرعت و زمان باقی‌ماندهٔ زنده از رویدادهای پیشرفت می‌آیند و در گزارش سریال‌شده قرار نمی‌گیرند تا خروجی بین اجراها و تعداد هسته‌ها بایت‌به‌بایت یکسان بماند. `health.algorithm_version` همان `"1.0"` است. نسخهٔ ابزار، دسکتاپ، اکشن، نصب‌کننده‌ها، مستندات و نمونه‌ها به ۰.۴.۰ به‌روز شده‌اند؛ دادهٔ دموی سایت عمداً گزارش‌های ضبط‌شدهٔ موتور ۰.۳.۰ را با همان برچسب نگه می‌دارد.

### مقایسه، آمادگی انتشار و خروجی CI

```sh
vibelint compare before.zip after.zip --format markdown -o compare.md
vibelint readiness . --format text
vibelint readiness . --write-baseline readiness-baseline.json --expires 2027-03-31 --reason "Legacy release triage"
vibelint readiness . --exceptions readiness-baseline.json --format json -o readiness.json
vibelint scan . --format sarif -o vibelint.sarif
vibelint readiness . --format sarif -o readiness.sarif
```

`compare` یافته‌ها را با همان هویت‌های مستقل از خط در `diff` تطبیق می‌دهد؛ در حالت مقایسه، `--fail-on` فقط یافته‌های `introduced` را بررسی می‌کند. `readiness` فایل‌های واقعی پروژه را بررسی می‌کند و ردیف‌های pass، warn، fail یا not_checked می‌سازد؛ بررسی آسیب‌پذیری فقط با پایگاه دادهٔ محلی JSON انجام می‌شود. هر یافته اثرانگشت پایدار `RF-...` دارد. استثناها در فایل JSON با فیلدهای `fingerprint`، `kind`، `path`، `reason` و `expires` نگهداری می‌شوند؛ یافتهٔ waiveشده با دلیل و تاریخ انقضا گزارش و از امتیاز خارج می‌شود و پس از تاریخ انقضا (به وقت UTC) خودکار به `expired` تبدیل شده و دوباره در امتیاز می‌آید. `--write-baseline` تاریخ انقضای آینده و دلیل غیرخالی می‌خواهد و توکن‌های حساس با اطمینان بالا را waive نمی‌کند. خطوط بلند در قطعه‌های هم‌پوشان بدون یافتهٔ تکراری اسکن می‌شوند و فایل‌های با پسوند ناشناخته بر پایهٔ محتوا رد یا بررسی می‌شوند.

خروجی `sarif` برای `scan`، `diff`، `compare` و `readiness` قطعی است و به `--threads` وابسته نیست. مسیرها نسبی و کدگذاری‌شده‌اند، شدت‌ها به error/warning/note نگاشت می‌شوند، نتیجه‌های کد اثرانگشت ۳۲ رقمی `vibelint/v1` و نتیجه‌های آمادگی اثرانگشت کامل `RF-...` در `vibelint-readiness/v1` دارند و موارد waiveشده با suppression خارجی پذیرفته‌شده می‌آیند. پیام‌ها فقط نام الگو، مسیر و شمارش دارند: مقدار خام توکن و شواهد حذف می‌شود. در `diff` و `compare` مقدار `baselineState` برای یافته‌های جدید `new`، موجود `unchanged` و رفع‌شده `absent` است. وایب‌لینت خودش چیزی را به GitHub آپلود نمی‌کند.

`vibelint init [PATH]` در یک پوشهٔ موجود پروژه (پیش‌فرض `.`) یک `vibelint.toml` شروع به‌صورت آفلاین می‌سازد. فایل‌های موجود بدون `--force` دست‌نخورده می‌مانند و `--dry-run` فقط برنامه را نشان می‌دهد. `--github-workflow` ورک‌فلوی `.github/workflows/vibelint.yml` و `--hook` (قابل تکرار) هوک‌های `.githooks/pre-commit` یا `pre-push` را می‌سازد. `--install-hooks` هوک‌ها را فقط پس از تأیید تعاملی یا با `--yes` در پوشهٔ هوک گیت کپی می‌کند؛ در غیر این صورت با `git config core.hooksPath .githooks` فعال می‌شوند. هوک‌های ساخته‌شده با `VIBELINT_SKIP_HOOKS=1` یا نبودن `vibelint` در `PATH` رد می‌شوند.

### بررسی امنیتی پیش از اشتراک‌گذاری

`vibelint share [PATH]` یک بررسی ساده و آفلاین برای پیش از فرستادن پوشه، بارگذاری ZIP یا تحویل پروژه به شخص دیگر است. سه پرسش را پاسخ می‌دهد: چه چیزی را باید حذف کنم، چه چیزی را باید پاک‌سازی کنم، و آیا اشتراک‌گذاری امن است؟ هیچ فایل ورودی را تغییر نمی‌دهد، حذف یا جابه‌جا نمی‌کند و هرگز مقدار کلید پیداشده را چاپ، ثبت یا ذخیره نمی‌کند. مسیرها و نام فایل‌ها در گزارش می‌آیند، پس خود گزارش را خصوصی بدانید.

| نتیجه | معنا | کد خروج |
| --- | --- | --- |
| **قرمز** | دست‌کم یک یافتهٔ با شدت زیاد: کلید احتمالی، فایل `.env`، کلید خصوصی یا فایل اعتبارنامه. هنوز به اشتراک نگذارید. | ۱ |
| **زرد** | یافتهٔ با شدت زیاد نیست، اما فایل یا پوشهٔ اضافه، هشدار یا مورد نیازمند بازبینی دستی وجود دارد. پیش از اشتراک‌گذاری بازبینی کنید. | ۰ |
| **سبز** | در محدودهٔ اسکن‌شده چیزی پیدا نشد. با این حال یک بار خودتان فایل‌ها را پیش از ارسال مرور کنید. | ۰ |

چه چیزی بررسی می‌شود:

- **کلیدها در فایل‌های متنی:** توکن‌های سرویس‌دهنده‌ها و ابزارها (AWS، GitHub، GitLab، OpenAI/Anthropic و کلیدهای سازگار، Stripe، Slack، Discord، Google، SendGrid، Twilio، npm، PyPI، Hugging Face، DigitalOcean، Telegram، age، Azure و احراز هویت رجیستری)، بلوک‌های کلید خصوصی از جمله PuTTY، رمزها و توکن‌های hardcode عمومی، اعتبارنامه در نشانی اتصال، JWT و سرآیند Bearer. هر یافته قاعده، مسیر و شماره خط را گزارش می‌کند و قاعدهٔ اختصاصی توکن روی همان خط اولویت دارد.
- **فایل‌های محیطی:** `.env`، `.env.local`، گونه‌های `.env.*` و `.envrc` حذف با شدت زیاد هستند؛ `.env.example`، `.env.sample`، `.env.template`، `.env.dist`، `.env.defaults` و گونه‌های دارای این واژه‌ها قالب محسوب می‌شوند. قالب‌ها و نمونه‌ها هم برای کلید واقعی‌نما اسکن می‌شوند.
- **کلیدهای خصوصی و اعتبارنامه‌ها:** کلید خصوصی SSH، فایل‌های `.key`، `.p12`، `.pfx`، `.p8`، `.jks`، `.keystore`، `.ppk`، `.kdbx`، فایل‌های `.pem` دارای محتوای کلید خصوصی و فایل‌های اعتبارنامه مانند `.git-credentials`، `.netrc`، `.pypirc`، `.aws/credentials`، `.docker/config.json`، `.kube/config`، اعتبارنامه‌های gcloud و GitHub CLI، اعتبارنامه‌های Cargo و gem، `.pgpass`، `.vault-token` و `credentials.tfrc.json`.
- **پوشه‌های اضافه:** پوشه‌های وابستگی (`node_modules`، `bower_components`، `.pnpm-store`، `Pods`)، خروجی ساخت (`target`، `dist`، `build`، `coverage`، `.next`، `.svelte-kit` و ...)، کش‌ها و محیط‌های مجازی (`.venv`، `venv`، `__pycache__`، `.gradle`، `.terraform` و ...)، کنترل نسخه (`.git`، `.svn`، `.hg`)، فرادادهٔ ویرایشگر (`.idea`، `.vscode`) و پوشه‌های فرادادهٔ سیستم‌عامل. هر پوشه یک بار گزارش می‌شود و داخل آن اسکن نمی‌شود؛ با حذف پوشه همهٔ محتوایش هم می‌رود.
- **فایل‌های اضافه:** فرادادهٔ سیستم‌عامل (`.DS_Store`، `Thumbs.db`، `desktop.ini`)، فایل‌های موقت و پشتیبان (`.bak`، `.tmp`، `.swp`، `~` و ...)، لاگ‌ها، آرشیوهای تودرتو و پایگاه‌های دادهٔ محلی (`.sqlite`، `.db` و ...؛ فایل‌های پایگاه داده مورد بازبینی‌اند و خودکار در فهرست حذف نمی‌آیند).

پاک‌سازی نمونه‌های ساختگی نتیجه را خوانا نگه می‌دارد: نمونه‌های واضح مانند `your_api_key_here`، `${VAR}`، `process.env.KEY`، `[REDACTED]`، توکن‌های تماماً `x`، مقدارهای `test`/`fake`/`example`، شمارنده‌های ساده، توکن نمونهٔ jwt.io و `postgres://user:password@localhost` رد می‌شوند. برای قاعده‌های با اطمینان بالا این روش محافظه‌کارانه است و برای مقداردهی‌های عمومی سخت‌گیرانه‌تر. ممکن است کلید واقعی‌ای که شبیه نمونه است از دست برود؛ و ممکن است کلید واقعی در فیکسچر تست هنوز قرمز شود.

```text
بررسی امنیتی پیش از اشتراک‌گذاری VibeLint
مورد بررسی: my-project
نتیجه: قرمز - هنوز به اشتراک نگذارید

این فایل‌ها و پوشه‌ها را پیش از اشتراک‌گذاری حذف کنید (3):
  - .env
  - deploy/id_rsa
  - node_modules/

این فایل‌ها را پاک‌سازی کنید و اگر کلید واقعی بوده آن را باطل و از نو بسازید (2):
  - .env
  - src/config.js

یافته‌ها (6):
  [زیاد] .env (env_file, حذف): فایل محیطی؛ تنظیمات محلی و اغلب داده‌های حساس دارد
  ...
```

محدوده و محدودیت‌ها:

- **ورودی‌ها:** هر پوشه یا هر قالب آرشیو پشتیبانی‌شده توسط وایب‌لینت (ZIP/ZIP64، TAR، TAR.GZ، TAR.XZ، TAR.BZ2، TAR.ZST، GZIP، 7Z؛ RAR رد می‌شود). آرشیوها در همان فضای موقت خصوصی `scan` با همان محدودیت‌ها باز می‌شوند و ورودی‌های ردشده به‌صورت هشدار گزارش می‌شوند. symlink، junction و ورودی‌های ویژه هرگز دنبال نمی‌شوند؛ پیوندی که از هدف خارج شود یا حلقه بسازد هشدار می‌گیرد.
- **قالب‌ها:** `--format text` (پیش‌فرض)، `json` (نام فیلدهای پایدار، نسخهٔ طرح‌واره `1.0`)، `markdown` و `html` (خودبسنده، آفلاین، بدون اسکریپت و با CSP سخت‌گیرانه). `--lang fa` متن، Markdown و HTML را فارسی و راست‌به‌چپ می‌کند؛ JSON برای ابزارها انگلیسی می‌ماند. خروجی برای ورودی یکسان قطعی است و رنگ فقط در متن تعاملی استفاده می‌شود و با `--no-color` یا `NO_COLOR` خاموش می‌شود.
- **پوشش و سقف‌ها:** فایل‌های متنی تا ۶۴ مگابایت اسکن می‌شوند؛ فایل بزرگ‌تر یافتهٔ `warning.truncated` می‌دهد. خطوط در قطعه‌های ۱ مگابایتی با هم‌پوشانی ۴۰۹۶ بایت جریانی می‌شوند تا یک کلید دو بار گزارش نشود؛ خط خیلی بلند `warning.long_line` اضافه می‌کند. UTF-8، UTF-8 BOM و UTF-16 LE/BE رمزگشایی می‌شوند و محتوای دودویی (امضای شناخته‌شده، بایت صفر یا نسبت بالای بایت‌های کنترلی) رد می‌شود. فایل‌های خوانده‌نشده و ورودی‌های ردشدهٔ آرشیو هشدار می‌گیرند. حداکثر ۴۰۰ یافته فهرست می‌شود و آخری `warning.findings_limit` است.
- **کد خروج:** ۰ برای سبز یا زرد، ۱ برای قرمز، ۲ برای استفادهٔ نامعتبر، مسیر خوانده‌نشده، آرشیو پشتیبانی‌نشده یا ناامن، یا مسیر خروجی ردشده. `-o` هرگز فایل موجود را بازنویسی نمی‌کند. یافته‌ها در هیچ قالبی مقدار کلید را در خود ندارند.

### امتیاز سلامت پروژه

هر گزارش یک نمرهٔ قطعی از ۰ تا ۱۰۰ با نمرهٔ حرفی (A+ تا F)، تفکیک دسته‌ها و توضیح قابل بازبینی دارد:

- چهار دستهٔ وزن‌دار: کد مرده (۳۰)، کد تکراری (۲۰)، پیچیدگی (۲۰)، وابستگی‌ها (۳۰).
- یافته‌ها بر اساس شدت، اطمینان و بزرگی (اندازهٔ گروه تکراری، پیچیدگی بالاتر از حد، تعداد ماژول‌های چرخه) وزن می‌گیرند و بر واحدهای متناسب با اندازهٔ پروژه تقسیم می‌شوند؛ پس پروژهٔ بزرگ فقط به‌خاطر بزرگی جریمه نمی‌شود.
- قانون‌های غیرقابل اندازه‌گیری با ذکر دلیل «قابل اعمال نیست» علامت می‌خورند و بی‌صدا ۱۰۰ نمی‌گیرند.
- پروژه‌های خالی، خیلی کوچک (کمتر از ۳۰ خط منطقی) یا کاملاً ناموفق در تحلیل، «دادهٔ ناکافی» با `score: null` می‌گیرند، نه ۱۰۰.
- تحلیل ناقص نمرهٔ «موقت» با سقف ۹۴ می‌دهد.
- `--only` دسته‌های غیرفعال را علامت می‌زند و از وزن‌دهی خارج می‌کند.

مدل کامل، فرمول‌ها، مثال‌های عددی و محدودیت‌ها در [docs/health-score.md](docs/health-score.md) آمده است. امتیاز فقط نشان‌دهندهٔ مشکلاتی است که وایب‌لینت می‌تواند تشخیص دهد و تضمینی برای درستی، امنیت، عملکرد یا کیفیت کلی نرم‌افزار نیست.

### کارت گزارش، نشان سلامت و نقد طنزآمیز

![کارت فارسی با تم تیره و امتیاز پروژهٔ نمونه](docs/assets/cards/polyglot-fa-dark.png)

- **کارت اشتراکی:** `vibelint scan . --card report.png` یا `report.svg`؛ ساخت محلی با فونت‌های همراه Vazirmatn و JetBrains Mono، دو تم (کرم روشن و شکلاتی تیره)، دو اندازه (۱۲۰۰×۶۳۰ و ۱۰۸۰×۱۰۸۰)، انگلیسی و فارسی راست‌به‌چپ، `--project-name` اختیاری (پیش‌فرض خالی) و `--roast` اختیاری. کارت هیچ کد سورس، مسیر یا نام کاربری ندارد. نمونه‌ها در [docs/assets/cards/](docs/assets/cards/) و راهنما در [docs/share-cards.md](docs/share-cards.md).
- **بج:** `vibelint scan . --badge health.svg --badge grade=grade.svg`؛ SVG محلی، قطعی، دسترس‌پذیر با `<title>`، رنگ‌بندی دقیق نمره، حالت صریح «دادهٔ ناکافی»، بدون جاوااسکریپت و بدون ارجاع خارجی. راهنما: [docs/badges.md](docs/badges.md).
- **رست کد:** `vibelint scan . --roast --lang fa` (و `--roast-seed N`)؛ موتور شوخی قالبی و آفلاین با ۷۷ پیام اصیل برای هر زبان در ۱۱ دسته که فقط از روی یافته‌های واقعی انتخاب می‌شود. بدون LLM، بدون شبکه، بدون ساختن یافتهٔ الکی و بدون مسخره کردن اسکن ناقص یا خالی. داشبورد HTML هم دکمهٔ عملی «رست کد» دارد. راهنما: [docs/roast-mode.md](docs/roast-mode.md).

### قوانین و زبان‌های پشتیبانی‌شده

| قانون | شدت پیش‌فرض | دسته | چه چیزی را گزارش می‌کند |
| --- | --- | --- | --- |
| `DEAD001` | متوسط | کد مرده | ماژولی که از هیچ نقطهٔ ورود شناخته‌شده‌ای در دسترس نیست؛ زنجیره‌های قطع‌شده یک یافته با شواهد هستند. |
| `DEAD002` | کم | کد مرده | تابع آزاد خصوصی Rust، تابع غیرخارجی JS/TS، تابع داخلی Python/Go یا متد خصوصی Java بدون ارجاع حل‌شده. |
| `DUP001` | متوسط | کد تکراری | بدنهٔ توابع هم‌خانواده با دنبالهٔ توکنی استانداردشده یکسان. فقط تطبیق ساختاری است؛ رفتار ممکن است متفاوت باشد. |
| `CPLX001` | کم | پیچیدگی | پیچیدگی حلقه‌ای هر تابع، فقط وقتی اکیداً بالاتر از `max_complexity` (پیش‌فرض ۱۰) باشد. |
| `DEP001` | متوسط | وابستگی‌ها | چرخه‌های import زمان اجرا در JS/TS، Python، Go و Java همراه با مسیر بستهٔ واقعی. |
| `DEP002` | کم | وابستگی‌ها | وابستگی‌های مستقیم زمان اجرا در `package.json` که هیچ فایل تحلیل‌شده‌ای import نمی‌کند، فقط وقتی شواهد کامل باشد. |

| خانواده | پارسر | توضیح |
| --- | --- | --- |
| Rust (`.rs`) | `syn` 2 | دسترسی‌پذیری ماژول، توابع آزاد خصوصی، تکرار، پیچیدگی. `mod` هرگز چرخهٔ زمان اجرا نیست. |
| JavaScript، TypeScript، JSX، TSX | Oxc 0.158 | هر شش قانون، شامل مسیرهای `tsconfig`، barrel، چرخه‌های زمان اجرا و وابستگی‌های بلااستفادهٔ `package.json`. |
| Python (`.py`، `.pyi`) | tree-sitter | دسترسی‌پذیری، توابع خصوصی ماژول، تکرار، پیچیدگی، چرخه‌های import زمان اجرا. |
| Go (`.go`، `go.mod`) | tree-sitter | دسترسی‌پذیری پکیج از `main` و تست‌ها، توابع و متدهای exportنشده، تکرار، پیچیدگی، چرخه‌های import پکیج. |
| Java (`.java`) | tree-sitter | دسترسی‌پذیری پکیج، متدهای خصوصی، تکرار، پیچیدگی، چرخه‌های ارجاع زمان اجرا بین پکیج‌ها. |

همهٔ پارسرها داخل فایل اجرایی کامپایل شده‌اند و نصب این زبان‌ها لازم نیست. ماتریس کامل در [docs/rules-coverage.md](docs/rules-coverage.md) و نتایج دقت در [docs/accuracy.md](docs/accuracy.md) است.

### مقایسه با گیت

</div>

```sh
vibelint diff . --base HEAD --format html -o changes.html
vibelint diff . --base origin/main --fail-on medium --format json
```

<div dir="rtl">

`diff` درخت کامیت پایه را (بدون checkout، با `gix`) با درخت کاری (فایل‌های stage شده، تغییرات stage نشده و فایل‌های untracked مجاز) مقایسه می‌کند. یافته‌ها با هویت‌های مستقل از شماره خط به چهار وضعیت `introduced`، `existing`، `resolved` و `unknown` تقسیم می‌شوند و تغییر نام فایل‌های هم‌محتوا با هش محتوا تشخیص داده می‌شود. اگر آخرین import یک فایل قدیمی را حذف کنید، ماژول مرده در همان فایلی که تغییری نکرده گزارش می‌شود. اگر فایلی تحلیل نشود، مقایسه‌های متأثر `unknown` می‌شوند و کد خروج ۳ است.

### اکشن گیت‌هاب و MCP

اکشن مرکب در ریشهٔ مخزن روی push و pull_request در حالت‌های `scan`، `diff` یا `compare` اجرا می‌شود، آرتیفکت گزارش می‌سازد، خلاصهٔ جاب می‌نویسد و خروجی‌های `health-score`، `grade`، `total-findings`، `introduced-findings`، `dead-code-count`، `duplicate-count`، `complexity-count`، `analysis-status` و `report-path` را می‌دهد. حالت `mode: compare` پوشه یا آرشیو قبلی `base-path` را با `path` بدون نیاز به تاریخچهٔ گیت مقایسه می‌کند و فقط یافته‌های `introduced` را در `fail-on` می‌سنجد. `format: sarif` فایل `.vibelint-action/vibelint-report.sarif` را برای بارگذاری اختیاری در GitHub code scanning می‌نویسد. حداقل دسترسی (`contents: read`) به‌صورت پیش‌فرض، بررسی هش SHA-256 فایل اجرایی، بدون `pull_request_target`، بدون تزریق شل، راهنمای صریح برای کلون‌های کم‌عمق و کامنت اختیاری پول‌ریکوئست بدون تکرار. برای آزمایش محلی می‌توانید با ورودی `vibelint-bin` یک باینری محلی بدهید. مرجع کامل و شش نمونهٔ ورک‌فلو در [docs/github-action.md](docs/github-action.md).

`vibelint mcp --stdio --root /absolute/path/to/project` یک سرور محلی و فقط‌خواندنی MCP روی stdio با شش ابزار `vibelint_scan`، `vibelint_diff`، `vibelint_compare`، `vibelint_readiness`، `vibelint_explain_rule` و `vibelint_get_finding` راه می‌اندازد. نمونهٔ تنظیمات در [docs/mcp/README.md](docs/mcp/README.md).

### نصب و سازگاری

[نسخهٔ پایدار](https://github.com/zyron-orion/VibeLint/releases/latest) را برای سیستم‌عامل خود دانلود کنید و هش آن را با `SHA256SUMS` بسنجید. برای ساخت نسخهٔ ۰.۵.۰ از همین سورس، به Rust نسخهٔ ۱.۹۷ یا بالاتر و کامپایلر C نیاز دارید. در پوشهٔ اصلی سورس دستور `cargo install --path . --locked` را اجرا کنید.

| سیستم‌عامل | x64 | ARM64 |
| --- | --- | --- |
| لینوکس | glibc و musl | musl |
| مک | اینتل | اپل سیلیکون |
| ویندوز | x64 | آزمایشی |

هر هفت خروجی نسخهٔ ۰.۳.۰ یک پروژهٔ نمونه را اسکن کردند. [نتایج اصلی](https://github.com/zyron-orion/VibeLint/actions/runs/50488462488) · [آزمایش معماری‌های دیگر](https://github.com/zyron-orion/VibeLint/actions/runs/50488935854) · [راهنمای نصب](docs/installation.md)

### بررسی اختیاری با هوش مصنوعی

وایب‌لینت به‌صورت پیش‌فرض آفلاین است. بررسی اختیاری AI فقط با رضایت صریح شما و از طریق دروازهٔ `https://vibelint.zyrondev.ir/v1/review` انجام می‌شود و کاربر هرگز کلید API، آدرس سرویس‌دهنده یا نام مدل را وارد نمی‌کند. سه سطح دارد:

- `summary` (پیش‌فرض): `vibelint scan . --ai` فقط زبان، نوع تحلیل و شش شمارش کلی قوانین را پیش‌نمایش می‌دهد؛ بدون کد، مسیر، نام فایل یا نام پروژه.
- `findings`: `vibelint scan . --ai --ai-mode findings` حداکثر ۱۵ خلاصهٔ پاک‌سازی‌شده از یافته‌ها (قانون، شدت، اطمینان، دسته، وضعیت، شواهد پاک‌سازی‌شده و اندازه‌گیری‌ها) را می‌افزاید؛ بدون مسیر و کد سورس.
- `context`: `vibelint scan . --ai --ai-mode context --ai-finding <id> --ai-goal explain|fix|prompt` یک یافتهٔ پاک‌سازی‌شده و قطعهٔ کوتاهی از اطراف خط آن (حداکثر ۲۵ خط و ۴۰۰۰ نویسه پس از پاک‌سازی) را می‌فرستد. فایل‌های شبیه اعتبارنامه رد می‌شوند.

پیش از ارسال، بدنهٔ دقیق JSON چاپ می‌شود و در حالت تعاملی تأیید گرفته می‌شود؛ در حالت غیرتعاملی `--ai-confirm` لازم است. پنل داشبورد همان پیش‌نمایش دقیق را نشان می‌دهد، تأیید صریح می‌خواهد و انتخاب سطح، نمایش بارگذاری، لغو، تلاش دوباره، پیام سهمیه/در دسترس نبودن، کپی پاسخ و کپی پرامپت تعمیر را دارد. در بارگذاری اولیه هیچ درخواستی نمی‌فرستد و از `file://` کار می‌کند. خروجی مدل فقط به‌صورت متن نمایش داده می‌شود. خطا یا اتمام سهمیه گزارش آفلاین و کد خروج را تغییر نمی‌دهد. جزئیات داده‌ها، پاک‌سازی، هزینه و راهنمای گرداننده در [docs/ai.md](docs/ai.md) است.

### حریم خصوصی

- تحلیل کاملاً محلی است: پارس، قوانین، امتیاز، کارت‌ها و داشبوردها همه داخل پروسهٔ وایب‌لینت اجرا می‌شوند.
- بدون تله‌متری و بدون فراخوانی مدل به‌صورت پیش‌فرض. بررسی اختیاری AI فقط پس از تأیید صریح از طریق کلادفلر و سرویس خارجی (و در صورت تنظیم، سرویس پشتیبان) انجام می‌شود. سطح ۱ فقط زبان، نوع تحلیل و شمارش‌ها؛ سطح ۲ خلاصه‌های پاک‌سازی‌شدهٔ یافته‌ها بدون مسیر؛ و سطح ۳ یک یافته به‌همراه قطعهٔ کدی که خودتان تأیید می‌کنید را می‌فرستد. پاسخ‌ها کلید API، خطای خام سرویس‌دهنده یا مشخصات مدل را برنمی‌گردانند؛ با این حال هویت مدل را نمی‌توان کاملاً پنهان کرد و خروجی مدل ممکن است نادرست باشد.
- فقط‌خواندنی: فایل‌های مخزن داده هستند؛ کد پروژه هرگز اجرا و سورس هرگز ویرایش نمی‌شود. `vibelint share` هیچ ورودی را تغییر نمی‌دهد، حذف یا جابه‌جا نمی‌کند و هرگز مقدار کلید پیداشده را چاپ، ثبت یا ذخیره نمی‌کند؛ گزارش آن مسیرها و نام فایل‌ها را دارد، پس آن را خصوصی بدانید.
- تنها نوشتن‌های عادی محلی عبارت‌اند از خروجی‌هایی که خودتان با `-o`، `--card` و `--badge` درخواست می‌کنید، ورودی‌های کش ماندگار محتوامحور در پوشهٔ کش کاربر (`--no-cache` یا `VIBELINT_NO_CACHE=1` آن را غیرفعال می‌کند) و فضای موقت خصوصی فایل فشرده که پس از پایان، خطا یا لغو پاک می‌شود.
- صفحهٔ معرفی در `site/` ایستا است، کوکی و ردیاب ندارد و فونت‌ها را از همان دامنه سرو می‌کند.
- گزارش HTML مسیرها و شواهد پروژه را در خود دارد؛ قبل از اشتراک‌گذاری آن را بررسی کنید.

### محدودیت‌های شناخته‌شده (۰.۵.۰)

- **آمادگی:** تشخیص الگومحور است و نبود اطلاعات حساس را اثبات نمی‌کند؛ اعتبار استثناها به همان اندازهٔ فایل استثناست. ساخت baseline تاریخ انقضای آینده و دلیل می‌خواهد، توکن‌های حساس با اطمینان بالا را waive نمی‌کند و استثنای منقضی خودکار فعال می‌شود. هوک‌های ساخته‌شده اگر `vibelint` در `PATH` نباشد خود را رد می‌کنند.
- **بررسی پیش از اشتراک‌گذاری:** این بررسی یک اسکنر الگومحور است و اثبات امن بودن پوشه نیست. آرشیوهای رمزدار یا اسناد رمزدار را باز نمی‌کند، داخل پوشه‌های اضافه‌ای که گزارش می‌کند را اسکن نمی‌کند (کل پوشه برای حذف فهرست می‌شود)، محتوای دودویی را رد می‌کند، فایل‌های متنی را در ۶۴ مگابایت و فهرست را در ۴۰۰ یافته محدود می‌کند. ممکن است کلید واقعی‌ای که شبیه نمونه است از دست برود و فیکسچر تست هنوز قرمز شود. تاریخچهٔ گیت، پیام‌های کامیت و فرادادهٔ فایل بررسی نمی‌شوند.
- **SARIF:** خروجی فقط محلی نوشته می‌شود و وایب‌لینت آن را آپلود نمی‌کند. GitHub code scanning به مرحلهٔ جداگانهٔ `upload-sarif` با دسترسی مناسب نیاز دارد و برای هر نوع مخزنی در دسترس نیست. SARIF شناسهٔ قاعده، مسیر نسبی، اثرانگشت و نام الگو را دارد و مقدار خام توکن یا شواهد را در خود ندارد.
- **فایل‌های فشرده:** RAR شناسایی می‌شود اما استخراج نمی‌شود؛ جریان‌های مستقل `.bz2`/`.xz`/`.zst` (نه TAR) پشتیبانی نمی‌شوند؛ بازنویسی ZIP64 برای ورودی تکراری با حجم بیش از ۴ گیگابایت آزمایش نشده است؛ فایل رمزدار رد می‌شود و رمز پرسیده نمی‌شود.
- **جریان و حافظه:** دسته‌بندی محدود برای `scan` (CLI، MCP، دسکتاپ و فشرده) اعمال می‌شود. `vibelint diff` هنوز snapshot پایهٔ گیت را یک‌جا می‌سازد؛ واقعیت‌های فشردهٔ پارس‌شده و متن Rust برای اسکن ماکروها پس از هر دسته نگه داشته می‌شوند.
- **زبان‌ها:** تحلیل کامل شش‌قانونی همچنان محدود به Rust، JS/TS/JSX/TSX، Python، Go و Java است. اسکریپت‌های Vue/Svelte/HTML بدون قالب و استایل تحلیل می‌شوند؛ C، C++، C#، PHP، Ruby، Kotlin، Swift، Dart، Lua، Scala، Shell و PowerShell آداپتور AST برای پیچیدگی و تکرار بدنه دارند و ادعای شش‌قانونی یا کد مرده ندارند؛ فرمت‌های ساختاری فقط بررسی محدود یا فهرست‌برداری‌اند. Latin-1/Windows-1252 رمزگشایی نمی‌شود.
- **سلامت:** اگر کمتر از ۵۰٪ فایل‌های کشف‌شده تحلیل شده باشند، امتیاز موقت و با سقف ۹۴ است؛ فرادادهٔ `.git` از مخرج پوشش حذف شده است. پروژه‌های خیلی کوچک در امتیاز هر پروژه هم «دادهٔ ناکافی» می‌گیرند.
- **داشبورد:** همهٔ دادهٔ گزارش برای کار آفلاین از `file://` در یک سند JSON جا می‌گیرد؛ رندر با صفحه‌بندی و سقف‌ها محدود است اما هزینهٔ پارس JSON اولیه با بزرگی گزارش رشد می‌کند.
- `DEAD002` در Rust فقط توابع آزاد خصوصی را پوشش می‌دهد؛ آیتم‌های عمومی، `#[test]`، `#[cfg]`، نام‌های ارجاع‌شده در ماکرو و آیتم‌های `impl`/trait محافظت یا رد می‌شوند. بدنهٔ ماکروها باز نمی‌شود.
- حل import در JS/TS شامل importهای نسبی، مسیرهای `tsconfig`، صادرات پکیج و نقاط ورود رایج Next.js است؛ specifierهای محاسبه‌شده و aliasهای webpack/vite خارج از `tsconfig.json` حل نمی‌شوند و ادعاهای متأثر را با پیام تحلیل سرکوب می‌کنند.
- `DUP001` تطبیق ساختاری توکن است، نه اثبات رفتار یکسان. بدنه‌های خیلی کوچک و ماکروهای مبهم رد می‌شوند.
- `DEP002` فقط `package.json` را و فقط وقتی شواهد import کامل باشد ارزیابی می‌کند.
- امتیاز سلامت فقط بازتاب شش قانون و فایل‌هایی است که وایب‌لینت توانسته پارس کند. شمارش خطوط منطقی تقریبی است و ثابت‌های اشباع و وزن‌ها انتخاب‌های کارشناسی نسخهٔ `health-v1.0` هستند.
- فایل‌های UTF-8 نامعتبر، فایل‌های دارای خطای پارس و فایل‌های بزرگ‌تر از `max_file_bytes` پوشش ناموفق حساب می‌شوند؛ گزارش نوشته می‌شود و کد خروج ۳ است.
- پیمایش، فایل‌های ignore را رعایت می‌کند و `.git`، `node_modules`، `target`، `vendor`، `dist`، `build`، `coverage`، کش‌ها و فایل‌های minified/lock را رد می‌کند. symlink و junction هرگز دنبال نمی‌شوند.
- سرور MCP فقط stdio محلی است. دیمن میزبان، حالت watch یا ویرایش خودکار وجود ندارد.
- دموی صفحهٔ معرفی فقط تحلیل‌های نمونهٔ همراه مخزن را نشان می‌دهد و کد دلخواه را در مرورگر اسکن نمی‌کند.
- سقف توکن پاسخ را ارائه‌دهنده تعیین می‌کند. وایب‌لینت برای دریافت پاسخ مدل محدودیت زمانی تعیین نمی‌کند. برای لغو، در داشبورد «لغو» و در ترمینال `Ctrl+C` را بزنید. مهلت برقراری اتصال اولیه در خط فرمان پنج ثانیه است.
- بررسی اختیاری AI به دروازهٔ مستقر و `curl` سیستم نیاز دارد؛ وقتی سرویس در دسترس نباشد یا سهمیه تمام شود، گزارش آفلاین و کد خروج تغییر نمی‌کند اما پیشنهادی اضافه نمی‌شود.
- پاک‌سازی الگومحور است و ممکن است همهٔ مقادیر حساس سفارشی را نگیرد؛ پیش‌نمایش دقیق را پیش از ارسال ببینید و هرگز اعتبارنامه وارد نکنید. خروجی مدل ممکن است اشتباه باشد، کل مخزن را نمی‌بیند، کد اجرا یا فایل را ویرایش نمی‌کند و پیشنهادها باید بررسی و آزمایش شوند.

### توسعه، مستندات و مجوز

</div>

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
cargo run --locked -- --help
node --test gateway/test.mjs
```

<div dir="rtl">

مستندات: [فایل‌های فشرده](docs/archives.md) · [پشتیبانی زبان‌ها](LANGUAGE_SUPPORT.md) · [دسکتاپ](docs/desktop.md) · [امنیت](SECURITY_REVIEW.md) · [عملکرد](PERFORMANCE_REPORT.md) · [دقت](ACCURACY_REPORT.md) · [وضعیت پیاده‌سازی](IMPLEMENTATION_STATUS.md) · [یادداشت انتشار ۰٫۵٫۰](docs/release-v0.5.0.md) · [یادداشت انتشار ۰٫۴٫۰](docs/release-v0.4.0.md) · [امتیاز سلامت](docs/health-score.md) · [کارت‌ها](docs/share-cards.md) · [رست](docs/roast-mode.md) · [بررسی اختیاری AI](docs/ai.md) · [اکشن گیت‌هاب](docs/github-action.md) · [نصب و پلتفرم‌ها](docs/installation.md) · [بج‌ها](docs/badges.md) · [وب‌سایت](docs/website.md) · [پوشش قوانین](docs/rules-coverage.md) · [دقت](docs/accuracy.md) · [MCP](docs/mcp/README.md) · [اسکیمای JSON](docs/schema/vibelint-report-v1.0.schema.json) · [تاریخچهٔ تغییرات](CHANGELOG.md) · [مشارکت](CONTRIBUTING.md) · [گزارش راستی‌آزمایی AI](AI_REVIEW.md) · [گزارش راستی‌آزمایی](REVIEW.md).

مشارکت شما خوش‌آمد است؛ اول [CONTRIBUTING.md](CONTRIBUTING.md) را بخوانید. مجوز پروژه MIT است ([LICENSE](LICENSE)) و فونت‌های همراه در `src/assets/fonts/` تحت مجوز SIL Open Font License 1.1 هستند.

</div>
