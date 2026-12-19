<p align="center">
  <img src="docs/assets/social-preview.png" alt="VibeLint: Your AI writes code. Who cleans up the mess?" width="100%">
</p>

<h1 align="center">VibeLint</h1>

<p align="center"><strong>Your AI writes code. Who cleans up the mess?</strong></p>

<p align="center">
  <a href="https://github.com/zyron-orion/VibeLint/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/zyron-orion/VibeLint?color=FF7A21&label=release"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-241B16"></a>
  <a href="https://github.com/zyron-orion/VibeLint/actions/workflows/ci.yml"><img alt="CI status" src="https://github.com/zyron-orion/VibeLint/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <img alt="Platforms: Linux, macOS, Windows" src="https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows-241B16">
  <img alt="Rust 1.97 or newer" src="https://img.shields.io/badge/Rust-1.97%2B-FF7A21?logo=rust&logoColor=white">
  <img alt="100% offline" src="https://img.shields.io/badge/network-none-241B16">
</p>

<p align="center"><strong>English</strong> &nbsp;|&nbsp; <a href="#فارسی">فارسی</a> &nbsp;·&nbsp; <a href="README.fa.md">README.fa.md</a> &nbsp;·&nbsp; <a href="docs/">Documentation</a></p>

---

**VibeLint** is a fast, offline reviewer for codebases after a coding session. It finds dead code, structural duplicates, excessive complexity, runtime dependency cycles and unused direct dependencies across eight languages, scores the project's health, compares the working tree with a Git revision, and renders reports, shareable cards and badges entirely on your machine.

- **No network, no execution.** Repository files are read as data. VibeLint never runs project scripts, `build.rs`, macros, Cargo, npm or repository tools, and it never checks out, resets or commits anything.
- **Deterministic by construction.** Output is sorted and independent of traversal order and thread count. JSON has no timestamps, durations or absolute host paths.
- **One typed model, six formats.** `text`, `compact`, `json`, `markdown`, `html` and `prompt` render the same report. Every report also carries the project health score (`health-v1.0`).

```sh
# Try it from a local checkout (Rust 1.97+ and a C compiler):
cargo install --path . --locked
vibelint scan . --format compact
vibelint scan . --format html -o report.html
```

<p align="center">
  <img src="docs/dashboard.png" alt="VibeLint 0.3.0 offline HTML dashboard showing the health score panel, category breakdown, share-card studio and findings" width="100%">
</p>

<p align="center">
  <img src="docs/assets/demo-terminal.gif" alt="Animated terminal recording of vibelint scan . --format compact on the polyglot fixture" width="720">
  <br><sub>Recorded from the real 0.3.0 binary on the bundled polyglot fixture.</sub>
</p>

## Quick start

| I want to... | Command |
| --- | --- |
| Scan the current directory | `vibelint scan . --format compact` |
| Open the offline dashboard | `vibelint scan . --format html -o report.html` |
| Review changes before committing | `vibelint diff . --base HEAD --format html -o changes.html` |
| Gate CI on new issues | `vibelint diff . --base origin/main --fail-on medium --format json` |
| Get a roast in Persian | `vibelint scan . --roast --lang fa` |
| Export a share card | `vibelint scan . --card report.png --card-theme dark` |
| Export a README badge | `vibelint scan . --badge health.svg` |
| Expose VibeLint to a coding agent | `vibelint mcp --stdio --root /absolute/path/to/project` |

The HTML report is a single self-contained file. Open it in a browser; switch between **English** and **فارسی** in the header without losing filters or expanded evidence. Press `/` to search, click chart bars or rows to filter, click a finding to see evidence and the suggested next check. Download a PNG or SVG share card from the built-in studio. Everything works from `file://` with no server and no remote requests.

## Project health score (new in 0.3.0)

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

![Sample VibeLint share cards](docs/assets/cards/polyglot-en-dark.png)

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
```

## CLI reference

```
vibelint scan [PATH] [OPTIONS]
vibelint diff [PATH] [--base REV] [OPTIONS]
vibelint mcp --stdio --root ABSOLUTE_DIR
vibelint --help
vibelint --version
```

| Option | Meaning |
| --- | --- |
| `--format text\|compact\|json\|markdown\|html\|prompt` | Output format, default `text`. |
| `-o, --output FILE` | Write the report to `FILE` instead of stdout. Must be inside the scan root, must not already exist, must not be a symlink or an analyzed input. Atomic write. |
| `--threads N` | Worker threads, 1 to 256. JSON is byte-identical for any thread count. |
| `--no-color` | Disable ANSI color (`NO_COLOR` is honored). |
| `--config FILE` | Configuration file instead of `<PATH>/vibelint.toml`. |
| `--only LIST` | Comma-separated categories: `dead,duplicates,complexity,deps`. Also marks other categories not applicable for the health score. |
| `--fail-on off\|low\|medium\|high` | Exit 1 when a visible finding meets the threshold. Diff mode gates only `introduced` findings. |
| `--roast`, `--lang en\|fa`, `--roast-seed N` | Offline roast message, language and seed. |
| `--card FILE`, `--card-theme light\|dark`, `--card-size social\|square`, `--project-name NAME` | Share card export. |
| `--badge [KIND=]FILE` | SVG badge export (repeatable). |

Exit codes, in precedence order: **0** completed and no gate reached, **1** a finding met `--fail-on`, **2** invalid arguments/configuration, missing base or fatal error (no report), **3** partial analysis (usable report still emitted).

## GitHub Action

A composite action at the repository root runs VibeLint on pushes and pull requests, uploads an HTML report artifact, writes a job summary and exposes `health-score`, `grade`, `total-findings`, `introduced-findings`, `dead-code-count`, `duplicate-count`, `complexity-count`, `analysis-status` and `report-path` outputs.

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
      - uses: zyron-orion/VibeLint@v0.3.0
        with:
          path: .
          mode: diff
          fail-on: high
          roast: false
```

Least privilege by default (`contents: read`), checksum-verified release binaries, no `pull_request_target`, no shell interpolation of inputs, explicit shallow-clone guidance, and opt-in PR comments that never duplicate. Until `v0.3.0` release assets exist, pass `vibelint-bin` with a local build. Full reference, five example workflows and local testing instructions: [docs/github-action.md](docs/github-action.md).

## MCP server

`vibelint mcp --stdio --root /absolute/path/to/project` starts a local, read-only Model Context Protocol server over stdio. It exposes four tools: `vibelint_scan`, `vibelint_diff`, `vibelint_explain_rule` and `vibelint_get_finding`. Every call is confined to the fixed root. Setup examples for Cursor, VS Code and Claude Desktop are in [docs/mcp/README.md](docs/mcp/README.md).

## Installation

The one-line installers verify SHA-256 checksums, need no administrator rights and never edit your shell configuration:

```sh
# Linux and macOS
curl -fsSL https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.3.0/install.sh | sh

# Windows PowerShell
irm https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.3.0/install.ps1 | iex
```

> The one-line commands require the `v0.3.0` tag and its published release assets. If that release is not available yet, build from source with Cargo: `cargo install --git https://github.com/zyron-orion/VibeLint --tag v0.3.0 --locked` or `cargo install --path . --locked` from a checkout.

Platform support for the release assets:

| Asset | Platform | Status |
| --- | --- | --- |
| `vibelint-Windows-X64.exe` | Windows x86_64 | Built and tested locally; CI `windows-latest` |
| `vibelint-Linux-X64` | Linux x86_64 (glibc) | Existing target; CI `ubuntu-latest` |
| `vibelint-macOS-ARM64` | macOS Apple Silicon | Existing target; CI `macos-latest` |
| `vibelint-Linux-X64-MUSL` | Linux x86_64 static musl | New; built and smoke-tested in CI, not built here |
| `vibelint-Linux-ARM64-MUSL` | Linux ARM64 static musl | New, experimental; cross-built in CI |
| `vibelint-macOS-X64` | macOS Intel | New; cross-built in CI |
| `vibelint-Windows-ARM64.exe` | Windows ARM64 | New, experimental; optional CI job |

See [docs/installation.md](docs/installation.md) for options (`--version`, `--dir`, `-InstallDir`, `-AddToPath`), checksum verification, manual download steps, uninstall commands and the exact support status of every target.

## Privacy

- Local analysis only: parsing, rules, scoring, cards and dashboards run inside the VibeLint process.
- No telemetry, analytics, accounts, API keys or model calls. No source code is uploaded anywhere.
- Read-only: repository files are data; project code is never executed and source is never edited.
- The only normal writes are the outputs you explicitly request with `-o`, `--card` and `--badge`.
- The landing page in `site/` is static, has no cookies or trackers and serves its fonts from its own directory.
- The HTML report embeds project paths and evidence; review it before sharing.

## Known limitations (0.3.0)

- Rust `DEAD002` covers private free functions only; public items, `#[test]`, `#[cfg]` items, macro-referenced names and `impl`/trait items are guarded or skipped. Macro bodies are not expanded.
- JS/TS resolution covers relative imports, `tsconfig` paths/baseUrl, package exports and common Next.js entries; computed specifiers, webpack/vite aliases outside `tsconfig.json` and unknown framework conventions are unresolved and suppress affected claims with diagnostics.
- `DUP001` is a structural token match, not proof of identical behavior. Very small bodies and bodies with opaque macros are skipped.
- `DEP002` only evaluates `package.json` and only when import evidence for the package is complete.
- The health score reflects only the six rules and the files VibeLint could parse. Logical lines are counted heuristically. Saturation constants and weights are expert choices for `health-v1.0`.
- Files that are invalid UTF-8, fail to parse or exceed `max_file_bytes` count as failed coverage; the report is still written and the exit code is 3.
- Discovery respects ignore files and skips `.git`, `node_modules`, `target`, `vendor`, `dist`, `build`, `coverage`, caches and minified/lock files. Symlinks and junctions are never followed.
- The MCP server uses local stdio only. There is no hosted daemon, watch mode or automatic editing.
- The landing page demo shows bundled sample analyses only; it does not scan arbitrary code in the browser.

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
- `scripts/web-tests/run.mjs` (Playwright + Chrome) checks the landing page and HTML dashboard across viewports, languages, themes and downloads.
- `examples/gen_bench.rs` generates a deterministic benchmark project; `examples/render_social_preview.rs` renders `docs/assets/social-preview.png`.
- `IMPLEMENTATION_STATUS.md` records the phase-by-phase progress of the 0.3.0 work; `REVIEW.md` is the verification report with test counts, performance measurements, platform matrix and unverified items.

Test suites: unit tests in `src/`, integration suites in `tests/` for the demo, Rust acceptance, JS/TS rules, Python/Go/Java rules, CLI contract, diff scenarios, discovery edges, HTML report, MCP server, health score, roast mode, cards and badges, installers and the GitHub Action.

## Documentation

- [Health score](docs/health-score.md)
- [Share cards](docs/share-cards.md)
- [Roast mode](docs/roast-mode.md)
- [GitHub Action](docs/github-action.md)
- [Installation and platforms](docs/installation.md)
- [Badges](docs/badges.md)
- [Website and GitHub Pages](docs/website.md)
- [Release notes 0.3.0](docs/release-v0.3.0.md)
- [Rules coverage](docs/rules-coverage.md) and [accuracy](docs/accuracy.md)
- [MCP setup](docs/mcp/README.md)
- [JSON Schema 1.0](docs/schema/vibelint-report-v1.0.schema.json) and [example reports](docs/examples/)
- [Changelog](CHANGELOG.md), [contributing](CONTRIBUTING.md) and [verification review](REVIEW.md)

## Contributing and license

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first: build, test, review and reporting guidelines are the same as for the 0.2.0 baseline. Please report security or privacy concerns privately through GitHub's security advisory flow when possible.

MIT licensed. See [LICENSE](LICENSE). Third-party fonts in `src/assets/fonts/` are licensed under the SIL Open Font License 1.1 (see `OFL-Vazirmatn.txt` and `OFL-JetBrainsMono.txt`).

---

## فارسی

<p align="center">
  <img src="docs/dashboard-fa.png" alt="داشبورد آفلاین وایب‌لینت نسخهٔ ۰٫۳٫۰ با پنل امتیاز سلامت، تفکیک دسته‌ها، استودیوی کارت اشتراکی و فهرست یافته‌ها" width="100%">
</p>

<p align="center">
  <img src="docs/assets/demo-terminal.gif" alt="ضبط متحرک ترمینال از اجرای vibelint scan . --format compact روی پروژهٔ نمونهٔ چندزبانه" width="720">
  <br><sub>ضبط‌شده از باینری واقعی ۰٫۳٫۰ روی پروژهٔ نمونهٔ چندزبانه.</sub>
</p>

**وایب‌لینت (VibeLint)** یک بازبین سریع و کاملاً آفلاین برای کدبیس بعد از یک جلسه کدنویسی است. این ابزار کد مرده، کد تکراری ساختاری، پیچیدگی بیش از حد، چرخه‌های وابستگی زمان اجرا و وابستگی‌های مستقیم بلااستفاده را در هشت زبان پیدا می‌کند، به سلامت پروژه امتیاز می‌دهد، درخت کاری را با یک مرجع گیت مقایسه می‌کند و گزارش‌ها، کارت‌های اشتراکی و بج‌ها را کاملاً روی دستگاه شما می‌سازد.

**شعار:** «هوش مصنوعی کد می‌نویسد. کی خرابکاری را جمع می‌کند؟»

- **بدون شبکه، بدون اجرای کد شما.** فایل‌های مخزن فقط به‌عنوان داده خوانده می‌شوند. وایب‌لینت هیچ اسکریپت پروژه، `build.rs`، ماکرو، Cargo، npm یا ابزار مخزن را اجرا نمی‌کند و هیچ‌وقت چیزی را checkout، reset یا commit نمی‌کند.
- **قطعی بودن ذاتی.** خروجی مرتب است و به ترتیب پیمایش و تعداد رشته‌ها وابسته نیست. JSON هیچ زمان، مدت یا مسیر مطلق میزبان ندارد.
- **یک مدل داده، شش قالب خروجی.** `text`، `compact`، `json`، `markdown`، `html` و `prompt` همه از یک گزارش می‌آیند و همه امتیاز سلامت پروژه (`health-v1.0`) را همراه دارند.

```sh
cargo install --path . --locked
vibelint scan . --format compact
vibelint scan . --format html -o report.html
```

### امتیاز سلامت پروژه

هر گزارش یک نمرهٔ قطعی از ۰ تا ۱۰۰ با نمرهٔ حرفی (A+ تا F)، تفکیک دسته‌ها و توضیح قابل بازبینی دارد:

- چهار دستهٔ وزن‌دار: کد مرده (۳۰)، کد تکراری (۲۰)، پیچیدگی (۲۰)، وابستگی‌ها (۳۰).
- یافته‌ها بر اساس شدت، اطمینان و بزرگی (اندازهٔ گروه تکراری، پیچیدگی بالاتر از حد، تعداد ماژول‌های چرخه) وزن می‌گیرند و بر واحدهای متناسب با اندازهٔ پروژه تقسیم می‌شوند؛ پس پروژهٔ بزرگ فقط به‌خاطر بزرگی جریمه نمی‌شود.
- قانون‌های غیرقابل اندازه‌گیری با ذکر دلیل «قابل اعمال نیست» علامت می‌خورند و بی‌صدا ۱۰۰ نمی‌گیرند.
- پروژه‌های خالی، خیلی کوچک (کمتر از ۳۰ خط منطقی) یا کاملاً ناموفق در تحلیل، «دادهٔ ناکافی» با `score: null` می‌گیرند، نه ۱۰۰.
- تحلیل ناقص نمرهٔ «موقت» با سقف ۹۴ می‌دهد.
- `--only` دسته‌های غیرفعال را علامت می‌زند و از وزن‌دهی خارج می‌کند.

مدل کامل، فرمول‌ها، مثال‌های عددی و محدودیت‌ها در [docs/health-score.md](docs/health-score.md) آمده است. امتیاز فقط نشان‌دهندهٔ مشکلاتی است که وایب‌لینت می‌تواند تشخیص دهد و تضمینی برای درستی، امنیت، عملکرد یا کیفیت کلی نرم‌افزار نیست.

### کارت اشتراکی، بج و رست کد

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

```sh
vibelint diff . --base HEAD --format html -o changes.html
vibelint diff . --base origin/main --fail-on medium --format json
```

`diff` درخت کامیت پایه را (بدون checkout، با `gix`) با درخت کاری (فایل‌های stage شده، تغییرات stage نشده و فایل‌های untracked مجاز) مقایسه می‌کند. یافته‌ها با هویت‌های مستقل از شماره خط به چهار وضعیت `introduced`، `existing`، `resolved` و `unknown` تقسیم می‌شوند و تغییر نام فایل‌های هم‌محتوا با هش محتوا تشخیص داده می‌شود. اگر آخرین import یک فایل قدیمی را حذف کنید، ماژول مرده در همان فایلی که تغییری نکرده گزارش می‌شود. اگر فایلی تحلیل نشود، مقایسه‌های متأثر `unknown` می‌شوند و کد خروج ۳ است.

### اکشن گیت‌هاب و MCP

اکشن مرکب در ریشهٔ مخزن روی push و pull_request اجرا می‌شود، آرتیفکت گزارش HTML می‌سازد، خلاصهٔ جاب می‌نویسد و خروجی‌های `health-score`، `grade`، `total-findings`، `introduced-findings`، `dead-code-count`، `duplicate-count`، `complexity-count`، `analysis-status` و `report-path` را می‌دهد. حداقل دسترسی (`contents: read`) به‌صورت پیش‌فرض، بررسی هش SHA-256 فایل اجرایی، بدون `pull_request_target`، بدون تزریق شل، راهنمای صریح برای کلون‌های کم‌عمق و کامنت اختیاری پول‌ریکوئست بدون تکرار. تا وقتی فایل‌های انتشار `v0.3.0` موجود نباشند، می‌توانید با ورودی `vibelint-bin` یک باینری محلی بدهید. مرجع کامل و پنج نمونهٔ ورک‌فلو در [docs/github-action.md](docs/github-action.md).

`vibelint mcp --stdio --root /absolute/path/to/project` یک سرور محلی و فقط‌خواندنی MCP روی stdio با چهار ابزار `vibelint_scan`، `vibelint_diff`، `vibelint_explain_rule` و `vibelint_get_finding` راه می‌اندازد. نمونهٔ تنظیمات در [docs/mcp/README.md](docs/mcp/README.md).

### نصب

```sh
# لینوکس و مک
curl -fsSL https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.3.0/install.sh | sh

# ویندوز (PowerShell)
irm https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.3.0/install.ps1 | iex
```

> این دستورهای تک‌خطی وقتی کار می‌کنند که تگ `v0.3.0` و فایل‌های انتشار آن منتشر شده باشند. اگر هنوز منتشر نشده، از سورس بسازید: `cargo install --git https://github.com/zyron-orion/VibeLint --tag v0.3.0 --locked` یا از کپی محلی `cargo install --path . --locked`.

نصب‌کننده‌ها سیستم‌عامل و پردازنده را تشخیص می‌دهند، SHA-256 را بررسی می‌کنند، بدون sudo یا دسترسی مدیر نصب می‌کنند، نصب را اتمیک انجام می‌دهند و در صورت خطا نصب قبلی را حفظ می‌کنند. فایل‌های شل را تغییر نمی‌دهند و فقط خط PATH را چاپ می‌کنند. گزینه‌ها، بررسی دستی، حذف نصب و وضعیت دقیق پلتفرم‌ها در [docs/installation.md](docs/installation.md).

### حریم خصوصی

- تحلیل کاملاً محلی است: پارس، قوانین، امتیاز، کارت‌ها و داشبوردها همه داخل پروسهٔ وایب‌لینت اجرا می‌شوند.
- بدون تله‌متری، آنالیتیکس، حساب کاربری، کلید API یا فراخوانی مدل. هیچ کد سورسی جایی آپلود نمی‌شود.
- فقط‌خواندنی: فایل‌های مخزن داده هستند؛ کد پروژه هرگز اجرا و سورس هرگز ویرایش نمی‌شود.
- تنها نوشتن‌های معمول، خروجی‌هایی هستند که خودتان با `-o`، `--card` و `--badge` درخواست می‌کنید.
- صفحهٔ معرفی در `site/` ایستا است، کوکی و ردیاب ندارد و فونت‌ها را از همان دامنه سرو می‌کند.
- گزارش HTML مسیرها و شواهد پروژه را در خود دارد؛ قبل از اشتراک‌گذاری آن را بررسی کنید.

### محدودیت‌های شناخته‌شده

- `DEAD002` در Rust فقط توابع آزاد خصوصی را پوشش می‌دهد؛ آیتم‌های عمومی، `#[test]`، `#[cfg]`، نام‌های ارجاع‌شده در ماکرو و آیتم‌های `impl`/trait محافظت یا رد می‌شوند. بدنهٔ ماکروها باز نمی‌شود.
- حل import در JS/TS شامل importهای نسبی، مسیرهای `tsconfig`، صادرات پکیج و نقاط ورود رایج Next.js است؛ specifierهای محاسبه‌شده و aliasهای webpack/vite خارج از `tsconfig.json` حل نمی‌شوند و ادعاهای متأثر را با پیام تحلیل سرکوب می‌کنند.
- `DUP001` تطبیق ساختاری توکن است، نه اثبات رفتار یکسان. بدنه‌های خیلی کوچک و ماکروهای مبهم رد می‌شوند.
- `DEP002` فقط `package.json` را و فقط وقتی شواهد import کامل باشد ارزیابی می‌کند.
- امتیاز سلامت فقط بازتاب شش قانون و فایل‌هایی است که وایب‌لینت توانسته پارس کند. شمارش خطوط منطقی تقریبی است و ثابت‌های اشباع و وزن‌ها انتخاب‌های کارشناسی نسخهٔ `health-v1.0` هستند.
- فایل‌های UTF-8 نامعتبر، فایل‌های دارای خطای پارس و فایل‌های بزرگ‌تر از `max_file_bytes` پوشش ناموفق حساب می‌شوند؛ گزارش نوشته می‌شود و کد خروج ۳ است.
- پیمایش، فایل‌های ignore را رعایت می‌کند و `.git`، `node_modules`، `target`، `vendor`، `dist`، `build`، `coverage`، کش‌ها و فایل‌های minified/lock را رد می‌کند. symlink و junction هرگز دنبال نمی‌شوند.
- سرور MCP فقط stdio محلی است. دیمن میزبان، حالت watch یا ویرایش خودکار وجود ندارد.
- دموی صفحهٔ معرفی فقط تحلیل‌های نمونهٔ همراه مخزن را نشان می‌دهد و کد دلخواه را در مرورگر اسکن نمی‌کند.

### توسعه، مستندات و مجوز

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
cargo run --locked -- --help
```

مستندات: [امتیاز سلامت](docs/health-score.md) · [کارت‌ها](docs/share-cards.md) · [رست](docs/roast-mode.md) · [اکشن گیت‌هاب](docs/github-action.md) · [نصب و پلتفرم‌ها](docs/installation.md) · [بج‌ها](docs/badges.md) · [وب‌سایت](docs/website.md) · [یادداشت انتشار ۰٫۳٫۰](docs/release-v0.3.0.md) · [پوشش قوانین](docs/rules-coverage.md) · [دقت](docs/accuracy.md) · [MCP](docs/mcp/README.md) · [اسکیمای JSON](docs/schema/vibelint-report-v1.0.schema.json) · [تاریخچهٔ تغییرات](CHANGELOG.md) · [مشارکت](CONTRIBUTING.md) · [گزارش راستی‌آزمایی](REVIEW.md).

مشارکت شما خوش‌آمد است؛ اول [CONTRIBUTING.md](CONTRIBUTING.md) را بخوانید. مجوز پروژه MIT است ([LICENSE](LICENSE)) و فونت‌های همراه در `src/assets/fonts/` تحت مجوز SIL Open Font License 1.1 هستند.

[بازگشت به بالا](#vibelint) · [English](#vibelint)
