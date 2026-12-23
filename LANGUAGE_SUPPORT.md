# VibeLint 0.4.0 Language Support and Capability Matrix

Date: 2026-12-21

This document states exactly what VibeLint 0.4.0 analyzes and what it only inventories. Extension detection is never presented as full rule support. The six rules are `DEAD001` (unreachable module), `DEAD002` (unreferenced private function), `DUP001` (structural duplicate function bodies), `CPLX001` (cyclomatic complexity), `DEP001` (runtime dependency cycles) and `DEP002` (unused npm dependencies).

## 1. Full six-rule adapters

| Language / format | Detection | Parser | DEAD001 | DEAD002 | DUP001 | CPLX001 | DEP001 | DEP002 | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Rust `.rs`, `Cargo.toml` | extension + manifest | `syn` 2 AST | full | full (private free functions) | full | full | n/a (Rust `mod` containment is not a runtime cycle) | n/a | Cargo targets, workspace members, `mod` graph. |
| JavaScript / TypeScript / JSX / TSX | extension | Oxc 0.158 AST | full | full | full | full | full | full | Package graph, tsconfig paths, barrel and dynamic import taint, npm dependency checks. |
| Python `.py`, `.pyi` | extension + markers | tree-sitter | full | full | full | full | full | n/a | Package/module graph with wildcard/dynamic taint. |
| Go `.go`, `go.mod` | extension + manifest | tree-sitter | full | full | full | full | full | n/a | Module/package graph, build tags are not evaluated. |
| Java `.java`, `pom.xml`, Gradle | extension + manifest | tree-sitter | full | full | full | full | full | n/a | Package graph. |

These five families remain the only formats with complete six-rule coverage. Existing evidence, taint and suppression behavior from 0.3.0 is preserved.

## 2. Embedded inline scripts in Vue, Svelte and HTML

| Format | Script extraction | Rules that can fire | What is not analyzed |
| --- | --- | --- | --- |
| Vue SFC `.vue` | Inline `<script>` / `<script setup>` blocks, `lang="ts"`, `lang="tsx"`, `lang="jsx"` | JS/TS rules on extracted functions and imports: DEAD001/DEAD002/DUP001/CPLX001 and dependency rules where module resolution succeeds | Templates, styles, external `src=` scripts, non-JS script blocks (`application/json` etc.) |
| Svelte `.svelte` | Inline `<script>` blocks, `lang="ts"` etc. | Same as Vue | Templates, styles, external scripts |
| HTML `.html`, `.htm` | Inline classic/module JavaScript script blocks | DEAD002, DUP001, CPLX001 on inline functions; DEAD001 for script modules when entries resolve | External scripts, JSON-LD/import maps, markup, styles |

Implementation details:

- Extraction masks every byte outside script bodies with spaces while preserving newlines and byte offsets (`src/embedded.rs`). Reported line and column numbers map to the original file.
- Files with no inline script are classified as structural templates (`vue`, `svelte`, `html`) and receive inventory only.
- `coverage.languages` counts these files as `vue`, `svelte` or `html` rather than claiming plain TypeScript. `coverage.unsupported` states that templates and styles are not analyzed.
- Duplicate comparison uses the existing `js-ts` language family, so an inline script function can match another JS/TS function in the same project if token bodies are identical. Project scoping still applies.

## 3. Structural formats (no six-rule claims)

| Format | Extensions / names | What 0.4.0 actually does | Rules |
| --- | --- | --- | --- |
| JSON | `.json` | Full syntax validation with `serde_json`; warnings on malformed JSON; inventory | none |
| JSONC | `.jsonc` | Inventory only; comments tolerated, no object model | none |
| TOML | `.toml` (except `vibelint.toml`, which is configuration) | Full syntax validation with the `toml` crate; warnings on malformed TOML; inventory | none |
| XML / XSD / XSL / plist | `.xml`, `.xsd`, `.xsl`, `.xslt`, `.plist` | Bounded open/close tag balance check with comments, CDATA, declarations and HTML void elements; not a validating XML parser | none |
| CSS / SCSS / Sass / Less | `.css`, `.scss`, `.sass`, `.less` | Bounded delimiter/comment/string balance check; block count; no selector or cascade analysis | none |
| YAML | `.yaml`, `.yml` (includes workspace YAML and Compose files) | Inventory and tab-indentation warning; no full YAML parser | none |
| Markdown | `.md`, `.markdown` | Inventory and heading count | none |
| SQL | `.sql` | Inventory and statement (`;`) count; no SQL parser | none |
| Dockerfile | `Dockerfile`, `Dockerfile.*` | Inventory and instruction count; never builds images | none |
| Makefile / CMake / .NET project files | `Makefile`, `GNUmakefile`, `CMakeLists.txt`, `*.csproj`, `*.sln`, `*.fsproj`, `*.vbproj` | Build metadata inventory and project-boundary detection | none |

Structural files count toward `coverage.analyzed` as evidenced inventory and always carry an explicit reason in `coverage.unsupported`. They never enter the function, cycle or dependency denominators of the health score. Syntax-check failures are bounded warnings, not fatal parse failures, so a malformed YAML or JSON data file does not make the whole code scan partial.

## 4. Syntax analysis and inventory

| Language | Extensions | 0.4.0 behavior | Six-rule analysis |
| --- | --- | --- | --- |
| C | `.c`, `.h` | Tree-sitter, named definitions with bodies | CPLX001 and DUP001 only |
| C++ | `.cc`, `.cpp`, `.cxx`, `.hpp`, `.hh`, `.hxx` | Tree-sitter, named definitions with bodies | CPLX001 and DUP001 only |
| C# | `.cs` | Tree-sitter, named definitions with bodies | CPLX001 and DUP001 only |
| PHP mixed HTML | `.php`, `.phtml` | Tree-sitter, named definitions with bodies | CPLX001 and DUP001 only |
| Kotlin | `.kt`, `.kts` | tree-sitter-kotlin-ng AST, named functions with bodies | CPLX001 and DUP001 only |
| Swift | `.swift` | tree-sitter-swift AST, named functions and initializers with bodies | CPLX001 and DUP001 only |
| Ruby | `.rb`, `.gemspec`, `Gemfile` | Tree-sitter, named definitions with bodies | CPLX001 and DUP001 only |
| Dart | `.dart`, `pubspec.yaml` | tree-sitter-dart AST, named functions and methods with bodies | CPLX001 and DUP001 only |
| Lua | `.lua` | tree-sitter-lua AST, named function declarations with bodies | CPLX001 and DUP001 only |
| Scala | `.scala`, `.sc` | tree-sitter-scala AST, named function definitions with bodies | CPLX001 and DUP001 only |
| Shell | `.sh`, `.bash`, `.zsh`, `.ksh` | tree-sitter-bash AST, named functions with bodies | CPLX001 and DUP001 only |
| PowerShell | `.ps1`, `.psm1`, `.psd1` | tree-sitter-powershell AST, named functions/methods with bodies | CPLX001 and DUP001 only |

These twelve syntax adapters extract named function definitions with bodies, count branch points for CPLX001 and compare normalized token sequences for DUP001 within one language family and project. They preserve identifier spelling and skip nested functions during duplicate matching. They do not infer unused declarations, module reachability, import cycles, or unused packages; those claims remain limited to the five full-rule families. Source files that fail to parse count as `failed`, receive an `invalid-encoding` or syntax diagnostic and make the scan partial (exit 3), like the existing full adapters. Syntax support is verified by `tests/new_features.rs::new_language_adapters_extract_complexity_and_duplicates_without_unsupported_files` for all twelve languages; external analyzer comparisons for them were not run.

## 5. Encoding support

| Encoding | Detection | Behavior |
| --- | --- | --- |
| UTF-8 | default | Decoded directly. |
| UTF-8 with BOM | `EF BB BF` | BOM stripped, decoded as UTF-8. |
| UTF-16 LE with BOM | `FF FE` | Decoded with `encoding_rs`; warning `decoded source as UTF-16LE`; invalid surrogate sequences fail the file as `invalid-encoding`. |
| UTF-16 BE with BOM | `FE FF` | Same as above with `UTF-16BE`. |
| UTF-16 LE/BE without BOM | even-length NUL-lane heuristic | Decoded when NUL bytes are concentrated in one byte lane; warning states "without BOM". |
| Invalid UTF-8/UTF-16 | none | File fails with `invalid-encoding`, counts toward `coverage.failed` and makes analysis partial (exit 3). |
| Latin-1 / Windows-1252 | not supported in 0.4.0 | Reported as invalid encoding; no heuristic fallback is claimed. |

UTF-16 binary detection and decoding were verified with ASCII, Persian content inside strings, and malformed surrogates (`tests/languages_monorepo.rs`).

## 6. Project and workspace boundaries

Project roots are detected from manifests and workspace files across ecosystems. The nearest enclosing root owns each file; findings and duplicate groups are scoped per project.

| Ecosystem | Recognized files | Notes |
| --- | --- | --- |
| Node / JS / TS | `package.json`, `pnpm-workspace.yaml`, `turbo.json`, `nx.json` | Workspace members are detected through their own manifests; root workspace aggregators do not swallow member files. |
| Rust | `Cargo.toml` | Nested crates and workspace members. |
| Go | `go.mod`, `go.work` | Module boundaries. |
| Python | `pyproject.toml`, `setup.py`, `setup.cfg` | Package boundaries. |
| Java / Kotlin | `pom.xml`, `build.gradle`, `build.gradle.kts` | Build roots. |
| PHP | `composer.json` | Composer package roots. |
| .NET | `*.csproj`, `*.fsproj`, `*.vbproj`, `*.sln` | Project/solution roots. |
| CMake | `CMakeLists.txt` | Build root. |
| Dart | `pubspec.yaml` | Package root. |
| Ruby | `Gemfile`, `*.gemspec` | Tree-sitter, named definitions with bodies | CPLX001 and DUP001 only |
| Swift | `Package.swift` | Swift package root. |

Behavior:

- `DUP001` groups include the project root in their grouping key. Identical functions in two different applications of a monorepo are not reported as one cross-project duplicate group.
- `DEAD002`, `DEAD001`, `DEP001` and `DEP002` already use their language-specific scope (crate, JS package, Go module/package, Python package, Java package); per-project report scoping keeps findings attribution consistent.
- Each `projects[]` entry has its own `files`, `logical_lines`, `languages`, `findings_by_rule`, `manifests`, `ecosystems` and independent `health` score. Top-level `health` remains the aggregate repository score.
- A synthetic root project is added only when files exist outside every manifest directory (or when a manifest exists at the root). A monorepo with only member packages does not receive an empty catch-all project.

## 7. Capability summary

| Capability | Status |
| --- | --- |
| Full six-rule static analysis | Rust, JavaScript/TypeScript/JSX/TSX, Python, Go, Java |
| Inline script analysis | Vue, Svelte, HTML (script blocks only) |
| Structural validation / inventory | JSON, TOML, XML, CSS/SCSS/Less, YAML, Markdown, SQL, Dockerfile, Make/Rake/CMake/.NET metadata |
| Named function complexity and duplicate bodies | C, C++, C#, PHP, Ruby, Kotlin, Swift, Dart, Lua, Scala, Shell, PowerShell (AST adapters; no dead-code or dependency claims) |
| Inventory only | Metadata formats such as JSONC and build metadata (Make, CMake, .NET project files); none of the twelve syntax-adapter languages |
| Encoding | UTF-8, UTF-8 BOM, UTF-16 LE/BE with or without BOM |
| Archive inputs | ZIP/ZIP64, TAR, TAR.GZ/TGZ, TAR.XZ, TAR.BZ2, TAR.ZST, GZIP, 7Z; RAR rejected explicitly |

## 8. Verification

Automated tests covering this matrix:

- `tests/languages_monorepo.rs`: monorepo project boundaries and independent health, generated-file modes, Vue/Svelte/HTML scripts, structural formats, UTF-16/UTF-8 BOM decoding, streaming determinism and cache behavior.
- `tests/archives.rs`: archive formats, safety, nesting and persistence across CLI.
- `tests/mcp_server.rs`: MCP archive path and parity.
- `tests/rules_js.rs`, `tests/rules_new_langs.rs`, `tests/acceptance_rust.rs`: full-adapter regressions preserved from 0.3.0.

The machine-readable capability rows also live in `src/structural.rs` (`capability_matrix()`).
