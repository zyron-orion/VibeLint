# Rule and language coverage

> For VibeLint 0.4.0, see [LANGUAGE_SUPPORT.md](../LANGUAGE_SUPPORT.md) for the current capability matrix including Vue/Svelte/HTML inline scripts, structural formats, the twelve tree-sitter syntax adapters, encodings, project boundaries and generated-code modes. This historical page documents the 0.2.0 AST adapter matrix and remains accurate for the full-adapter families.

# Additional language support in 0.2.0

| Rule | Python | Go | Java |
|---|---|---|---|
| DEAD001 | Local modules with entry evidence | Local package graph | Local packages rooted in entry points |
| DEAD002 | Private functions and name-mangled methods | Unexported functions and methods | Private methods |
| DUP001 | Within Python | Within Go | Within Java |
| CPLX001 | Functions and methods | Functions and methods | Methods and constructors |
| DEP001 | Runtime imports | Package imports | Imported symbols with reference evidence |
| DEP002 | Unsupported | Unsupported | Unsupported |

Complexity starts at one. Report only values strictly over the threshold. See the count_complexity implementations in src/langs/python.rs, go.rs and java.rs for the exact branch rules. Duplicate matches use normalized tokens and require manual review.

These parsers do not run code or resolve a complete type system. Dynamic imports, Python decorators, Go build tags and interfaces, Java reflection, overloads, and framework entry points can change reachability. Java edges use referenced import names, so a matching local name may still be ambiguous. Review a reported cycle before restructuring code.

# Rule and language coverage matrix (v0.2.0)

This document states exactly what each rule covers per language, how scores and tokens are
counted, and what is intentionally out of scope. It matches the implementation in `src/rules/`,
`src/js/`, `src/rust/` and the tests under `tests/`.

## Matrix

| Rule | Rust (`.rs`) | JavaScript / TypeScript (`.js`, `.jsx`, `.mjs`, `.cjs`, `.ts`, `.tsx`, `.mts`, `.cts`) |
| --- | --- | --- |
| `DEAD001` unreachable module | Yes. Modules are files reached from Cargo targets via `mod` declarations. | Yes. Modules are files reached from entry points via runtime and type-only import edges. |
| `DEAD002` unused private/non-exported function | Yes, private free functions. | Yes, non-exported functions (declarations, function expressions and arrow functions bound to a name). |
| `DUP001` structural duplicates | Yes, `fn` items (free functions, inherent/trait impl methods and trait default methods with bodies). Trait method declarations without a body have no body to compare. | Yes, function declarations, function expressions and arrow functions with block bodies. |
| `CPLX001` complexity | Yes, every function with a body. | Yes, function declarations, arrow/function expressions, methods and class methods with block bodies. |
| `DEP001` runtime import cycles | No. Cargo `mod` declarations are module containment, not runtime imports. | Yes, local runtime edges only (see below). |
| `DEP002` unused `package.json` dependency | Not applicable (no `package.json`). | Yes, only `package.json` `dependencies` (not `devDependencies`/`peerDependencies`/`optionalDependencies`). |

## DEAD001 — unreachable module (medium, dead)

**JS/TS reachability.**

- Roots: explicit `entries` from configuration that resolve to analyzed files; `package.json`
  fields (`main`, `module`, `browser`, `exports` targets, `bin`); conventional entry files
  (`index.*`, `src/index.*`, `src/main.*` etc. per package); Next.js `app/` and `pages/` route
  files and layouts; optional `next.config.*` presence is used as evidence for framework
  dependency classification.
- Edges: resolved local imports/re-exports (named, default, namespace, side-effect), literal
  `import("...")` / `require("...")`, and type-only imports for liveness. Type-only edges keep a
  file live but never create a runtime edge for `DEP001`.
- A module is reported when no import path from the package's root set reaches it.
- A disconnected chain is reported as a unit of evidence: the head-of-chain message names the
  unreachable parent (when one exists) and the evidence records the root set, why no path
  reaches the module, and the disconnected chain. Children imported only by dead parents are
  each reported with their unreachable parent.
- **Suppression (unknown edges).** If a package has a *reachable* module containing a computed
  dynamic `import()`, a glob re-export, or an import that did not resolve to an analyzed file,
  `DEAD001` claims for the whole package are suppressed and a warning diagnostic
  (`unresolved-evidence`) explains why. A computed `require()`/`import()` argument records an
  unresolved dynamic import; a literal one is resolved.
- **No entry point.** If a package has no established entry point, skip DEAD001 for that package and emit a `no-entry` warning diagnostic that explains how to supply entries (`entries` in `vibelint.toml` or `package.json` fields). Rules
  with adequate evidence still run.

**Rust reachability.**

- Roots: Cargo targets discovered from `Cargo.toml` as data: `src/lib.rs`, explicit `[lib]`
  path, `src/main.rs`, explicit `[[bin]]` paths, auto-discovered `src/bin/*.rs`, explicit and
  auto-discovered `examples/*.rs`, `tests/*.rs`, `benches/*.rs`, plus `build.rs`. Workspace
  members listed in the root manifest (and root members when scanning a member directory) are
  handled as ordinary packages.
- Edges: `mod foo;` resolves `foo.rs` or `foo/mod.rs` next to the declaring file; inline
  `mod foo { ... }` is part of its containing file; `#[path = "..."]` attributes are honored.
  `include!` and `#[path]` targets outside the analyzed set mark the group's unresolved edges.
- Groups: files are grouped by their nearest Cargo manifest directory. A group with no crate
  root is skipped (the `no-entry` diagnostic is emitted for such groups where applicable). If any
  member of a group has an unresolved `mod`/`include!`/`#[path]` edge, unreachable claims for
  the whole group are suppressed.
- A file is reported when no `mod` declaration chain from any crate root reaches it. Children
  reachable only through an unreachable parent are reported as a chain with the parent recorded
  in evidence and related locations. A module whose children are reachable from another root is
  not reported (conservative).

## DEAD002 — unused function (low, dead)

**Rust.**

- Candidates: private free functions only (items inside `mod` blocks, including inline modules
  and the crate root). Methods, associated functions and trait default methods (anything
  declared inside an `impl` block or trait), closures and local items are out of scope and
  never reported, even when they take no `self` parameter.
- Guarded (never reported): `pub` items (including `pub(crate)`/`pub(super)`), items under
  `#[cfg(...)]`/`#[cfg_attr(...)]`/`#[test]` attributes, functions with a `self` parameter,
  `main`, and well-known trait-method names (`fmt`, `clone`, `drop`, `from`, `into`, `default`,
  `eq`, `cmp`, `hash`, `deref`, `next`, `poll`, ... — full list in `src/rules/dead.rs`).
- References: plain identifier uses outside the function's own definition span. Any mention of
  the identifier (identifier-boundary match) in an attribute, a macro invocation's arguments, a
  non-`macro_rules!` token stream, or a `pub use` re-export counts as a reference. Uses inside
  `macro_rules!` *definitions* are not counted as references (the macro body is a template).
  String literals inside attributes/macros other than plain `#[doc = "..."]`-style attributes do
  not create false negatives for normal identifiers; doc comments are ignored.
- A function re-exported by `pub use` is treated as externally visible.
- `macro_generated` items (functions produced by item-level macros) do not exist in the syn AST
  and therefore are never reported.
- A self-call alone does not prove external use: self-recursion is not a reference, so a
  recursive private function with no other use is still reported.

**JavaScript / TypeScript.**

- Candidates: functions in analyzed source files that are not exported, directly or through
  `export { name }`, `export default name`, or a barrel `export * from`. Methods of classes,
  object literal methods and functions inside unreachable files are out of scope (a function in
  an already unreachable file is not reported again by design).
- References: resolved identifier references in its own module, JSX tag uses of component-like
  names, function values and callbacks passed as arguments, property assignments and object
  shorthand uses, and references from any other analyzed file that imports the binding. Type
  references keep a symbol live. Free identifier analysis distinguishes local shadowing from
  global uses; known JS/TS globals are not mistaken for local references.
- Functions in files that failed to parse make the failure visible in coverage; cross-file
  absence claims are conservative where evidence is incomplete.

## DUP001 — structural duplicates (medium, duplicates)

- Candidate bodies: functions in the same language family (`js-ts` or `rust`) whose canonical
  token stream is not skipped and whose significant token count is at least `min_clone_tokens`
  (default 20; the demo fixture sets 12).
- **Token counting.** Tokens are emitted in body order. Comments and whitespace never produce
  tokens. Bound identifiers (parameters and locals declared in the function) are renamed
  consistently in first-appearance order (`#1`, `#2`, ...) after binding; free identifiers
  (captured/imported/global names) keep their text; member/property/key names keep their text;
  keywords, operators and literal values are preserved (numeric separators/underscores and
  radix spellings normalize, but `1` and `1.0` differ; string values are preserved). Braces,
  grouping parentheses, commas, semicolons, colons, arrows and the optional marker are not
  counted as significant tokens, while they do participate in the canonical sequence. A
  synthetic parameter-shape marker (`pshape` + arity) and body marker (`body`) are counted as
  one token each so functions with different parameter shapes do not collide. Skipped bodies
  (unsafe normalization: shadowed bindings, opaque macro invocations, unsupported syntax) never
  enter a group and are documented in code comments.
- **Grouping.** Candidates are bucketed by body hash and then verified for exact canonical
  equality before grouping. Each group produces one finding covering all locations.
  JSON contains a language-specific digest instead of the canonical token stream.
- **Diff matching.** Compare function names and rename-adjusted module paths with
  multiplicities within each fingerprint. Line shifts preserve group identity.
  A new member makes the group introduced, with that member first. Shrinking to two
  or more members keeps the group existing. Below two the old group resolves.
  Moving a same-named function between scopes in one file may be indistinguishable.

## CPLX001 — complexity (low, complexity)

Score = `1 + if + loops + catch + conditional expression + non-default switch case +
non-fallback match arm + short-circuit &&/||`.

- Counted as `if`: `if` statements/expressions (including `else if` chains).
- Loops: `for`, `for..in`, `for..of`, `while`, `do..while`, Rust `loop`.
- `catch` clauses (JS/TS); `?` error-propagation is not counted as a branch in this
  approximation and is documented here.
- Conditional expressions: `cond ? a : b` (JS/TS); Rust `if` expressions are already counted
  as `if`; `matches!` macro invocations count one each.
- `switch`: each `case` except `default` counts; `match`: each arm except the last arm, a
  wildcard `_` arm, or an identifier-binding fallback arm counts.
- Short-circuit operators: each `&&` and `||` counts (JS/TS and Rust; not `&`/`|`, not `??`).
- Nested function bodies (closures, inner `fn`/function declarations, arrow functions, function
  expressions, class methods) are excluded from their parent; their bodies are scored as their
  own function.
- Reported only when the score is **strictly above** `max_complexity` (default 10). Every
  finding carries the score, threshold, counting rule, language and function identity.

## DEP001 — local runtime import cycles (medium, deps)

- **Languages:** JS/TS module family in this section (`.js`, `.jsx`, `.mjs`, `.cjs`, `.ts`, `.tsx`,
  `.mts`, `.cts`). Rust is not covered by this rule because Cargo `mod` edges are containment;
  Rust file cycles are reported by `DEAD001` reachability instead.
- Graph nodes are analyzed JS/TS modules; edges are resolved local imports/re-exports that are
  not type-only. Type-only edges (`import type`, `export type`, `import { type X }`) are
  excluded. Package imports and unresolved imports are not local edges.
- Strongly connected components (Tarjan) with at least two modules produce exactly one finding
  per component. Evidence lists the component membership, a real closed edge path inside the
  component (start -> ... -> start), and the language coverage statement. Location is the first
  module of the component in sorted order, line 1, column 1; other members are related
  locations.
- Diff identity: canonical sorted module membership of the component.

## DEP002 — potentially unused runtime dependency (low, deps)

- Scope: direct `dependencies` entries of each analyzed `package.json` (including workspace
  member manifests). `devDependencies`, `peerDependencies` and `optionalDependencies` are not
  reported. Scoped packages (`@scope/name`) and subpath imports (`pkg/sub`) are normalized to
  the package name and counted as used.
- Used when any analyzed file of the package has a static import, re-export, side-effect import,
  literal dynamic `import()`/`require()`, or type-only import of the package or a subpath;
  package.json script launches of an installed binary also count as use (`script-launches`).
- Never reported: tooling/build/test packages, implicit framework dependencies (e.g. React
  runtime with Next.js config, TypeScript types, bundler plugins), and packages listed in
  `package.json` scripts as executables (`vite`, `tsc`, `eslint`, `vitest`, ...).
- **Complete-evidence requirement.** The rule skips a package when: any of its source files
  failed to parse or was excluded by size/encoding; any file contains a computed dynamic
  `import()`/`require()`; any import in the package has an unknown or unresolved package
  specifier; or a glob re-export could forward unknown package usage. The skipped package gets
  no claim (other rules continue). In diff mode a vanished DEP002 is `resolved`; a new one is
  `introduced` unless the package's evidence is incomplete on either side.
- Test fixtures: one used and one unused dependency (`tests/rules_js.rs`).

## Languages and file discovery

- Parsed source languages: Rust (`.rs`, syn 2 with spans) and JS/TS family (`.js`, `.jsx`,
  `.mjs`, `.cjs`, `.ts`, `.tsx`, `.mts`, `.cts`, Oxc 0.158.0). Manifests read as data:
  `Cargo.toml`, `package.json`, `tsconfig*.json`, `next.config.*`.
- Ignore rules: `.gitignore`, `.ignore`, `.git/info/exclude` and config `exclude` globs. Tracked
  files are protected in `diff` mode even if a `.gitignore` rule matches them; untracked
  ignored files are excluded. Default-skip directories (`.git`, `node_modules`, `target`,
  `vendor`, `dist`, `build`, `coverage`, dependency/tooling caches, `__pycache__`, `.venv`, ...)
  are never traversed and their file count is reported as excluded with a diagnostic. Minified
  files (`*.min.js` and similar) and lockfiles are excluded as generated output.
- Symlinks and junctions are never followed; symlinked files/directories and paths resolving
  outside the scan root are excluded. Pathological names (broken links, loops) are skipped
  safely.
- In-scope source files that are invalid UTF-8, fail to parse, or exceed `max_file_bytes` count
  as failed coverage with reasons and make the run partial (exit 3). Parser panics are caught
  per file.
- The analysis process never executes repository code, never invokes a shell with interpolated
  arguments, never runs Cargo/npm in the scanned repository and never contacts the network.

## Positions and ordering

- Paths are root-relative, slash-separated, and never absolute.
- Lines and columns are one-based; the column unit is the Unicode scalar value (character).
- File-level findings (DEAD001, DEP001, DEP002) use line 1, column 1. Function findings use the
  function name/definition start position (TS/JS: name or `export`/declaration start; Rust:
  `fn` item position).
- Findings sort by status rank (`introduced`, `existing`, `current`, `unknown`, `resolved`), then
  rule ID, path, line, column and stable ID.

## CLI and configuration coverage

- Commands: `scan [PATH]`, `diff [PATH] [--base REV]`, `--help`, `--version`.
- Shared options: `--format text|json|markdown|prompt`, `-o/--output FILE`, `--no-color`,
  `--threads N`, `--config FILE`, `--only LIST`, `--fail-on off|low|medium|high`; `NO_COLOR` is
  honored. Unknown values are concise usage errors (exit 2).
- Exit codes: 0 clean/completed, 1 threshold met, 2 usage/config/missing base/fatal, 3 partial
  analysis; precedence 2 > 3 > 1 > 0.
- Report formats share one typed model. Text shows actionable locations first; Markdown is
  review-ready; prompt output is self-contained, prioritizes new issues in diff mode and asks
  the receiving agent to verify behavior, make minimal changes and run relevant tests. Untrusted
  repository text is escaped for terminal/Markdown and labelled in prompt output.

## Not covered in v0.2.0

- No type checking or semantic resolution; JSX/TS types are used only as liveness/type-only
  evidence.
- No macro expansion in Rust, no procedural macro awareness beyond lexical mentions, no
  `cargo metadata` or toolchain invocation.
- No bundler aliases outside `tsconfig.json` `paths`/`baseUrl`, no webpack loaders, no computed
  module specifiers.
- No Rust `DEP001`/`DEP002`; C/C++ support covers CPLX001 and DUP001.
- No watch mode, hosted daemon, auto-fix, embeddings or npm distribution.
