# Contributing to VibeLint

Thank you for helping improve VibeLint. This project values small, reviewable changes that keep
the analyzer deterministic, offline and safe on untrusted repositories.

## Ground rules

- Never execute code from a scanned repository: no project scripts, `build.rs`, macros, Cargo,
  npm/npx/pnpm/yarn, compilers or repository tools, and no shell commands with interpolated
  repository paths.
- Never contact the network during analysis. Do not add dependencies that perform network access
  at runtime for scanning.
- Keep the target read-only. The only permitted write during a run is the explicit report file
  (atomic temporary file + rename), and only when `-o` is given. Do not overwrite existing
  paths, symlinks or scanned inputs.
- Do not publish releases, push commits, upload code to third parties or register package names
  from project automation.
- Keep the report model single and typed. Every renderer (`text`, `json`, `markdown`, `prompt`)
  must show the same rule IDs, counts, evidence and locations.
- Keep JSON output deterministic and free of timestamps, durations and absolute host paths.

## Development setup

- Stable Rust (minimum declared in `Cargo.toml`: `rust-version = "1.97"`; tested locally with
  1.100.1).
- A C compiler for the `gix` SHA-1 code. On Windows with the GNU toolchain, put `gcc` on `PATH`
  and configure the target in `.cargo/config.toml` (already present). MSVC and Unix toolchains
  need no project-specific configuration.
- Git is required to run the diff tests; those tests fail with a clear message if `git` is
  missing, rather than being skipped.

Build and test:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
cargo run --locked -- --help
```

On Windows with the GNU toolchain used by the maintainers:

```powershell
$env:PATH = "D:\tools\mingw64\bin;$env:PATH"
cargo +stable-x86_64-pc-windows-gnu test --target x86_64-pc-windows-gnu --workspace --locked
```

## Making a change

1. **Open an issue or describe the problem** with a minimal fixture: expected rule, path, span
   and exit code, plus the actual behavior.
2. **Add or update a test first.** Integration tests live under `tests/` and invoke the compiled
   binary via `tests/common/mod.rs`. Unit tests live next to the module they cover (`#[cfg(test)]`).
   Small, readable fixtures with explicit rule IDs, statuses, paths, spans and exit codes are
   preferred. Never weaken a test to make a change pass unless the test itself was wrong; explain
   why in the pull request.
3. **Implement the change** in the module that owns the responsibility:
   - discovery/safety: `src/discover.rs`, `src/config.rs`;
   - Git inputs: `src/git.rs`;
   - language facts: `src/js/`, `src/rust/`;
   - rules: `src/rules/`;
   - matching/statuses: `src/report.rs`;
   - rendering/escaping: `src/render.rs`;
   - CLI and exit codes: `src/cli.rs`.
4. **Update documentation** (`README.md`, `docs/rules-coverage.md`, `CHANGELOG.md`) when a rule,
   setting, output field or limitation changes. Regenerate `docs/examples/` from actual runs so
   the examples stay real.
5. **Run the full verification list above** and report failures honestly.

## Adding or changing a rule

- Use a stable rule ID and the default severity/category documented in `docs/rules-coverage.md`.
- Every finding must state an observable fact, explain its uncertainty, and propose a small
  verification step. Never suggest automatic deletion, rewrite or merge as an action already
  taken; suggestions must be phrased as next checks for a human or reviewing agent.
- Absence claims (dead code, unused package) require adequate evidence. When evidence is missing
  (failed parse, unresolved imports, computed dynamic imports, glob re-exports, missing entry
  points), suppress the affected claim and emit a diagnostic that explains the limitation and
  how to supply the missing information.
- Give each rule a stable, line-independent matching identity (`match_key` in `src/report.rs`)
  and ensure diff statuses behave under line shifts, renames, member-set changes and partial
  analysis.
- Add positive and negative tests, including at least one false-positive guard.

## Changing output or schema

- The JSON schema is versioned: `docs/schema/vibelint-report-v1.0.schema.json`. Breaking changes
  require a schema version bump and a changelog entry.
- Update all four renderers from the shared model; do not compute counts separately per format.
- Keep escaping tests passing: terminal controls, Markdown metacharacters, backtick runs and
  untrusted prompt delimiters are security-relevant.
- Verify that `--threads 1` and `--threads 4` produce byte-identical JSON.

## Review checklist

- [ ] `cargo fmt --all -- --check` passes.
- [ ] `cargo clippy --workspace --all-targets --locked -- -D warnings` passes.
- [ ] `cargo test --workspace --locked` passes (no skipped tests counted as passed).
- [ ] `cargo build --release --locked` succeeds.
- [ ] No project code is executed, no network is used, no repository mutation occurs.
- [ ] `README.md`, `docs/rules-coverage.md`, examples and `CHANGELOG.md` are updated when needed.

## License

By contributing, you agree that your contributions are licensed under the MIT License
(see `LICENSE`).
