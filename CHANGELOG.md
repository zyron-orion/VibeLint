# Changelog

All notable changes to VibeLint are documented in this file. The format follows Keep a Changelog
and the project uses semantic versioning for its CLI, JSON schema and rule IDs.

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
