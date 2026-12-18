<a name="english"></a>
<p align="center" dir="ltr"><a href="#persian">Persian</a> &nbsp; | &nbsp; <a href="#english">English</a></p>

# VibeLint 0.2.0

VibeLint is a local, offline reviewer for codebases after a coding session. It reports dead-code
candidates, structural duplicates, cyclomatic complexity, local runtime dependency cycles and
potentially unused packages, and it can compare the working tree against a base Git revision so
it finds regressions in files you never edited.

- **No network, no execution.** Repository files are read as data. VibeLint never runs project
  scripts, `build.rs`, macros, Cargo, npm or repository tools, and it never checks out, resets or
  commits anything. The only normal write is a report you explicitly request with `-o`.
- **Deterministic by construction.** Output is sorted and independent of traversal order and
  thread count; JSON contains no timestamps, durations or absolute host paths.
- **One typed model, six formats.** `text`, `compact`, `json`, `markdown`, `html` and `prompt` render the same
  report (rule IDs, evidence, counts, locations).

[Download VibeLint](https://github.com/zyron-orion/VibeLint/releases/latest) · [Dashboard example](docs/examples/scan-polyglot.html)

![VibeLint dashboard showing a polyglot scan](docs/dashboard.png)

## Review a project

VibeLint supports Rust, JavaScript, TypeScript, JSX, TSX, Python, Go and Java. The new language parsers are compiled into the executable. A scan does not need those languages installed.

```sh
vibelint scan . --format compact
vibelint scan . --format html -o report.html
vibelint diff . --base HEAD --format html -o changes.html
vibelint mcp --stdio --root /absolute/path/to/project
```

Open the standalone HTML report locally in a browser. The dashboard follows your browser language on first use. Select **فارسی** or **English** in the header to switch without losing filters or expanded evidence. The selection is remembered when the browser allows local storage. Original analyzer messages and raw evidence remain unchanged. Vazirmatn is embedded under the SIL Open Font License. Press `/` to search. Print / PDF includes all filtered pages. Save JSON exports the full report, including the language field used by the dashboard.

گزارش را در مرورگر باز کنید و از بالای صفحه «فارسی» را انتخاب کنید. نام فایل‌ها و شناسه‌ها چپ‌به‌راست می‌مانند. برای مشاهدهٔ شواهد فنی، روی ردیف هر یافته بزنید.

Select a chart bar to filter, search by path or message, inspect a finding and use Reset filters to return to the full list. Use a new output filename for every report. The HTML contains project paths and evidence, so review it before sharing.

[Agent setup](docs/mcp/README.md) · [Accuracy and limits](docs/accuracy.md) · [Verification](REVIEW.md)

## First scan on Windows

With Rust stable and the Windows build tools installed, open PowerShell in the folder containing `Cargo.toml`. The first build may download dependencies. Scanning runs locally.

```powershell
cargo build --release --locked
.\target\release\vibelint.exe scan . --format compact
```

Replace `.` after `scan` with a quoted project path to review another folder. Compact output shows one line per finding. Use the default text format for details.

## Rules

| Rule | Default severity | Category | What it reports |
| --- | --- | --- | --- |
| `DEAD001` | medium | dead | A module unreachable from all known entry points. A disconnected chain is reported as a unit of evidence (head, children, root set, missing path). Suppressed when unresolved evidence (computed dynamic imports, unresolved imports, glob re-exports) could reach the module, and skipped with an explicit `no-entry` diagnostic when a package has no entry point. |
| `DEAD002` | low | dead | A private Rust free function, non-exported JS/TS function, internal Python or Go callable, or private Java method, with no resolved reference in its supported scope. Function values, callbacks and JSX uses count as uses. Self-recursion alone does not count as external use. Functions in an already unreachable module are not reported again. |
| `DUP001` | medium | duplicates | Nontrivial function bodies in the same language family with the same canonical token sequence (formatting, comments and consistently bound parameter/local names normalized away; operators, literals, free identifiers, property keys, member names, call targets and control flow preserved). Each group is reported once with all locations. **Structural match only: behavior may differ.** |
| `CPLX001` | low | complexity | Cyclomatic complexity approximation per function; reported only when strictly above `max_complexity` (default 10). |
| `DEP001` | medium | deps | Local runtime import cycles (strongly connected components with at least two JS/TS or Python modules, Go packages or Java packages), one finding per component with a real closed edge path. Type-only edges are excluded; Rust `mod` containment is never a runtime cycle. |
| `DEP002` | low | deps | Potentially unused direct runtime dependencies in `package.json`, only when import evidence is complete. Subpaths, side-effect imports, scoped packages, tooling packages, implicit framework dependencies and script-launched binaries are accounted for. |

The full per-rule and per-language matrix, counting rules and documented limits live in
[docs/rules-coverage.md](docs/rules-coverage.md).

## Installation

Requirements:

- Stable Rust (the crate declares `rust-version = "1.97"`; local verification used Rust 1.100.1).
- A C compiler for the bundled Tree-sitter grammars and SHA-1 code in the `gix` dependency (the GNU toolchain used locally needs
  `gcc` on `PATH`; MSVC, clang and Apple's toolchain work the same way).
- Git is needed only for `vibelint diff`. `vibelint scan` runs in any directory.

From a source checkout:

```sh
cargo install --path . --locked
```

or build and run in place:

```sh
cargo build --release --locked
./target/release/vibelint --help
```

`Cargo.lock` is committed, so `--locked` resolves the exact dependency versions recorded there.
The project is not published to crates.io (`publish = false`) and does not contact the network
at analysis time. The committed `.github/workflows/ci.yml` runs the same commands on Linux,
macOS and Windows with the host default toolchain.

## Command-line interface

```text
vibelint scan [PATH] [OPTIONS]
vibelint diff [PATH] [--base REV] [OPTIONS]
vibelint --help
vibelint --version
```

`PATH` defaults to the current directory. `scan` works outside Git. `diff` requires a local Git
worktree and restricts the comparison to the selected directory within it; `--base` defaults to
`HEAD` and may be any local revision Git can resolve.

Shared options (both subcommands):

| Option | Meaning |
| --- | --- |
| `--format text\|compact\|json\|markdown\|html\|prompt` | Output format, default `text`. |
| `-o, --output FILE` | Write the report to `FILE` instead of stdout. `FILE` is resolved relative to the current directory. The destination must be inside the scan root. Existing paths, symbolic links and scanned inputs are refused (exit 2) and writes are atomic (temporary file + rename in the destination directory). |
| `--no-color` | Disable ANSI color in text output. `NO_COLOR` (non-empty) is honored as well. |
| `--threads N` | Worker threads for parsing, 1–256 (default: available parallelism capped at 8). JSON output is byte-identical for any thread count. |
| `--config FILE` | Use `FILE` instead of `<PATH>/vibelint.toml`. |
| `--only LIST` | Comma-separated category filter: `dead,duplicates,complexity,deps`. All prerequisite analysis still runs; only visible findings are filtered. |
| `--fail-on off\|low\|medium\|high` | Exit 1 when a visible finding meets the threshold (default `off`). In diff mode only `introduced` findings are gated. |

`diff` also accepts `--base REV`.

Exit codes, in precedence order 2, then 3, then 1, then 0:

| Code | Meaning |
| --- | --- |
| 0 | Completed; no configured threshold was reached. A scan with findings still exits 0 when `--fail-on off`. |
| 1 | Completed; at least one eligible visible finding met `--fail-on`. |
| 2 | Invalid arguments or configuration, missing base revision, `diff` outside a Git worktree, or another fatal error. No report is emitted. |
| 3 | Partial analysis (coverage failures or `unknown` comparison claims). The usable report is still emitted. |

Errors go to stderr and explain what to try next. stdout carries exactly one complete report.
Progress lines go to stderr only for terminal text output and are disabled when the stream is
redirected, when `--format` is not `text`, and when `NO_PROGRESS` is set.

## Configuration

Settings are read from the scan root's `vibelint.toml` (or the file passed with `--config`).
Defaults are loaded first, then the file, then explicit CLI overrides (`--only`, `--fail-on`).
Project paths are slash-separated and resolved relative to the scan root. Unknown keys, malformed
patterns, absolute or escaping paths, and out-of-range numbers are rejected with exit 2.

```toml
# vibelint.toml
exclude = ["**/generated/**", "fixtures/vendor/**"]
entries = ["src/main.tsx", "crates/app/src/main.rs"]
min_clone_tokens = 20
max_complexity = 10
max_file_bytes = 2097152
```

| Key | Default | Meaning |
| --- | --- | --- |
| `exclude` | `[]` | Globs relative to the scan root; matching files/directories are skipped and counted as excluded. Use `/` separators. Absolute paths and patterns starting with `..` are rejected. |
| `entries` | `[]` | Entry files relative to the scan root. Each entry must name an existing regular file inside the root; a missing entry, directory, symlink or escaping path is a configuration error (exit 2). Entries augment the entry points discovered from manifests and conventions. |
| `min_clone_tokens` | `20` | Minimum significant body tokens for `DUP001` (1–100000). The demo fixture sets `12`. |
| `max_complexity` | `10` | `CPLX001` threshold; a function is reported only when its score is strictly above this value (1–100000). |
| `max_file_bytes` | `2097152` | In-scope source files larger than this are not analyzed; they count as failed coverage with an `oversized` diagnostic and make the run partial (exit 3). |

## Output contract

The JSON report follows [docs/schema/vibelint-report-v1.0.schema.json](docs/schema/vibelint-report-v1.0.schema.json)
(schema version `1.0`). Top-level keys: `schema_version`, `tool_version`, `mode` (`scan` or
`diff`), `base_revision` (diff only), `coverage`, `summary`, `findings`, `diagnostics`.

- **Coverage** distinguishes `analyzed`, `excluded` and `failed` counts, language counts
  (`rust`, `javascript`, `jsx`, `typescript`, `tsx`, `python`, `go`, `java`) and `unsupported` cases with reasons.
- **Findings** contain `id` (stable hash of the rule and its identity evidence), `rule_id`,
  `category`, `severity` and `confidence` (`low`/`medium`/`high`), `status` (`current` for scan;
  `introduced`, `existing`, `resolved` or `unknown` for diff), `message`, `location`,
  `related_locations`, `evidence` and `suggestion`.
- **Locations** use root-relative, slash-separated paths, an explicit `base` or `current` side,
  and one-based line and column numbers. The **column unit is the Unicode scalar value**
  (character), not bytes or UTF-16 units. File-level findings use line 1, column 1.
- **Ordering** is by status, rule, path, line, column and ID. JSON is pretty-printed with
  deterministic key order and no timestamps, durations or absolute host paths.
- **Untrusted data.** Repository-derived text (paths, names, messages, evidence) is treated as
  data by every renderer: terminal control characters are escaped in text output, Markdown and
  HTML metacharacters are escaped and backtick runs are wrapped/broken in Markdown, and the
  prompt renderer wraps repository text in `<<<...>>>` delimiters labelled `UNTRUSTED DATA`, puts
  new issues first in diff mode, and asks the receiving agent to verify behavior, make minimal
  changes and run relevant tests. Raw source is never embedded by default.

Example reports generated from committed fixtures live in
[docs/examples/](docs/examples): `scan-rust.json`, `diff-demo.json`, `diff-demo.md`,
`diff-demo.prompt.txt`. They are validated against the schema in `tests/discovery_edge.rs`.

### Diff semantics

`vibelint diff` runs the same analysis pipeline on two inputs: tracked blobs read from the base
commit's tree without checking it out, and the actual working tree (staged, unstaged and eligible
untracked files, with repository ignore rules applied). Tracked files are kept even when an
ignore rule now matches them; untracked ignored files are excluded.

- Findings are matched with rule-specific, line-independent identities (module path, module path
  + symbol, duplicate canonical group + member set, cycle membership, manifest path + dependency).
- Unambiguous identical-content renames are detected by content hash and matched as `existing`
  under the new path; the old path is not reported as `resolved`.
- `introduced` means a new issue, or a new member joining an existing duplicate group (the
  previous members are listed as related locations). `existing` means still present; a duplicate
  group that shrinks but keeps two members stays `existing`. `resolved` means the issue
  disappeared under comparable coverage.
- If either side failed to analyze a file, claims in the affected language family / manifest
  directory whose comparison changed are reported as `unknown` instead of `introduced` or
  `resolved`, and the command exits 3. Findings that are still present stay `existing`.

## Reproducible demo

The demo fixture is also committed under `tests/fixtures/demo/` and exercised by
`tests/acceptance_demo.rs`. To run it by hand in a temporary directory:

```sh
tmp=$(mktemp -d)
mkdir -p "$tmp/src"
cat > "$tmp/vibelint.toml" <<'EOF'
entries = ["src/main.ts"]
min_clone_tokens = 12
EOF
cat > "$tmp/src/money.ts" <<'EOF'
export function total(price: number, rate: number) {
  const fee = price * rate / 100;
  const subtotal = price + fee;
  return Math.round(subtotal * 100) / 100;
}
EOF
cat > "$tmp/src/legacy.ts" <<'EOF'
export function legacy() { return "v1"; }
EOF
cat > "$tmp/src/main.ts" <<'EOF'
import { total } from "./money";
import { legacy } from "./legacy";
console.log(total(100, 5), legacy());
EOF
(cd "$tmp" && git init -q && git add -A && git commit -qm base)

# Base must be clean.
vibelint scan "$tmp" --format json

# Edit: copy money.ts to quote.ts, rename total->quote, price->amount, rate->percent;
# replace the legacy import/call in main.ts with quote. Leave legacy.ts untouched.
cat > "$tmp/src/quote.ts" <<'EOF'
export function quote(amount: number, percent: number) {
  const fee = amount * percent / 100;
  const subtotal = amount + fee;
  return Math.round(subtotal * 100) / 100;
}
EOF
cat > "$tmp/src/main.ts" <<'EOF'
import { total } from "./money";
import { quote } from "./quote";
console.log(total(100, 5), quote(100, 5));
EOF

# Accept: exit 1, one introduced DEAD001 (src/legacy.ts) and one introduced DUP001
# group linking src/money.ts and src/quote.ts, both with evidence.
vibelint diff "$tmp" --base HEAD --format json --fail-on medium

# Change only the divisor in quote.ts from 100 to 200: DUP001 disappears, DEAD001 remains.
# Restore the legacy import/call while continuing to use quote: exit 0 and no introduced findings.
```

`docs/examples/diff-demo.json`, `diff-demo.md` and `diff-demo.prompt.txt` are the JSON, Markdown
and prompt outputs of the first `diff` command above. A committed-duplicate variant (commit the
duplicated version, then add blank lines above the clone) is covered by
`demo_existing_duplicate_group_stays_existing_after_blank_lines` and confirms the group remains
`existing` and no threshold fires.

## Rust acceptance case

Committed under `tests/fixtures/rust-acceptance/` and exercised by `tests/acceptance_rust.rs`:

```sh
vibelint scan tests/fixtures/rust-acceptance --format text
```

`src/main.rs` declares `mod calc;`, a private unused `fn spare() -> i32 { 7 }`, and `fn main()`
taking a function pointer to `calc::twice`. `src/calc.rs` defines `pub fn twice(x: i32) -> i32`.
Expected: one `DEAD002` for `spare` in `src/main.rs` at line 2, column 1, and no finding on
`calc` or `twice`. Adding a real call to `spare()` clears the warning (see
`rust_acceptance_spare_reported_then_cleared_by_real_call`).

## Tests and verification

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
cargo run --locked -- --help
```

Unit tests live in `src/` (config validation, clone hash normalization, Rust lexer, manifest
parsing, path resolution, column mapping, Git errors). Integration tests invoke the compiled
binary against small fixtures:

| Test file | Focus |
| --- | --- |
| `tests/acceptance_demo.rs` | Prompt demo, divisor change, restore cases, committed duplicate + blank lines, read-only check. |
| `tests/acceptance_rust.rs` | Prompt Rust acceptance, real call clears `DEAD002`, renamed-parameter duplicate, cfg/macro guards, public lib API, workspace member, module tree and `pub use`, impl-associated-function and comment-context regressions. |
| `tests/rules_js.rs` | Clean JS/JSX/TS/TSX, React JSX use, unused private function, barrel export, type-only import, side-effect import, literal and computed dynamic imports, no-entry limitation, duplicate normalization cases, complexity limit, runtime cycles, acyclic graph, `DEP002` used/unused. |
| `tests/cli_contract.rs` | Help/version, usage errors, exit codes and precedence, output collisions, all formats, `NO_COLOR`, thread-count identity, invalid config, read-only scan/diff, scan outside Git, escaping. |
| `tests/diff_scenarios.rs` | Staged/unstaged/untracked, deletions, pure rename, missing revision, non-Git directory, new unreachable chain, removed import, existing debt, partial parses on either side, subdirectory scan, ignored trees, duplicate group new member/shrink/line shifts. |
| `tests/discovery_edge.rs` | Unicode paths and columns, ignored trees and default exclusions, config excludes, malformed/oversized files, empty directory, unsupported files, schema and example validation. |

Tests never count skipped as passed. Every test that needs Git checks for the executable and
fails with a clear message if it is missing (there are no silently ignored tests). The
`#[cfg(unix)]` tests (Unix symlink safety and ESC bytes in filenames) are only compiled on Unix
and do not exist on Windows; see `REVIEW.md` for the exact local run counts.

The repository root contains a `vibelint.toml` for self-scans: it excludes `tests/fixtures/**`
(the fixtures carry their own configuration) and lists `src/main.rs` and `src/lib.rs` as
entries. Because the fixture demos live inside the repository, run them from a temporary copy
(see the demo section) rather than from `tests/fixtures/demo` directly: a `.gitignore`-driven
demo repo must be its own Git repository.

### Self-scan and benchmark

```sh
# Run the release binary on its own source.
cargo build --release --locked
./target/release/vibelint scan . --format json -o scan-self.json

# Generate a reproducible larger mixed Rust + TypeScript input and scan it.
cargo run --release --locked --example gen_bench -- "$tmp/bench"
./target/release/vibelint scan "$tmp/bench" --format json -o bench.json
./target/release/vibelint diff "$tmp/bench" --base HEAD --format json -o bench-diff.json
```

`examples/gen_bench.rs` deterministically creates a Cargo package (a binary with `mod`
declarations and many generated modules, including dead functions, duplicates, complex
functions and a module cycle) and a TypeScript project (`package.json`, `tsconfig.json` and many
modules with reachable import chains, duplicate bodies, unreachable files, a runtime import
cycle and unused dependencies). Timings and measurement method are recorded in `REVIEW.md`.

### CI

[.github/workflows/ci.yml](.github/workflows/ci.yml) runs the verification commands on
`ubuntu-latest`, `macos-latest` and `windows-latest` with stable Rust, builds native release
binaries and uploads each binary with a SHA-256 checksum file as a workflow artifact. It never
publishes releases, pushes commits or uploads to third parties. The workflow has not been
executed in this environment (no remote is configured); see `REVIEW.md` for the distinction
between local results and unexecuted CI.

## Limitations and assumptions (v0.2.0)

- **Rust `DEAD002`** starts with private free functions in supported scopes. Public items,
  `#[test]` items, `#[cfg]`-gated items, anything declared inside an `impl` block or trait
  (methods, associated functions and trait default methods, with or without `self`), items
  referenced by attributes or macro invocations (lexical identifier scan), and items reachable
  through `pub use` re-exports are guarded or skipped. Closures and local items are out of
  scope. Macro bodies are not expanded, so a use generated by a macro is only recognized when
  the function name appears lexically in the macro tokens or attributes.
- **JS/TS resolution** handles relative imports with extension and directory-index lookup,
  `compilerOptions.paths`/`baseUrl`, `package.json` exports/main/module fields, barrel re-exports,
  literal `import()`/`require()`, side-effect imports and type-only imports. Globs, computed
  specifiers, webpack/vite aliases outside `tsconfig.json`, loaders and framework conventions
  beyond common Next.js app/pages route files and conventional entry names are unresolved;
  affected claims are suppressed and explained in diagnostics.
- **`DEAD001` taint** suppresses unreachable-module claims for a package when a reachable module
  contains a computed dynamic import, an unresolved import, or a glob re-export.
- **`DUP001`** is a token-sequence structural match, not a semantic equivalence proof. It skips
  bodies with opaque macro invocations (except a small allow-list of transparent standard
  macros), bodies below `min_clone_tokens`, and normalizes bound names only where binding is
  unambiguous. Two structurally equal bodies can behave differently.
- **`DEP001`** covers JS/TS and Python modules, Go packages and referenced Java imports; Rust `mod` declarations are containment, not runtime
  imports, and are excluded. Type-only edges are excluded.
- **`DEP002`** is intentionally conservative and only claims when import evidence for the package
  is complete (no failed files, no computed dynamic import, no unresolved import/glob re-export,
  no unknown package specifier). Tooling/implicit framework dependencies and packages launched by
  `package.json` scripts are never reported.
- **Partial analysis.** Files that are invalid UTF-8, fail to parse, exceed `max_file_bytes`, or
  manifests that fail to parse count as failed coverage; the report is still written and exit
  code is 3 (unless a fatal error made it 2). Parser panics are caught per file and reported as
  parse failures.
- **Discovery** respects `.gitignore`, `.ignore`, `.git/info/exclude` and explicit config
  excludes, and always skips `.git`, `node_modules`, `target`, `vendor`, `dist`, `build`,
  `coverage`, dependency/tooling directories and minified/lock files. Symlinks and junctions are
  never followed; paths that resolve outside the scan root are excluded. The repository is
  scanned read-only; a root `vibelint.toml` is read as configuration (a symlinked config is
  rejected). The committed `vibelint.toml` excludes `tests/fixtures/**` so the self-scan covers
  only the crate source.
- **Platforms.** Locally built and verified on Windows (x86_64-pc-windows-gnu). Unix-specific
  behavior (ESC bytes in filenames, broken symlinks) is covered by `#[cfg(unix)]` tests that were
  not compiled on Windows. Linux and macOS builds are configured in CI but unexecuted locally.
- The MCP server uses local stdio. No hosted daemon, watch mode or automatic editing is provided.

## Architecture

| Module | Responsibility |
| --- | --- |
| `src/model.rs` | Report model, finding/location/evidence types, sealed constructors, final sort. |
| `src/config.rs` | TOML settings, validation, path checks, entry existence checks. |
| `src/discover.rs` | File discovery (ignore rules, default policy, excludes, symlink safety), coverage counting. |
| `src/git.rs` | Local Git access via `gix`: resolve base revision, read base tree blobs, worktree root, ignore matching. |
| `src/pipeline.rs` | Parallel parsing (bounded scoped thread pool, panic isolation), adapters, package/manifest facts, rules invocation, summarization. |
| `src/js/` | Oxc adapter (JS/JSX/TS/TSX), package.json/tsconfig handling, module resolution. |
| `src/rust/` | syn adapter with spans, Cargo.toml workspace parsing, `mod`/`use` resolution, lexical token canonicalization. |
| `src/rules/` | The six rules (`dead.rs`, `dup.rs`, `complex.rs`, `deps.rs`). |
| `src/clone_hash.rs` | Canonical token builder and hashing for duplicates. |
| `src/report.rs` | Rule-specific matching, rename detection, diff statuses, partial-analysis `unknown` logic, report assembly. |
| `src/render.rs` | Text, JSON, Markdown and prompt renderers with escaping. |
| `src/cli.rs` | clap interface, exit codes, output checks and atomic writes. |
| `docs/schema/` | Versioned JSON Schema for the report. |
| `docs/examples/` | Real example reports generated from the committed fixtures. |

## Documentation and license

- [docs/rules-coverage.md](docs/rules-coverage.md) — rule and language coverage matrix, counting rules, limits.
- [docs/schema/vibelint-report-v1.0.schema.json](docs/schema/vibelint-report-v1.0.schema.json) — JSON report schema.
- [docs/examples/](docs/examples) — example reports.
- [CHANGELOG.md](CHANGELOG.md) — release notes.
- [CONTRIBUTING.md](CONTRIBUTING.md) — build, test and review workflow.
- [REVIEW.md](REVIEW.md) — environment, verification results, timings, limitations, assumptions and reproduction steps.

MIT licensed; see [LICENSE](LICENSE).

---

<a name="persian"></a>
<p align="center" dir="ltr"><a href="#persian">Persian</a> &nbsp; | &nbsp; <a href="#english">English</a></p>

<div dir="rtl" lang="fa">

# وایب‌لینت (VibeLint) نسخهٔ ۰.۲.۰

بعد از یک جلسه کدنویسی، چطور بفهمیم چه کدهایی دیگر استفاده نمی‌شوند؟ فرض کنید دستیار هوش مصنوعی شما تابع جدیدی برای محاسبهٔ قیمت نوشته و همهٔ فراخوانی‌ها را به آن منتقل کرده است. فایل قدیمی تغییری نکرده، اما شاید دیگر هیچ‌جا از آن استفاده نشود. **وایب‌لینت** با مقایسهٔ پروژه با آخرین کامیت گیت، می‌تواند این تغییر را در فایل قدیمی هم پیدا کند.

تحلیل روی دستگاه شما انجام می‌شود. برای اسکن به اینترنت، حساب کاربری یا کلید API نیاز ندارید. وایب‌لینت کد پروژه را اجرا نمی‌کند و فایل‌های سورس را تغییر نمی‌دهد.

[دانلود آخرین نسخه](https://github.com/zyron-orion/VibeLint/releases/latest) · [دانلود نمونهٔ داشبورد](https://github.com/zyron-orion/VibeLint/releases/download/v0.2.0/vibelint-demo.html) · [راهنمای اتصال به دستیارهای کدنویسی](docs/mcp/README.md)

![داشبورد فارسی وایب‌لینت با نمودار شدت، تفکیک قوانین و فهرست یافته‌ها](docs/dashboard-fa.png)

## شروع سریع

از [صفحهٔ انتشار](https://github.com/zyron-orion/VibeLint/releases/latest) فایل مناسب سیستم‌عامل و پردازندهٔ خود را بگیرید. برای استفاده از فایل اجرایی آماده، نصب Rust لازم نیست. می‌توانید هش فایل را با مقدار ثبت‌شده در `SHA256SUMS` مقایسه کنید.

### ویندوز ۶۴ بیتی

فایل `vibelint-Windows-X64.exe` را به `vibelint.exe` تغییر نام دهید. در پوشه‌ای که فایل را ذخیره کرده‌اید PowerShell را باز کنید. در دستور زیر مسیر نمونه را با مسیر پروژهٔ خودتان جایگزین کنید.

<div dir="ltr">

```powershell
$project = "C:\Projects\MyApp"
.\vibelint.exe scan "$project" --format html -o "$project\report.html"
Start-Process "$project\report.html"
```

</div>

### لینوکس و مک

برای لینوکس ۶۴ بیتی فایل `vibelint-Linux-X64` و برای مک با پردازندهٔ اپل فایل `vibelint-macOS-ARM64` را بگیرید. نام فایل را به `vibelint` تغییر دهید و در همان پوشه اجرا کنید.

<div dir="ltr">

```sh
chmod +x ./vibelint
project="$HOME/Projects/MyApp"
./vibelint scan "$project" --format html -o "$project/report.html"
```

</div>

فایل `report.html` را در مرورگر باز کنید. گزارش باید داخل پوشهٔ اسکن‌شده ذخیره شود. اگر فایل از قبل وجود دارد، برای گزارش بعدی نام تازه‌ای انتخاب کنید.

### ساخت از سورس

اگر Rust پایدار، Cargo و کامپایلر C دارید، در پوشهٔ حاوی `Cargo.toml` دستور زیر را اجرا کنید. نصب اولیه ممکن است به اینترنت نیاز داشته باشد.

<div dir="ltr">

```sh
cargo install --path . --locked
```

</div>

## بررسی تغییرات پیش از کامیت

در مثال‌های بعدی فرض می‌کنیم دستور `vibelint` در مسیر اجرایی سیستم در دسترس است و ترمینال را در پوشهٔ پروژه باز کرده‌اید.

<div dir="ltr">

```sh
vibelint scan . --format compact
vibelint diff . --base HEAD --format html -o changes.html
vibelint diff . --base HEAD --format prompt
```

</div>

دستور اول وضعیت فعلی پروژه را خلاصه می‌کند. دستور دوم تغییرات نسبت به آخرین کامیت را در داشبورد نشان می‌دهد. دستور سوم متنی برای بررسی تغییرات با دستیار کدنویسی آماده می‌کند. وایب‌لینت این متن را خودکار به سرویسی نمی‌فرستد.

برای اجرای `scan` نیازی به مخزن گیت ندارید. دستور `diff` به مخزن گیت و یک مرجع محلی معتبر نیاز دارد. در گزارش مقایسه، یافته‌ها به چهار گروه جدید، قبلی، رفع‌شده و نامشخص تقسیم می‌شوند. اگر تحلیل ناقص باشد، قبل از نتیجه‌گیری دربارهٔ رفع مشکل، پیام‌های تحلیل را بخوانید.

## چه چیزهایی بررسی می‌شوند؟

زبان‌های پشتیبانی‌شده شامل Rust، JavaScript، TypeScript، JSX، TSX، Python، Go و Java هستند. دامنهٔ هر قانون به زبان و ساختار پروژه بستگی دارد.

| شناسه | موضوع | برای بررسی چه کاری انجام دهید؟ |
| --- | --- | --- |
| `DEAD001` | ماژول خارج از دسترس | بررسی کنید آیا مسیری از نقطه‌های ورود برنامه به این ماژول وجود دارد. |
| `DEAD002` | تابع یا متد بدون استفاده | فراخوانی‌های غیرمستقیم، دکوراتورها و استفاده‌های فریم‌ورک را بررسی کنید. |
| `DUP001` | کد تکراری | رفتار توابع مشابه را پیش از ادغام مقایسه کنید. شباهت ساختاری لزوماً به معنی رفتار یکسان نیست. |
| `CPLX001` | پیچیدگی تابع | شاخه‌های تصمیم‌گیری و مسیرهای فاقد تست را بررسی کنید. حد پیش‌فرض ۱۰ است. |
| `DEP001` | چرخهٔ وابستگی | مسیر بستهٔ بین ماژول‌ها یا پکیج‌ها را دنبال کنید. |
| `DEP002` | وابستگی احتمالاً بدون استفاده | وابستگی‌های مستقیم `package.json` را با اسکریپت‌ها و تنظیمات پروژه تطبیق دهید. |

یافته‌ها را پیش از حذف کد بازبینی کنید. بارگذاری پویا، بازتاب در جاوا و تنظیمات ساخت می‌توانند نتیجه را تغییر دهند. [پوشش قوانین](docs/rules-coverage.md) و [گزارش ارزیابی دقت](docs/accuracy.md) جزئیات بیشتری دارند.

## داشبورد فارسی و انگلیسی

از بالای گزارش **فارسی** یا **English** را انتخاب کنید. با تغییر زبان، فیلترها و جزئیات بازشده حفظ می‌شوند. مسیر فایل‌ها و شناسه‌ها در هر دو حالت از چپ به راست نمایش داده می‌شوند.

- روی بخشی از راهنمای نمودار یا نام یک فایل کلیک کنید تا یافته‌های مرتبط را ببینید.
- با کلید `/` به جست‌وجو بروید و نام فایل یا شناسهٔ قانون را وارد کنید.
- روی یک ردیف کلیک کنید تا پیشنهاد اصلاح، محل‌های مرتبط و شواهد فنی را ببینید.
- برای ذخیرهٔ نتایج فیلترشده از گزینهٔ چاپ و ذخیره به صورت PDF استفاده کنید. گزینهٔ ذخیرهٔ JSON همهٔ یافته‌ها را خروجی می‌گیرد.

داشبورد در یک فایل HTML آفلاین ذخیره می‌شود. این فایل می‌تواند نام فایل‌ها و جزئیات پروژه را در خود داشته باشد. قبل از اشتراک‌گذاری، محتوای آن را بررسی کنید.

## تنظیمات پروژه

برای تغییر تنظیمات، فایل `vibelint.toml` را در ریشهٔ پوشهٔ اسکن‌شده بسازید.

<div dir="ltr">

```toml
exclude = ["**/generated/**", "fixtures/vendor/**"]
min_clone_tokens = 20
max_complexity = 10
max_file_bytes = 2097152
```

</div>

اگر برنامه نقطهٔ ورود خاصی دارد، مسیر آن را با گزینه‌ای مثل `entries = ["src/main.tsx"]` مشخص کنید. فایل باید واقعاً وجود داشته باشد. مسیرها نسبت به ریشهٔ اسکن محاسبه می‌شوند. برای انتخاب فایل تنظیمات دیگری از `--config` استفاده کنید.

| گزینه | کاربرد |
| --- | --- |
| `--format` | یکی از قالب‌های `text`، `compact`، `json`، `markdown`، `html` یا `prompt` |
| `--only` | محدود کردن نمایش به گروه‌های دلخواه، مانند `dead,duplicates` |
| `--threads` | تعداد رشته‌های پردازش از ۱ تا ۲۵۶ |
| `--no-color` | حذف رنگ از خروجی متنی |
| `--fail-on` | آستانهٔ شکست با مقادیر `off`، `low`، `medium` یا `high` |

## استفاده در فرایند تست خودکار

برای اینکه فقط یافته‌های جدید با شدت متوسط یا بالاتر باعث شکست بررسی شوند، مرجع گیت را به شاخه یا کامیت مبنای مقایسه تنظیم کنید. در مثال زیر شاخهٔ `origin/main` باید از قبل به‌صورت محلی در دسترس باشد.

<div dir="ltr">

```sh
vibelint diff . --base origin/main --fail-on medium --format json
```

</div>

کد خروجی **۰** یعنی بررسی بدون رسیدن به آستانه تمام شده است. **۱** یعنی یافته‌ای به آستانه رسیده، **۲** نشان‌دهندهٔ خطای اجرا یا پیکربندی و **۳** نشان‌دهندهٔ تحلیل ناقص است. در حالت پیش‌فرض، وجود یافته به‌تنهایی باعث شکست دستور نمی‌شود.

## اتصال به دستیارهای کدنویسی با MCP

سرور محلی و فقط‌خواندنی وایب‌لینت از طریق ورودی و خروجی استاندارد با دستیار ارتباط می‌گیرد. در تنظیمات دستیار، مسیر کامل فایل اجرایی و مسیر پروژه را مشخص کنید.

<div dir="ltr">

```sh
vibelint mcp --stdio --root /absolute/path/to/project
```

</div>

چهار ابزار در اختیار دستیار قرار می‌گیرد. `vibelint_scan` پروژه را تحلیل می‌کند، `vibelint_diff` تغییرات را می‌سنجد، `vibelint_explain_rule` یک قانون را توضیح می‌دهد و `vibelint_get_finding` شواهد یک یافته را برمی‌گرداند.

[نمونه تنظیمات Cursor، VS Code و Claude Desktop](docs/mcp/README.md)

## توسعه و مشارکت

برای بررسی تغییرات خودتان در سورس وایب‌لینت، این دستورها را از ریشهٔ مخزن اجرا کنید.

<div dir="ltr">

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
```

</div>

[راهنمای مشارکت](CONTRIBUTING.md) · [تاریخچهٔ تغییرات](CHANGELOG.md) · [مجوز MIT](LICENSE)

</div>
