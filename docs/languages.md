# Language support

The complete, truthful capability matrix lives in the repository root report: [LANGUAGE_SUPPORT.md](../LANGUAGE_SUPPORT.md). It was compiled for 0.4.0; the language capability set is unchanged in 0.5.0.

Quick summary:

- **Full six-rule analysis:** Rust, JavaScript/TypeScript/JSX/TSX, Python, Go, Java.
- **Inline script analysis:** Vue, Svelte and HTML `<script>` blocks (Oxc on masked text; templates and styles are not analyzed).
- **Structural validation / inventory:** JSON, TOML, XML, CSS/SCSS/Less, YAML, Markdown, SQL, Dockerfile and build metadata. Syntax checks are bounded and warnings are non-fatal; no six-rule claims are made.
- **Tree-sitter AST adapters** for named functions and methods in C, C++, C#, PHP, Ruby, Kotlin, Swift, Dart, Lua, Scala, Shell and PowerShell, with CPLX001 complexity and DUP001 duplicate bodies. These adapters do not claim dead-code, reachability or dependency analysis; those rules remain limited to the five full-rule families.
- **Encoding:** UTF-8, UTF-8 BOM and UTF-16 LE/BE with or without BOM. Latin-1/Windows-1252 fallback is not implemented as of 0.5.0 and is reported as invalid encoding.
- **Project boundaries:** Cargo, npm/pnpm/turbo/nx, Go modules/workspaces, Python, Maven/Gradle, Composer, .NET, CMake, Dart and Ruby/Swift manifests. Duplicate findings are scoped per project; each project receives its own health score.
