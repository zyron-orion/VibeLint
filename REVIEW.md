# Verification of the revised source

The Linux release build passed its self-scan with 37 analyzed files, zero failures and zero findings. The complexity threshold remains 10. The repository configuration excludes test fixtures as before. Smaller functions now separate traversal, resolution and reporting.

All 104 tests passed on Linux. Formatting, Clippy with warnings denied and the locked release build also passed. The demo diff reported two introduced findings. The Windows GNU and macOS x86-64 targets passed Cargo checks with the portable blake3/pure feature. Native Windows and macOS runs and GitHub Actions remain unverified for this revision.

## Release scans of published sources

| Input | Files analyzed | Failed | Complexity findings |
|---|---:|---:|---:|
| syn 2.0.119 | 97 | 0 | 91 |
| gix 0.91.0 | 194 | 0 | 39 |
| oxc_parser 0.158.0 | 49 | 0 | 52 |
| lodash-es 4.17.21 | 644 | 0 | 28 |
| RxJS 7.8.2 src only | 252 | 0 | 6 |

Each input produced identical JSON with one and four threads. The revised analyzer no longer flagged three benchmark functions in syn or the helper called via super in gix as unused. Regression tests also cover TypeScript imports with JavaScript extensions and JSX references.

Coverage and repeatability do not measure precision. Review dead-code candidates manually, particularly when entry points or package exports fall outside the scanned directory.

---

## Historical reports from earlier builds

The results below describe previous revisions. The checks above apply to this archive.

# Independent Linux review

Rust 1.100.1 on Linux. All 98 tests passed with cargo test --workspace --locked.
Formatting and Clippy with warnings denied passed. The demo now has two findings.
The three internal duplicate groups were consolidated. Self-scan reports 59
complexity warnings and no DUP001 groups. These are heuristic review prompts.
Terminal titles now escape control characters. A new regression test covers a
same-named clone added in a third file. This revision was checked in debug mode.
Release builds, other platforms and hosted CI were not retested here.

The Windows report below is historical. Its counts and timings predate these changes.

---

# VibeLint v0.1.0 — Review and verification record

This file lets another engineering agent independently review the implementation. It records
what was built, the environment, the exact commands that were run and their actual results,
local measurements, unexecuted CI jobs, known limitations and assumptions, and the steps to
reproduce both acceptance cases.

Everything under "Local results" was executed on the machine described below on 2026-12-17/18.
Nothing under "Unexecuted / not verified" was run here.

## 1. Environment

| Item | Value |
| --- | --- |
| OS | Windows 11 Pro, 64-bit |
| CPU / RAM | AMD Ryzen 7 7730U, 16 logical processors, 9.8 GB RAM |
| Toolchain | Rust 1.100.1 (`rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1 (3acc79c0c 2026-11-05)`) via `+stable-x86_64-pc-windows-gnu` |
| Linker / C compiler | MinGW-w64 gcc 16.2.0 (`D:\tools\mingw64\bin\gcc.exe`) |
| Target | `x86_64-pc-windows-gnu` (the default host target is `x86_64-pc-windows-msvc`, which has no C compiler installed on this machine) |
| Git | 2.56.0.windows.2 |
| Command wrapper | Every cargo command was run as `cargo +stable-x86_64-pc-windows-gnu <args> --target x86_64-pc-windows-gnu` with `D:\tools\mingw64\bin` prepended to `PATH` |

No repository-local `.cargo/config.toml` is committed; the `--target` flag and toolchain
selection above are host-specific. The CI workflow runs plain `cargo ... --locked` without
`--target`, so it relies on the host default toolchain and linker.

## 2. What was delivered

Repository root: `D:\NewProject-2026` (not a Git repository; the deliverable is the source
tree plus a source archive; no commits were made).

| Path | Content |
| --- | --- |
| `Cargo.toml`, `Cargo.lock` | Crate `vibelint` 0.1.0 (lib + bin), `publish = false`, reproducible locked dependency resolution. |
| `src/main.rs`, `src/cli.rs` | CLI (`scan`, `diff`, `--base`, `--format`, `-o/--output`, `--no-color`, `--threads`, `--config`, `--only`, `--fail-on`, `--help`, `--version`), exit codes 0/1/2/3 with precedence 2>3>1>0, output checks (no overwrite, no symlink, no input as output, atomic write), progress on stderr only for terminal text output. |
| `src/model.rs`, `src/render.rs`, `src/report.rs` | Typed report model, text/JSON/Markdown/prompt renderers with escaping, rule-specific line-independent matching, rename detection, diff statuses (`introduced`/`existing`/`resolved`/`unknown`), partial-analysis logic. |
| `src/config.rs`, `src/discover.rs`, `src/git.rs` | `vibelint.toml` / `--config` validation (unknown keys, patterns, escaping paths, ranges, entry existence), ignore-aware discovery with default skip policy and coverage counting, local Git access via `gix` (base tree blobs, worktree root, ignore handling). |
| `src/pipeline.rs`, `src/clone_hash.rs`, `src/text.rs`, `src/lib.rs` | Parallel parsing with bounded scoped pool and per-file panic isolation, deterministic merge, coverage/summary assembly, canonical token builder, Unicode-scalar column mapping. |
| `src/js/` | Oxc adapter for JS/JSX/TS/TSX, package.json/tsconfig handling, module resolution, Next.js route protection, canonicalization, complexity. |
| `src/rust/` | syn adapter with spans, Cargo.toml workspace parsing, `mod`/`use`/`pub use` resolution, lexical identifier lexer, token canonicalization, complexity. |
| `src/rules/` | `DEAD001`, `DEAD002` (`dead.rs`), `DUP001` (`dup.rs`), `CPLX001` (`complex.rs`), `DEP001`/`DEP002` (`deps.rs`). |
| `tests/common/mod.rs` | Binary-invocation helpers (temp dirs, git init/commit without hooks, JSON parsing, snapshots of file bytes and `.git` state). |
| `tests/acceptance_demo.rs` | Prompt demo: baseline clean, introduced DEAD001 + DUP001 (exit 1), divisor 200 change, restore cases, committed duplicate + blank lines, read-only check. |
| `tests/acceptance_rust.rs` | Prompt Rust acceptance (`spare` DEAD002, cleared by a real call), renamed-parameter duplicates, cfg/macro guards, public lib API, workspace member, module tree + `pub use`, impl-associated-function and comment-context regression tests. |
| `tests/rules_js.rs` | Clean JS/JSX/TS/TSX, React JSX use, unused private function, barrel, type-only import, side-effect import, literal and computed dynamic imports, no-entry limitation, duplicate normalization cases (shadowing, operator, literal, free calls, tiny wrapper, three-member group, rename), complexity at limit and one over, runtime cycle, acyclic graph, `DEP002` used/unused. |
| `tests/cli_contract.rs` | Help/version, usage errors, exit codes and precedence, output collisions, all formats, `NO_COLOR`, redirected stream, thread-count identity, invalid config, read-only scan/diff, scan outside Git, escaping (markdown/HTML/backticks; Unix-only ESC-in-filename test). |
| `tests/diff_scenarios.rs` | Staged/unstaged/untracked, deletions, pure rename, missing revision, non-Git directory, new unreachable chain, removed import, existing debt, failed parse on either side, subdirectory scan, ignored trees, duplicate group new member/shrink/line shifts, declaration-only clean, rename. |
| `tests/discovery_edge.rs` | Spaces/Unicode paths, Unicode columns, ignored trees and default exclusions, config excludes, malformed/oversized files, empty directory, unsupported files, malformed `package.json`, schema + example report validation, summary/sort consistency. |
| `tests/fixtures/demo/`, `tests/fixtures/rust-acceptance/` | Committed fixtures (with their own `vibelint.toml`; excluded from the crate package). |
| `docs/schema/vibelint-report-v1.0.schema.json` | Versioned JSON Schema for the report. |
| `docs/examples/` | `scan-rust.json`, `diff-demo.json`, `diff-demo.md`, `diff-demo.prompt.txt` generated by the release binary from the committed fixtures. |
| `docs/rules-coverage.md` | Rule/language coverage matrix, token and complexity counting definitions, limits. |
| `examples/gen_bench.rs` | Deterministic larger mixed Rust + TypeScript input generator. |
| `vibelint.toml` | Project configuration for self-scans (`tests/fixtures/**` excluded, crate entries listed). |
| `README.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `LICENSE`, `.gitignore` | Documentation, contribution guide, changelog, MIT license, ignore rules for local artifacts. |
| `.github/workflows/ci.yml` | Linux/macOS/Windows verification job + native release binary and SHA-256 checksum artifact upload. |
| `REVIEW.md` | This file. |
| `scan-self.json` | Release-binary self-scan output (local artifact, ignored by `.gitignore`). |
| Source archive | `D:\NewProject-2026-source.tar` (77 entries, about 862 KB) and `D:\NewProject-2026-source.zip` (61 entries, about 212 KB), both outside the project directory — the 14 top-level source items, without `target/`, `.git`, `scan-self.json` or caches. The project directory itself is not a Git repository. |

Source size: 28 Rust files under `src/`, 12,947 lines; 9 Rust files under `tests/`, 4,144 lines.
The final release binary (`target/x86_64-pc-windows-gnu/release/vibelint.exe`, built from the
final source after the `src/pipeline.rs` entry-diagnostic fix) is 8,444,416 bytes; SHA-256:
`03c064114ce14fdb66634b54cfdb68f65946fbbdc4068ba45c9f16d3c8d903b5`. `vibelint --version`
prints `vibelint 0.1.0`. (Hashes differ across toolchains/OSes, so CI computes its own
checksums.)

## 3. Verification commands — actual results (local)

All commands were run from `D:\NewProject-2026` with the wrapper described above. "Wall time"
includes cargo's own overhead; "test time" is the per-binary time reported by libtest.

| Command | Result | Wall time / notes |
| --- | --- | --- |
| `cargo fmt --all -- --check` | exit 0 | under 1 s |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | exit 0, no warnings | about 5 s (incremental) |
| `cargo test --workspace --locked` | exit 0: **94 passed, 0 failed, 0 ignored** across 8 binaries | 19.0 s total |
| `cargo build --release --locked` | exit 0 | about 56 s (incremental, crate changed; full dependency build earlier took 1 m 55 s); rebuilt once more after the entry-diagnostic fix in section 5, then `fmt --check` re-run with exit 0 |
| `cargo run --locked -- --help` | exit 0, prints usage/commands/options/exit codes | 0.7 s |
| `cargo install --path . --locked --root <temp>` | exit 0: `Installed package vibelint v0.1.0 ... (executable vibelint.exe)`; `vibelint --version` prints `vibelint 0.1.0` | 18.4 s (run before the last source edit; install build only, not re-run on the final tree) |

`cargo test --workspace --locked` per-binary breakdown (the last full run, which included the
final `src/pipeline.rs` entry-diagnostic change):

| Binary | Tests | Result | libtest time |
| --- | --- | --- | --- |
| `src/lib.rs` unit tests | 12 | 12 passed | 0.00 s |
| `src/main.rs` unit tests | 0 | 0 passed | 0.00 s |
| `tests/acceptance_demo.rs` | 7 | 7 passed | 2.39 s |
| `tests/acceptance_rust.rs` | 8 | 8 passed | 0.12 s |
| `tests/cli_contract.rs` | 19 | 19 passed | 1.57 s |
| `tests/diff_scenarios.rs` | 17 | 17 passed | 2.86 s |
| `tests/discovery_edge.rs` | 10 | 10 passed | 0.19 s |
| `tests/rules_js.rs` | 21 | 21 passed | 0.27 s |
| doctests / other | 0 | 0 passed | 0.00 s |
| **Total** | **94** | **94 passed, 0 failed, 0 ignored** | |

Notes on the local run:

- **Unix-only tests are not compiled on Windows.** Three tests are behind `#[cfg(unix)]` and
  therefore do not exist in the Windows test binaries: `output_symlink_is_refused_on_unix` and
  `terminal_control_characters_in_paths_are_escaped_or_impossible` in `tests/cli_contract.rs`,
  and `broken_symlinks_and_symlink_dirs_are_skipped_safely_on_unix` in
  `tests/discovery_edge.rs` (symlink output target, ESC byte in a Unix filename, broken
  symlinks/symlink directories). They must be executed on Linux/macOS (CI or a local Unix run)
  to be verified. No test is marked `#[ignore]`; the Git-dependent tests check for `git` and
  fail with a message if it is missing.
- The Windows-native ESC-in-filename test is replaced by a filename injection test using
  characters valid on Windows (`[link](javascript-alert)`, backticks, `#`, spaces); the raw
  ESC-byte path is covered only by the Unix test.
- A few test fixtures were adjusted during development after the implementation's documented
  semantics were confirmed: (a) the complexity test uses 9 `if`s for "at limit 10" because the
  base score is 1 (10 `if`s is 11 and is correctly reported); (b) the pure-rename diff test no
  longer expects a `resolved` entry for the old path because the debt moved intact and the
  new-path finding is `existing`; (c) the base-side partial test expects one `unknown` claim
  because the working tree's now-reachable module looks newly dead against an incomplete base;
  (d) the ignored-tree test names its minified file `bundle.min.js` because the default policy
  only excludes `.min.js`-style names (a plain `min.js` is ordinary source); (e) the escaping
  test uses Windows-valid characters; (f) the `DEP002` computed-import test proves the rule
  still fires in a second, untainted package because a computed dynamic import in the same
  package suppresses `DEP002` by design.

## 4. Acceptance cases — reproduction steps and actual outputs

### 4.1 Demo acceptance (prompt section 08)

Automated in `tests/acceptance_demo.rs` (7 tests, all pass). Manual reproduction from a shell
(works on any OS with Git; replace `./target/release/vibelint` with the installed binary):

```sh
tmp=$(mktemp -d)
mkdir -p "$tmp/src"
printf 'entries = ["src/main.ts"]\nmin_clone_tokens = 12\n' > "$tmp/vibelint.toml"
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
(cd "$tmp" && git init -q && git -c user.email=t@example.invalid -c user.name=t add -A && git -c user.email=t@example.invalid -c user.name=t commit -qm base)
./target/release/vibelint scan "$tmp" --format json      # expect: 0 findings, exit 0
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
./target/release/vibelint diff "$tmp" --base HEAD --format json --fail-on medium
```

Actual result of the `diff` (generated `docs/examples/diff-demo.json`, same 3 findings):

| Rule | Status | Location | Related / evidence |
| --- | --- | --- | --- |
| `DEAD001` | introduced | `src/legacy.ts:1:1` current | evidence `entry-roots` (1 root: `src/main.ts`) and `reachable-path` (no import path from the root set reaches `src/legacy.ts`) |
| `DUP001` | introduced | `src/money.ts:1:8` current | `related_locations`: `src/quote.ts` current at 1:8; evidence `structural match` (2 verified members, hash prefix `598b5ae91d62`), `tokens` (28 significant body tokens, minimum 12), `language-family` (`js-ts`), `members` (`src/money.ts:1:8, src/quote.ts:1:8`), `symbol` (`total@js-ts`), `group-canonical` and `group-key` |
| `DUP001` | introduced | `src/quote.ts:1:8` current | `related_locations`: `src/money.ts` current at 1:8; same evidence |

Exit code is 1 with `--fail-on medium` (all three findings are medium). No other rule fires.

Follow-ups (each is a test in `tests/acceptance_demo.rs`):

- Change only the divisor in `src/quote.ts` (`/ 100` → `/ 200`): `DUP001` disappears, `DEAD001`
  on `src/legacy.ts` remains, exit 1, one finding.
- Restore the `legacy` import and call while still calling `quote` (and keeping the `/ 200`
  change): exit 0, zero findings, no introduced findings.
- Variant: restore `legacy` while keeping `quote.ts` identical to the duplicate body: only the
  two `DUP001` findings are introduced (exit 1 with `--fail-on medium`), `DEAD001` is gone.
- Separate committed-duplicate test: commit the duplicated version, run `diff` → 2 `existing`
  `DUP001` findings, exit 0 with `--fail-on low`; insert blank lines above the clone in both
  files → still 2 `existing` findings, exit 0, `introduced = 0`.
- Read-only check: file bytes and `.git` state (HEAD ref, index checksum, status) are identical
  before and after `diff`.

### 4.2 Rust acceptance (prompt section 09)

Automated in `tests/acceptance_rust.rs` (8 tests, all pass). Committed fixture:

```sh
./target/release/vibelint scan tests/fixtures/rust-acceptance --format text --no-color
```

Actual output (exit 0):

- `DEAD002` `src/main.rs:2:1` — `private function 'spare' in module '<crate root>' has no references in its crate`
  (severity low, confidence medium; evidence lists visibility, 0 resolved references in the
  crate scope of 2 files, crate roots `src/main.rs`, excluded evidence note).
- No finding on `calc` or `twice`.

Adding a real call to `spare()` in `main` clears the finding (test
`rust_acceptance_real_call_clears_spare`, verified exit 0 with zero findings). Other Rust tests
cover renamed-parameter duplicates, `#[cfg]`-gated and macro-referenced functions, a public
library API, a workspace member, module tree + `pub use` re-exports, and the impl associated
function / comment context regressions found by the self-scan.

## 5. Self-scan and benchmark (local measurements)

Method: release binary `target\x86_64-pc-windows-gnu\release\vibelint.exe`, JSON output to a
file inside the scanned directory (`-o scan-self.json`), wall time measured with
`System.Diagnostics.Stopwatch` around the process invocation in PowerShell. Each run is a cold
process start; file-system caches are warm after the first run. Times are wall-clock
milliseconds including process start-up and JSON serialization.

### 5.1 Self-scan of this repository

Command: `vibelint scan D:\NewProject-2026 --format json -o scan-self.json`

- 5 runs: **585.3, 546.3, 587.5, 584.1, 579.5 ms** (median 584.1 ms; first run included in the
  list, no warm-up excluded).
- Coverage: **36 analyzed, 9771 excluded, 0 failed**; languages `{"rust": 36}`. The excluded
  count is dominated by `target/` (default-skip directory counted and reported with a
  `default-skip` diagnostic) and `tests/fixtures/**` (explicit config exclude); the other 14
  unsupported files (`.md`, `.toml`, `Cargo.lock`, generated JSON, ...) are listed in
  `coverage.unsupported` with a reason each.
- Findings: **65 total** — `CPLX001` 59, `DUP001` 6 (3 groups of 2: `src/config.rs:231:1` +
  `src/rust/resolve.rs:77:1`, `src/js/resolve.rs:30:5` + `src/rust/resolve.rs:82:1`, and
  `src/model.rs:217:9` + `src/pipeline.rs:671:1`; each group emits one finding per member). No
  `DEAD001`, `DEAD002`, `DEP001`, `DEP002`.
- Diagnostics: only `default-skip target/` (after the fix described below, which stopped
  configured Rust entries from being reported as "JS/TS entry not found"). Exit 0 (default
  `--fail-on off`).
- JSON size: 94,049 bytes; repeated runs produced identical output (determinism covered by
  tests; self-scan output was stable across the timed runs).

The self-scan found two real bugs during development, both fixed and covered by regression
tests: (1) a comment ending in `.` or `::` marked the next line's identifier as a member/path
access, causing a used private function to be reported `DEAD002` (fixed in
`src/rust/lexer.rs` with a new lexer unit test); (2) private associated functions inside `impl`
blocks without `self` were reported `DEAD002` (fixed by guarding all `impl`/trait items, with an
integration test in `tests/acceptance_rust.rs`). After the fixes the self-scan no longer reports
those functions; the remaining `DUP001` groups are genuine structural matches of helper
functions and `CPLX001` entries are genuine high-complexity functions in the adapter/CLI.

### 5.2 Committed fixtures

| Fixture | Command | Coverage | Findings | Wall time (3 runs) |
| --- | --- | --- | --- | --- |
| `tests/fixtures/rust-acceptance` | `vibelint scan ... --format json` | 2 analyzed, 0 failed | 1 (`DEAD002` `spare`) | 31.1, 27.3, 26.1 ms |
| `tests/fixtures/demo` | `vibelint scan ... --format json` | 4 analyzed, 0 failed | 3 (`DEAD001` at `src/legacy.ts:1:1` because the committed `main.ts` imports `quote` instead of `legacy`, plus the `DUP001` pair `src/money.ts:1:8` / `src/quote.ts:1:8`) | 30.4, 28.2, 27.5 ms |

Note: the committed demo fixture directory holds the "after the change" state (`quote.ts` added
and imported, `legacy.ts` left untouched), so a plain scan of that directory reports those three
findings; the clean baseline and every diff scenario are constructed in temporary Git
repositories by `tests/acceptance_demo.rs` (see 4.1).

### 5.3 Reproducibly generated larger input

Generation: `cargo run --release --locked --example gen_bench -- <out_dir> 200` (deterministic;
writes 432 files: 200 Rust modules + `main.rs` + 2 duplicates + `Cargo.toml`, 200 TypeScript
modules + 20 orphans + 2 cycle modules + 2 duplicates + `package.json` + `tsconfig.json`,
`vibelint.toml`). No randomness, no timestamps.

Command: `vibelint scan <out_dir> --format json`

- 5 runs: **313.3, 290.4, 271.3, 292.5, 273.0 ms** (median 290.4 ms).
- Coverage: **428 analyzed, 0 excluded, 0 failed**; languages `{"rust": 203, "typescript": 225}`.
- Files on disk: 432 — `rs/Cargo.toml`, `rs/src/main.rs`, 200 `rs/src/m*.rs` modules, 2 Rust
  duplicates (`dup_a.rs`, `dup_b.rs`); `ts/package.json`, `ts/tsconfig.json`, `ts/src/index.ts`,
  200 `ts/src/mod*.ts` modules, 20 TS orphans, 2 cycle modules (`cyc_a.ts`, `cyc_b.ts`), 2 TS
  duplicates (`dup_a.ts`, `dup_b.ts`); `vibelint.toml`.
- Findings: **98 total**:
  - `CPLX001` 16 — 8 Rust and 8 TypeScript generated high-branch functions.
  - `DEAD001` 22 — the 20 TypeScript orphan modules, plus `rs/src/dup_a.rs` and `rs/src/dup_b.rs`
    (the Rust duplicate pair is not declared with `mod`, so the files are not reached from
    `main.rs`; the generator deliberately places both dead files and dead functions in the tree).
  - `DEAD002` 40 — 20 TypeScript unused functions and 20 Rust spare private functions.
  - `DEP001` 1 — the `cyc_a`/`cyc_b` import cycle.
  - `DEP002` 1 — the unused `bench-unused-pkg` dependency in `ts/package.json`.
  - `DUP001` 18 — an 8-member Rust group (8 findings: `m000.rs`, `m025.rs`, ...), an 8-member
    TypeScript group (8 findings: `mod000.ts`, `mod025.ts`, ...) and the TypeScript duplicate
    pair `dup_a.ts`/`dup_b.ts` (2 findings).
- `--threads 1` and `--threads 4` produced byte-identical JSON (verified by string comparison).
- Wall times are for the release binary on this machine only; no claim is made about other
  hardware or platforms.

## 6. Unexecuted / not verified

- **CI workflow not executed.** `.github/workflows/ci.yml` has never run: the project has no
  remote and nothing was pushed. In particular, the Linux and macOS jobs (including the
  `#[cfg(unix)]` tests, Unix `sha256sum` packaging path, and building without the local GNU
  toolchain wrapper) are unverified by execution. Only the Windows commands were executed
  locally, with the GNU target described above.
- **No coverage measurement tool** was run; test counts are the evidence.
- **No other architectures** (ARM, 32-bit) were built or tested.
- **`scan-self.json`** and the source archive are local artifacts and are not part of the source
  tree proper.

## 7. Remaining limitations and assumptions

Documented in `README.md` and `docs/rules-coverage.md`; the most important ones for a reviewer:

1. **Rust `DEAD002`** covers private free functions only. Public/`pub(crate)` items, impl/trait
   items, `#[test]`, `#[cfg]`-gated items, macro-generated items, trait-named methods, and
   functions lexically mentioned in attributes/macros/`pub use` are guarded. Macro bodies are
   not expanded; a use generated purely by a macro that never spells the function name
   lexically is not seen (documented limitation).
2. **Rust `DEAD001`** relies on `mod` declarations and Cargo target discovery; a file not
   reached by any `mod` chain from a crate root is reported. Unresolved `mod`/`include!`/`#[path]`
   edges suppress claims for the group. Macro-generated `mod` declarations are not expanded.
3. **JS/TS resolution** supports relative imports, extension/index lookup, `tsconfig` `paths`/
   `baseUrl`, `package.json` entry fields, barrels, literal `import()`/`require()`, side-effect
   and type-only imports. Computed specifiers, globs, bundler-specific aliases, loaders and
   framework conventions beyond Next.js `app`/`pages` route files are unresolved; a computed
   dynamic import or unresolved import in a reachable module suppresses `DEAD001` for the whole
   package with an `unresolved-evidence` diagnostic. `DEAD002` in JS/TS is conservative in
   tainted packages.
4. **`DUP001`** is a structural token-sequence match, explicitly labelled as such; behavior may
   differ. Bodies with unsafe normalization cases (shadowed bindings, opaque macros) are skipped.
   Braces and grouping punctuation do not count toward `min_clone_tokens` but do participate in
   the canonical sequence hash.
5. **`DEP001`** covers JS/TS runtime edges only; Rust `mod` containment is excluded.
6. **`DEP002`** requires complete evidence: a package with a failed file, computed dynamic
   import, unresolved package import or glob re-export gets no `DEP002` claim. Implicit framework
   dependencies, tooling packages and script-launched binaries are excluded (see
   `src/js/package.rs`).
7. **Partial analysis** (invalid UTF-8, parse errors, oversized files, malformed manifests) makes
   the run exit 3 (unless a fatal error made it 2); in diff mode affected claims become
   `unknown`. The implementation catches parser panics per file.
8. **Output location:** `-o` refuses paths outside the scanned directory (in addition to
   existing paths, symlinks and scanned inputs), so reports must be written inside the scan
   root or to stdout. This is stricter than "any file path" and is exercised by tests.
9. **Tracking:** the scanned tree is never modified; in diff mode base blobs are read from the
   Git object database through `gix` without checkout, and no hooks/filters/network are invoked.
10. **v0.1.0 scope:** no watch mode, daemon, dashboard, MCP, embeddings, auto-fix, npm packaging,
    public releases, or languages other than Rust and JS/TS.
11. **Assumptions:** Git-independent scans still honor `.gitignore`/`.ignore` files (the ignore
    walker does not require a Git repository). Entries in `vibelint.toml` must name existing
    regular files inside the scan root (a missing entry is a configuration error, exit 2).
    Windows paths are normalized to `/` separators in reports.

## 8. Reviewer quick start

```sh
# 1. Inspect the report model and rules
src/model.rs, src/rules/*.rs, docs/rules-coverage.md

# 2. Run the complete verification (with the local toolchain wrapper on Windows):
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
cargo run --locked -- --help

# 3. Reproduce the demo case (section 4.1) and Rust acceptance (section 4.2).

# 4. Self-scan and benchmark:
./target/release/vibelint scan . --format json -o scan-self.json
cargo run --release --locked --example gen_bench -- /tmp/vibelint-bench 200
./target/release/vibelint scan /tmp/vibelint-bench --format json
```
